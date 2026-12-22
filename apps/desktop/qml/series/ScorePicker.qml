// The score picker: 101 values from 0.0 to 10.0, Save, and Clear when a score exists.
// Opens under an anchor in the frame's overlay; Escape or a click outside closes it.
// Up and Down move a tenth, Page Up and Page Down a point, Return saves.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Sheet {
    id: root
    property alias open: root.shown
    property real current: -1
    property real draft: 8.0
    signal saved(real value)
    signal cleared()
    z: 900
    // The shield takes any press outside the panel, which closes the picker, and every
    // press, wheel or hover meant for what is under it
    scrim: false
    centred: false
    focusBack: "prev"

    readonly property var values: { var v = []; for (var i = 0; i <= 100; i++) v.push((i / 10).toFixed(1)); return v }
    function openAt(anchor, currentScore) {
        current = currentScore
        draft = currentScore >= 0 ? currentScore : 8.0
        // Under the anchor, or under the whole raised tile it sits on (the player's rating
        // prompt), so the picker never covers the tile's own foot
        var foot = anchor
        for (var a = anchor.parent; a; a = a.parent) if (a.raised === true) { foot = a; break }
        var px = anchor.mapToItem(root, 0, anchor.height).x
        var py = foot.mapToItem(root, 0, foot.height).y
        panel.x = Math.max(theme.space(2), Math.min(px, root.width - panel.width - theme.space(2)))
        panel.y = Math.max(theme.space(2), Math.min(py + theme.space(1), root.height - panel.height - theme.space(2)))
        root.present()
        list.positionViewAtIndex(Math.round(draft * 10), ListView.Center)
        root.forceActiveFocus()
    }

    // The keyboard, the way the frame menu takes it: Up and Down move the highlight a row
    // (a tenth), Page Up and Page Down a whole point, Home and End to the ends, Return
    // saves. Escape propagates to the frame, which closes the picker.
    function step(d) {
        draft = Math.max(0, Math.min(10, Math.round(draft * 10 + d) / 10))
        list.positionViewAtIndex(Math.round(draft * 10), ListView.Contain)
    }
    function save() { close(); saved(draft) }
    Keys.onUpPressed: step(-1)
    Keys.onDownPressed: step(1)
    Keys.onReturnPressed: save()
    Keys.onEnterPressed: save()
    Keys.onPressed: function(e) {
        if (e.key === Qt.Key_PageUp) step(-10)
        else if (e.key === Qt.Key_PageDown) step(10)
        else if (e.key === Qt.Key_Home) step(-100)
        else if (e.key === Qt.Key_End) step(100)
        else return
        e.accepted = true
    }
    Component.onDestruction: root.close()

    // The glass is one fill step above raised: it floats over a raised surface (the player's
    // controls tile, the rating prompt), and the same fill would merge with it
    panel.objectName: "score-picker-panel"
    panelWidth: theme.space(48); panelHeight: theme.space(60)
    ListView {
        id: list
        anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
        anchors.bottom: buttons.top; anchors.margins: theme.space(2)
        clip: true
        model: root.values
        WheelStep { flick: list }
        delegate: Corner {
            required property string modelData
            required property int index
            objectName: "score-picker-row-" + index
            // A Dropdown row's height and its current-row treatment: the highlight a step up
            // from the panel, the value in the accent
            width: list.width; height: theme.controlHeight
            readonly property bool isDraft: Number(modelData) === Number(root.draft.toFixed(1))
            radius: theme.radiusSm
            color: isDraft ? (m.containsMouse ? theme.accentSoftHover : theme.accentSoft) : m.containsMouse ? theme.floatHover : "transparent"
            Text { anchors.centerIn: parent; text: modelData; color: parent.isDraft ? theme.accentInk : theme.text; font.family: theme.fontUi; font.pointSize: theme.typeNormal; font.weight: theme.roleWeight(parent.isDraft ? "title" : "ui") }
            // The picker owns the keys (Up and Down move the draft), so a row takes no Tab stop
            PressArea { id: m; anchors.fill: parent; takesFocus: false; ring: false; onActivated: root.draft = Number(modelData); Accessible.role: Accessible.RadioButton; Accessible.name: theme.nameNear(parent); Accessible.checkable: true; Accessible.checked: isDraft }
        }
        QC.ScrollBar.vertical: ThinScrollBar {}
    }
    Row {
        id: buttons
        anchors.bottom: parent.bottom; anchors.right: parent.right; anchors.margins: theme.space(2)
        spacing: theme.space(2)
        Button { visible: root.current >= 0; msg: "action-clear"; danger: true; small: true; onClicked: { root.close(); root.cleared() } }
        Button { msg: "action-save"; primary: true; small: true; onClicked: root.save() }
    }
}
