// Any season, for Airing now: a floating pane of years, newest first, each a row of its four
// quarters. It opens under the control that asked, scrolled to the season showing, and
// scrolls natively all the way back to 1940. The season showing is in the accent, the
// quarter this moment falls in carries a dot. Picking emits `picked(name, year)` and closes;
// Escape or a click outside closes it alone. The arrow keys move a highlight over the cells
// and Return or Space picks it, so the keys that open it can finish the job.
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
    readonly property int currentYear: current !== "" ? parseInt(current.split(" ")[1]) : thisYear
    readonly property bool opened: pop.opened

    // The control's own click: closes the pane when it is open. A press outside the pane closes
    // it (and `visible` holds through its exit fade) before the click that follows lands, so a
    // pane that closed a moment ago counts as open too, or the click would put it straight back.
    function toggle() {
        if (pop.visible || Date.now() - pop.closedAt < 250) { pop.close(); return }
        open()
    }
    function open() {
        // The highlight starts on the season showing, else the one this moment is in
        var parts = current.split(" ")
        pop.hiYear = current !== "" ? parseInt(parts[1]) : thisYear
        pop.hiQuarter = current !== "" ? names.indexOf(parts[0]) : thisQuarter
        place()
        pop.open()
    }
    function pickHighlighted() {
        pop.close()
        root.picked(names[pop.hiQuarter], pop.hiYear)
    }

    function place() {
        var win = root.Window.window
        if (!win) return
        var top = root.mapToItem(null, 0, 0).y
        var below = win.height - (top + root.height) - pop.gap - pop.edge
        pop.height = Math.max(pop.rowHeight * 3, Math.min(pop.wanted, below))
        pop.y = root.height + pop.gap
        var left = root.mapToItem(null, 0, 0).x
        pop.x = Math.min(0, win.width - pop.edge - (left + pop.width))
    }

    QC.Popup {
        id: pop
        readonly property real rowHeight: theme.controlHeight + theme.space(1)
        readonly property real inset: theme.space(2)
        readonly property real gap: theme.space(1.5)
        readonly property real edge: theme.space(2)
        readonly property real yearWidth: theme.space(15)
        readonly property real cellWidth: theme.space(20)
        readonly property real wanted: rowHeight * 9 + inset * 2
        width: yearWidth + cellWidth * 4 + inset * 2
        height: wanted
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
        property int hiYear: root.thisYear
        property int hiQuarter: 0
        function move(dy, dq) {
            var q = hiQuarter + dq, y = hiYear - dy
            if (q < 0) { q = 3; y-- } else if (q > 3) { q = 0; y++ }
            hiYear = Math.max(root.oldest, Math.min(root.newest, y))
            hiQuarter = q
            years.positionViewAtIndex(root.newest - hiYear, ListView.Contain)
        }

        onOpened: {
            years.positionViewAtIndex(root.newest - root.currentYear, ListView.Center)
            years.forceActiveFocus()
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
            ListView {
                id: years
                anchors.fill: parent
                anchors.margins: pop.inset
                clip: true
                model: root.newest - root.oldest + 1
                boundsBehavior: Flickable.StopAtBounds
                interactive: false
                WheelStep { id: wheel; flick: years }
                Keys.onUpPressed: pop.move(-1, 0)
                Keys.onDownPressed: pop.move(1, 0)
                Keys.onLeftPressed: pop.move(0, -1)
                Keys.onRightPressed: pop.move(0, 1)
                Keys.onReturnPressed: root.pickHighlighted()
                Keys.onEnterPressed: root.pickHighlighted()
                Keys.onSpacePressed: root.pickHighlighted()
                Keys.onTabPressed: pop.close()
                Keys.onBacktabPressed: pop.close()
                Keys.onPressed: function(e) {
                    if (e.key === Qt.Key_PageUp) { pop.move(-8, 0); e.accepted = true }
                    else if (e.key === Qt.Key_PageDown) { pop.move(8, 0); e.accepted = true }
                }
                delegate: Item {
                    id: yearRow
                    required property int index
                    readonly property int year: root.newest - index
                    width: years.width
                    height: pop.rowHeight
                    // This year's row rests on a faint band, so "now" is findable while scrolling
                    Corner {
                        anchors.fill: parent
                        anchors.topMargin: theme.space(0.5); anchors.bottomMargin: theme.space(0.5)
                        radius: theme.radiusSm
                        smoothing: theme.cornerSmoothing
                        color: yearRow.year === root.thisYear ? theme.glassOf(0.05) : "transparent"
                    }
                    Label {
                        x: theme.space(3)
                        width: pop.yearWidth - theme.space(3)
                        anchors.verticalCenter: parent.verticalCenter
                        text: yearRow.year
                        role: "ui"
                        color: yearRow.year === root.currentYear && root.current !== "" ? theme.accent
                             : yearRow.year === root.thisYear ? theme.text : theme.textDim
                    }
                    Row {
                        x: pop.yearWidth
                        anchors.verticalCenter: parent.verticalCenter
                        Repeater {
                            model: 4
                            Corner {
                                id: cell
                                required property int index
                                readonly property string label: root.names[index] + " " + yearRow.year
                                readonly property bool on: label === root.current
                                readonly property bool here: yearRow.year === root.thisYear && index === root.thisQuarter
                                readonly property bool lit: cm.containsMouse || (yearRow.year === pop.hiYear && index === pop.hiQuarter)
                                objectName: "season-" + root.names[index].toLowerCase() + "-" + yearRow.year
                                width: pop.cellWidth - theme.space(1)
                                height: theme.controlHeight
                                radius: height / 2
                                smoothing: theme.cornerSmoothing
                                color: on ? (lit ? theme.accentSoftHover : theme.accentSoft) : lit ? theme.floatHover : "transparent"
                                borderColor: on ? theme.accentEdge : "transparent"
                                borderWidth: 1
                                // The quarter this moment is in: a dot at the cell's left, so
                                // the names stay centred in their cells
                                Rectangle {
                                    visible: cell.here
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: theme.space(3)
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
                                    Accessible.name: theme.nameNear(parent)
                                    id: cm
                                    anchors.fill: parent
                                    onEntered: { pop.hiYear = yearRow.year; pop.hiQuarter = cell.index }
                                    onActivated: { pop.close(); root.picked(root.names[cell.index], yearRow.year) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
