// Any season, for Airing now: a floating pane of glass (the Liquid Glass look) that opens under
// the control that asked, with a faint shadow, capsule controls and one fluid spring carrying
// everything. The year sits in a glass capsule between two glass buttons that step it; the year
// opens a grid of years in place. The seasons are a glass capsule between two glass buttons that
// step one season at a time across years (Fall 2026 to Winter 2027), and its thumb springs to
// the one pressed. A press lifts a button. There is no Done and no staging: the page follows each
// change a moment after it. "This season" is the one shortcut. The control's own click toggles
// the pane (`toggle`); Escape or a click outside closes it, and Escape closes the year grid first.
import QtQuick
import QtQuick.Shapes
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
        // Starts on the season showing, else the one this moment is in
        var parts = current.split(" ")
        pop.year = current !== "" ? parseInt(parts[1]) : thisYear
        pop.q = current !== "" ? names.indexOf(parts[0]) : thisQuarter
        pop.open()
        place()
    }
    function place() {
        var win = root.Window.window
        if (!win) return
        pop.y = root.height + pop.gap
        var left = root.mapToItem(null, 0, 0).x
        pop.x = Math.min(0, win.width - pop.edge - (left + pop.width))
    }
    // "Winter 2027" in the words the page uses
    function labelOf(q, year) { return words.t("airing-season", { season: names[q], year: year }) }

    QC.Popup {
        id: pop
        readonly property real inset: theme.space(2.5)
        readonly property real gap: theme.space(1.5)
        readonly property real edge: theme.space(2)
        // The choice so far: the season (0 to 3) and the year
        property int year: root.thisYear
        property int q: 0
        function commit() { root.picked(root.names[q], year) }
        // The loaded view's own size: a Loader keeps the size it was first built at
        readonly property real viewW: view.item ? view.item.implicitWidth : 0
        readonly property real viewH: view.item ? view.item.implicitHeight : 0
        width: viewW + inset * 2
        height: inset * 2 + viewH
        onWidthChanged: if (visible) root.place()
        Behavior on height { enabled: pop.opened && !theme.reducedMotion; NumberAnimation { duration: 300; easing.type: Easing.OutBack; easing.overshoot: 1.1 } }
        margins: edge
        padding: 0
        focus: true
        background: null
        // Grows out of the control and fades; shorter on the way out
        transformOrigin: QC.Popup.TopLeft
        // A spring out of the control: the glass overshoots a little
        enter: Transition {
            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: theme.reducedMotion ? 0 : 140; easing.type: Easing.OutCubic }
            NumberAnimation {
                property: "scale"; from: 0.82; to: 1
                duration: theme.reducedMotion ? 0 : 320
                easing.type: Easing.OutBack; easing.overshoot: 1.4
            }
        }
        exit: Transition {
            NumberAnimation { property: "opacity"; to: 0; duration: theme.reducedMotion ? 0 : 80; easing.type: Easing.InCubic }
            NumberAnimation { property: "scale"; to: 0.98; duration: theme.reducedMotion ? 0 : 80; easing.type: Easing.InCubic }
        }
        // Any press outside the pane closes it, the other cells of the switch under it included
        closePolicy: QC.Popup.CloseOnEscape | QC.Popup.CloseOnPressOutside
        onOpened: if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.push("popover", pop)
        property real closedAt: 0
        onClosed: { closedAt = Date.now(); if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.pop(pop) }
        Component.onDestruction: if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.pop(pop)

        contentItem: Corner {
            id: panel
            objectName: "season-picker"
            radius: theme.space(8)
            smoothing: theme.cornerSmoothing
            color: theme.glassFloat
            borderColor: theme.glassOf(0.22)
            borderWidth: 1
            highlight: theme.glassHighlight
            // The glass's sheen: a faint light over the top half
            Corner {
                anchors.fill: parent; anchors.margins: 1
                radius: panel.radius - 1
                smoothing: theme.cornerSmoothing
                fillGradient: LinearGradient {
                    x1: 0; y1: 0; x2: 0; y2: panel.height * 0.55
                    GradientStop { position: 0; color: theme.glassOf(0.10) }
                    GradientStop { position: 1; color: "transparent" }
                }
            }

            // Built when the pane opens, so each open starts from the choice so far
            Loader {
                id: view
                objectName: "season-view"
                x: pop.inset; y: pop.inset
                active: pop.visible
                sourceComponent: appleView
            }
        }
    }

    // ---- Apple ------------------------------------------------------------------------------

    // A glass control: a capsule (or a circle) of translucent glass with the top highlight. A
    // press lifts it with a spring, the way Liquid Glass swells under a finger.
    component Glass: Corner {
        id: g
        property string glyph: ""
        property string label: ""
        property bool tint: false
        signal tapped()
        smoothing: theme.cornerSmoothing
        radius: height / 2
        color: tint ? (gm.containsMouse ? theme.accentSoftHover : theme.accentSoft)
                    : gm.pressed ? theme.glassOf(0.22) : gm.containsMouse ? theme.glassOf(0.15) : theme.glassOf(0.09)
        borderColor: tint ? theme.accentEdge : theme.glassOf(0.24)
        borderWidth: 1
        highlight: theme.glassHighlight
        scale: gm.pressed ? 1.08 : 1
        Behavior on scale { enabled: !theme.reducedMotion; SpringAnimation { spring: 5; damping: 0.3; epsilon: 0.002 } }
        Icon { visible: g.glyph !== ""; anchors.centerIn: parent; glyph: g.glyph; size: theme.space(4.5); color: theme.text }
        Label { visible: g.label !== ""; anchors.centerIn: parent; text: g.label; role: "ui"; color: theme.text }
        PressArea { id: gm; anchors.fill: parent; Accessible.name: g.label !== "" ? g.label : g.glyph; onActivated: g.tapped() }
    }

    Component {
        id: appleView
        Item {
            id: av
            implicitWidth: theme.space(104)
            // One row height for every glass piece: the circles, the capsules, the thumb's cell
            readonly property real row: theme.space(11)
            readonly property real gap: theme.space(2)
            readonly property real cell: theme.space(10)
            property bool yearList: false
            readonly property real bodyH: yearList ? cell * 4 : row
            implicitHeight: row + gap + bodyH
            // Away from this season: the way back appears inside the year capsule
            readonly property bool away: index !== root.thisYear * 4 + root.thisQuarter
            focus: true
            Component.onCompleted: forceActiveFocus()
            // The page follows a moment after the last change
            Timer { id: settle; interval: 220; onTriggered: pop.commit() }
            function set(q, year) {
                pop.q = q
                pop.year = Math.max(root.oldest, Math.min(root.newest, year))
                settle.restart()
            }
            // One season on, across years: Fall 2026 to Winter 2027, and back
            readonly property int index: pop.year * 4 + pop.q
            function canStep(d) { var i = index + d; return i >= root.oldest * 4 && i <= root.newest * 4 + 3 }
            function stepSeason(d) { if (canStep(d)) { var i = index + d; set(i % 4, Math.floor(i / 4)) } }
            Keys.onLeftPressed: if (!yearList) stepSeason(-1)
            Keys.onRightPressed: if (!yearList) stepSeason(1)
            Keys.onUpPressed: set(pop.q, pop.year + 1)
            Keys.onDownPressed: set(pop.q, pop.year - 1)
            Keys.onReturnPressed: pop.close()
            Keys.onEnterPressed: pop.close()
            Keys.onEscapePressed: function(e) { if (yearList) yearList = false; else e.accepted = false }

            // The year: a glass button each side of a big glass capsule that opens the years
            Item {
                id: yearBar
                width: parent.width; height: av.row
                Glass {
                    objectName: "season-year-previous"
                    width: parent.height; height: width
                    glyph: "chevron-left"
                    opacity: pop.year > root.oldest ? 1 : theme.disabledOpacity
                    onTapped: av.set(pop.q, pop.year - 1)
                }
                Glass {
                    objectName: "season-year-text"
                    x: parent.height + av.gap; width: parent.width - (parent.height + av.gap) * 2; height: parent.height
                    onTapped: av.yearList = !av.yearList
                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.horizontalCenterOffset: av.away ? -(nowChip.width + theme.space(2)) / 2 : 0
                        Behavior on anchors.horizontalCenterOffset { enabled: !theme.reducedMotion; SpringAnimation { spring: 4; damping: 0.4; epsilon: 0.2 } }
                        spacing: theme.space(2)
                        Label { anchors.verticalCenter: parent.verticalCenter; text: pop.year; role: "title"; font.pointSize: theme.typeNormal * 1.5; color: theme.text }
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            glyph: "chevron-down"; size: theme.space(4); color: theme.textDim
                            rotation: av.yearList ? 180 : 0
                            Behavior on rotation { enabled: !theme.reducedMotion; SpringAnimation { spring: 4; damping: 0.35; epsilon: 0.2 } }
                        }
                    }
                    // Back to this season: floats inside the capsule, only while away from it
                    Glass {
                        id: nowChip
                        objectName: "season-this"
                        tint: true
                        height: parent.height - theme.space(3)
                        width: nowLabel.implicitWidth + theme.space(6)
                        anchors.right: parent.right
                        anchors.rightMargin: theme.space(1.5)
                        anchors.verticalCenter: parent.verticalCenter
                        visible: opacity > 0.01
                        opacity: av.away ? 1 : 0
                        transformOrigin: Item.Right
                        scale: av.away ? 1 : 0.6
                        Behavior on opacity { NumberAnimation { duration: theme.reducedMotion ? 0 : 160 } }
                        Behavior on scale { enabled: !theme.reducedMotion; SpringAnimation { spring: 5; damping: 0.32; epsilon: 0.002 } }
                        onTapped: av.set(root.thisQuarter, root.thisYear)
                        Label { id: nowLabel; anchors.centerIn: parent; text: words.t("airing-this-season"); role: "ui"; font.pointSize: theme.typeSmall; color: theme.text }
                    }
                }
                Glass {
                    objectName: "season-year-next"
                    x: parent.width - width; width: parent.height; height: width
                    glyph: "chevron-right"
                    opacity: pop.year < root.newest ? 1 : theme.disabledOpacity
                    onTapped: av.set(pop.q, pop.year + 1)
                }
            }

            // The body: the seasons, or the years in their place
            Item {
                y: av.row + av.gap
                width: parent.width; height: av.bodyH
                // The seasons: a glass capsule, its thumb springing to the one pressed
                // One season back and on, each a glass circle as tall as the capsule
                Repeater {
                    model: [-1, 1]
                    Glass {
                        required property int modelData
                        objectName: modelData < 0 ? "season-previous" : "season-next"
                        visible: !av.yearList
                        x: modelData < 0 ? 0 : parent.width - width
                        width: capsule.height; height: width
                        glyph: modelData < 0 ? "chevron-left" : "chevron-right"
                        opacity: av.canStep(modelData) ? 1 : theme.disabledOpacity
                        onTapped: av.stepSeason(modelData)
                    }
                }
                Corner {
                    id: capsule
                    visible: !av.yearList
                    opacity: av.yearList ? 0 : 1
                    x: height + av.gap
                    width: parent.width - x * 2; height: av.row
                    radius: height / 2
                    smoothing: theme.cornerSmoothing
                    color: theme.glassOf(0.06)
                    borderColor: theme.glassOf(0.16)
                    borderWidth: 1
                    readonly property real pad: theme.space(1)
                    readonly property real cellW: (width - pad * 2) / 4
                    Corner {
                        id: thumb
                        objectName: "season-thumb"
                        x: capsule.pad + pop.q * capsule.cellW
                        y: capsule.pad; width: capsule.cellW; height: capsule.height - capsule.pad * 2
                        radius: height / 2
                        smoothing: theme.cornerSmoothing
                        color: theme.glassOf(0.20)
                        borderColor: theme.glassOf(0.34)
                        borderWidth: 1
                        highlight: theme.glassHighlight
                        scale: pressedCell ? 1.07 : 1
                        property bool pressedCell: false
                        Behavior on x { enabled: !theme.reducedMotion; SpringAnimation { spring: 3.6; damping: 0.27; epsilon: 0.2 } }
                        Behavior on scale { enabled: !theme.reducedMotion; SpringAnimation { spring: 5; damping: 0.3; epsilon: 0.002 } }
                    }
                    Repeater {
                        model: 4
                        Item {
                            id: sc
                            required property int index
                            objectName: "season-" + root.names[index].toLowerCase()
                            x: capsule.pad + index * capsule.cellW; y: capsule.pad
                            width: capsule.cellW; height: capsule.height - capsule.pad * 2
                            readonly property bool here: pop.year === root.thisYear && index === root.thisQuarter
                            Label {
                                anchors.centerIn: parent
                                text: root.names[sc.index]
                                role: "ui"
                                color: pop.q === sc.index ? theme.text : theme.textDim
                            }
                            Rectangle {
                                visible: sc.here
                                anchors.horizontalCenter: parent.horizontalCenter
                                y: parent.height - theme.space(3)
                                width: theme.space(1.25); height: width; radius: width / 2
                                color: theme.accent
                            }
                            PressArea {
                                id: sp
                                anchors.fill: parent
                                Accessible.name: theme.nameNear(parent)
                                onPressedChanged: if (pressed) thumb.pressedCell = true; else thumb.pressedCell = false
                                onActivated: av.set(sc.index, pop.year)
                            }
                        }
                    }
                }
                // The years, in place of the seasons
                GridView {
                    id: grid
                    objectName: "season-years"
                    visible: av.yearList
                    opacity: av.yearList ? 1 : 0
                    Behavior on opacity { NumberAnimation { duration: 140 } }
                    width: parent.width; height: av.cell * 4
                    cellWidth: width / 5; cellHeight: av.cell
                    clip: true
                    model: root.newest - root.oldest + 1
                    boundsBehavior: Flickable.StopAtBounds
                    interactive: false
                    WheelStep { flick: grid }
                    onVisibleChanged: if (visible) positionViewAtIndex(root.newest - pop.year, GridView.Center)
                    delegate: Item {
                        id: yc
                        required property int index
                        readonly property int yr: root.newest - index
                        readonly property bool on: yr === pop.year
                        width: grid.cellWidth; height: grid.cellHeight
                        Corner {
                            anchors.fill: parent
                            anchors.margins: theme.space(0.75)
                            radius: height / 2
                            smoothing: theme.cornerSmoothing
                            color: yc.on ? theme.glassOf(0.2) : yp.containsMouse ? theme.glassOf(0.1) : "transparent"
                            borderColor: yc.on ? theme.glassOf(0.34) : "transparent"
                            borderWidth: 1
                            highlight: yc.on ? theme.glassHighlight : "transparent"
                            Label { anchors.centerIn: parent; text: yc.yr; role: "ui"; color: yc.on || yp.containsMouse || yc.yr === root.thisYear ? theme.text : theme.textDim }
                        }
                        PressArea { id: yp; anchors.fill: parent; Accessible.name: yc.yr; onActivated: { av.set(pop.q, yc.yr); av.yearList = false } }
                    }
                }
            }
        }
    }
}
