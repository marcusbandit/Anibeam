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
    // A linked TV (#1977): shown once a device turned up or a link is on, lit while linked
    property bool castShown: false
    property bool castOn: false
    property string castTip: ""
    signal castClicked(var anchor)
    // The Support menu is up: the heart stays lit as if hovered
    property bool supportOpen: false
    signal supportClicked(var anchor)

    // Tip modes, one per group of tiles (see Tooltip.Group): the four places are one group, the
    // round buttons at the foot another. Each has its own delay before the first tip and its own
    // time to stay in tip mode after the pointer has left.
    Tooltip.Group { id: placesTips; showDelay: 600; grace: 500 }
    Tooltip.Group { id: footTips; showDelay: 600; grace: 500 }

    // `key` names the --drive target (rail-<key>) and the page it opens, `msg` the words
    readonly property var places: [
        { key: "home", msg: "rail-home", icon: "house", activeIcon: "house-filled" },
        { key: "library", msg: "rail-library", icon: "library-big", activeIcon: "library-big-filled" },
        { key: "airing", msg: "rail-airing", icon: "radio", activeIcon: "radio-filled" },
        { key: "downloads", msg: "rail-downloads", icon: "download", activeIcon: "download-filled" }
    ]

    // A rail glyph: cross-fades and subtly blooms from its outline to its filled variant when
    // active, and lifts gently with the same understated settle across the whole rail.
    component RailGlyph: Item {
        id: g
        property string outlineGlyph: ""
        property string filledGlyph: ""
        property real size: theme.space(5)
        property color color: theme.text
        property bool lit: false
        property real litScale: 1.06
        anchors.centerIn: parent
        width: size
        height: size
        scale: theme.reducedMotion || !lit ? 1 : litScale
        Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        Behavior on color { enabled: !theme.reducedMotion; ColorAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }

        Icon {
            anchors.centerIn: parent
            glyph: g.outlineGlyph
            size: g.size
            color: g.color
            opacity: g.lit ? 0 : 1
            Behavior on opacity { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        }
        Icon {
            anchors.centerIn: parent
            glyph: g.filledGlyph
            size: g.size
            color: g.color
            opacity: g.lit ? 1 : 0
            scale: theme.reducedMotion || g.lit ? 1 : 0.84
            Behavior on opacity { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
            Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        }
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
        var rounds = castShown ? 4 : 3
        var free = height - (pad + theme.space(1)) - brand - pad * 6 - pad - (roundSize * rounds + pad * rounds)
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
                Accessible.onPressAction: root.picked(modelData.key)
                width: root.itemWidth
                height: root.tileSize
                radius: theme.radiusTile
                color: on ? theme.accentSoft : m.containsMouse ? theme.raised : "transparent"
                Behavior on color { enabled: !theme.reducedMotion; ColorAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                scale: theme.reducedMotion ? 1 : (m.pressed ? 0.96 : 1)
                Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                activeFocusOnTab: true
                Keys.onReturnPressed: root.picked(modelData.key)
                Keys.onSpacePressed: root.picked(modelData.key)
                Keys.onEnterPressed: root.picked(modelData.key)
                RailGlyph {
                    outlineGlyph: entry.modelData.icon
                    filledGlyph: entry.modelData.activeIcon
                    size: theme.space(6)
                    lit: entry.on
                    color: entry.on ? theme.accentInk : (m.containsMouse ? theme.text : theme.textDim)
                }
                FocusRing {}
                // Grown into the rail's gaps, half a gap up and down and the side gap across,
                // so no point on the column between two tiles is dead
                MouseArea {
                    id: m
                    anchors.fill: parent
                    anchors.topMargin: -root.pad / 2; anchors.bottomMargin: -root.pad / 2
                    anchors.leftMargin: -root.pad; anchors.rightMargin: -root.pad
                    hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                    onClicked: root.picked(entry.modelData.key)
                }
                Tooltip { group: placesTips; side: "right"; text: entry.Accessible.name }
                // Complete subscriptions on Downloads: an accent count over the glyph's top right.
                // Done is not an error, so not red; the Following lens carries the same dot
                Rectangle {
                    objectName: "rail-downloads-badge"
                    visible: entry.badge > 0
                    height: theme.space(4.5)
                    width: Math.max(height, badgeText.implicitWidth + theme.space(2))
                    radius: height / 2
                    x: entry.width - width * 0.8
                    y: -height * 0.2
                    color: theme.accent
                    border.color: theme.tile
                    border.width: 2
                    Label {
                        id: badgeText
                        anchors.centerIn: parent
                        text: entry.badge > 99 ? "99+" : String(entry.badge)
                        role: "ledger"
                        font.pointSize: theme.typeSmall
                        font.weight: theme.roleWeight("title")
                        color: theme.inkOn(theme.accent)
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
            Accessible.role: Accessible.Button
            Accessible.name: words.t(root.inRoom ? "rail-in-room" : "rail-join-room")
            Accessible.onPressAction: root.roomClicked()
            x: (root.itemWidth - width) / 2
            width: root.roundSize; height: width
            radius: width / 2
            color: on ? theme.accentSoft : rm.containsMouse ? theme.raised : "transparent"
                Behavior on color { enabled: !theme.reducedMotion; ColorAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
            scale: theme.reducedMotion ? 1 : (rm.pressed ? 0.95 : 1)
            Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
            activeFocusOnTab: true
            Keys.onReturnPressed: root.roomClicked()
            Keys.onSpacePressed: root.roomClicked()
            Keys.onEnterPressed: root.roomClicked()
            RailGlyph {
                outlineGlyph: "users"
                filledGlyph: "users-filled"
                size: theme.space(5)
                lit: roomEntry.on
                color: roomEntry.on ? theme.accentInk : (rm.containsMouse ? theme.text : theme.textDim)
            }
            FocusRing {}
            // Grown into the gaps around it like the place tiles
            MouseArea {
                id: rm
                anchors.fill: parent
                anchors.topMargin: -root.pad / 2; anchors.bottomMargin: -root.pad / 2
                anchors.leftMargin: -root.pad; anchors.rightMargin: -root.pad
                hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                onClicked: root.roomClicked()
            }
            Tooltip { group: footTips; side: "right"; text: root.inRoom ? words.t("rail-room-in") : words.t("rail-room") }
        }

        // A linked TV (#1977): the device picker, and the way to the control panel
        Rectangle {
            id: castEntry
            objectName: "rail-cast"
            visible: root.castShown
            Accessible.role: Accessible.Button
            Accessible.name: root.castTip
            Accessible.onPressAction: root.castClicked(castEntry)
            x: (root.itemWidth - width) / 2
            width: root.roundSize; height: width
            radius: width / 2
            color: root.castOn ? theme.accentSoft : cm.containsMouse ? theme.raised : "transparent"
            Behavior on color { enabled: !theme.reducedMotion; ColorAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
            scale: theme.reducedMotion ? 1 : (cm.pressed ? 0.95 : 1)
            Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
            activeFocusOnTab: visible
            Keys.onReturnPressed: root.castClicked(castEntry)
            Keys.onSpacePressed: root.castClicked(castEntry)
            Keys.onEnterPressed: root.castClicked(castEntry)
            RailGlyph {
                outlineGlyph: "cast"
                filledGlyph: "cast"
                size: theme.space(5)
                lit: root.castOn
                color: root.castOn ? theme.accentInk : (cm.containsMouse ? theme.text : theme.textDim)
            }
            FocusRing {}
            MouseArea {
                id: cm
                anchors.fill: parent
                anchors.topMargin: -root.pad / 2; anchors.bottomMargin: -root.pad / 2
                anchors.leftMargin: -root.pad; anchors.rightMargin: -root.pad
                hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                onClicked: root.castClicked(castEntry)
            }
            Tooltip { group: footTips; side: "right"; text: root.castTip }
        }

        // Support Anibeam (#1028): opens a popover menu with GitHub Sponsors and Ko-fi
        Rectangle {
            id: supportEntry
            objectName: "rail-support"
            Accessible.role: Accessible.Button
            Accessible.name: words.t("rail-support")
            Accessible.onPressAction: root.supportClicked(supportEntry)
            x: (root.itemWidth - width) / 2
            width: root.roundSize; height: width
            radius: width / 2
            // The one warm thing on the rail: a red heart, filled on a red wash while hovered or open
            readonly property bool lit: supm.containsMouse || root.supportOpen
            color: lit ? theme.redSoft : "transparent"
            Behavior on color { enabled: !theme.reducedMotion; ColorAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
            scale: theme.reducedMotion ? 1 : (supm.pressed ? 0.95 : 1)
            Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
            activeFocusOnTab: true
            Keys.onReturnPressed: root.supportClicked(supportEntry)
            Keys.onSpacePressed: root.supportClicked(supportEntry)
            Keys.onEnterPressed: root.supportClicked(supportEntry)
            RailGlyph {
                outlineGlyph: "heart"
                filledGlyph: "heart-filled"
                size: theme.space(5)
                lit: supportEntry.lit
                litScale: 1.1
                color: theme.red
            }
            FocusRing {}
            // Grown into the gaps around it like the place tiles
            MouseArea {
                id: supm
                anchors.fill: parent
                anchors.topMargin: -root.pad / 2; anchors.bottomMargin: -root.pad / 2
                anchors.leftMargin: -root.pad; anchors.rightMargin: -root.pad
                hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                onClicked: root.supportClicked(supportEntry)
            }
            Tooltip { group: footTips; side: "right"; text: words.t("rail-support") }
        }

        Rectangle {
            id: settingsEntry
            objectName: "rail-settings"
            readonly property bool on: root.lit === "settings"
            Accessible.role: Accessible.PageTab
            Accessible.name: words.t("rail-settings")
            Accessible.selected: on
            Accessible.onPressAction: root.picked("settings")
            x: (root.itemWidth - width) / 2
            width: root.roundSize; height: width
            radius: width / 2
            color: on ? theme.accentSoft : sm.containsMouse ? theme.raised : "transparent"
            Behavior on color { enabled: !theme.reducedMotion; ColorAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
            scale: theme.reducedMotion ? 1 : (sm.pressed ? 0.95 : 1)
            Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
            activeFocusOnTab: true
            Keys.onReturnPressed: root.picked("settings")
            Keys.onSpacePressed: root.picked("settings")
            Keys.onEnterPressed: root.picked("settings")
            RailGlyph {
                outlineGlyph: "settings"
                filledGlyph: "settings-filled"
                size: theme.space(5)
                lit: settingsEntry.on
                color: settingsEntry.on ? theme.accentInk : (sm.containsMouse ? theme.text : theme.textDim)
            }
            FocusRing {}
            // Grown into the gaps around it like the place tiles
            MouseArea {
                id: sm
                anchors.fill: parent
                anchors.topMargin: -root.pad / 2; anchors.bottomMargin: -root.pad
                anchors.leftMargin: -root.pad; anchors.rightMargin: -root.pad
                hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                onClicked: root.picked("settings")
            }
            Tooltip { group: footTips; side: "right"; text: root.settingsBadge && root.settingsNote !== "" ? words.t("rail-settings-note", { note: root.settingsNote }) : words.t("rail-settings") }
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
