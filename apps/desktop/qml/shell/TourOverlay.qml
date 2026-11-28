// Interactive, multi-page Guided Tour: walks through Home, Library, Airing, Downloads,
// Watch together, and Settings. On navigation steps, the spotlight hole is genuinely
// clickable (pulsing beacon ring + "Click to open" cue) so clicking the real rail button
// opens the page and advances the tour automatically. Next works too, and Skip / Escape
// exits cleanly at any moment.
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

    // Stops alternate between interactive rail prompts ("click the real button") and concise
    // on-page callouts explaining what lives there.
    readonly property var stops: [
        { target: "home-hero", fallback: "rail-home", icon: "house", tint: theme.cyan,
          title: words.t("tour-home-title"), body: words.t("tour-home-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "home" },
        { target: "home-week", fallback: "rail-home", icon: "calendar", tint: theme.blue,
          title: words.t("tour-calendar-title"), body: words.t("tour-calendar-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "home" },
        { target: "rail-library", fallback: "", icon: "layers", tint: theme.green,
          title: words.t("tour-open-library-title"), body: words.t("tour-open-library-body"),
          interactive: true, expectPage: "library", expectRoom: false, goPage: "library" },
        { target: "sort-menu", fallback: "library-search", icon: "sliders-horizontal", tint: theme.green,
          title: words.t("tour-library-tools-title"), body: words.t("tour-library-tools-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "library" },
        { target: "rail-airing", fallback: "", icon: "radio", tint: theme.blue,
          title: words.t("tour-open-airing-title"), body: words.t("tour-open-airing-body"),
          interactive: true, expectPage: "airing", expectRoom: false, goPage: "airing" },
        { target: "rail-airing", fallback: "", icon: "radio", tint: theme.blue,
          title: words.t("tour-airing-title"), body: words.t("tour-airing-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "airing" },
        { target: "rail-downloads", fallback: "", icon: "download", tint: theme.purple,
          title: words.t("tour-open-downloads-title"), body: words.t("tour-open-downloads-body"),
          interactive: true, expectPage: "downloads", expectRoom: false, goPage: "downloads" },
        { target: "rail-downloads", fallback: "", icon: "download", tint: theme.purple,
          title: words.t("tour-downloads-title"), body: words.t("tour-downloads-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "downloads" },
        { target: "rail-room", fallback: "", icon: "users", tint: theme.cyan,
          title: words.t("tour-together-title"), body: words.t("tour-together-body"),
          interactive: true, expectPage: "", expectRoom: true, goPage: "" },
        { target: "rail-settings", fallback: "", icon: "settings", tint: theme.accent,
          title: words.t("tour-open-settings-title"), body: words.t("tour-open-settings-body"),
          interactive: true, expectPage: "settings", expectRoom: false, goPage: "settings" },
        { target: "rail-settings", fallback: "", icon: "settings", tint: theme.accent,
          title: words.t("tour-settings-title"), body: words.t("tour-settings-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "settings" }
    ]
    readonly property var currentStop: stops[Math.max(0, Math.min(step, stops.length - 1))]

    // Spotlight geometry (smoothly glides between targets with Easing.OutCubic)
    property bool hasSpot: false
    property real spotX: 8
    property real spotY: 60
    property real spotW: 48
    property real spotH: 48
    Behavior on spotX { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
    Behavior on spotY { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
    Behavior on spotW { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
    Behavior on spotH { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }

    function findByObjectName(item, name) {
        if (!item || !name) return null
        if (item.objectName === name && item.visible && item.width > 4 && item.height > 4) return item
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
        if (!target && currentStop.fallback) target = findByObjectName(frame, currentStop.fallback)
        if (!target) {
            hasSpot = false
            return
        }
        var pt = target.mapToItem(root, 0, 0)
        // Clamp huge full-section spotlights so they stay visible inside the window
        var x0 = Math.max(0, pt.x - 6)
        var y0 = Math.max(0, pt.y - 6)
        var w0 = Math.min(root.width - x0, target.width + 12)
        var h0 = Math.min(root.height - y0, target.height + 12)
        if (w0 < 8 || h0 < 8 || y0 >= root.height - 8) {
            hasSpot = false
            return
        }
        hasSpot = true
        spotX = x0
        spotY = y0
        spotW = w0
        spotH = h0
    }
    Timer { id: remeasure; interval: 180; onTriggered: root.measureSpot() }

    // Auto-advance when the user clicks the actual highlighted rail button!
    Connections {
        target: frame.nav
        enabled: root.active
        function onCurrentChanged() {
            if (!root.active || !root.currentStop) return
            if (root.currentStop.expectPage !== "" && frame.nav.current.page === root.currentStop.expectPage) {
                root.step++
                remeasure.restart()
            } else {
                remeasure.restart()
            }
        }
    }
    Connections {
        target: frame.roomSheetPanel
        enabled: root.active
        function onVisibleChanged() {
            if (!root.active || !root.currentStop) return
            if (root.currentStop.expectRoom && frame.roomSheetPanel.visible) {
                // Let the user see the room sheet briefly, then move to Settings on next click or after closing
                remeasure.restart()
            }
        }
    }

    function open(force) {
        if (!force && kept.done) return
        if (Shell.shoot !== "" || Shell.driveOut !== "") return
        step = 0
        active = true
        frame.escapeStack.push("tour", root)
        remeasure.restart()
        forceActiveFocus()
    }
    function close() {
        if (!active) return
        kept.done = true
        active = false
        if (frame.roomSheetPanel && frame.roomSheetPanel.visible) frame.roomSheetPanel.close()
        frame.escapeStack.pop(root)
        if (frame.nav.current.page !== "home") frame.go("home")
        frame.focusPage(root)
    }
    function next() {
        if (!currentStop) { close(); return }
        if (frame.roomSheetPanel && frame.roomSheetPanel.visible) frame.roomSheetPanel.close()
        // If Next is clicked on an interactive navigation stop, perform that navigation too
        if (currentStop.interactive) {
            if (currentStop.expectRoom) {
                if (step < stops.length - 1) { step++; remeasure.restart() }
                else close()
                return
            }
            if (currentStop.goPage !== "" && frame.nav.current.page !== currentStop.goPage) {
                frame.go(currentStop.goPage)
                return
            }
        }
        if (step < stops.length - 1) {
            step++
            remeasure.restart()
        } else {
            close()
        }
    }
    function prev() {
        if (step > 0) {
            if (frame.roomSheetPanel && frame.roomSheetPanel.visible) frame.roomSheetPanel.close()
            step--
            if (currentStop && currentStop.goPage && !currentStop.interactive && frame.nav.current.page !== currentStop.goPage)
                frame.go(currentStop.goPage)
            remeasure.restart()
        }
    }

    onStepChanged: remeasure.restart()
    onWidthChanged: if (active) Qt.callLater(measureSpot)
    onHeightChanged: if (active) Qt.callLater(measureSpot)

    Keys.onReturnPressed: next()
    Keys.onEnterPressed: next()
    Keys.onRightPressed: next()
    Keys.onLeftPressed: prev()

    // Four-rectangle spotlight scrim: leaves the spotlighted hole 100% clickable!
    readonly property color scrimColor: Qt.rgba(0, 0, 0, theme.dark ? 0.56 : 0.42)
    Rectangle {
        visible: root.hasSpot
        x: 0; y: 0; width: root.width; height: Math.max(0, root.spotY); color: root.scrimColor
        MouseArea { anchors.fill: parent; enabled: root.active }
    }
    Rectangle {
        visible: root.hasSpot
        x: 0; y: root.spotY + root.spotH; width: root.width; height: Math.max(0, root.height - (root.spotY + root.spotH)); color: root.scrimColor
        MouseArea { anchors.fill: parent; enabled: root.active }
    }
    Rectangle {
        visible: root.hasSpot
        x: 0; y: root.spotY; width: Math.max(0, root.spotX); height: root.spotH; color: root.scrimColor
        MouseArea { anchors.fill: parent; enabled: root.active }
    }
    Rectangle {
        visible: root.hasSpot
        x: root.spotX + root.spotW; y: root.spotY; width: Math.max(0, root.width - (root.spotX + root.spotW)); height: root.spotH; color: root.scrimColor
        MouseArea { anchors.fill: parent; enabled: root.active }
    }
    // Fallback soft dim when no specific element is spotlighted
    Rectangle {
        visible: !root.hasSpot
        anchors.fill: parent; color: root.scrimColor
        MouseArea { anchors.fill: parent; enabled: root.active }
    }

    // Pulsing outer beacon ring on interactive steps so it's unmistakable you can click it
    Rectangle {
        visible: root.hasSpot && root.currentStop && root.currentStop.interactive
        x: root.spotX - 4; y: root.spotY - 4; width: root.spotW + 8; height: root.spotH + 8
        radius: theme.radiusTile + 3
        color: "transparent"
        border.width: 2
        border.color: root.currentStop ? root.currentStop.tint : theme.accent
        SequentialAnimation on opacity {
            running: root.active && root.hasSpot && root.currentStop && root.currentStop.interactive && !theme.reducedMotion
            loops: Animation.Infinite
            NumberAnimation { from: 0.75; to: 0.1; duration: 950; easing.type: Easing.InOutSine }
            NumberAnimation { from: 0.1; to: 0.75; duration: 950; easing.type: Easing.InOutSine }
        }
    }

    // Crisp animated spotlight ring around the target
    Rectangle {
        visible: root.hasSpot
        x: root.spotX; y: root.spotY; width: root.spotW; height: root.spotH
        radius: theme.radiusTile
        color: "transparent"
        border.width: 2
        border.color: root.currentStop ? Qt.rgba(root.currentStop.tint.r, root.currentStop.tint.g, root.currentStop.tint.b, 0.9) : theme.accent
        Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
    }

    // Floating callout card: automatically positions beside rail icons, below/above page targets,
    // or centered cleanly if no target rect is active.
    Tile {
        id: card
        objectName: "tour-card"
        readonly property bool targetIsWide: root.hasSpot && root.spotW > root.width * 0.35
        readonly property real targetX: !root.hasSpot
            ? Math.round((root.width - width) / 2)
            : targetIsWide
                ? Math.max(theme.space(4), Math.min(root.width - width - theme.space(4), root.spotX + root.spotW - width - theme.space(4)))
                : Math.min(root.width - width - theme.space(4), root.spotX + root.spotW + theme.space(4))
        readonly property real targetY: !root.hasSpot
            ? Math.round((root.height - height) / 2)
            : targetIsWide
                ? (root.spotY + root.spotH + height + theme.space(6) < root.height
                    ? root.spotY + root.spotH + theme.space(4)
                    : Math.max(theme.space(4), root.spotY - height - theme.space(4)))
                : Math.max(theme.space(4), Math.min(root.height - height - theme.space(4), root.spotY + (root.spotH - height) / 2))
        x: targetX
        y: targetY
        Behavior on x { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
        Behavior on y { NumberAnimation { duration: theme.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic } }
        width: Math.min(theme.space(96), Math.max(theme.space(68), root.width - theme.space(16)))
        padding: theme.space(5)
        height: cardCol.implicitHeight + padding * 2
        raised: true
        clip: true
        readonly property color tint: root.currentStop ? root.currentStop.tint : theme.accent
        borderColor: Qt.rgba(tint.r, tint.g, tint.b, 0.58)
        borderWidth: 1.5
        Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }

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
                    spacing: theme.space(1)
                    Label { width: parent.width; text: root.currentStop ? root.currentStop.title : ""; role: "title"; font.pointSize: theme.typeLarge * 1.05; elide: Text.ElideRight }
                    Row {
                        spacing: theme.space(1)
                        Repeater {
                            model: root.stops.length
                            Rectangle {
                                required property int index
                                width: index === root.step ? theme.space(3.5) : theme.space(1.4)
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

            // Clear interactive cue when the highlighted button is directly clickable
            Row {
                visible: root.currentStop && root.currentStop.interactive
                spacing: theme.space(1.5)
                Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; radius: 3; color: card.tint }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    msg: "tour-click-hint"
                    font.pointSize: theme.typeSmall
                    font.weight: Font.DemiBold
                    color: card.tint
                }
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
