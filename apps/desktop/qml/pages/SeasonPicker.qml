// Any season, for Airing now: a small pane that opens under the control that asked. One row
// picks the year (previous and next arrows round the year, the wheel and Up and Down step it,
// from 1940 to the year after this one), and one set of the four seasons sits under it, shown
// once. Pressing a season picks it in the year showing and closes the pane. The season showing
// is in the accent, the quarter this moment falls in carries a dot. Escape or a click outside
// closes it alone; the control's own click toggles it (`toggle`). Left and Right move the
// highlight over the seasons, Up and Down and Page Up and Down change the year, and Return or
// Space picks, so the keys that open it can finish the job.
import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Item {
    id: root
    // The season showing, "Spring 2019", or "" for none of these
    property string current: ""
    property real nowMs: Date.now()
    signal picked(string name, int year)

    readonly property var names: ["Winter", "Spring", "Summer", "Fall"]
    readonly property int thisYear: new Date(nowMs).getUTCFullYear()
    readonly property int thisQuarter: Math.floor(new Date(nowMs).getUTCMonth() / 3)
    // AniList lists seasons a year or so ahead; the oldest is where its seasons start
    readonly property int newest: thisYear + 1
    readonly property int oldest: 1940
    readonly property bool opened: pop.opened

    // The control's own click: closes the pane when it is open. A press outside the pane closes
    // it (and `visible` holds through its exit fade) before the click that follows lands, so a
    // pane that closed a moment ago counts as open too, or the click would put it straight back.
    function toggle() {
        if (pop.visible || Date.now() - pop.closedAt < 250) { pop.close(); return }
        open()
    }
    function open() {
        // The year starts on the season showing, else this one; the highlight on its quarter
        var parts = current.split(" ")
        pop.year = current !== "" ? parseInt(parts[1]) : thisYear
        pop.hi = current !== "" ? names.indexOf(parts[0]) : thisQuarter
        place()
        pop.open()
    }
    function pickHighlighted() { pop.choose(pop.hi) }

    function place() {
        var win = root.Window.window
        if (!win) return
        pop.y = root.height + pop.gap
        var left = root.mapToItem(null, 0, 0).x
        pop.x = Math.min(0, win.width - pop.edge - (left + pop.width))
    }

    QC.Popup {
        id: pop
        readonly property real inset: theme.space(3)
        readonly property real gap: theme.space(1.5)
        readonly property real edge: theme.space(2)
        readonly property real cellWidth: theme.space(21)
        readonly property real stepSize: theme.controlHeight
        width: cellWidth * 4 + inset * 2
        height: inset * 2 + stepSize + theme.space(2) + theme.controlHeight
        margins: edge
        padding: 0
        focus: true
        background: null
        // Grows out of the control and fades; shorter on the way out
        transformOrigin: QC.Popup.TopLeft
        enter: Transition {
            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: theme.reducedMotion ? 0 : 120; easing.type: Easing.OutCubic }
            NumberAnimation { property: "scale"; from: 0.96; to: 1; duration: theme.reducedMotion ? 0 : 140; easing.type: Easing.OutCubic }
        }
        exit: Transition {
            NumberAnimation { property: "opacity"; to: 0; duration: theme.reducedMotion ? 0 : 80; easing.type: Easing.InCubic }
            NumberAnimation { property: "scale"; to: 0.98; duration: theme.reducedMotion ? 0 : 80; easing.type: Easing.InCubic }
        }
        // Any press outside the pane closes it, the other cells of the switch under it included
        closePolicy: QC.Popup.CloseOnEscape | QC.Popup.CloseOnPressOutside
        // The year showing, and the season the keys have highlighted
        property int year: root.thisYear
        property int hi: 0
        function step(dy) { year = Math.max(root.oldest, Math.min(root.newest, year + dy)) }
        function choose(q) { pop.close(); root.picked(root.names[q], year) }

        onOpened: {
            keys.forceActiveFocus()
            if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.push("popover", pop)
        }
        property real closedAt: 0
        onClosed: { closedAt = Date.now(); if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.pop(pop) }
        Component.onDestruction: if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.pop(pop)

        contentItem: Corner {
            objectName: "season-picker"
            radius: theme.radiusTile
            smoothing: theme.cornerSmoothing
            color: theme.glassFloat
            borderColor: theme.lineStrong
            borderWidth: 1
            highlight: theme.glassHighlight

            // Takes the keys and the wheel for the whole pane
            Item {
                id: keys
                anchors.fill: parent
                focus: true
                Keys.onUpPressed: pop.step(1)
                Keys.onDownPressed: pop.step(-1)
                Keys.onLeftPressed: pop.hi = Math.max(0, pop.hi - 1)
                Keys.onRightPressed: pop.hi = Math.min(3, pop.hi + 1)
                Keys.onReturnPressed: root.pickHighlighted()
                Keys.onEnterPressed: root.pickHighlighted()
                Keys.onSpacePressed: root.pickHighlighted()
                Keys.onTabPressed: pop.close()
                Keys.onBacktabPressed: pop.close()
                Keys.onPressed: function(e) {
                    if (e.key === Qt.Key_PageUp) { pop.step(10); e.accepted = true }
                    else if (e.key === Qt.Key_PageDown) { pop.step(-10); e.accepted = true }
                }
                // One notch, one year; a touchpad's pixels add up to a notch's worth first
                property real wheelSum: 0
                WheelHandler {
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    onWheel: function(e) {
                        keys.wheelSum += e.angleDelta.y
                        while (keys.wheelSum >= 120) { keys.wheelSum -= 120; pop.step(1) }
                        while (keys.wheelSum <= -120) { keys.wheelSum += 120; pop.step(-1) }
                    }
                }
            }

            // ---- The year: older, the year, newer
            Item {
                id: stepper
                objectName: "season-year"
                x: pop.inset; y: pop.inset
                width: parent.width - pop.inset * 2
                height: pop.stepSize
                Repeater {
                    model: [-1, 1]
                    Corner {
                        id: arrow
                        required property int modelData
                        readonly property bool enabledStep: modelData < 0 ? pop.year > root.oldest : pop.year < root.newest
                        objectName: modelData < 0 ? "season-year-previous" : "season-year-next"
                        x: modelData < 0 ? 0 : stepper.width - width
                        width: pop.stepSize; height: width
                        radius: height / 2
                        smoothing: theme.cornerSmoothing
                        color: !enabledStep ? "transparent" : am.pressed ? theme.glassOf(0.16) : am.containsMouse ? theme.floatHover : "transparent"
                        opacity: enabledStep ? 1 : theme.disabledOpacity
                        Icon { anchors.centerIn: parent; glyph: arrow.modelData < 0 ? "chevron-left" : "chevron-right"; size: theme.space(4.5); color: theme.text }
                        PressArea {
                            id: am
                            anchors.fill: parent
                            Accessible.name: arrow.modelData < 0 ? words.t("home-hero-previous") : words.t("home-hero-next")
                            onActivated: if (arrow.enabledStep) pop.step(arrow.modelData)
                        }
                    }
                }
                Label {
                    objectName: "season-year-text"
                    anchors.centerIn: parent
                    text: pop.year
                    role: "title"
                    color: theme.text
                }
            }

            // ---- The four seasons, once
            Row {
                x: pop.inset
                y: pop.inset + pop.stepSize + theme.space(2)
                Repeater {
                    model: 4
                    Corner {
                        id: cell
                        required property int index
                        readonly property string label: root.names[index] + " " + pop.year
                        readonly property bool on: label === root.current
                        readonly property bool here: pop.year === root.thisYear && index === root.thisQuarter
                        readonly property bool lit: cm.containsMouse || pop.hi === index
                        objectName: "season-" + root.names[index].toLowerCase()
                        width: pop.cellWidth
                        height: theme.controlHeight
                        radius: height / 2
                        smoothing: theme.cornerSmoothing
                        color: on ? (lit ? theme.accentSoftHover : theme.accentSoft) : lit ? theme.floatHover : "transparent"
                        borderColor: on ? theme.accentEdge : "transparent"
                        borderWidth: 1
                        // The quarter this moment is in: a dot at the cell's left, so the names
                        // stay centred in their cells
                        Rectangle {
                            visible: cell.here
                            anchors.verticalCenter: parent.verticalCenter
                            x: theme.space(3.5)
                            width: theme.space(1.5); height: width; radius: width / 2
                            color: theme.accent
                        }
                        Label {
                            anchors.centerIn: parent
                            text: root.names[cell.index]
                            role: "ui"
                            color: cell.on ? theme.accent : cell.lit ? theme.text : theme.textDim
                        }
                        PressArea {
                            id: cm
                            anchors.fill: parent
                            Accessible.name: theme.nameNear(parent)
                            onEntered: pop.hi = cell.index
                            onActivated: pop.choose(cell.index)
                        }
                    }
                }
            }
        }
    }
}
