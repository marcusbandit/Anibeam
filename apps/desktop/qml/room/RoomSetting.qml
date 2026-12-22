// One setting in the room panel (#1844): its name on the left and its control, the one child,
// on the right. When the two do not fit side by side, as in a longer language, the control
// takes the line under the name.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property string msg: ""
    default property alias control: slot.data
    readonly property bool split: name.implicitWidth + theme.space(4) + slot.width > width
    implicitHeight: split ? name.implicitHeight + theme.space(2) + slot.height + theme.space(2) : Math.max(theme.space(10), slot.height)
    height: implicitHeight
    Label {
        id: name
        y: root.split ? theme.space(1) : Math.round((root.height - height) / 2)
        width: Math.min(implicitWidth, root.width)
        msg: root.msg
        role: "ui"
        elide: Text.ElideRight
    }
    Item {
        id: slot
        width: childrenRect.width; height: childrenRect.height
        x: root.split ? 0 : root.width - width
        y: root.split ? name.y + name.implicitHeight + theme.space(1) : Math.round((root.height - height) / 2)
    }
}
