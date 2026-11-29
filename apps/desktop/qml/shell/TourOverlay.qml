// Guided Tour: a crisp 10-stop Next-driven walkthrough across Home, Library, Airing,
// Downloads, Watch together, and the 4 core Settings tabs (Appearance, Library, Tracking,
// Plugins). Spotlight and callout glide together in one synchronized OutQuart animation.
// Always skippable via Skip tour or Escape; saves completion in shell.conf.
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
    property bool includeCalendar: true

    Settings {
        id: kept
        location: Shell.settingsUrl
        category: "tour"
        property bool done: false
    }

    readonly property var stops: {
        var list = [
            { page: "home", tab: "", target: "home-hero", fallback: "rail-home", icon: "house", tint: theme.cyan,
              title: words.t("tour-home-title"), body: words.t("tour-home-body") }
        ]
        if (includeCalendar) {
            list.push({ page: "home", tab: "", target: "home-week", fallback: "rail-home", icon: "calendar", tint: theme.blue,
                        title: words.t("tour-calendar-title"), body: words.t("tour-calendar-body") })
        }
        list.push(
            { page: "library", tab: "", target: "sort-menu", fallback: "rail-library", icon: "sliders-horizontal", tint: theme.green,
              title: words.t("tour-library-tools-title"), body: words.t("tour-library-tools-body") },
            { page: "airing", tab: "", target: "airing-out-now", fallback: "rail-airing", icon: "radio", tint: theme.blue,
              title: words.t("tour-airing-title"), body: words.t("tour-airing-body") },
            { page: "downloads", tab: "", target: "source-attach", fallback: "rail-downloads", icon: "download", tint: theme.purple,
              title: words.t("tour-downloads-title"), body: words.t("tour-downloads-body") },
            { page: "downloads", tab: "", target: "rail-room", fallback: "", icon: "users", tint: theme.cyan,
              title: words.t("tour-together-title"), body: words.t("tour-together-body") },
            { page: "settings", tab: "appearance", target: "settings-tabs-appearance", fallback: "rail-settings", icon: "palette", tint: theme.cyan,
              title: words.t("tour-settings-appearance-title"), body: words.t("tour-settings-appearance-body") },
            { page: "settings", tab: "library", target: "settings-tabs-library", fallback: "rail-settings", icon: "folder-open", tint: theme.green,
              title: words.t("tour-settings-library-title"), body: words.t("tour-settings-library-body") },
            { page: "settings", tab: "tracking", target: "settings-tabs-tracking", fallback: "rail-settings", icon: "user-check", tint: theme.blue,
              title: words.t("tour-settings-tracking-title"), body: words.t("tour-settings-tracking-body") },
            { page: "settings", tab: "plugins", target: "settings-tabs-plugins", fallback: "rail-settings", icon: "sparkles", tint: theme.purple,
              title: words.t("tour-settings-plugins-title"), body: words.t("tour-settings-plugins-body") }
        )
        return list
    }
    function stopAt(idx) {
        return stops[Math.max(0, Math.min(idx, stops.length - 1))]
    }
    readonly property var currentStop: stopAt(step)

    // Spotlight + callout card geometry driven together by ONE synchronized ParallelAnimation
    property bool hasSpot: false
    property real spotX: 8
    property real spotY: 60
    property real spotW: 48
    property real spotH: 48
    property real cardX: 72
    property real cardY: 60

    property real toSpotX: 8
    property real toSpotY: 60
    property real toSpotW: 48
    property real toSpotH: 48
    property real toCardX: 72
    property real toCardY: 60

    ParallelAnimation {
        id: glide
        readonly property int dur: theme.reducedMotion ? 0 : 320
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
        var s = stopAt(step)
        if (!active || !s) return false
        var target = findByObjectName(frame, s.target)
        var usedFallback = false
        if (!target && s.fallback) {
            target = findByObjectName(frame, s.fallback)
            usedFallback = true
        }
        var cw = card.width
        var ch = Math.max(card.implicitHeight, card.height, theme.space(38))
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
        return !usedFallback
    }
    Timer { id: pageSettle; interval: 90; onTriggered: root.computeDestinations(false) }

    function applyStep(snap) {
        var s = stopAt(step)
        if (!active || !s) return
        if (s.page && frame.nav.current.page !== s.page) {
            if (s.page === "settings" && s.tab)
                frame.go("settings", { tab: s.tab })
            else
                frame.go(s.page)
            pageSettle.restart()
            return
        }
        if (s.page === "settings" && s.tab && frame.pageItem && frame.pageItem.open)
            frame.pageItem.open(s.tab)
        Qt.callLater(function() {
            if (!root.computeDestinations(snap)) pageSettle.restart()
        })
    }

    function open(force) {
        if (!force && kept.done) return
        if (Shell.shoot !== "" || Shell.driveOut !== "") return
        includeCalendar = findByObjectName(frame, "home-week") !== null
        step = 0
        active = true
        frame.escapeStack.push("tour", root)
        applyStep(true)
        forceActiveFocus()
    }
    function close() {
        if (!active) return
        glide.stop()
        pageSettle.stop()
        kept.done = true
        active = false
        frame.escapeStack.pop(root)
        if (frame.nav.current.page !== "home") frame.go("home")
        frame.focusPage(root)
    }
    function next() {
        if (step < stops.length - 1) step++
        else close()
    }
    function prev() {
        if (step > 0) step--
    }

    onStepChanged: if (active) applyStep(false)
    onWidthChanged: if (active) Qt.callLater(function() { root.computeDestinations(true) })
    onHeightChanged: if (active) Qt.callLater(function() { root.computeDestinations(true) })

    Keys.onReturnPressed: next()
    Keys.onEnterPressed: next()
    Keys.onRightPressed: next()
    Keys.onLeftPressed: prev()

    // Four-rectangle spotlight scrim
    readonly property color scrimColor: Qt.rgba(0, 0, 0, theme.dark ? 0.56 : 0.42)
    Rectangle { visible: root.hasSpot; x: 0; y: 0; width: root.width; height: Math.max(0, root.spotY); color: root.scrimColor }
    Rectangle { visible: root.hasSpot; x: 0; y: root.spotY + root.spotH; width: root.width; height: Math.max(0, root.height - (root.spotY + root.spotH)); color: root.scrimColor }
    Rectangle { visible: root.hasSpot; x: 0; y: root.spotY; width: Math.max(0, root.spotX); height: root.spotH; color: root.scrimColor }
    Rectangle { visible: root.hasSpot; x: root.spotX + root.spotW; y: root.spotY; width: Math.max(0, root.width - (root.spotX + root.spotW)); height: root.spotH; color: root.scrimColor }
    Rectangle { visible: !root.hasSpot; anchors.fill: parent; color: root.scrimColor }

    // Block clicks behind the tour cleanly
    MouseArea { anchors.fill: parent; enabled: root.active }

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

    // Floating callout card moving in exact lockstep with the spotlight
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
