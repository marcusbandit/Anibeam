// The frame's menu: rows of text and a glyph on a raised tile. Every row is as wide as the
// widest one, so the hover highlight is one even column. Opened by the frame at a point;
// closes on a pick, a click outside, or Escape through the escape stack. Up, Down, Home
// and End move the highlight, Return picks; it takes key focus while open and gives it back to
// whatever had it.
//
// `above`, for an opener at the foot of the window (the player's More button): the point is
// the menu's bottom right corner rather than its top left, so it sits over the opener,
// right edges in line, from its own measured size. `centred`, for an opener beside it (the
// rail's Support heart): the point is the middle of the menu's left edge, so it grows out
// sideways from the opener's centre.
//
// It opens with a short fade and a scale up from the element that opened it (`from`, its centre),
// or from the point it is anchored to when there is none, and closes the same way back.
//
// `popover`, for a menu that should not take over the window (the Support menu): no shield.
// A press outside closes it and still reaches what it landed on, and hover, the wheel and
// the opener's highlight carry on under it. `tag` names who opened it, so an opener can
// stay lit while its menu is up.
//
// A row may be split in two, `{ split: [left, right] }`, each half a row of its own with its
// own `enabled`: Back and Forward share the top row this way. Left and Right move between
// the halves of a highlighted split row. A row with `gapBefore` starts a new group: a hairline
// in a gap above it, which the keys step over like any space.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    objectName: "frame-menu"
    property var items: []
    property bool open: false
    property real originX: 0
    property real originY: 0
    property bool above: false
    property bool centred: false
    property bool popover: false
    // The element that opened the menu, when there is one: the menu grows out of its centre and
    // folds back into it. Without one (a right-click) it grows out of the point it was opened at.
    property Item from: null
    property string tag: ""
    // A popover's opener: a press on it is left to the opener, which toggles the menu itself
    property Item opener: null
    // 0 to 1 as the menu opens, for the fade and scale; straight to 1 with reduced motion
    property real shown: 0
    NumberAnimation { id: showAnim; target: root; property: "shown"; to: 1; duration: theme.motionNormal; easing.type: theme.easeOut }
    NumberAnimation { id: hideAnim; target: root; property: "shown"; to: 0; duration: theme.motionFast; easing.type: theme.easeOut }
    // The keyboard highlight; -1 until Up or Down, and the hovered row follows the pointer
    property int hi: -1
    // Which half of a split row the keys are on
    property int side: 0
    visible: open || shown > 0
    anchors.fill: parent
    z: 1000

    property Item prevFocus: null
    // `opts`: { above, centred, popover, tag, opener, from }, each false or empty when left out
    function openAt(x, y, list, opts) {
        var o = opts || {}
        var fresh = !open
        if (!open) prevFocus = frame.hostWindow ? frame.hostWindow.activeFocusItem : null
        items = list; originX = x; originY = y; above = !!o.above; centred = !!o.centred
        popover = !!o.popover; tag = o.tag || ""; opener = o.opener || null; hi = -1; side = 0
        from = o.from || null; open = true
        if (fresh) {
            hideAnim.stop(); showAnim.stop()
            // A right-click menu has no opener to grow from: it just appears, no animation
            // Reopened while still fading out: it grows back from where it is
            if (theme.reducedMotion || !from) shown = 1
            else showAnim.start()
        }
        frame.escapeStack.push("popover", root)
        root.forceActiveFocus()
    }
    // Closed at once for input, focus and the escape stack; only the picture fades out
    function close() {
        if (!open) return
        open = false; tag = ""; opener = null
        frame.escapeStack.pop(root); frame.focusPage(root, prevFocus); prevFocus = null
        showAnim.stop()
        if (theme.reducedMotion || !from) shown = 0
        else hideAnim.start()
    }
    // The mouse and the keyboard share one path: close first, so an action that navigates
    // or opens another layer starts from a closed menu.
    function pick(i, half) {
        if (i < 0 || i >= items.length) return
        var it = items[i].split ? items[i].split[half === undefined ? side : half] : items[i]
        if (!it || it.enabled === false) return
        var action = it.action
        close()
        if (action) action()
    }
    // Escape is not handled here: it propagates to the frame, which closes the top entry.
    Keys.onUpPressed: hi = hi <= 0 ? items.length - 1 : hi - 1
    Keys.onDownPressed: hi = (hi + 1) % items.length
    Keys.onPressed: function(e) {
        if (e.key === Qt.Key_Home) { hi = 0; e.accepted = true }
        else if (e.key === Qt.Key_End) { hi = items.length - 1; e.accepted = true }
        else if (e.key === Qt.Key_Left) { side = 0; e.accepted = true }
        else if (e.key === Qt.Key_Right) { side = 1; e.accepted = true }
    }
    // Nothing highlighted yet: Return takes the first row
    Keys.onReturnPressed: pick(Math.max(0, hi))
    Keys.onEnterPressed: pick(Math.max(0, hi))

    readonly property real pad: theme.space(1.5)
    readonly property real rowWidth: {
        var w = theme.space(40)
        for (var i = 0; i < rows.count; i++) {
            var row = rows.itemAt(i)
            if (row) w = Math.max(w, row.contentWidth + theme.space(6))
        }
        // No wider than the window leaves inside the panel's margins: a long row is cut
        // short instead of running the panel off a narrow window
        return Math.min(w, Math.max(theme.space(20), root.width - panel.margin * 2 - root.pad * 2))
    }

    // The shield: a press of any button outside the panel closes the menu, and neither it
    // nor a wheel or a hover reaches the page under the menu.
    Blocker { anchors.fill: parent; visible: root.open && !root.popover; scrim: false; dismissOnPress: true; onDismissed: root.close() }
    // A popover's outside press: close, and leave the press unaccepted so it goes on to
    // whatever is under the pointer. No hover, so nothing below loses its own.
    MouseArea {
        anchors.fill: parent
        visible: root.open && root.popover
        acceptedButtons: Qt.AllButtons
        cursorShape: undefined
        // For the hitbox overlay: a press here goes on to what is under it
        readonly property bool passesOn: true
        onPressed: function(m) {
            m.accepted = false
            var o = root.opener
            if (o) {
                var p = o.mapFromItem(this, m.x, m.y)
                if (o.contains(p)) return
            }
            root.close()
        }
    }
    Frost {
        id: panel
        objectName: "frame-menu-panel"
        readonly property real margin: theme.space(2)
        // Clamped both ways, so a window narrower or shorter than the menu never pushes it
        // off the top or left edge
        x: Math.max(margin, Math.min(root.above ? root.originX - width : root.originX, root.width - width - margin))
        y: Math.max(margin, Math.min(root.above ? root.originY - height : root.centred ? root.originY - height / 2 : root.originY, root.height - height - margin))
        opacity: root.shown
        // Scales from the opener's centre, or the anchor point when there is no opener
        transform: Scale {
            origin.x: (root.from ? root.from.mapToItem(root, root.from.width / 2, 0).x : root.originX) - panel.x
            origin.y: (root.from ? root.from.mapToItem(root, 0, root.from.height / 2).y : root.originY) - panel.y
            xScale: 0.6 + 0.4 * root.shown; yScale: xScale
        }
        width: root.rowWidth + root.pad * 2
        height: column.implicitHeight + root.pad * 2
        radius: theme.radiusTile
        // A step up from what it opens over: the strong hairline always, and the float
        // fill when it opens over the drawer, itself a raised surface
        readonly property bool overRaised: {
            var d = frame.drawerPanel
            if (!root.open || !d.open) return false
            var p = d.mapToItem(root, 0, 0)
            return root.originY >= p.y && root.originX >= p.x && root.originX <= p.x + d.width
        }
        color: overRaised ? theme.raisedFloat : theme.glassFloat
        borderColor: theme.lineStrong
        // Takes presses on the padding and the gaps between rows, which would otherwise
        // reach the shield and close the menu; the rows are declared after it, on top.
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
        // Fading out it takes no input: what is under it is already live again
        enabled: root.open
        Column {
            id: column
            x: root.pad; y: root.pad
            Repeater {
                id: rows
                model: root.items
                Item {
                    id: rowItem
                    required property var modelData
                    required property int index
                    objectName: "frame-menu-row-" + index
                    readonly property bool highlighted: index === root.hi
                    readonly property bool isSplit: !!modelData.split
                    readonly property real contentWidth: isSplit ? halves.contentWidth : plain.contentWidth
                    readonly property real sepH: modelData.gapBefore && index > 0 ? theme.space(3) : 0
                    width: root.rowWidth
                    height: theme.controlHeight + sepH
                    Rectangle {
                        visible: rowItem.sepH > 0
                        x: theme.space(2); width: parent.width - theme.space(4)
                        y: Math.round(rowItem.sepH / 2) - 1
                        height: 1
                        color: theme.lineStrong
                    }
                    MenuRow {
                        id: plain
                        y: rowItem.sepH
                        visible: !rowItem.isSplit
                        width: parent.width
                        entry: rowItem.isSplit ? ({}) : rowItem.modelData
                        highlighted: rowItem.highlighted
                        onHoveredIn: root.hi = rowItem.index
                        onChosen: root.pick(rowItem.index)
                    }
                    Row {
                        id: halves
                        y: rowItem.sepH
                        visible: rowItem.isSplit
                        readonly property real contentWidth: left.contentWidth + right.contentWidth + theme.space(8)
                        MenuRow {
                            id: left
                            width: rowItem.width / 2
                            entry: rowItem.isSplit ? rowItem.modelData.split[0] : ({})
                            highlighted: rowItem.highlighted && root.side === 0
                            onHoveredIn: { root.hi = rowItem.index; root.side = 0 }
                            onChosen: root.pick(rowItem.index, 0)
                        }
                        MenuRow {
                            id: right
                            width: rowItem.width / 2
                            entry: rowItem.isSplit ? rowItem.modelData.split[1] : ({})
                            highlighted: rowItem.highlighted && root.side === 1
                            onHoveredIn: { root.hi = rowItem.index; root.side = 1 }
                            onChosen: root.pick(rowItem.index, 1)
                        }
                    }
                }
            }
        }
    }

    // One row, or one half of a split row: a glyph and its words, dimmed when it cannot act.
    // `trailing` puts the glyph after the words, for a half that points right.
    component MenuRow: Corner {
        id: mr
        property var entry: ({})
        property bool highlighted: false
        readonly property bool usable: entry.enabled !== false
        // The words' natural width, not the Row's, which follows the label once it is cut short
        readonly property real glyphWidth: rowIcon.visible ? rowIcon.width + line.spacing : 0
        readonly property real contentWidth: glyphWidth + rowLabel.implicitWidth
        signal hoveredIn()
        signal chosen()
        height: theme.controlHeight
        radius: theme.radiusInner(root.pad)
        smoothing: theme.cornerSmoothing
        color: highlighted && usable ? (m.pressed ? theme.surfacePressed : theme.floatHover) : "transparent"
        Row {
            id: line
            anchors.left: mr.entry.trailing ? undefined : parent.left
            anchors.right: mr.entry.trailing ? parent.right : undefined
            anchors.leftMargin: theme.space(3); anchors.rightMargin: theme.space(3)
            anchors.verticalCenter: parent.verticalCenter
            spacing: theme.space(2)
            layoutDirection: mr.entry.trailing ? Qt.RightToLeft : Qt.LeftToRight
            opacity: mr.usable ? 1 : theme.disabledOpacity
            Icon { id: rowIcon; visible: !!mr.entry.icon; glyph: mr.entry.icon || ""; anchors.verticalCenter: parent.verticalCenter; size: theme.space(4); color: mr.entry.iconColor ? mr.entry.iconColor : mr.highlighted ? theme.text : theme.textDim }
            // No tip for the cut words: tips stand down while a popover such as this is up;
            // the spoken name still reads the whole text
            Label { id: rowLabel; width: Math.min(implicitWidth, Math.max(0, mr.width - theme.space(6) - mr.glyphWidth)); text: mr.entry.text || ""; role: "ui"; elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter }
        }
        // The menu owns Up, Down and Return; its rows are not Tab stops of their own
        PressArea { id: m; anchors.fill: parent; takesFocus: false; ring: false; cursorShape: mr.usable ? Qt.PointingHandCursor : Qt.ArrowCursor
            Accessible.role: Accessible.MenuItem; Accessible.name: theme.nameNear(parent)
            onEntered: mr.hoveredIn(); onActivated: if (mr.usable) mr.chosen() }
    }
}
