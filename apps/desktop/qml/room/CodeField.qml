// A room code to type: six dots, each turning into its letter (CodeDots.qml). Whatever is
// typed or pasted becomes the code, upper case, from the room alphabet only; a pasted room link
// gives its code. The dots draw a one line input that lies over them with its own text and caret
// transparent, so typing, paste and backspace behave as in any field, and a screen reader finds
// a text field.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    // The code as typed so far, never more than `length` characters
    property alias text: input.text
    property int length: 6
    property bool invalid: false
    property string accessibleName: ""
    readonly property bool full: input.text.length === length
    readonly property bool typing: input.activeFocus
    // The first dot sits here in the item, where the hidden code's does in its own tile
    property alias dots: dots
    // All six typed, once per code: more keys on a full field send nothing again
    signal filled(string code)
    // Return or Enter, unless the code already went out as `filled` and was not turned down
    signal submitted(string code)
    // Pasted from the keyboard with no code in what was copied
    signal missed()
    // The full code `filled` last sent
    property string sent: ""

    // The core's room::code::ALPHABET and LEN (crates/room/src/code.rs); change them there and here
    readonly property string alphabet: "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"

    implicitWidth: dots.implicitWidth
    implicitHeight: theme.controlHeight

    function focusInput() { input.forceActiveFocus() }

    // A link's code read the way the relay reads one (code_from_query in crates/room/src/page.rs): no
    // query or fragment, the last path segment that is not empty. Then upper case, and nothing
    // outside the alphabet. A stray "/" typed after a few characters leaves them alone.
    function clean(raw) {
        var parts = String(raw).split(/[?#]/)[0].split("/").filter(function(p) { return p.trim() !== "" })
        var s = parts.length ? parts[parts.length - 1].toUpperCase() : ""
        var out = ""
        for (var i = 0; i < s.length && out.length < root.length; i++)
            if (root.alphabet.indexOf(s[i]) >= 0) out += s[i]
        return out
    }

    // The code in what was copied; "" when there is none, so an unrelated word never goes out as
    // one. A room link anywhere in the text; or the whole text as a code, spaces and dashes left
    // out like the core does; or, in a sentence, a word in capitals that is one
    function codeIn(raw) {
        var text = String(raw).trim(), parts = text.split(/\s+/)
        var code = function(s) { return s.length === root.length && root.clean(s) === s ? s : "" }
        for (var i = 0; i < parts.length; i++) {
            if (parts[i].indexOf("/") < 0) continue
            var path = parts[i].split(/[?#]/)[0].replace(/[^A-Za-z0-9]+$/, "").split("/")
            var found = code(path[path.length - 1].toUpperCase())
            if (found !== "") return found
        }
        var whole = code(text.replace(/[ -]/g, "").toUpperCase())
        if (whole !== "") return whole
        for (var j = 0; j < parts.length; j++) {
            var word = code(parts[j].replace(/^[^A-Za-z0-9]+|[^A-Za-z0-9]+$/g, ""))
            if (word !== "") return word
        }
        return ""
    }
    // What was copied, as if typed; false when it holds no code
    function paste() {
        board.text = ""
        board.paste()
        var c = codeIn(board.text)
        board.text = ""
        if (c === "") return false
        sent = ""
        if (input.text === c) { sent = c; filled(c) } else input.text = c
        return true
    }
    function clear() { input.text = "" }
    // A code the room server would not take: a short shake of the head
    function shake() { if (!theme.reducedMotion) no.restart() }
    TextEdit { id: board; visible: false }

    TextInput {
        id: input
        activeFocusOnTab: true
        objectName: "code-input-text"
        // The size of the field and fully opaque, so the accessibility tree reports it as
        // showing; its text, caret and selection are transparent, since the dots draw them
        anchors.fill: parent
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        color: "transparent"
        selectionColor: "transparent"
        selectedTextColor: "transparent"
        cursorDelegate: Item {}
        Accessible.role: Accessible.EditableText
        Accessible.name: theme.spokenName(root.accessibleName, "", root, "")
        inputMethodHints: Qt.ImhUppercaseOnly | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
        selectByMouse: false
        // Read like the Paste button does: cleaned as typed text, a sentence gives a made-up code
        Keys.onPressed: function(e) {
            if (!e.matches(StandardKey.Paste)) return
            e.accepted = true
            if (!root.paste()) root.missed()
        }
        onTextChanged: {
            var c = root.clean(text)
            if (c !== text) { text = c; cursorPosition = c.length; return }
            if (c.length < root.length) root.sent = ""
            else if (c !== root.sent) { root.sent = c; root.filled(c) }
        }
        onAccepted: if (text !== root.sent || root.invalid) root.submitted(text)
        // The caret always sits at the end: the dots fill left to right
        onCursorPositionChanged: if (cursorPosition !== text.length) cursorPosition = text.length
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.IBeamCursor
        onClicked: input.forceActiveFocus()
    }

    CodeDots {
        id: dots
        anchors.verticalCenter: parent.verticalCenter
        count: root.length
        text: input.text
        pitch: theme.space(8)
        moves: !theme.reducedMotion
        invalid: root.invalid
        current: input.activeFocus ? input.text.length : -1
        transform: Translate { id: aside }
    }
    SequentialAnimation {
        id: no
        NumberAnimation { target: aside; property: "x"; to: -theme.space(1); duration: 60; easing.type: Easing.OutCubic }
        NumberAnimation { target: aside; property: "x"; to: theme.space(1); duration: 90; easing.type: Easing.InOutCubic }
        NumberAnimation { target: aside; property: "x"; to: -theme.space(0.5); duration: 80; easing.type: Easing.InOutCubic }
        NumberAnimation { target: aside; property: "x"; to: 0; duration: 160; easing.type: Easing.OutCubic }
    }
}
