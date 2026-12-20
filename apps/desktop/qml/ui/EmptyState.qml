// A glyph, a title and its buttons, centred in the page.
import QtQuick
import com.marcusrosado.Anibeam

Column {
    property string icon: "info"
    property string title: ""
    default property alias actions: actionRow.data
    anchors.centerIn: parent
    spacing: theme.space(3)
    Icon { glyph: icon; size: theme.space(12); color: theme.textFaint; anchors.horizontalCenter: parent.horizontalCenter }
    Label { text: title; role: "title"; anchors.horizontalCenter: parent.horizontalCenter }
    Row { id: actionRow; spacing: theme.space(2); anchors.horizontalCenter: parent.horizontalCenter }
}
