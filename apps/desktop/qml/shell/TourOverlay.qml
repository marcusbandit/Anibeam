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
        { target: "airing-out-now", fallback: "airing-sort-row", icon: "radio", tint: theme.blue,
          title: words.t("tour-airing-title"), body: words.t("tour-airing-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "airing" },
        { target: "rail-downloads", fallback: "", icon: "download", tint: theme.purple,
          title: words.t("tour-open-downloads-title"), body: words.t("tour-open-downloads-body"),
          interactive: true, expectPage: "downloads", expectRoom: false, goPage: "downloads" },
        { target: "source-attach", fallback: "rail-downloads", icon: "download", tint: theme.purple,
          title: words.t("tour-downloads-title"), body: words.t("tour-downloads-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "downloads" },
        { target: "rail-room", fallback: "", icon: "users", tint: theme.cyan,
          title: words.t("tour-together-title"), body: words.t("tour-together-body"),
          interactive: true, expectPage: "", expectRoom: true, goPage: "" },
        { target: "rail-settings", fallback: "", icon: "settings", tint: theme.accent,
          title: words.t("tour-open-settings-title"), body: words.t("tour-open-settings-body"),
          interactive: true, expectPage: "settings", expectRoom: false, goPage: "settings", settingsTab: "appearance" },
        { target: "settings-tabs-appearance", fallback: "settings-index", icon: "palette", tint: theme.cyan,
          title: words.t("tour-settings-appearance-title"), body: words.t("tour-settings-appearance-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "settings", settingsTab: "appearance" },
        { target: "settings-tabs-library", fallback: "settings-index", icon: "folder-open", tint: theme.green,
          title: words.t("tour-settings-library-title"), body: words.t("tour-settings-library-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "settings", settingsTab: "library" },
        { target: "settings-tabs-tracking", fallback: "settings-index", icon: "user-check", tint: theme.blue,
          title: words.t("tour-settings-tracking-title"), body: words.t("tour-settings-tracking-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "settings", settingsTab: "tracking" },
        { target: "settings-tabs-plugins", fallback: "settings-index", icon: "sparkles", tint: theme.purple,
          title: words.t("tour-settings-plugins-title"), body: words.t("tour-settings-plugins-body"),
          interactive: false, expectPage: "", expectRoom: false, goPage: "settings", settingsTab: "plugins" }
    ]
    readonly property var currentStop: stops[Math.max(0, Math.min(step, stops.length - 1))]

    // Current rendered geometry for spotlight + callout card, driven together by ONE
    // synchronized ParallelAnimation (never nested Behaviors chasing each other!).
    property bool hasSpot: false
    property real spotX: 8
    property real spotY: 60
    property real spotW: 48
    property real spotH: 48
    property real cardX: 72
    property real cardY: 60

    // Pre-computed destinations for the single synchronized glide
    property real toSpotX: 8
    property real toSpotY: 60
    property real toSpotW: 48
    property real toSpotH: 48
    property real toCardX: 72
    property real toCardY: 60

    ParallelAnimation {
        id: glide
        readonly property int dur: theme.reducedMotion ? 0 : 340
        NumberAnimation { target: root; property: "spotX"; to: root.toSpotX; duration: glide.dur; easing.type: Easing.OutQuart }
        NumberAnimation { target: root; property: "spotY"; to: root.toSpotY; duration: glide.dur; easing.type: Easing.OutQuart }
        NumberAnimation { target: root; property: "spotW"; to: root.toSpotW; duration: glide.dur; easing.type: Easing.OutQuart }
        NumberAnimation { target: root; property: "spotH"; to: root.toSpotH; duration: glide.dur; easing.type: Easing.OutQuart }
        NumberAnimation { target: root; property: "cardX"; to: root.toCardX; duration: glide.dur; easing.type: Easing.OutQuart }
        NumberAnimation { target: root; property: "cardY"; to: root.toCardY; duration: glide.dur; easing.type: Easing.OutQuart }
    }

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
    function computeDestinations(snap) {
        if (!active || !currentStop) return false
        var target = findByObjectName(frame, currentStop.target)
        if (!target && currentStop.fallback) target = findByObjectName(frame, currentStop.fallback)
        var cw = card.width
        var ch = Math.max(card.implicitHeight, card.height, theme.space(40))
        if (!target) {
            hasSpot = false
            toCardX = Math.round((root.width - cw) / 2)
            toCardY = Math.round((root.height - ch) / 2)
            if (snap) { cardX = toCardX; cardY = toCardY }
            else { glide.stop(); glide.start() }
            return false
        }
        var pt = target.mapToItem(root, 0, 0)
        var x0 = Math.max(0, pt.x - 6)
        var y0 = Math.max(0, pt.y - 6)
        var w0 = Math.min(root.width - x0, target.width + 12)
        var h0 = Math.min(root.height - y0, target.height + 12)
        if (w0 < 8 || h0 < 8 || y0 >= root.height - 8) {
            hasSpot = false
            toCardX = Math.round((root.width - cw) / 2)
            toCardY = Math.round((root.height - ch) / 2)
            if (snap) { cardX = toCardX; cardY = toCardY }
            else { glide.stop(); glide.start() }
            return false
        }
        var wide = w0 > root.width * 0.35
        var cx = wide
            ? Math.max(theme.space(4), Math.min(root.width - cw - theme.space(4), x0 + w0 - cw - theme.space(4)))
            : Math.min(root.width - cw - theme.space(4), x0 + w0 + theme.space(4))
        var cy = wide
            ? (y0 + h0 + ch + theme.space(6) < root.height
                ? y0 + h0 + theme.space(4)
                : Math.max(theme.space(4), y0 - ch - theme.space(4)))
            : Math.max(theme.space(4), Math.min(root.height - ch - theme.space(4), y0 + (h0 - ch) / 2))

        hasSpot = true
        toSpotX = x0; toSpotY = y0; toSpotW = w0; toSpotH = h0
        toCardX = cx; toCardY = cy
        if (snap) {
            glide.stop()
            spotX = x0; spotY = y0; spotW = w0; spotH = h0
            cardX = cx; cardY = cy
        } else {
            glide.stop()
            glide.start()
        }
        return true
    }
    // Single fast fallback tick only when a newly navigated page hasn't laid out its target yet
    Timer { id: pageSettle; interval: 60; onTriggered: root.computeDestinations(false) }

    // Auto-advance when the user clicks the actual highlighted rail button!
    Connections {
        target: frame.nav
        enabled: root.active
        function onCurrentChanged() {
            if (!root.active || !root.currentStop) return
            if (root.currentStop.expectPage !== "" && frame.nav.current.page === root.currentStop.expectPage) {
                root.step++
                pageSettle.restart()
            } else {
                pageSettle.restart()
            }
        }
    }
    Connections {
        target: frame.roomSheetPanel
        enabled: root.active
        function onVisibleChanged() {
            if (!root.active || !root.currentStop) return
            if (root.currentStop.expectRoom && frame.roomSheetPanel.visible)
                Qt.callLater(function() { root.computeDestinations(false) })
        }
    }

    function open(force) {
        if (!force && kept.done) return
        if (Shell.shoot !== "" || Shell.driveOut !== "") return
        step = 0
        active = true
        frame.escapeStack.push("tour", root)
        Qt.callLater(function() {
            if (!root.computeDestinations(true)) pageSettle.restart()
        })
        forceActiveFocus()
    }
    function close() {
        if (!active) return
        glide.stop()
        pageSettle.stop()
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
        if (currentStop.interactive) {
            if (currentStop.expectRoom) {
                if (step < stops.length - 1) step++
                else close()
                return
            }
            if (currentStop.goPage !== "" && frame.nav.current.page !== currentStop.goPage) {
                frame.go(currentStop.goPage)
                return
            }
        }
        if (step < stops.length - 1) step++
        else close()
    }
    function prev() {
        if (step > 0) {
            if (frame.roomSheetPanel && frame.roomSheetPanel.visible) frame.roomSheetPanel.close()
            step--
            if (currentStop && currentStop.goPage && !currentStop.interactive && frame.nav.current.page !== currentStop.goPage)
                frame.go(currentStop.goPage)
        }
    }

    onStepChanged: {
        if (!active) return
        if (currentStop && currentStop.settingsTab && frame.nav.current.page === "settings"
                && frame.pageItem && frame.pageItem.open) {
            frame.pageItem.open(currentStop.settingsTab)
        }
        Qt.callLater(function() {
            if (!root.computeDestinations(false)) pageSettle.restart()
        })
    }
    onWidthChanged: if (active) Qt.callLater(function() { root.computeDestinations(true) })
    onHeightChanged: if (active) Qt.callLater(function() { root.computeDestinations(true) })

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

    // Floating callout card: moves in exact lockstep with the spotlight via root.cardX / cardY
    Tile {
        id: card
        objectName: "tour-card"
        x: root.cardX
        y: root.cardY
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
