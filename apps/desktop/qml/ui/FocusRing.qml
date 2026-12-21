// The one focus ring (#1798): a 2 px line of theme.focusRing just outside its parent, round at
// the parent's radius plus the gap so the two curves stay concentric. Every clickable thing
// that takes Tab draws this one, so focus looks the same on a button, a chip, a row or a cell
// and never reads as hover. It takes no input.
import QtQuick
import com.marcusrosado.Anibeam

Rectangle {
    // Whether it shows: the parent's own keyboard focus unless the site says otherwise
    property bool shown: parent ? parent.activeFocus : false
    // The radius of what it rings; a parent that has one gives it
    property real targetRadius: parent && parent.radius !== undefined ? parent.radius : 0
    // Its target sits on the series band, which stays dark on a light theme
    property bool onArt: false
    // Pull the ring in to sit on the edge where the space outside is clipped
    property real outset: theme.focusGap + theme.focusWidth
    visible: shown
    anchors.fill: parent
    anchors.margins: -outset
    // A square target still gets a soft corner, so the ring reads as the same ring
    radius: targetRadius > 0 ? targetRadius + outset : theme.radiusSm
    color: "transparent"
    border.width: theme.focusWidth
    border.color: onArt ? theme.focusRingOnArt : theme.focusRing
    z: 100
}
