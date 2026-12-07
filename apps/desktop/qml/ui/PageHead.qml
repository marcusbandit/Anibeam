// A page's own head: whatever leads (Downloads' back), the title in the page cut, its one
// line beside it on the baseline, and the controls handed to it at the right, which the
// line elides against. LibraryHeader is the Library views' richer take on the same.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property string text: ""
    property string summary: ""
    property string summaryName: ""
    property alias leading: leadingRow.data
    default property alias trailing: trailingRow.data
    property alias trailingSpacing: trailingRow.spacing
    width: parent ? parent.width : 0
    height: theme.space(20)
    Row { id: leadingRow; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter }
    Label {
        id: titleLabel
        anchors.left: leadingRow.right
        anchors.leftMargin: leadingRow.width > 0 ? theme.space(4) : 0
        anchors.verticalCenter: parent.verticalCenter
        text: root.text
        role: "display"
        font.pointSize: theme.typePage
    }
    Label {
        objectName: root.summaryName
        visible: root.summary !== ""
        anchors.left: titleLabel.right
        anchors.leftMargin: theme.space(3)
        anchors.right: trailingRow.left
        anchors.rightMargin: theme.space(4)
        anchors.baseline: titleLabel.baseline
        text: root.summary
        role: "ui"
        color: theme.textDim
        elide: Text.ElideRight
    }
    Row { id: trailingRow; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: theme.space(2) }
}
