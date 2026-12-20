// A switch written as a chip: its words, a check while on, faint while off. The control
// height, so it lines up with the pills and buttons beside it. A Tab stop: Space, Return
// or Enter flips it as a click does (Chip's own keys), and focus draws the one ring (#325).
import QtQuick
import com.marcusrosado.Anibeam

Chip {
    id: root
    property bool checked: false
    signal toggled(bool on)
    Accessible.role: Accessible.CheckBox
    Accessible.checkable: true
    Accessible.checked: checked
    Accessible.onToggleAction: flip()
    height: theme.controlHeight
    mono: false
    clickable: interactive
    selected: checked
    dimmed: !checked
    icon: checked ? "check" : "plus"
    // Shown but not in play: what it switches has no effect right now
    property bool interactive: true
    opacity: interactive ? 1 : theme.disabledOpacity
    function flip() { if (interactive) root.toggled(!checked) }
    onClicked: flip()
}
