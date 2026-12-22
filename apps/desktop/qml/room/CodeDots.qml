// The six places of a room code, a dot in each until a letter takes it (#1844). The panel shows
// a room's hidden code with it, and the code being typed to join one, so the two are one thing:
// a letter grows in where its dot shrinks away, and the other way round.
//
// Item's left edge is the first dot's when `pitch` is `tight`; a wider pitch, which letters
// need, moves every place out from there.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    // The letters so far; the places after them hold a dot
    property string text: ""
    property int count: 6
    readonly property real tight: theme.space(4.5)
    property real pitch: tight
    // Every dot gone too: the code stands somewhere else
    property bool away: false
    property bool moves: true
    // Between one dot and the next, and before the first comes back, when they go or come as a row
    property int stagger: 0
    property int wait: 0
    property bool invalid: false
    // The place the next letter goes to, which blinks; below 0 none does
    property int current: -1
    readonly property real dot: theme.space(2)
    implicitWidth: (count - 1) * pitch + dot + (pitch - tight)
    implicitHeight: dot
    Behavior on pitch { enabled: root.moves; Glide { duration: 420 } }

    component Glide: NumberAnimation { easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] }

    Repeater {
        model: root.count
        Item {
            id: cell
            required property int index
            readonly property string letter: root.text.charAt(index)
            // The letter stays to be seen shrinking after it is taken out
            property string last: letter
            onLetterChanged: if (letter !== "") last = letter
            property real gone: root.away || letter !== "" ? 1 : 0
            property real there: letter !== "" ? 1 : 0
            Behavior on gone {
                id: going
                enabled: root.moves
                SequentialAnimation {
                    // Off from the left, back from the right: the way back is the way out turned round
                    PauseAnimation { duration: going.targetValue === 1 ? cell.index * root.stagger : root.wait + (root.count - 1 - cell.index) * root.stagger }
                    Glide { duration: going.targetValue === 1 ? 260 : 420 }
                }
            }
            Behavior on there { id: coming; enabled: root.moves; Glide { duration: coming.targetValue === 1 ? 320 : 160 } }
            x: root.dot / 2 + (root.pitch - root.tight) / 2 + index * root.pitch
            y: root.height / 2
            Rectangle {
                id: point
                readonly property bool next: cell.index === root.current
                x: -width / 2; y: -height / 2
                width: root.dot; height: width; radius: width / 2
                scale: 1 - cell.gone
                visible: scale > 0
                color: root.invalid ? theme.red : next ? theme.text : theme.textDim
                opacity: (1 - cell.gone) * blink
                property real blink: 1
                SequentialAnimation on blink {
                    running: point.next && !theme.reducedMotion
                    loops: Animation.Infinite
                    onStopped: point.blink = 1
                    NumberAnimation { to: 0.25; duration: theme.caretBlink; easing.type: theme.easeInOut }
                    NumberAnimation { to: 1; duration: theme.caretBlink; easing.type: theme.easeInOut }
                }
            }
            Label {
                x: -width / 2; y: -height / 2
                visible: cell.there > 0
                opacity: cell.there
                scale: 0.2 + 0.8 * cell.there
                text: cell.last
                role: "ledger"
                font.pointSize: theme.typeHeading
                font.weight: theme.roleWeight("title")
                color: root.invalid ? theme.red : theme.text
                Accessible.ignored: true
            }
        }
    }
}
