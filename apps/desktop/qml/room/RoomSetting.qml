// One setting in the room panel (#1844): its name on the left and its control, the one child,
// on the right. When the two do not fit side by side, as in a longer language, the control
// takes the line under the name. `about`, when set, is what an info mark after the name says on
// hover.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property string msg: ""
    property string about: ""
    default property alias control: slot.data
    readonly property bool split: name.implicitWidth + (mark.visible ? mark.width : 0) + theme.space(4) + slot.width > width
    implicitHeight: split ? name.implicitHeight + theme.space(2) + slot.height + theme.space(2) : Math.max(theme.space(10), slot.height)
    height: implicitHeight
    Label {
        id: name
        y: root.split ? theme.space(1) : Math.round((root.height - height) / 2)
        width: Math.min(implicitWidth, root.width - (mark.visible ? mark.width : 0))
        msg: root.msg
        role: "ui"
        elide: Text.ElideRight
    }
    Item {
        id: mark
        objectName: root.objectName !== "" ? root.objectName + "-about" : ""
        visible: root.about !== ""
        anchors.left: name.right; anchors.leftMargin: theme.space(0.5)
        anchors.verticalCenter: name.verticalCenter
        width: theme.space(7); height: width
        Accessible.role: Accessible.StaticText
        Accessible.name: root.about
        Icon { anchors.centerIn: parent; glyph: "info"; size: theme.space(4); color: tip.hovered ? theme.text : theme.textDim }
        // There to be read, so it opens almost at once
        Tooltip.Group { id: soon; showDelay: 120 }
        Tooltip { id: tip; group: soon; text: root.about }
    }
    Item {
        id: slot
        width: childrenRect.width; height: childrenRect.height
        x: root.split ? 0 : root.width - width
        y: root.split ? name.y + name.implicitHeight + theme.space(1) : Math.round((root.height - height) / 2)
    }
}
