// A hand-drawn button's hit area: a hovering MouseArea with the pointing hand that a screen
// reader can press. A click and the accessible press both emit `activated`, so a site writes
// its action once. It stays a plain MouseArea with no items of its own, so grid and list
// delegates can use it, and a site sets cursorShape, hoverEnabled or Accessible.role itself
// where it differs.
import QtQuick

MouseArea {
    signal activated()
    hoverEnabled: true
    cursorShape: Qt.PointingHandCursor
    Accessible.role: Accessible.Button
    Accessible.onPressAction: activated()
    onClicked: activated()
}
