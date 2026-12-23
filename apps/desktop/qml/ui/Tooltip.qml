// Hover text for one item. The tip itself is drawn by the frame in its overlay after a
// 600 ms hover intent, so it is never clipped by the item's own parent. Once a tip has
// shown, the next item's comes at once (the frame's tipWarm), the way desktop tips do, and
// moving straight to a neighbour hands the tip over without it blinking off in between.
//
// A HoverHandler on the item it describes, not a MouseArea over it. A hovering MouseArea
// takes the hover from every sibling under it, so a button's own MouseArea declared before
// its Tooltip never saw containsMouse and its hover fill never showed. A HoverHandler laid
// over it as a sibling still did (measured: an overlapping Item with a HoverHandler kept the
// MouseArea under it at containsMouse false), so this item covers nothing at all and its
// handler sits on the parent: hover reaches every ancestor of what is under the pointer, so
// the parent's handler sees it whichever child takes it.
//
// Groups (`group`: a Tooltip.Group shared by the items of one toolbar): the way macOS and Figma
// toolbars do tips. A group has its own `showDelay` and `grace`. Until a tip in the group has
// shown, an item's tip takes the group's showDelay. Once one has, the group is in tip mode: any
// item of it shows its tip at once. When the pointer leaves the group the grace timer runs; the
// pointer coming back to any item before it ends keeps the mode, and only its end puts the
// showDelay back. Another toolbar makes its own group and sets its own two numbers. An item with
// no group keeps the frame's own warm-up.
//
// No tip while a popover is up (a dropdown's list, a picker, the menu): the click that
// opened it would otherwise bring the tip up over it 600 ms later.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    // The words by message ID (#792), `msgArgs` filled in; `text` set directly wins
    property string msg: ""
    property var msgArgs: ({})
    property string text: msg ? words.t(msg, msgArgs) : ""
    // Read by theme.tipOf, so the item this tip describes can name itself to a screen reader
    readonly property bool isTooltip: true
    readonly property bool hovered: hh.hovered
    readonly property Item target: parent
    // Manual mode: the owner tracks the pointer itself and says when it is on the target
    // with `held` and `show()`, as EpisodeCubes does for one tip over a whole grid. `area`
    // is what the pointer has to stay inside for the tip to stand, the target by default.
    property bool manual: false
    property bool held: false
    property Item area: null
    // Where the tip opens from the item: "bottom" (default), "top", "right" or "left". The
    // frame flips it to the opposite side, then clamps it, when it would leave the window.
    property string side: "bottom"
    // The pointer on the target, or on the hit area a Button grows past its drawn edge
    readonly property bool pointerOn: hh.hovered || (!manual && !!target && target.hitHovered === true)
    readonly property bool over: manual ? held : pointerOn
    // What the pointer has to stay inside: the set area, else a Button's grown hit area
    readonly property Item reach: area ? area : (target && target.hitArea ? target.hitArea : null)
    // The frame that draws the tip. Under Main's tokens page `frame` is Main's Loader, not
    // the Frame, so the Frame is its item there.
    readonly property var host: typeof frame === "undefined" || !frame ? null
        : frame.showTip ? frame : (frame.item && frame.item.showTip ? frame.item : null)
    width: 0; height: 0

    // A set of items that share one tip mode: declare one per toolbar and give its items
    // `group: thatGroup`
    component Group: QtObject {
        id: grp
        // How long the pointer rests on an item before the first tip shows, in ms
        property int showDelay: 600
        // How long the group stays in tip mode after the pointer leaves it, in ms
        property int grace: 500
        // Tip mode: a tip has shown and the pointer has not been away for `grace`
        property bool active: false
        // Items under the pointer now
        property int inside: 0
        function entered() { graceTimer.stop(); inside++ }
        function left() {
            inside = Math.max(0, inside - 1)
            if (inside === 0 && active) graceTimer.restart()
        }
        function shown() { active = true }
        readonly property Timer graceTimer: Timer {
            interval: grp.grace
            onTriggered: grp.active = false
        }
    }
    // The group this item's tip belongs to, if any
    property var group: null
    property bool counted: false
    function enterGroup() { if (group && !counted) { counted = true; group.entered() } }
    function leaveGroup() { if (group && counted) { counted = false; group.left() } }
    Component.onDestruction: leaveGroup()

    function popoverUp() {
        if (!host || !host.escapeStack) return false
        var e = host.escapeStack.entries
        for (var i = 0; i < e.length; i++) if (e[i].kind === "popover") return true
        return false
    }
    // The tip for this item, if the pointer is still on it
    function fire() {
        if (!root.over || !root.host || root.text === "" || root.popoverUp()) return
        root.host.showTip(root.target, root.text, root.reach || undefined, false, false, root.side)
        if (root.group) root.group.shown()
    }
    function hide() { if (watch) watch.intent.stop(); if (host) host.hideTip() }
    // The pointer left: let the frame keep the tip through the gap to a neighbour
    function release() { if (watch) watch.intent.stop(); if (host) { if (host.releaseTip) host.releaseTip(root.reach || root.target); else host.hideTip() } }
    // The pointer reached the target (again): the tip comes after the hover intent, or at
    // once while another tip is up or has just gone
    function show() {
        if (root.text === "") return
        // The next tick, not this call: `over` follows the handler's own hover signal and has
        // not caught up with it yet while that signal is still being delivered
        var intent = watching().intent
        if (root.group) intent.interval = root.group.active ? 1 : root.group.showDelay
        else intent.interval = root.host && root.host.tipWarm && root.host.tipWarm() ? 1 : 600
        intent.restart()
    }

    HoverHandler {
        id: hh
        parent: root.target
        enabled: !root.manual
    }
    onPointerOnChanged: {
        if (root.manual) return
        if (!pointerOn) { root.release(); root.leaveGroup(); return }
        root.enterGroup()
        root.show()
    }
    onTextChanged: if (root.over && text === "") hide()
    // Keyboard focus shows the tip too, after the same pause, and losing it takes it away
    readonly property bool focused: target !== null && target.activeFocus
    onFocusedChanged: {
        if (focused && text !== "" && !over) watching().focusIntent.restart()
        else if (!focused) { if (watch) watch.focusIntent.stop(); if (!over) hide() }
    }
    // The waits and the watch on popovers, made once the pointer or the focus first reaches
    // the item: a page holds a hundred tips and shows a few
    property QtObject watch: null
    function watching() {
        if (!watch) watch = watchOf.createObject(root)
        return watch
    }
    Component {
        id: watchOf
        QtObject {
            readonly property Timer focusIntent: Timer {
                interval: 600
                onTriggered: if (root.target.activeFocus && root.host && root.text !== "" && !root.popoverUp()) root.host.showTip(root.target, root.text, root.target, true, true, root.side)
            }
            readonly property Timer intent: Timer {
                interval: 600
                onTriggered: root.fire()
            }
            // A tip already up when a popover opens (a click on the hovered button) goes
            readonly property Connections popovers: Connections {
                target: root.over && root.host ? root.host.escapeStack : null
                function onEntriesChanged() { if (root.popoverUp()) root.hide() }
            }
        }
    }
}
