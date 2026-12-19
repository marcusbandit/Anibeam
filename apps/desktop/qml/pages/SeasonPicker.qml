// Any season, for Airing now: a floating pane in Anibeam's own surfaces (the floating glass fill,
// tile and line colours, the accent thumb of a Seg, the tile radius) that opens under the control
// that asked. The year sits in a capsule between two round buttons that step it; the year opens a
// grid of years in place. The seasons are a capsule between two round buttons that step one season
// at a time across years (Fall 2026 to Winter 2027); its thumb glides to the one pressed and never
// leaves the capsule. A press lifts a button. There is no Done and no staging: the page follows
// each change a moment after it. "This season" is the one shortcut. The control's own click
// toggles the pane (`toggle`); Escape or a click outside closes it, and Escape closes the year
// grid first.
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
    // `from` is the element that opens the pane (the dropdown arrow): the pane grows out of its
    // centre and collapses back into it, so it always reads as living under its button.
    function toggle(from) {
        if (pop.visible || Date.now() - pop.closedAt < 250) { pop.close(); return }
        open(from)
    }
    function open(from) {
        if (from) pop.trigger = from
        // Starts on the season showing, else the one this moment is in
        var parts = current.split(" ")
        pop.year = current !== "" ? parseInt(parts[1]) : thisYear
        pop.q = current !== "" ? names.indexOf(parts[0]) : thisQuarter
        pop.liquid = typeof frame !== "undefined" && frame.liquidPopups === true
        pop.open()
        place()
    }
    function place() {
        var win = root.Window.window
        if (!win) return
        pop.y = root.height + pop.gap
        var left = root.mapToItem(null, 0, 0).x
        pop.x = Math.min(0, win.width - pop.edge - (left + pop.width))
        pop.aim()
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
        // The element that opened the pane, and where its centre is in the pane's own
        // coordinates: the point the pane scales from and back into
        property Item trigger: null
        // The trigger's centre in this picker's coordinates (the popup sits in them too), worked
        // out when the pane opens; the origin follows the popup's place, so it never shifts
        // while the pane animates
        property real fromX: 0
        property real fromY: 0
        readonly property real originX: fromX - pop.x
        readonly property real originY: fromY - pop.y
        // 0 closed, 1 open: drives the fade and the scale
        property real grow: 0
        property real fromW: 0
        property real fromH: 0
        // An experiment (Ctrl+Shift+M flips it): the trigger stretches into the pane like liquid
        // instead of the pane scaling out. Read when the pane opens; the grow-from-origin
        // animation stays the fallback.
        property bool liquid: false
        function aim() {
            var t = trigger || root
            var c = t.mapToItem(root, t.width / 2, t.height / 2)
            fromX = c.x; fromY = c.y; fromW = t.width; fromH = t.height
        }
        // The loaded view's own size: a Loader keeps the size it was first built at
        readonly property real viewW: view.item ? view.item.implicitWidth : 0
        readonly property real viewH: view.item ? view.item.implicitHeight : 0
        width: viewW + inset * 2
        height: inset * 2 + viewH
        onWidthChanged: if (visible) root.place()
        Behavior on height { enabled: pop.opened && !theme.reducedMotion; NumberAnimation { duration: 300; easing.type: Easing.OutCubic } }
        margins: edge
        padding: 0
        focus: true
        // The liquid morph's body: one shape drawn from the trigger's box and the pane's box
        // joined by a smooth minimum, behind the pane's content (see ui/morph.frag)
        background: Item {
            Loader {
                active: pop.liquid
                sourceComponent: morphBody
            }
        }
        // Grows out of the element that opened it and fades in; collapses back into it. The
        // liquid mode keeps the pane opaque (the shape is what appears) and runs longer.
        enter: Transition {
            NumberAnimation { property: "opacity"; from: pop.liquid ? 1 : 0; to: 1; duration: theme.reducedMotion ? 0 : 140; easing.type: Easing.OutCubic }
            NumberAnimation {
                target: pop; property: "grow"; from: 0; to: 1
                duration: theme.reducedMotion ? 0 : pop.liquid ? 520 : 280
                easing.type: Easing.OutBack; easing.overshoot: pop.liquid ? 0.8 : 0.6
            }
        }
        exit: Transition {
            NumberAnimation { property: "opacity"; to: pop.liquid ? 1 : 0; duration: theme.reducedMotion ? 0 : 140; easing.type: Easing.InCubic }
            NumberAnimation { target: pop; property: "grow"; to: 0; duration: theme.reducedMotion ? 0 : pop.liquid ? 380 : 160; easing.type: Easing.InOutCubic }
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
            radius: theme.radiusTile
            smoothing: theme.cornerSmoothing
            // The liquid mode draws the body itself, so the pane's own surface goes clear
            color: pop.liquid ? "transparent" : theme.glassFloat
            borderColor: pop.liquid ? "transparent" : theme.lineStrong
            borderWidth: 1
            highlight: pop.liquid ? "transparent" : theme.glassHighlight
            transform: Scale {
                origin.x: pop.originX; origin.y: pop.originY
                xScale: pop.liquid ? 1 : 0.5 + 0.5 * pop.grow; yScale: xScale
            }

            // Built when the pane opens, so each open starts from the choice so far
            Loader {
                id: view
                objectName: "season-view"
                x: pop.inset; y: pop.inset
                active: pop.visible
                // In the liquid mode the content shows once the shape has mostly formed
                opacity: pop.liquid ? Math.max(0, Math.min(1, (pop.grow - 0.72) / 0.28)) : 1
                sourceComponent: appleView
            }
        }
    }

    // ---- Apple ------------------------------------------------------------------------------

    // The liquid morph's shape: where the trigger sits and where the pane ends up, in the
    // popup's coordinates (its top left is the pane's), and how far along the morph is
    Component {
        id: morphBody
        ShaderEffect {
            id: blob
            readonly property real m: pop.grow
            readonly property real reach: theme.space(12)
            readonly property real pillX: pop.originX - pop.fromW / 2
            readonly property real pillY: pop.originY - pop.fromH / 2
            readonly property real t: Math.max(0, Math.min(1, m))
            // The pane's box from the trigger's to its own, as a drop: it travels ahead of
            // its growth (position follows t^0.65, size t^1.5), so a thin neck stretches
            // between the trigger and the drop before the drop swells into the pane
            readonly property real over: m - t
            readonly property real moved: Math.pow(t, 0.65) + over
            readonly property real grown: Math.pow(t, 1.5) + over
            readonly property real budW: pop.fromW + (pop.width - pop.fromW) * grown
            readonly property real budH: pop.fromH + (pop.height - pop.fromH) * grown
            readonly property real budX: pop.originX + (pop.width / 2 - pop.originX) * moved - budW / 2
            readonly property real budY: pop.originY + (pop.height / 2 - pop.originY) * moved - budH / 2
            x: Math.min(0, pillX) - reach
            y: Math.min(0, pillY) - reach
            width: Math.max(pop.width, pillX + pop.fromW) + reach - x
            height: Math.max(pop.height, pillY + pop.fromH) + reach - y
            // Fades in at the start so the shape takes over from the trigger, and out at the end
            opacity: Math.min(1, m * 8)

            property vector4d size: Qt.vector4d(width, height, 0, 0)
            property vector4d pill: Qt.vector4d(pillX - x, pillY - y, pop.fromW, pop.fromH)
            property vector4d bud: Qt.vector4d(budX - x, budY - y, budW, budH)
            // Pill radius (a full capsule), pane radius, the join's reach (widest mid-way), the pill's
            // size (it drains into the pane)
            property vector4d params: Qt.vector4d(pop.fromH / 2, pillCorner(), theme.space(9) * Math.sin(Math.PI * t),
                                                  1 - Math.min(1, Math.max(0, (t - 0.45) / 0.5)))
            property color fillColour: theme.glassFloat
            property color lineColour: theme.lineStrong
            function pillCorner() { return pop.fromH / 2 + (theme.radiusTile - pop.fromH / 2) * t }
            fragmentShader: Qt.resolvedUrl("../ui/morph.frag.qsb")
        }
    }

    // A round or capsule control in the tile surface with its line. A press lifts it a little.
    component Glass: Corner {
        id: g
        property string glyph: ""
        property string label: ""
        property bool tint: false
        signal tapped()
        smoothing: theme.cornerSmoothing
        radius: height / 2
        color: tint ? (gm.containsMouse ? theme.accentSoftHover : theme.accentSoft)
                    : gm.pressed ? theme.floatHover : gm.containsMouse ? theme.tileHover : theme.tile
        borderColor: tint ? theme.accentEdge : theme.line
        borderWidth: 1
        scale: gm.pressed ? 1.05 : 1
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
            // 0 seasons, 1 years: the years grow out of the year capsule and fold back into it
            property real yg: yearList ? 1 : 0
            Behavior on yg { enabled: !theme.reducedMotion; NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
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
                        Label { anchors.verticalCenter: parent.verticalCenter; text: pop.year; role: "title"; color: theme.text }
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
                    visible: av.yg < 0.99
                    opacity: 1 - av.yg
                    x: height + av.gap
                    width: parent.width - x * 2; height: av.row
                    radius: height / 2
                    smoothing: theme.cornerSmoothing
                    color: theme.tile
                    borderColor: theme.line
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
                        color: theme.accentSoft
                        borderColor: theme.accentEdge
                        borderWidth: 1
                        scale: pressedCell ? 1.04 : 1
                        property bool pressedCell: false
                        // A glide with no overshoot: a long jump (Winter to Fall) stops on its cell
                        Behavior on x { enabled: !theme.reducedMotion; NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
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
                    visible: av.yg > 0.01
                    enabled: av.yearList
                    opacity: av.yg
                    transform: Scale {
                        origin.x: grid.width / 2; origin.y: -(av.gap + av.row / 2)
                        xScale: 0.7 + 0.3 * av.yg; yScale: xScale
                    }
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
                            color: yc.on ? theme.accentSoft : yp.containsMouse ? theme.floatHover : "transparent"
                            borderColor: yc.on ? theme.accentEdge : "transparent"
                            borderWidth: 1
                            Label { anchors.centerIn: parent; text: yc.yr; role: "ui"; color: yc.on || yp.containsMouse || yc.yr === root.thisYear ? theme.text : theme.textDim }
                        }
                        PressArea { id: yp; anchors.fill: parent; Accessible.name: yc.yr; onActivated: { av.set(pop.q, yc.yr); av.yearList = false } }
                    }
                }
            }
        }
    }
}
