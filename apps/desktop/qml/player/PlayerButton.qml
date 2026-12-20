// A square glyph button for the player's islands: a bare Button (#1798), nothing but the
// glyph at rest, the fill arriving on hover and deepening on press, at the island's tile
// radius. The tip comes from the frame's own overlay so it is never clipped by the island.
//
// It never takes the keyboard (`takesFocus: false`): a focused button would swallow Space
// and Return before the player's own keys see them. The tip runs off the hover once the
// pointer has rested a full second, every time: over the picture a tip that comes at once is
// in the way. A click cancels it.
//
// `interactive`, not the root's own `enabled`: a disabled button loses its hover too, and
// could never say why it is dim. Only the click is gated.
import QtQuick
import com.marcusrosado.Anibeam

Button {
    id: root
    property string glyph: ""
    property string tip: ""
    property bool active: false
    icon: glyph
    bare: true
    takesFocus: false
    accessibleName: tip
    glyphColor: active ? theme.accent : theme.text
    // Square at Button's own control height, the one size every player glyph button takes
    implicitWidth: implicitHeight
    radius: theme.radiusTile

    // Whether this button's tip is the one on screen, so a text change can follow it and a
    // click can take it down without a hover that has since moved on re-showing it.
    property bool tipShown: false
    function showTip() { tipShown = true; frame.showTip(root, root.tip) }
    function dropTip() { tipIntent.stop(); if (tipShown) frame.hideTip(); tipShown = false }
    onPressedChanged: if (pressed) dropTip()
    Timer { id: tipIntent; interval: 1000; onTriggered: root.showTip() }
    onHoveredChanged: { if (hovered && tip !== "") tipIntent.restart(); else { tipIntent.stop(); if (tipShown) frame.releaseTip(root); tipShown = false } }
    // A tip whose text changes under the pointer (Play becoming Pause) follows it.
    onTipChanged: if (tipShown) { if (tip === "") dropTip(); else showTip() }
    // Hidden with the chrome while the pointer rests on it: no exit would ever arrive.
    onVisibleChanged: if (!visible) dropTip()
    Component.onDestruction: dropTip()
}
