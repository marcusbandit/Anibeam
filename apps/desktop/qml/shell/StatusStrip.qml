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
    // It has something to say with no pointer on it
    property bool speaking: false
    property bool open: false
    // The panel is on screen, opening or on its way back down
    property bool joined: false
    property real openWidth: 0
    property real maxWidth: 0
    readonly property alias hovered: mouse.containsMouse
    readonly property bool up: hovered || open || joined
    signal clicked()

    // The arrow, the surface behind it and the words all follow this one number, so they come
    // and go together
    property real rise: up ? 1 : 0
    Behavior on rise { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
    property real said: speaking ? 1 : 0
    Behavior on said { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
    // Wide at once under the rising panel, and drawn back in once that is gone
    property real spread: 0
    onJoinedChanged: {
        fold.stop()
        if (joined || theme.reducedMotion) spread = joined ? 1 : 0
        else fold.start()
    }
    NumberAnimation { id: fold; target: root; property: "spread"; to: 0; duration: theme.motionFast; easing.type: theme.easeOut }
    readonly property real ownWidth: Math.min(maxWidth, line.width + theme.space(8))

    width: joined ? openWidth : ownWidth

    // The rail's surface, on into the rail at the left and the window's edge below
    Item {
        x: -1
        width: root.ownWidth + (root.openWidth - root.ownWidth) * root.spread + 1
        height: parent.height
        clip: true
        opacity: root.rise
        visible: opacity > 0
        Rectangle { anchors.fill: parent; anchors.leftMargin: -2; anchors.bottomMargin: -2; topRightRadius: root.joined ? 0 : theme.radiusTile; color: theme.bg }
        Rectangle { anchors.fill: parent; anchors.leftMargin: -2; anchors.bottomMargin: -2; anchors.topMargin: root.joined ? -2 : 0
            topRightRadius: root.joined ? 0 : theme.radiusTile; color: theme.tile; border.width: 1; border.color: theme.line }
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
        opacity: Math.max(root.rise, root.said)
        x: theme.space(4)
        anchors.verticalCenter: parent.verticalCenter
        Item {
            id: arrow
            objectName: "activity-arrow"
            anchors.verticalCenter: parent.verticalCenter
            width: theme.space(7) * root.rise
            height: theme.space(5)
            clip: true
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
            id: messageLabel
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(0, Math.min(implicitWidth, (root.joined ? root.openWidth : root.maxWidth) - theme.space(17) - stageChip.width * (stageChip.visible ? 1 : 0) - stamp.width - (errors.visible ? errors.width + theme.space(3) : 0)))
            text: root.message
            role: "ui"
            elide: Text.ElideRight
        }
        Item { visible: stamp.text !== ""; width: theme.space(2); height: 1 }
        Label {
            id: stamp
            anchors.verticalCenter: parent.verticalCenter
            text: root.time
            color: theme.textDim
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
    // The whole foot band clicks, not only the words: the area runs on right of the strip to
    // the band's end (maxWidth), as the frame promises a click on the empty band opens the drawer
    PressArea {
        id: mouse
        objectName: "activity-strip"
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.margins: 0
        width: Math.max(root.width, root.maxWidth)
        // The ring goes round the strip itself, not round the band
        ring: false
        onActivated: root.clicked()
        Accessible.name: theme.nameNear(parent)
        // The whole line when the strip cuts it. On the press area, which lies over the
        // label and so takes its hover
        Tooltip { side: "top"; text: messageLabel.truncated ? root.message : "" }
    }
    // Drawn just inside the edge: the window's foot and the rail sit right against the strip
    FocusRing { shown: mouse.activeFocus; outset: 0 }
}
