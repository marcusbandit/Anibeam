// The room code beside its QR code (#1844). While it is hidden nothing of it is on screen; when
// `shown` turns on, each letter comes in where it stands, from nothing, one after the other.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property string text: ""
    property bool shown: false
    // Off, and the letters are simply there or gone
    property bool moves: true
    implicitWidth: letters.implicitWidth
    implicitHeight: letters.implicitHeight
    Accessible.role: Accessible.StaticText
    Accessible.name: shown ? words.t("room-panel-code-label") + " " + text : ""
    Accessible.ignored: !shown

    Row {
        id: letters
        spacing: theme.space(1)
        Repeater {
            model: root.text.length
            Item {
                id: cell
                required property int index
                property real there: root.shown ? 1 : 0
                Behavior on there {
                    id: coming
                    enabled: root.moves
                    SequentialAnimation {
                        // In once the dots are off, out at once
                        PauseAnimation { duration: coming.targetValue === 1 ? 130 + cell.index * 40 : cell.index * 8 }
                        NumberAnimation { duration: coming.targetValue === 1 ? 380 : 120; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] }
                    }
                }
                width: letter.implicitWidth; height: letter.implicitHeight
                Label {
                    id: letter
                    // Gone, not only clear, while hidden: a screen reader finds no code to read
                    visible: cell.there > 0
                    opacity: cell.there
                    scale: 0.2 + 0.8 * cell.there
                    text: root.text.charAt(cell.index)
                    role: "ledger"
                    font.pointSize: theme.typeHeading
                    font.weight: theme.roleWeight("title")
                    Accessible.ignored: true
                }
            }
        }
    }
}
