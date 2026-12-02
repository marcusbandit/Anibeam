// The sidebar (#1012): one flat column a step up from the ground, holding four places and three
// round buttons, glyphs only, each named by its tip. The brand at the top, then Home, Library,
// Airing and Downloads as square tiles, and at the foot Join room, Support and Settings. The column is
// one tile wide plus the same gap on each side as between the tiles, so a lit tile sits with
// an even margin all round. The pages that used to have glyphs of their own live inside a
// place: the feed opens from Home's week, and Watching, Stats and Show info are tabs of
// Library, so the rail lights Library while one of them is open. The title language is a
// row in Settings, Appearance, and the version with What's new is in Settings, About. The
// active place takes the soft accent; nothing else is lit.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    // The page open now, or the rail page the trail last passed through; the rail lights the
    // place that holds it
    property string page: "home"
    // Complete subscriptions waiting to be cleared: a red count on Downloads
    property int downloadsBadge: 0
    // An update waits: a red dot on Settings until it is installed, and its line in the tip
    property bool settingsBadge: false
    property string settingsNote: ""
    // A place picked, by the page it opens
    signal picked(string page)
    // Watch together (#846): lit while in a room or while its panel is up
    property bool inRoom: false
    property bool roomOpen: false
    signal roomClicked()
    // The Support menu is up: the heart stays lit as if hovered
    property bool supportOpen: false
    signal supportClicked(var anchor)

    // `key` names the --drive target (rail-<key>) and the page it opens, `msg` the words
    readonly property var places: [
        { key: "home", msg: "rail-home", icon: "house", activeIcon: "house-filled" },
        { key: "library", msg: "rail-library", icon: "library-big", activeIcon: "library-big-filled" },
        { key: "airing", msg: "rail-airing", icon: "radio", activeIcon: "radio-filled" },
        { key: "downloads", msg: "rail-downloads", icon: "download", activeIcon: "download-filled" }
    ]

    // A rail glyph: lifts on hover or selection, and plays a short engagement bounce when
    // clicked or selected (plus a subtle 60-degree turn for the 6-tooth Settings gear).
    component RailGlyph: Icon {
        id: g
        property bool active: false
        property bool hovered: false
        property real activeScale: 1.08
        property real hoverScale: 1.06
        property bool spinOnEngage: false
        property bool ready: false
        anchors.centerIn: parent
        scale: theme.reducedMotion ? 1 : (active ? activeScale : (hovered ? hoverScale : 1))
        Behavior on scale { NumberAnimation { duration: 160; easing.type: Easing.OutBack } }
        transform: Scale {
            id: popScale
            origin.x: g.width / 2
            origin.y: g.height / 2
            xScale: 1
            yScale: 1
        }
        SequentialAnimation {
            id: popAnim
            ParallelAnimation {
                NumberAnimation { target: popScale; property: "xScale"; to: 0.84; duration: 60; easing.type: Easing.OutQuad }
                NumberAnimation { target: popScale; property: "yScale"; to: 0.84; duration: 60; easing.type: Easing.OutQuad }
            }
            ParallelAnimation {
                NumberAnimation { target: popScale; property: "xScale"; to: 1.16; duration: 170; easing.type: Easing.OutBack; easing.overshoot: 2.0 }
                NumberAnimation { target: popScale; property: "yScale"; to: 1.16; duration: 170; easing.type: Easing.OutBack; easing.overshoot: 2.0 }
            }
            ParallelAnimation {
                NumberAnimation { target: popScale; property: "xScale"; to: 1.0; duration: 130; easing.type: Easing.OutCubic }
                NumberAnimation { target: popScale; property: "yScale"; to: 1.0; duration: 130; easing.type: Easing.OutCubic }
            }
        }
        NumberAnimation {
            id: spinAnim
            target: g
            property: "rotation"
            from: 0
            to: 60
            duration: 280
            easing.type: Easing.OutBack
            onFinished: g.rotation = 0
        }
        function engage() {
            if (theme.reducedMotion) return
            popAnim.restart()
            if (spinOnEngage) spinAnim.restart()
        }
        onActiveChanged: if (ready && active && !popAnim.running) engage()
        Component.onCompleted: ready = true
    }
    // Which place holds each page that is not a place itself. Library's three must match the
    // pages in LibraryTabs.qml
    readonly property var holders: ({ feed: "home", watching: "library", stats: "library", metadata: "library" })
    readonly property string lit: holders[page] || page

    // One gap everywhere: beside the tiles, between them and above the brand
    readonly property real pad: theme.space(2)
    readonly property real itemWidth: theme.space(12)
    width: itemWidth + pad * 2
    // The frame cuts its status strip to this, so the two share one band along the foot
    readonly property real footHeight: theme.space(9)
    readonly property real roundSize: itemWidth
    // A short window shrinks the place tiles before they run under the round buttons at the
    // foot; a tall one leaves them square. Upper: the brand, a gap and four tiles, a gap between
    // each; lower: three round buttons over the bottom gap.
    readonly property real tileSize: {
        var brand = itemWidth - theme.space(2)
        var free = height - (pad + theme.space(1)) - brand - pad * 6 - pad - (roundSize * 3 + pad * 3)
        return Math.max(theme.space(8), Math.min(itemWidth, Math.floor(free / 4)))
    }

    Rectangle { anchors.fill: parent; color: theme.tile }
    Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: theme.line }

    Column {
        id: upper
        x: root.pad
        // The brand sits as far from the top as from the sides
        y: root.pad + theme.space(1)
        spacing: root.pad

        Image {
            x: (root.itemWidth - width) / 2
            width: root.itemWidth - theme.space(2); height: width
            source: Qt.resolvedUrl("../../assets/" + (Theme.appIcon === "dark" ? "icon-dark.png" : Shell.defaultIcon))
            sourceSize: Qt.size(96, 96)
            // Decoded off the Qt thread, not inside the frame's first build
            asynchronous: true
            smooth: true
        }
        Item { width: 1; height: root.pad }

        Repeater {
            model: root.places
            Rectangle {
                id: entry
                required property var modelData
                objectName: "rail-" + modelData.key   // a --drive target
                readonly property bool on: modelData.key === root.lit
                readonly property int badge: modelData.key === "downloads" ? root.downloadsBadge : 0
                Accessible.role: Accessible.PageTab
                Accessible.name: badge > 0 ? words.t("rail-downloads-complete", { count: badge }) : words.t(modelData.msg)
                Accessible.selected: on
                function activate() { entryIcon.engage(); root.picked(entry.modelData.key) }
                Accessible.onPressAction: entry.activate()
                width: root.itemWidth
                height: root.tileSize
                radius: theme.radiusTile
                color: on ? theme.accentSoft : m.containsMouse ? theme.raised : "transparent"
                border.color: entry.activeFocus ? theme.focusRing : "transparent"
                border.width: 1
                scale: theme.reducedMotion ? 1 : (m.pressed ? 0.97 : 1)
                activeFocusOnTab: true
                Keys.onReturnPressed: entry.activate()
                Keys.onSpacePressed: entry.activate()
                RailGlyph {
                    id: entryIcon
                    glyph: entry.on ? entry.modelData.activeIcon : entry.modelData.icon
                    size: theme.space(6)
                    active: entry.on
                    hovered: m.containsMouse
                    color: entry.on ? theme.accent : (m.containsMouse ? theme.text : theme.textDim)
                }
                MouseArea { id: m; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: entry.activate() }
                Tooltip { text: entry.Accessible.name }
                // Complete subscriptions on Downloads: a red count over the glyph's top right
                Rectangle {
                    objectName: "rail-downloads-badge"
                    visible: entry.badge > 0
                    height: theme.space(4.5)
                    width: Math.max(height, badgeText.implicitWidth + theme.space(2))
                    radius: height / 2
                    x: entry.width - width * 0.8
                    y: -height * 0.2
                    color: theme.red
                    border.color: theme.tile
                    border.width: 2
                    Label {
                        id: badgeText
                        anchors.centerIn: parent
                        text: entry.badge > 99 ? "99+" : String(entry.badge)
                        role: "ledger"
                        font.pointSize: theme.typeSmall * 0.85
                        font.weight: 600
                        color: theme.contrast(theme.red, Qt.rgba(1, 1, 1, 1)) >= 4.5 ? "#ffffff" : "#0d0e11"
                    }
                }
            }
        }
    }

    // The foot: Join room, Support and Settings, round and named by their tips
    Column {
        id: lower
        x: root.pad
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.pad
        spacing: root.pad

        // Watch together (#888): not a page, a panel; Ctrl+J opens it too
        Rectangle {
            id: roomEntry
            objectName: "rail-room"
            readonly property bool on: root.inRoom || root.roomOpen
            function activate() { roomIcon.engage(); root.roomClicked() }
            Accessible.role: Accessible.Button
            Accessible.name: words.t(root.inRoom ? "rail-in-room" : "rail-join-room")
            Accessible.onPressAction: roomEntry.activate()
            x: (root.itemWidth - width) / 2
            width: root.roundSize; height: width
            radius: width / 2
            color: on ? theme.accentSoft : rm.containsMouse ? theme.raised : "transparent"
            border.color: roomEntry.activeFocus ? theme.focusRing : "transparent"
            border.width: 1
            scale: theme.reducedMotion ? 1 : (rm.pressed ? 0.95 : 1)
            activeFocusOnTab: true
            Keys.onReturnPressed: roomEntry.activate()
            Keys.onSpacePressed: roomEntry.activate()
            RailGlyph {
                id: roomIcon
                glyph: roomEntry.on ? "users-filled" : "users"
                size: theme.space(5)
                active: roomEntry.on
                hovered: rm.containsMouse
                color: roomEntry.on ? theme.accent : (rm.containsMouse ? theme.text : theme.textDim)
            }
            MouseArea { id: rm; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: roomEntry.activate() }
            Tooltip { text: root.inRoom ? words.t("rail-room-in") : words.t("rail-room") }
        }

        // Support Anibeam (#1028): opens a popover menu with GitHub Sponsors and Ko-fi
        Rectangle {
            id: supportEntry
            objectName: "rail-support"
            function activate() { supportIcon.engage(); root.supportClicked(supportEntry) }
            Accessible.role: Accessible.Button
            Accessible.name: words.t("rail-support")
            Accessible.onPressAction: supportEntry.activate()
            x: (root.itemWidth - width) / 2
            width: root.roundSize; height: width
            radius: width / 2
            // The one warm thing on the rail: a rose heart, filled on a rose wash while hovered or open
            readonly property color love: "#E0707F"
            readonly property bool lit: supm.containsMouse || root.supportOpen
            color: lit ? Qt.rgba(love.r, love.g, love.b, 0.12) : "transparent"
            border.color: supportEntry.activeFocus ? theme.focusRing : "transparent"
            border.width: 1
            scale: theme.reducedMotion ? 1 : (supm.pressed ? 0.95 : 1)
            activeFocusOnTab: true
            Keys.onReturnPressed: supportEntry.activate()
            Keys.onSpacePressed: supportEntry.activate()
            RailGlyph {
                id: supportIcon
                glyph: supportEntry.lit ? "heart-filled" : "heart"
                size: theme.space(5)
                active: root.supportOpen
                hovered: supm.containsMouse
                activeScale: 1.1
                hoverScale: 1.1
                color: supportEntry.love
            }
            MouseArea { id: supm; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: supportEntry.activate() }
            Tooltip { text: words.t("rail-support") }
        }

        Rectangle {
            id: settingsEntry
            objectName: "rail-settings"
            readonly property bool on: root.lit === "settings"
            function activate() { settingsIcon.engage(); root.picked("settings") }
            Accessible.role: Accessible.PageTab
            Accessible.name: words.t("rail-settings")
            Accessible.selected: on
            Accessible.onPressAction: settingsEntry.activate()
            x: (root.itemWidth - width) / 2
            width: root.roundSize; height: width
            radius: width / 2
            color: on ? theme.accentSoft : sm.containsMouse ? theme.raised : "transparent"
            border.color: settingsEntry.activeFocus ? theme.focusRing : "transparent"
            border.width: 1
            scale: theme.reducedMotion ? 1 : (sm.pressed ? 0.95 : 1)
            activeFocusOnTab: true
            Keys.onReturnPressed: settingsEntry.activate()
            Keys.onSpacePressed: settingsEntry.activate()
            RailGlyph {
                id: settingsIcon
                glyph: settingsEntry.on ? "settings-filled" : "settings"
                size: theme.space(5)
                active: settingsEntry.on
                hovered: sm.containsMouse
                spinOnEngage: true
                color: settingsEntry.on ? theme.accent : (sm.containsMouse ? theme.text : theme.textDim)
            }
            MouseArea { id: sm; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: settingsEntry.activate() }
            Tooltip { text: root.settingsBadge && root.settingsNote !== "" ? words.t("rail-settings-note", { note: root.settingsNote }) : words.t("rail-settings") }
            // An update waits: a red dot over the glyph's top right
            Rectangle {
                objectName: "rail-settings-badge"
                visible: root.settingsBadge
                width: theme.space(3.5); height: width
                radius: width / 2
                x: settingsEntry.width - width * 1.1
                y: width * 0.1
                color: theme.red
                border.color: theme.tile
                border.width: 2
            }
        }
    }
}
