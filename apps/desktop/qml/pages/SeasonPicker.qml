// Any season, for Airing now: a pane that opens under the control that asked. Two takes on the
// same input live here side by side while the owner chooses, and a small switch at the pane's
// foot picks which one shows (kept in settings):
//
// Apple, as it designs today (Liquid Glass): a compact floating pane of translucent glass with a
// sheen and a faint shadow, capsule controls and one fluid spring that carries everything.
// The year sits in a glass capsule between two glass buttons (a press lifts them); the year opens
// a grid of years in place. The seasons are a glass capsule whose thumb springs to the one
// pressed. There is no Done and no staging: the page follows each change a moment after it.
// "This season" is the only shortcut.
//
// Google, as Material 3 Expressive: a wide tonal pane that uses all of its width. The choice so
// far is the headline, season in heavy type and the year beside it, a field that can be typed
// into. Four big tiles are the seasons, the picked one springing into a full capsule in the
// accent. A year slider spans the width (1940 to next year, with a step button at each end) so
// no year is more than a drag away. Quick chips jump to last, this and next season. Nothing
// changes until Apply; Cancel leaves it.
//
// Both: the control's own click toggles the pane (`toggle`), Escape or a click outside closes it.
import QtQuick
import QtQuick.Shapes
import QtQuick.Window
import QtQuick.Controls.Basic as QC
import QtCore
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

    Settings { id: kv; location: Shell.settingsUrl; category: "airing-picker"; property string variant: "apple" }
    readonly property string variant: kv.variant === "google" ? "google" : "apple"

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
        readonly property real inset: theme.space(3)
        readonly property real gap: theme.space(1.5)
        readonly property real edge: theme.space(2)
        // The choice so far: the season (0 to 3) and the year
        property int year: root.thisYear
        property int q: 0
        function commit() { root.picked(root.names[q], year) }
        // The loaded view's own size: a Loader keeps the size it was first built at
        readonly property real viewW: view.item ? view.item.implicitWidth : 0
        readonly property real viewH: view.item ? view.item.implicitHeight : 0
        width: Math.max(viewW, switcher.implicitWidth) + inset * 2
        height: inset * 2 + viewH + theme.space(3) + switcher.height
        onWidthChanged: if (visible) root.place()
        Behavior on height { enabled: pop.opened && !theme.reducedMotion; NumberAnimation { duration: 300; easing.type: Easing.OutBack; easing.overshoot: 1.1 } }
        margins: edge
        padding: 0
        focus: true
        background: null
        // Grows out of the control and fades; shorter on the way out
        transformOrigin: QC.Popup.TopLeft
        // A spring out of the control: the glass overshoots a little, the Material pane more
        enter: Transition {
            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: theme.reducedMotion ? 0 : 140; easing.type: Easing.OutCubic }
            NumberAnimation {
                property: "scale"; from: root.variant === "google" ? 0.86 : 0.82; to: 1
                duration: theme.reducedMotion ? 0 : 320
                easing.type: Easing.OutBack; easing.overshoot: root.variant === "google" ? 2.2 : 1.4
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
            radius: theme.space(root.variant === "google" ? 9 : 8)
            smoothing: theme.cornerSmoothing
            color: root.variant === "google" ? theme.raised : theme.glassFloat
            borderColor: root.variant === "google" ? theme.line : theme.glassOf(0.22)
            borderWidth: 1
            highlight: theme.glassHighlight
            // The glass's sheen: a faint light over the top half
            Corner {
                visible: root.variant !== "google"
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
                objectName: "season-view-" + root.variant
                x: pop.inset; y: pop.inset
                active: pop.visible
                sourceComponent: root.variant === "google" ? googleView : appleView
            }
            Seg {
                id: switcher
                objectName: "season-variant"
                small: true
                anchors.horizontalCenter: parent.horizontalCenter
                y: pop.inset + pop.viewH + theme.space(3)
                options: ["Apple", "Google"]  // i18n: none
                index: root.variant === "google" ? 1 : 0
                onPicked: function(i) { kv.variant = i === 1 ? "google" : "apple" }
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
            implicitWidth: theme.space(78)
            readonly property real bar: theme.space(12)
            readonly property real cell: theme.space(10)
            property bool yearList: false
            readonly property real bodyH: yearList ? cell * 4 : theme.space(13)
            implicitHeight: bar + theme.space(3) + bodyH + theme.space(3) + theme.controlHeight
            focus: true
            Component.onCompleted: forceActiveFocus()
            // The page follows a moment after the last change
            Timer { id: settle; interval: 220; onTriggered: pop.commit() }
            function set(q, year) {
                pop.q = q
                pop.year = Math.max(root.oldest, Math.min(root.newest, year))
                settle.restart()
            }
            Keys.onLeftPressed: if (!yearList) set(Math.max(0, pop.q - 1), pop.year)
            Keys.onRightPressed: if (!yearList) set(Math.min(3, pop.q + 1), pop.year)
            Keys.onUpPressed: set(pop.q, pop.year + 1)
            Keys.onDownPressed: set(pop.q, pop.year - 1)
            Keys.onReturnPressed: pop.close()
            Keys.onEnterPressed: pop.close()
            Keys.onEscapePressed: function(e) { if (yearList) yearList = false; else e.accepted = false }

            // The year: a glass button each side of a big glass capsule that opens the years
            Item {
                id: yearBar
                width: parent.width; height: av.bar
                Glass {
                    objectName: "season-year-previous"
                    width: parent.height; height: width
                    glyph: "chevron-left"
                    opacity: pop.year > root.oldest ? 1 : theme.disabledOpacity
                    onTapped: av.set(pop.q, pop.year - 1)
                }
                Glass {
                    objectName: "season-year-text"
                    x: parent.height + theme.space(2); width: parent.width - (parent.height + theme.space(2)) * 2; height: parent.height
                    onTapped: av.yearList = !av.yearList
                    Row {
                        anchors.centerIn: parent
                        spacing: theme.space(2)
                        Label { anchors.verticalCenter: parent.verticalCenter; text: pop.year; role: "title"; font.pointSize: theme.typeNormal * 1.7; color: theme.text }
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            glyph: "chevron-down"; size: theme.space(4); color: theme.textDim
                            rotation: av.yearList ? 180 : 0
                            Behavior on rotation { enabled: !theme.reducedMotion; SpringAnimation { spring: 4; damping: 0.35; epsilon: 0.2 } }
                        }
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
                y: av.bar + theme.space(3)
                width: parent.width; height: av.bodyH
                // The seasons: a glass capsule, its thumb springing to the one pressed
                Corner {
                    id: capsule
                    visible: !av.yearList
                    opacity: av.yearList ? 0 : 1
                    width: parent.width; height: theme.space(13)
                    radius: height / 2
                    smoothing: theme.cornerSmoothing
                    color: theme.glassOf(0.06)
                    borderColor: theme.glassOf(0.16)
                    borderWidth: 1
                    readonly property real pad: theme.space(1.5)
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

            Glass {
                objectName: "season-this"
                tint: true
                height: theme.controlHeight
                width: nowLabel.implicitWidth + theme.space(10)
                anchors.horizontalCenter: parent.horizontalCenter
                y: av.bar + theme.space(3) + av.bodyH + theme.space(3)
                onTapped: av.set(root.thisQuarter, root.thisYear)
                Label { id: nowLabel; anchors.centerIn: parent; text: "This season"; role: "ui"; color: theme.text }  // i18n: none
            }
        }
    }

    // ---- Google -----------------------------------------------------------------------------

    Component {
        id: googleView
        Item {
            id: gv
            implicitWidth: theme.space(124)
            implicitHeight: col.implicitHeight
            readonly property real gap: theme.space(4)
            function apply() { pop.close(); pop.commit() }
            // A quarter as one number: year * 4 + season
            function jump(index) {
                index = Math.max(root.oldest * 4, Math.min(root.newest * 4 + 3, index))
                pop.year = Math.floor(index / 4); pop.q = index % 4
            }
            readonly property int nowIndex: root.thisYear * 4 + root.thisQuarter
            readonly property int pickIndex: pop.year * 4 + pop.q
            focus: true
            Component.onCompleted: forceActiveFocus()
            Keys.onReturnPressed: apply()
            Keys.onEnterPressed: apply()
            Keys.onLeftPressed: jump(pickIndex - 1)
            Keys.onRightPressed: jump(pickIndex + 1)
            Keys.onUpPressed: pop.year = Math.min(root.newest, pop.year + 1)
            Keys.onDownPressed: pop.year = Math.max(root.oldest, pop.year - 1)

            Column {
                id: col
                width: parent.width
                spacing: gv.gap

                // The headline: the season in heavy type, the year beside it, typed into
                Row {
                    spacing: theme.space(3)
                    height: theme.space(20)
                    Label {
                        id: seasonWord
                        anchors.baseline: yearIn.baseline
                        text: root.names[pop.q]
                        role: "ui"
                        font.pointSize: theme.typeDisplay * 1.05
                        font.variableAxes: ({ "wght": 800, "wdth": 100 })
                        color: theme.text
                    }
                    TextInput {
                        id: yearIn
                        objectName: "season-year-input"
                        Accessible.role: Accessible.EditableText
                        Accessible.name: pop.year
                        anchors.bottom: parent.bottom
                        width: Math.max(theme.space(34), implicitWidth)
                        validator: IntValidator { bottom: root.oldest; top: root.newest }
                        inputMethodHints: Qt.ImhDigitsOnly
                        maximumLength: 4
                        font.family: theme.fontFamily
                        font.pointSize: theme.typeDisplay * 1.05
                        font.variableAxes: ({ "wght": 300, "wdth": 100 })
                        color: activeFocus ? theme.accent : theme.textDim
                        selectionColor: theme.accentSoft
                        selectedTextColor: theme.text
                        selectByMouse: true
                        Binding { target: yearIn; property: "text"; value: String(pop.year); when: !yearIn.activeFocus }
                        onActiveFocusChanged: if (activeFocus) selectAll()
                        onTextEdited: {
                            var v = parseInt(text)
                            if (text.length === 4 && v >= root.oldest && v <= root.newest) pop.year = v
                        }
                        onEditingFinished: text = String(pop.year)
                        Keys.onReturnPressed: gv.apply()
                        Keys.onEnterPressed: gv.apply()
                    }
                }

                // The seasons: four big tiles; the picked one springs into a full capsule
                Row {
                    spacing: theme.space(2)
                    Repeater {
                        model: 4
                        Corner {
                            id: tile
                            required property int index
                            readonly property bool on: pop.q === index
                            readonly property bool here: pop.year === root.thisYear && index === root.thisQuarter
                            objectName: "season-" + root.names[index].toLowerCase()
                            width: (gv.width - theme.space(2) * 3) / 4
                            height: theme.space(24)
                            radius: on ? height / 2 : theme.space(5)
                            smoothing: theme.cornerSmoothing
                            color: on ? theme.accent : tm.containsMouse ? theme.floatHover : theme.tile
                            scale: tm.pressed ? 0.95 : 1
                            Behavior on radius { enabled: !theme.reducedMotion; SpringAnimation { spring: 4.5; damping: 0.28; epsilon: 0.2 } }
                            Behavior on scale { enabled: !theme.reducedMotion; SpringAnimation { spring: 6; damping: 0.3; epsilon: 0.002 } }
                            Label {
                                anchors.centerIn: parent
                                text: root.names[tile.index]
                                role: "ui"
                                font.pointSize: theme.typeNormal * 1.25
                                font.variableAxes: ({ "wght": tile.on ? 750 : 450, "wdth": 100 })
                                color: tile.on ? theme.bg : theme.text
                            }
                            Rectangle {
                                visible: tile.here
                                anchors.horizontalCenter: parent.horizontalCenter
                                y: theme.space(3.5)
                                width: theme.space(2); height: width; radius: width / 2
                                color: tile.on ? theme.bg : theme.accent
                            }
                            PressArea { id: tm; anchors.fill: parent; Accessible.name: theme.nameNear(parent); onActivated: pop.q = tile.index }
                        }
                    }
                }

                // The year slider: the whole width, a step button at each end
                Item {
                    id: slider
                    width: parent.width
                    height: theme.space(14)
                    readonly property real btn: height
                    readonly property real trackX: btn + theme.space(2)
                    readonly property real trackW: width - trackX * 2
                    readonly property real frac: (pop.year - root.oldest) / (root.newest - root.oldest)
                    Repeater {
                        model: [-1, 1]
                        Corner {
                            id: stepper
                            required property int modelData
                            readonly property bool can: modelData < 0 ? pop.year > root.oldest : pop.year < root.newest
                            objectName: modelData < 0 ? "season-year-previous" : "season-year-next"
                            x: modelData < 0 ? 0 : slider.width - width
                            width: slider.btn; height: width
                            radius: sm.pressed ? theme.space(4) : height / 2
                            smoothing: theme.cornerSmoothing
                            color: !can ? theme.tile : sm.pressed ? theme.accentSoftHover : sm.containsMouse ? theme.floatHover : theme.tile
                            opacity: can ? 1 : theme.disabledOpacity
                            Behavior on radius { enabled: !theme.reducedMotion; SpringAnimation { spring: 5; damping: 0.3; epsilon: 0.2 } }
                            Icon { anchors.centerIn: parent; glyph: stepper.modelData < 0 ? "chevron-left" : "chevron-right"; size: theme.space(5); color: theme.text }
                            PressArea {
                                id: sm
                                anchors.fill: parent
                                Accessible.name: stepper.modelData < 0 ? words.t("home-hero-previous") : words.t("home-hero-next")
                                onActivated: if (stepper.can) pop.year += stepper.modelData
                            }
                        }
                    }
                    // The track, filled up to the handle
                    Corner {
                        id: track
                        objectName: "season-year-slider"
                        x: slider.trackX; width: slider.trackW
                        anchors.verticalCenter: parent.verticalCenter
                        height: theme.space(9)
                        radius: height / 2
                        smoothing: theme.cornerSmoothing
                        color: theme.tile
                        Corner {
                            width: Math.max(height, parent.width * slider.frac + height / 2 * (1 - slider.frac))
                            height: parent.height
                            radius: height / 2
                            smoothing: theme.cornerSmoothing
                            color: theme.accentSoft
                        }
                        // A tick at each decade
                        Repeater {
                            model: Math.floor((root.newest - 1950) / 10) + 1
                            Rectangle {
                                required property int index
                                readonly property int yr: 1950 + index * 10
                                x: (yr - root.oldest) / (root.newest - root.oldest) * (track.width - track.height) + track.height / 2 - 0.5
                                anchors.verticalCenter: parent.verticalCenter
                                width: 1; height: theme.space(2); color: theme.glassOf(0.25)
                            }
                        }
                        Corner {
                            id: handle
                            x: slider.frac * (track.width - width)
                            anchors.verticalCenter: parent.verticalCenter
                            width: sd.pressed ? theme.space(2.5) : theme.space(2)
                            height: sd.pressed ? theme.space(13) : theme.space(12)
                            radius: width / 2
                            smoothing: theme.cornerSmoothing
                            color: theme.accent
                            Behavior on width { enabled: !theme.reducedMotion; SpringAnimation { spring: 6; damping: 0.3; epsilon: 0.01 } }
                            Behavior on height { enabled: !theme.reducedMotion; SpringAnimation { spring: 6; damping: 0.3; epsilon: 0.01 } }
                        }
                        MouseArea {
                            id: sd
                            anchors.fill: parent
                            anchors.topMargin: -theme.space(2); anchors.bottomMargin: -theme.space(2)
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            function at(mx) {
                                var f = Math.max(0, Math.min(1, (mx - handle.width / 2) / (track.width - handle.width)))
                                pop.year = root.oldest + Math.round(f * (root.newest - root.oldest))
                            }
                            onPressed: function(e) { at(e.x) }
                            onPositionChanged: function(e) { if (pressed) at(e.x) }
                        }
                    }
                }

                // Quick jumps, full width, one to each side and the middle
                Row {
                    spacing: theme.space(2)
                    Repeater {
                        model: [
                            { text: "Last season", d: -1 },  // i18n: none
                            { text: "This season", d: 0 },  // i18n: none
                            { text: "Next season", d: 1 }  // i18n: none
                        ]
                        Corner {
                            id: quick
                            required property var modelData
                            readonly property bool on: gv.pickIndex === gv.nowIndex + modelData.d
                            width: (gv.width - theme.space(2) * 2) / 3
                            height: theme.controlHeight * 1.2
                            radius: qm.pressed ? theme.space(3) : height / 2
                            smoothing: theme.cornerSmoothing
                            color: on ? theme.accentSoft : qm.containsMouse ? theme.floatHover : theme.tile
                            borderColor: on ? theme.accentEdge : "transparent"
                            borderWidth: 1
                            Behavior on radius { enabled: !theme.reducedMotion; SpringAnimation { spring: 5; damping: 0.3; epsilon: 0.2 } }
                            Label { anchors.centerIn: parent; text: quick.modelData.text; role: "ui"; color: quick.on ? theme.accent : theme.text }
                            PressArea { id: qm; anchors.fill: parent; Accessible.name: quick.modelData.text; onActivated: gv.jump(gv.nowIndex + quick.modelData.d) }
                        }
                    }
                }

                // Nothing applies until Apply
                Row {
                    spacing: theme.space(2)
                    Corner {
                        objectName: "season-cancel"
                        width: (gv.width - theme.space(2)) * 0.36; height: theme.space(14)
                        radius: cm2.pressed ? theme.space(4) : height / 2
                        smoothing: theme.cornerSmoothing
                        color: cm2.containsMouse ? theme.floatHover : theme.tile
                        Behavior on radius { enabled: !theme.reducedMotion; SpringAnimation { spring: 5; damping: 0.3; epsilon: 0.2 } }
                        Label { anchors.centerIn: parent; text: words.t("action-cancel"); role: "ui"; color: theme.text }
                        PressArea { id: cm2; anchors.fill: parent; Accessible.name: words.t("action-cancel"); onActivated: pop.close() }
                    }
                    Corner {
                        objectName: "season-apply"
                        width: (gv.width - theme.space(2)) * 0.64; height: theme.space(14)
                        radius: ap.pressed ? theme.space(4) : height / 2
                        smoothing: theme.cornerSmoothing
                        color: ap.containsMouse ? Qt.lighter(theme.accent, 1.1) : theme.accent
                        Behavior on radius { enabled: !theme.reducedMotion; SpringAnimation { spring: 5; damping: 0.3; epsilon: 0.2 } }
                        Label { anchors.centerIn: parent; text: words.t("action-apply"); role: "ui"; font.variableAxes: ({ "wght": 700, "wdth": 100 }); color: theme.bg }
                        PressArea { id: ap; anchors.fill: parent; Accessible.name: words.t("action-apply"); onActivated: gv.apply() }
                    }
                }
            }
        }
    }
}
