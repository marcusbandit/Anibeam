// One named setting over its control: the icon, the name and an undo beside it, the value at
// the right, the control under them across the whole cell. `changed` brings the undo in.
// Settings search finds it by its name, as it does a SettingRow.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: cell
    property string label: ""
    property string icon: ""
    // A bigger, brighter glyph, for two cells told apart by it alone
    property bool loud: false
    property string tip: ""
    property string value: ""
    property bool changed: false
    signal undo()
    default property alias control: slot.data
    // The control's first Tab stop, or a text field, which is none
    function focusControl() {
        var next = back.nextItemInFocusChain(true)
        for (var up = next; up; up = up.parent) if (up === slot) { next.forceActiveFocus(Qt.TabFocusReason); return }
        var left = [slot]
        while (left.length) {
            var it = left.shift()
            if (it.visible && it.focusInput !== undefined) { it.focusInput(); return }
            for (var i = 0; i < it.children.length; i++) left.push(it.children[i])
        }
    }
    readonly property bool settingTarget: true
    property real flash: 0
    function pulse() { flashAnim.restart() }
    SequentialAnimation {
        id: flashAnim
        NumberAnimation { target: cell; property: "flash"; to: 1; duration: theme.motionFast }
        PauseAnimation { duration: theme.motionHold }
        NumberAnimation { target: cell; property: "flash"; to: 0; duration: theme.reducedMotion ? 0 : theme.motionSlow }
    }
    // Standing in a SettingGrid: the room its half rows keep around their own content
    property real inset: 0
    width: parent && parent.cellWidth !== undefined ? parent.cellWidth : theme.space(60)
    implicitHeight: head.y * 2 + head.height + theme.space(2) + slot.height
    Rectangle {
        visible: cell.flash > 0
        anchors.fill: parent
        anchors.margins: cell.inset > 0 ? 0 : -theme.space(2.5)
        radius: theme.radiusMd
        color: theme.accentSoft
        opacity: cell.flash
    }
    Item {
        id: head
        x: cell.inset; y: cell.inset > 0 ? theme.space(3) : 0
        width: parent.width - x * 2
        height: Math.max(theme.textSpace(6), name.height)
        Icon { id: mark; visible: cell.icon !== ""; anchors.verticalCenter: parent.verticalCenter; glyph: cell.icon || "type"; size: theme.space(cell.loud ? 6 : 4.5); color: cell.loud ? theme.text : theme.textDim }
        Label { id: name; x: cell.icon !== "" ? mark.width + theme.space(cell.loud ? 2.5 : 2) : 0; anchors.verticalCenter: parent.verticalCenter; text: cell.label; role: "ui"; width: parent.width - x - worth.width - theme.space(12); wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; Tooltip { text: cell.tip !== "" ? cell.tip : name.truncated ? cell.label : "" } }
        Button {
            id: back
            x: name.x + name.contentWidth + theme.space(1)
            anchors.verticalCenter: parent.verticalCenter
            small: true; round: true; bare: true; icon: "rotate-ccw"
            accessibleName: words.t("settings-subtitles-reset") + ", " + cell.label
            opacity: cell.changed ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
            // It goes once the value is back, so the keyboard moves on to the control first
            onClicked: { cell.focusControl(); cell.undo() }
            Tooltip { msg: "settings-subtitles-reset" }
        }
        Label { id: worth; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: cell.value; role: "ledger"; color: theme.textDim }
    }
    Item { id: slot; x: head.x; y: head.y + head.height + theme.space(2); width: head.width; height: childrenRect.height }
}
