// A one line text field: a pane of glass with its edge, placeholder in faint text, the
// edge in the accent on focus. `mono` sets the ledger cut, tabular figures for numbers and codes.
// `code` sets a fixed width face, the system's own, for data read letter by letter: a hex colour.
import QtQuick
import com.marcusrosado.Anibeam

Corner {
    id: root
    property alias text: input.text
    property string placeholder: ""
    property bool mono: false
    property bool code: false
    // A password: the characters are hidden as typed
    property bool secret: false
    // A value the owner could not take: the edge goes red until it can
    property bool invalid: false
    // Something was typed since the last `edited`. Leaving a field nobody typed in says nothing,
    // so Tab may pass through it; Return says it either way, to try the same text again.
    property bool typed: false
    signal edited(string text)

    implicitWidth: theme.space(40)
    implicitHeight: theme.controlHeight
    radius: height / 2
    smoothing: theme.cornerSmoothing
    color: input.activeFocus ? theme.raised : theme.tile
    // Focus is the accent edge
    borderColor: invalid ? theme.red : input.activeFocus ? theme.focusRing : hover.containsMouse ? theme.lineStrong : theme.line
    borderWidth: 1

    function focusInput() { input.forceActiveFocus() }

    MouseArea {
        id: hover
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.IBeamCursor
        onClicked: input.forceActiveFocus()
    }
    property string accessibleName: ""
    TextInput {
        id: input
        activeFocusOnTab: true
        Accessible.role: Accessible.EditableText
        Accessible.name: theme.spokenName(root.accessibleName, "", root, "") || root.placeholder
        anchors.fill: parent
        anchors.leftMargin: theme.space(3)
        anchors.rightMargin: theme.space(3)
        verticalAlignment: TextInput.AlignVCenter
        echoMode: root.secret ? TextInput.Password : TextInput.Normal
        color: theme.text
        font.family: !root.code ? theme.fontFamily : Qt.platform.os === "osx" ? "Menlo" : Qt.platform.os === "windows" ? "Consolas" : "monospace" // i18n: none
        font.pointSize: root.mono ? theme.typeSmall : theme.typeNormal
        font.weight: theme.roleWeight(root.mono ? "ledger" : "ui")
        font.variableAxes: theme.roleAxes(root.mono ? "ledger" : "ui")
        font.features: theme.roleFeatures(root.mono ? "ledger" : "ui")
        selectionColor: theme.accentSoft
        selectedTextColor: theme.text
        clip: true
        property bool entered: false
        onTextEdited: root.typed = true
        onAccepted: entered = true
        onEditingFinished: {
            if (!root.typed && !entered) return
            entered = false
            root.edited(text)
            root.typed = false
        }
        // Not being edited, a value longer than the field shows its start, not its end: an
        // address reads "http://local..." rather than "...ost:8080". The caret stays put.
        autoScroll: activeFocus
        Text {
            anchors.fill: parent
            verticalAlignment: Text.AlignVCenter
            visible: !input.text
            textFormat: Text.PlainText
            text: root.placeholder
            color: theme.textFaint
            font: input.font
        }
    }
}
