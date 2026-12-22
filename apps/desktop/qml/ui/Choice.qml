// One setting as a row of pictures, a picture and a name to an option, all in one tray so they
// read as one choice, with a frame on the picked one. One Tab stop, and Left and Right pick,
// the way Seg does. `picture` draws an option at the width it is
// given and reads two things off its loader: `option`, its id, and `hovered`.
// `Choice.Screen`, `Choice.Poster` and `Choice.Line` are the small screen, the poster and the
// line of text those pictures are drawn with.
import QtQuick
import com.marcusrosado.Anibeam

Column {
    id: choice
    property string label: ""   // the heading over it; "" when the group's own title is it
    property string spoken: label
    property string prefix: ""   // names the tiles for --drive
    property var options: []   // [{ id, msg, args }], or `text` for a name nobody translates
    property string current: ""
    property Component picture: null
    signal picked(string id)
    // What the settings search looks for and lights (SettingsTab.findTarget)
    readonly property bool settingTarget: label !== ""
    property real flash: 0
    function pulse() { flashAnim.restart() }
    SequentialAnimation {
        id: flashAnim
        NumberAnimation { target: choice; property: "flash"; to: 1; duration: theme.motionFast }
        PauseAnimation { duration: theme.motionHold }
        NumberAnimation { target: choice; property: "flash"; to: 0; duration: theme.reducedMotion ? 0 : theme.motionSlow }
    }
    function pick(i) { if (i >= 0 && i < options.length) picked(options[i].id) }
    spacing: theme.space(2.5)
    Label {
        visible: choice.label !== ""
        width: parent.width
        role: "title"
        font.pointSize: theme.typeNormal
        text: choice.label
        color: Qt.tint(theme.text, Qt.alpha(theme.accentInk, choice.flash))
        elide: Text.ElideRight
    }
    // The room between the tray's edge and its options, and the width of a tray of `n` options
    // `cell` wide each, for a page that lines up two trays on the same cells
    readonly property real pad: theme.space(1.5)
    function trayWidth(cell, n) { return cell * n + pad * 2 }
    Corner {
        id: tray
        width: parent.width
        height: tiles.height
        radius: theme.radiusTile
        color: theme.tile
        // The frame glides to the option that is picked. It is kept as a place in the row, not
        // in pixels, so a window being resized never leaves it behind.
        readonly property int at: tiles.at
        property real place: -1
        onAtChanged: if (place < 0) place = at
        Component.onCompleted: place = at
        FrameAnimation {
            running: tray.at >= 0 && tray.place !== tray.at
            onTriggered: {
                var to = theme.follow(tray.place, tray.at, frameTime)
                tray.place = Math.abs(to - tray.at) < 0.002 ? tray.at : to
            }
        }
        Corner {
            visible: tray.at >= 0
            x: choice.pad + tray.place * tiles.cell
            y: choice.pad
            width: tiles.cell
            height: tray.height - choice.pad * 2
            radius: theme.radiusInner(choice.pad)
            color: theme.tileHover
            borderColor: theme.accent
            borderWidth: theme.space(0.5)
            FocusRing { shown: tiles.activeFocus }
        }
    }
    Row {
        id: tiles
        parent: tray
        readonly property int at: choice.options.findIndex(function(o) { return o.id === choice.current })
        readonly property real cell: (width - choice.pad * 2) / Math.max(1, choice.options.length)
        width: parent.width
        padding: choice.pad
        activeFocusOnTab: true
        Accessible.role: Accessible.Grouping
        Accessible.name: choice.spoken
        Keys.onLeftPressed: choice.pick(at - 1)
        Keys.onRightPressed: choice.pick(at + 1)
        Repeater {
            model: choice.options
            Corner {
                id: tile
                required property int index
                required property var modelData
                readonly property bool on: index === tiles.at
                objectName: choice.prefix + "-" + modelData.id   // a --drive target
                width: tiles.cell
                height: shown.y * 2 + shown.height + tileName.height + theme.space(1.5)
                radius: theme.radiusInner(choice.pad)
                color: area.containsMouse && !on ? theme.tileHover : "transparent"
                Loader {
                    id: shown
                    readonly property string option: tile.modelData.id
                    readonly property bool hovered: area.containsMouse
                    x: theme.space(2.5); y: x
                    width: parent.width - x * 2
                    sourceComponent: choice.picture
                }
                Label {
                    id: tileName
                    anchors.top: shown.bottom
                    anchors.topMargin: theme.space(1.5)
                    x: theme.space(1.5)
                    width: parent.width - x * 2
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    text: tile.modelData.text || words.t(tile.modelData.msg, tile.modelData.args || ({}))
                    color: tile.on || area.containsMouse ? theme.text : theme.textDim
                }
                PressArea {
                    id: area
                    anchors.fill: parent
                    takesFocus: false
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: tileName.text
                    Accessible.checkable: true
                    Accessible.checked: tile.on
                    // The row takes the keyboard first: a field being edited saves itself then
                    onActivated: { var i = tile.index; tiles.forceActiveFocus(); choice.pick(i) }
                }
            }
        }
    }

    // The small screen a size or motion picture is drawn on, in the app's own colours and cut
    // off at its edge the way a window cuts off a page. `u` is a fortieth of its width.
    component Screen: Corner {
        id: screen
        readonly property real u: width / 40
        default property alias drawn: glass.data
        implicitHeight: Math.round(u * 25)
        radius: theme.radiusMd
        color: theme.bg
        borderColor: theme.line
        borderWidth: 1
        Item { id: glass; anchors.fill: parent; anchors.margins: 1; clip: true }
    }
    // A poster in one of those pictures, and a line of text
    component Poster: Rectangle { property real u: 1; radius: u; color: Qt.tint(theme.bg, Qt.alpha(theme.text, 0.24)) }
    component Line: Rectangle { property real u: 1; height: u * 1.4; radius: height / 2; color: theme.textDim }
}
