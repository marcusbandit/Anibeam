// A settings group: a heading on the ground in the title cut, then one flat pane
// (`theme.tile`, the tile radius) holding the rows. Panel draws a hairline under each row
// that sets `hairline: true`, except the last. One surface per group
// and dividers inside it, never a pane in a pane. Three slots: `rows` (the default) flow from
// the top at their natural height, `stretch` holds one item that takes whatever is left when
// the group is taller than its content, and `foot` pins rows to the pane's bottom edge. `bare`
// drops the pane for a group whose content draws its own surfaces (the previews). The group is
// laid out by the ColumnLayout it sits in: it fills the column's width, its minimum is its
// content height, and with `grows` it takes the column's spare height. `icon` is accepted for
// old callers and not drawn: the settings index carries the glyphs. `tools` holds a small
// button or two at the right end of the heading's line.
import QtQuick
import QtQuick.Layouts
import com.marcusrosado.Anibeam

Item {
    id: root
    property string title: ""
    property string icon: ""
    property bool grows: false
    property bool spread: false
    property bool bare: false
    // A red dot beside the heading: this group is what its settings section's dot is about
    property bool warns: false
    // Search lands here when its words name the group rather than one row
    readonly property bool settingTarget: true
    property real flash: 0
    // Under reduced motion the row still lights for the hold, it only skips the fades
    function pulse() { flashAnim.restart() }
    SequentialAnimation {
        id: flashAnim
        NumberAnimation { target: root; property: "flash"; to: 1; duration: theme.motionFast }
        PauseAnimation { duration: theme.motionHold }
        NumberAnimation { target: root; property: "flash"; to: 0; duration: theme.reducedMotion ? 0 : theme.motionSlow }
    }
    default property alias rows: body.data
    property alias stretch: fill.data
    property alias foot: footer.data
    property alias tools: toolRow.data

    // The pane's side padding, shared with the rows so their hairlines run inside it
    readonly property real inset: bare ? 0 : theme.space(5)
    readonly property real pad: bare ? 0 : theme.space(1.5)
    readonly property real gap: theme.space(3)
    readonly property Item stretchItem: fill.children.length ? fill.children[0] : null
    readonly property real naturalStretch: stretchItem ? stretchItem.implicitHeight : 0
    readonly property bool hasRows: laidRows.n > 0
    readonly property bool hasFoot: footer.children.length > 0
    readonly property bool hasHead: title !== ""
    // The rows' natural height read off the children, not body.height, so `spread` can
    // widen the gaps without feeding back into the height it spreads over. A Column lays
    // out only visible children with a size, so only those count.
    // `ruled` are the rows Panel draws a hairline under: each laid row that asks for one
    // with `hairline: true`, except the row that closes the pane.
    readonly property var laidRows: {
        var n = 0, sum = 0, laid = []
        for (var i = 0; i < body.children.length; i++) {
            var c = body.children[i]
            if (!c.visible || c.height <= 0 || c.width <= 0) continue
            n++; sum += c.height; laid.push(c)
        }
        var ruled = laid.slice(0, -1).filter(function(c) { return c.hairline === true })
        return { n: n, sum: sum, ruled: ruled }
    }
    readonly property real bodyNatural: laidRows.sum
    readonly property real paneNatural: pad * 2 + (hasRows ? bodyNatural : 0)
                                        + (stretchItem ? (hasRows ? gap : 0) + naturalStretch : 0)
                                        + (hasFoot ? gap + footer.height : 0)

    implicitHeight: (hasHead ? head.height + theme.space(3) : 0) + paneNatural
    Layout.fillWidth: true
    Layout.fillHeight: grows
    Layout.minimumHeight: implicitHeight
    Layout.preferredHeight: implicitHeight

    Column {
        id: head
        visible: root.hasHead
        width: root.width
        spacing: theme.space(1)
        Label {
            visible: root.title !== ""
            text: root.title
            width: Math.min(implicitWidth, root.width - (toolRow.width > 0 ? toolRow.width + theme.space(4) : 0))
            elide: Text.ElideRight
            role: "heading"
            font.pointSize: theme.typeLarge
            color: root.flash > 0 ? theme.tone(theme.text, theme.accentInk, root.flash) : theme.text
            // The dot beside it, said aloud with the heading
            Accessible.name: text
            Accessible.description: root.warns ? words.t("settings-needs-attention") : ""
            // The group is why its settings index entry wears a red dot: the same dot, here
            Rectangle {
                objectName: "panel-warns-dot"
                visible: root.warns
                x: parent.paintedWidth + theme.space(3)
                y: (parent.height - height) / 2
                width: theme.space(2); height: width; radius: width / 2
                color: theme.red
            }
        }
    }
    Row {
        id: toolRow
        visible: root.hasHead
        anchors.right: parent.right
        y: (head.height - height) / 2
        spacing: theme.space(2)
    }
    Rectangle {
        id: pane
        y: root.hasHead ? head.height + theme.space(3) : 0
        width: root.width
        height: root.height - y
        radius: theme.radiusTile
        color: root.bare ? "transparent" : theme.tile
        border.width: root.flash > 0 ? 1 : 0
        border.color: theme.alpha(theme.accent, root.flash)

        Column {
            id: body
            x: root.inset
            y: root.pad
            width: pane.width - root.inset * 2
            spacing: root.spread && root.laidRows.n > 1 && !root.stretchItem
                     ? Math.max(0, root.height - root.implicitHeight) / (root.laidRows.n - 1)
                     : 0
        }
        // The hairlines between rows, drawn over the body at each ruled row's foot
        Repeater {
            model: root.laidRows.ruled
            Rectangle {
                required property Item modelData
                x: body.x
                y: body.y + modelData.y + modelData.height - 1
                width: body.width
                height: 1
                color: theme.line
            }
        }
        // The stretch slot: one child, anchored to fill it, that declares its own implicitHeight
        Item {
            id: fill
            x: root.inset
            y: body.y + (root.hasRows ? body.height + root.gap : 0)
            width: pane.width - root.inset * 2
            height: Math.max(0, footer.y - (root.hasFoot ? root.gap : 0) - y)
        }
        Column {
            id: footer
            x: root.inset
            y: pane.height - root.pad - height
            width: pane.width - root.inset * 2
            spacing: theme.space(2)
        }
    }
}
