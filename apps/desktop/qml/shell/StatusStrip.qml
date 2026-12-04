// The status strip, docked in the bottom left corner against the rail and only as wide as what
// it says: the latest activity line with its time, a progress line along its top while a job
// runs, and the unseen error count. The pointer over it brings up an arrow at its left; a click
// opens the activity panel, which grows out of it and has it as its foot (`open`, `openWidth`),
// and a click there closes it.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property string stage: "scan"
    property string message: ""
    property string time: ""
    property bool running: false
    property real fraction: 0
    property int unseenErrors: 0
    property bool open: false
    property real openWidth: 0
    property real maxWidth: 0
    readonly property alias hovered: mouse.containsMouse
    readonly property bool up: hovered || open
    signal clicked()

    width: open ? openWidth : Math.min(maxWidth, line.width + theme.space(8))

    // The rail's surface, on into the rail at the left and the window's edge below
    Item {
        anchors.fill: parent
        anchors.leftMargin: -1
        clip: true
        visible: root.up
        Rectangle { anchors.fill: parent; anchors.leftMargin: -2; anchors.bottomMargin: -2; topRightRadius: root.open ? 0 : theme.radiusTile; color: theme.bg }
        Rectangle { anchors.fill: parent; anchors.leftMargin: -2; anchors.bottomMargin: -2; anchors.topMargin: root.open ? -2 : 0
            topRightRadius: root.open ? 0 : theme.radiusTile; color: theme.tile; border.width: 1; border.color: theme.line }
    }
    Rectangle {
        visible: root.running
        anchors.top: parent.top
        width: (parent.width - theme.radiusTile) * Math.max(0, Math.min(1, root.fraction))
        height: 2
        color: theme.accent
    }
    Row {
        id: line
        x: theme.space(4)
        anchors.verticalCenter: parent.verticalCenter
        Item {
            id: arrow
            objectName: "activity-arrow"
            anchors.verticalCenter: parent.verticalCenter
            width: root.up ? theme.space(7) : 0
            height: theme.space(5)
            clip: true
            Behavior on width { enabled: !theme.reducedMotion; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
            Icon { anchors.verticalCenter: parent.verticalCenter; glyph: root.open ? "chevron-down" : "chevron-up" }
        }
        Chip {
            id: stageChip
            visible: root.stage !== ""
            anchors.verticalCenter: parent.verticalCenter
            text: root.stage
            small: true
            color: theme.raised
            textColor: theme.textDim
        }
        Item { visible: stageChip.visible; width: theme.space(2); height: 1 }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(0, Math.min(implicitWidth, (root.open ? root.openWidth : root.maxWidth) - theme.space(17) - stageChip.width * (stageChip.visible ? 1 : 0) - stamp.width - (errors.visible ? errors.width + theme.space(3) : 0)))
            text: root.message
            role: "ui"
            elide: Text.ElideRight
        }
        Item { visible: stamp.text !== ""; width: theme.space(2); height: 1 }
        Label {
            id: stamp
            anchors.verticalCenter: parent.verticalCenter
            text: root.time
            color: theme.textFaint
            role: "ledger"
        }
        Item { visible: errors.visible; width: theme.space(3); height: 1 }
        Chip {
            id: errors
            anchors.verticalCenter: parent.verticalCenter
            visible: root.unseenErrors > 0
            msg: "status-strip-errors"
            msgArgs: ({ count: root.unseenErrors })
            icon: "circle-alert"
            small: true
            color: theme.redSoft
            textColor: theme.red
        }
    }
    MouseArea {
        id: mouse
        objectName: "activity-strip"
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
        Accessible.role: Accessible.Button
        Accessible.onPressAction: root.clicked()
        Accessible.name: theme.nameNear(parent)
    }
}
