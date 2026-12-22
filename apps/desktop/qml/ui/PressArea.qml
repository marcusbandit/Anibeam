// A hand-drawn button's hit area: a hovering MouseArea with the pointing hand that a screen
// reader can press. A click, the accessible press and Space, Return or Enter all emit
// `activated`, so a site writes its action once. A site sets cursorShape, hoverEnabled or
// Accessible.role itself where it differs.
//
// The click floor and the focus ring live here (#1798), so every hand-drawn button gets them:
// - It is a Tab stop (`takesFocus`, on by default) and draws the one 2 px ring around what it
//   fills, at that item's radius (`ringRadius`). A site whose focus is shown another way (a
//   grid tile with its own ring, a row inside a list that owns the keys) turns it off.
// - Whatever it fills, it reaches at least theme.hitMin each way: a 24 px glyph takes the
//   pointer over 32. A site that sets its own anchors.margins keeps them.
import QtQuick
import com.marcusrosado.Anibeam

MouseArea {
    id: area
    signal activated()
    property bool takesFocus: true
    property bool ring: true
    // What it fills: its anchors.fill, else its parent
    readonly property Item filled: anchors.fill ? anchors.fill : parent
    property real ringRadius: filled && filled.radius !== undefined ? filled.radius : 0
    hoverEnabled: true
    cursorShape: Qt.PointingHandCursor
    activeFocusOnTab: takesFocus && enabled && visible
    Accessible.role: Accessible.Button
    Accessible.focusable: activeFocusOnTab
    Accessible.onPressAction: activated()
    anchors.margins: filled ? -theme.hitPad(Math.min(filled.width, filled.height)) : 0
    onClicked: activated()
    Keys.onSpacePressed: function(e) { if (e.isAutoRepeat) return; area.activated() }
    Keys.onReturnPressed: area.activated()
    Keys.onEnterPressed: area.activated()

    FocusRing {
        // Around what it fills, not around the grown hit area
        anchors.margins: -outset - (area.anchors.fill ? area.anchors.leftMargin : 0)
        shown: area.ring && area.activeFocus
        targetRadius: area.ringRadius
    }
}
