// The one scaffold every sheet stands on: a pane of glass on the frame's escape stack.
// present() shows it and pushes it; close() hides it and pops it, and Escape (through the
// frame), the shield and every Close button come through close(), so all of them leave the
// same way. Children go into the pane, inset by `padding`.
//
// With `shield` (the default) the sheet fills its parent and lays its own Blocker under the
// pane, which sits centred, or wherever the file puts panel.x and panel.y when `centred` is
// off. Without it the sheet is the pane itself, sized by its file and placed by the page,
// which lays the Blocker under it.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property bool shown: false
    property bool shield: true
    property bool centred: true
    property alias scrim: blocker.scrim
    property real panelWidth: 0
    property real panelHeight: 0
    property real padding: 0
    property alias panel: panel
    property alias radius: panel.radius
    property alias color: panel.color
    property alias borderColor: panel.borderColor
    property alias highlight: panel.highlight
    // Its record on the escape stack: a "sheet" keeps tooltips on, a "popover" does not
    property string kind: "popover"
    // Where the keyboard goes on close: "" leaves it, "page" hands it to the page, "prev" to
    // what had it before present() while that is still on screen
    property string focusBack: ""
    property Item prevFocus: null
    // Asked by close() first: a function answering false keeps the sheet up (a sheet that
    // asks before it drops what was typed). shut() is close() without it.
    property var closeGate: null
    default property alias content: inner.data
    signal closed(string how)

    visible: shown
    anchors.fill: shield ? parent : undefined

    function present() {
        if (!shown && focusBack === "prev") prevFocus = frame.hostWindow ? frame.hostWindow.activeFocusItem : null
        shown = true
        frame.escapeStack.push(kind, root)
    }
    function close(how) { if (shown && !(closeGate && !closeGate())) shut(how) }
    function shut(how) {
        if (!shown) return
        shown = false
        frame.escapeStack.pop(root)
        closed(how || "")
        if (focusBack !== "") frame.focusPage(root, prevFocus)
        prevFocus = null
    }
    // A navigation can destroy the sheet without close(): the stack must not keep it. A sheet
    // whose close() undoes more (a count of open menus) calls close() from its own
    // onDestruction too; close() is guarded for the never-opened case.
    Component.onDestruction: if (shown) frame.escapeStack.pop(root)
    // The most of the room the pane may take: `want`, less space(8) on either side
    function fitWidth(want) { return Math.min(want, (parent ? parent.width : want) - theme.space(16)) }
    function fitHeight(want) { return Math.min(want, (parent ? parent.height : want) - theme.space(16)) }

    Blocker { id: blocker; visible: root.shield; anchors.fill: parent; dismissOnPress: true; onDismissed: root.close() }
    Corner {
        id: panel
        anchors.centerIn: root.shield && root.centred ? parent : undefined
        width: root.shield ? root.panelWidth : root.width
        height: root.shield ? root.panelHeight : root.height
        color: theme.glassFloat
        borderColor: theme.lineStrong
        borderWidth: 1
        highlight: theme.glassHighlight
        // The pane's own press sink: a press, wheel or hover on its padding never reaches the
        // shield or the page under it
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; hoverEnabled: true; onWheel: function(w) { w.accepted = true } }
        Item { id: inner; anchors.fill: parent; anchors.margins: root.padding }
    }
}
