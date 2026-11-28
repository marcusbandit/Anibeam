// Quick post-onboarding spotlight tour on Home: walks through the 6 sidebar rail stops
// with an eased spotlight cutout and gliding callout card. Always skippable via Skip,
// Escape, or clicking outside; remembers completion in shell.conf so it never nags twice.
import QtQuick
import QtCore
import com.marcusrosado.Anibeam

Item {
    id: root
    objectName: "tour-overlay"
    anchors.fill: parent
    visible: opacity > 0.01
    opacity: active ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: theme.reducedMotion ? 0 : 200; easing.type: Easing.OutCubic } }

    property bool active: false
    property int step: 0

    Settings {
        id: kept
        location: Shell.settingsUrl
        category: "tour"
        property bool done: false
    }

    readonly property var stops: [
        { target: "rail-home", icon: "house", tint: theme.cyan,
          title: words.t("tour-home-title"), body: words.t("tour-home-body") },
        { target: "rail-library", icon: "layers", tint: theme.green,
          title: words.t("tour-library-title"), body: words.t("tour-library-body") },
        { target: "rail-airing", icon: "radio", tint: theme.blue,
          title: words.t("tour-airing-title"), body: words.t("tour-airing-body") },
        { target: "rail-downloads", icon: "download", tint: theme.purple,
          title: words.t("tour-downloads-title"), body: words.t("tour-downloads-body") },
        { target: "rail-room", icon: "users", tint: theme.cyan,
          title: words.t("tour-together-title"), body: words.t("tour-together-body") },
        { target: "rail-settings", icon: "settings", tint: theme.accent,
          title: words.t("tour-settings-title"), body: words.t("tour-settings-body") }
    ]
    readonly property var currentStop: stops[Math.max(0, Math.min(step, stops.length - 1))]

    // Spotlight geometry (animated smoothly between rail icons)
    property real spotX: 8
    property real spotY: 60
    property real spotW: 48
    property real spotH: 48
    Behavior on spotX { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
    Behavior on spotY { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
    Behavior on spotW { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
    Behavior on spotH { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }

    function findByObjectName(item, name) {
        if (!item) return null
        if (item.objectName === name && item.visible) return item
        var kids = item.children || []
        for (var i = 0; i < kids.length; i++) {
            var hit = findByObjectName(kids[i], name)
            if (hit) return hit
        }
        return null
    }
    function measureSpot() {
        if (!active || !currentStop) return
        var target = findByObjectName(frame, currentStop.target)
        if (!target) return
        var pt = target.mapToItem(root, 0, 0)
        var pad = 6
        spotX = Math.max(0, pt.x - pad)
        spotY = Math.max(0, pt.y - pad)
        spotW = target.width + pad * 2
        spotH = target.height + pad * 2
    }

    function open(force) {
        if (!force && kept.done) return
        if (Shell.shoot !== "" || Shell.driveOut !== "") return
        step = 0
        active = true
        frame.escapeStack.push("tour", root)
        Qt.callLater(measureSpot)
        forceActiveFocus()
    }
    function close() {
        if (!active) return
        kept.done = true
        active = false
        frame.escapeStack.pop(root)
        frame.focusPage(root)
    }
    function next() {
        if (step < stops.length - 1) { step++; Qt.callLater(measureSpot) }
        else close()
    }
    function prev() {
        if (step > 0) { step--; Qt.callLater(measureSpot) }
    }

    onStepChanged: Qt.callLater(measureSpot)
    onWidthChanged: if (active) Qt.callLater(measureSpot)
    onHeightChanged: if (active) Qt.callLater(measureSpot)

    Keys.onReturnPressed: next()
    Keys.onEnterPressed: next()
    Keys.onRightPressed: next()
    Keys.onLeftPressed: prev()

    // Four-rectangle spotlight scrim: dims everything except the highlighted rail icon
    readonly property color scrimColor: Qt.rgba(0, 0, 0, theme.dark ? 0.62 : 0.45)
    Rectangle { x: 0; y: 0; width: root.width; height: Math.max(0, root.spotY); color: root.scrimColor }
    Rectangle { x: 0; y: root.spotY + root.spotH; width: root.width; height: Math.max(0, root.height - (root.spotY + root.spotH)); color: root.scrimColor }
    Rectangle { x: 0; y: root.spotY; width: Math.max(0, root.spotX); height: root.spotH; color: root.scrimColor }
    Rectangle { x: root.spotX + root.spotW; y: root.spotY; width: Math.max(0, root.width - (root.spotX + root.spotW)); height: root.spotH; color: root.scrimColor }

    // Clicking anywhere outside the card dismisses the tour cleanly
    MouseArea {
        anchors.fill: parent
        enabled: root.active
        onClicked: root.close()
    }

    // Crisp animated glow ring around the highlighted rail target
    Rectangle {
        x: root.spotX; y: root.spotY; width: root.spotW; height: root.spotH
        radius: theme.radiusTile
        color: "transparent"
        border.width: 2
        border.color: root.currentStop ? Qt.rgba(root.currentStop.tint.r, root.currentStop.tint.g, root.currentStop.tint.b, 0.85) : theme.accent
        Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
    }

    // Floating callout card beside the spotlighted rail icon
    Tile {
        id: card
        objectName: "tour-card"
        readonly property real targetX: Math.min(root.width - width - theme.space(4), root.spotX + root.spotW + theme.space(4))
        readonly property real targetY: Math.max(theme.space(4), Math.min(root.height - height - theme.space(4), root.spotY + (root.spotH - height) / 2))
        x: targetX
        y: targetY
        Behavior on x { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
        Behavior on y { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
        width: Math.min(theme.space(92), Math.max(theme.space(64), root.width - (root.spotX + root.spotW) - theme.space(8)))
        padding: theme.space(5)
        height: cardCol.implicitHeight + padding * 2
        raised: true
        clip: true
        readonly property color tint: root.currentStop ? root.currentStop.tint : theme.accent
        borderColor: Qt.rgba(tint.r, tint.g, tint.b, 0.55)
        borderWidth: 1.5
        Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }

        // Eat clicks inside the card so they don't dismiss the backdrop
        MouseArea { anchors.fill: parent; anchors.margins: -card.padding }

        Rectangle {
            anchors.fill: parent; anchors.margins: -card.padding + 1
            radius: Math.max(0, card.radius - 1)
            gradient: Gradient {
                GradientStop {
                    position: 0.0
                    color: Qt.rgba(card.tint.r, card.tint.g, card.tint.b, theme.dark ? 0.16 : 0.10)
                    Behavior on color { ColorAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                }
                GradientStop { position: 0.75; color: "transparent" }
            }
        }

        Column {
            id: cardCol
            width: parent.width
            spacing: theme.space(3.5)

            Row {
                width: parent.width
                spacing: theme.space(3)
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: theme.space(9); height: width; radius: width / 2
                    color: Qt.rgba(card.tint.r, card.tint.g, card.tint.b, 0.18)
                    border.width: 1; border.color: Qt.rgba(card.tint.r, card.tint.g, card.tint.b, 0.5)
                    Icon { anchors.centerIn: parent; glyph: root.currentStop ? root.currentStop.icon : "sparkles"; size: theme.space(4.5); color: card.tint }
                }
                Column {
                    width: Math.max(0, parent.width - theme.space(12))
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(0.5)
                    Label { width: parent.width; text: root.currentStop ? root.currentStop.title : ""; role: "title"; font.pointSize: theme.typeLarge * 1.05; elide: Text.ElideRight }
                    Row {
                        spacing: theme.space(1)
                        Repeater {
                            model: root.stops.length
                            Rectangle {
                                required property int index
                                width: index === root.step ? theme.space(4) : theme.space(1.8)
                                height: 3; radius: 1.5
                                color: index <= root.step ? card.tint : theme.glassOf(0.16)
                                Behavior on width { NumberAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                            }
                        }
                    }
                }
            }

            Label {
                width: parent.width
                text: root.currentStop ? root.currentStop.body : ""
                color: theme.textDim
                wrapMode: Text.WordWrap
                lineHeight: 1.25
            }

            Item {
                width: parent.width
                height: Math.max(skipBtn.height, nextBtn.height)
                Button {
                    id: skipBtn
                    objectName: "tour-skip"
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    msg: "tour-skip"
                    flat: true
                    small: true
                    onClicked: root.close()
                }
                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(2)
                    Button {
                        visible: root.step > 0
                        msg: "action-back"
                        icon: "arrow-left"
                        small: true
                        onClicked: root.prev()
                    }
                    Button {
                        id: nextBtn
                        objectName: "tour-next"
                        primary: true
                        small: true
                        icon: root.step === root.stops.length - 1 ? "check" : "arrow-right"
                        msg: root.step === root.stops.length - 1 ? "tour-done" : "tour-next"
                        onClicked: root.next()
                    }
                }
            }
        }
    }
}
