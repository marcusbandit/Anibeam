// A section heading: the name in the display cut, its count and one fact beside it on the
// baseline, and an action at the right, all sitting `inset` above the foot. A count shows
// from 0 up, so -1 leaves it out. A fact too long for the row either drops whole
// (`wholeFact`, On hold's split row) or elides (`elideFact`) rather than running into the
// action; otherwise it runs at its own width.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property string text: ""
    property string fact: ""
    property int count: -1
    property color textColor: theme.text
    property color factColor: theme.textDim
    property bool wholeFact: false
    property bool elideFact: false
    property real inset: theme.space(2)
    property real actionInset: inset
    property alias action: actionSlot.data
    readonly property bool hasAction: actionSlot.visibleChildren.length > 0
    width: parent ? parent.width : 0
    height: theme.space(12)
    Row {
        id: row
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.inset
        spacing: theme.space(3)
        Label { id: headingText; text: root.text; role: "display"; font.pointSize: theme.typeHeading; font.variableAxes: ({ "wdth": 70, "wght": 420 }); color: root.textColor }
        Label { visible: root.count >= 0; anchors.baseline: headingText.baseline; text: String(root.count); role: "ledger"; color: theme.textFaint }
        Label {
            anchors.baseline: headingText.baseline
            text: root.fact
            role: "ui"
            color: root.factColor
            visible: !root.wholeFact || implicitWidth <= root.width - headingText.implicitWidth - row.spacing - (root.hasAction ? actionSlot.width + theme.space(3) : 0)
            width: root.elideFact ? Math.max(0, Math.min(implicitWidth, root.width - (root.hasAction ? actionSlot.width : 0) - headingText.width - theme.space(24))) : implicitWidth
            elide: root.elideFact ? Text.ElideRight : Text.ElideNone
        }
    }
    Item { id: actionSlot; anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.bottomMargin: root.actionInset; width: childrenRect.width; height: childrenRect.height }
}
