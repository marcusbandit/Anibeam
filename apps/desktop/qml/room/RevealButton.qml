// Show room code, and the eye it turns into (#1844): one button for both ends of `reveal`. At 0
// it is a pill, the eye and its words. On the way to 1 its left edge draws in until only a
// circle is left at the right, so the eye rides from the pill into the corner, the words go,
// and the slash draws itself across the eye.
//
// It also comes from the join view's button (#1844): `arrive` goes from that one's width, glyph and
// words to its own.
//
// The file that uses it holds its right edge still and owns `reveal` and `arrive`.
import QtQuick
import com.marcusrosado.Anibeam

Button {
    id: root
    property string label: ""
    property real reveal: 0
    readonly property real pad: theme.space(4)
    readonly property real wide: pad * 2 + glyphSize + theme.space(1.5) + caption.implicitWidth
    property real arrive: 1
    property real fromWidth: wide
    property string fromIcon: ""
    property string fromText: ""
    readonly property real own: height + (wide - height) * (1 - reveal)
    width: fromWidth + (own - fromWidth) * arrive
    accessibleName: label

    Row {
        anchors.centerIn: parent
        spacing: theme.space(1.5)
        visible: opacity > 0
        opacity: Math.max(0, Math.min(1, (0.55 - root.arrive) / 0.5))
        Icon { anchors.verticalCenter: parent.verticalCenter; glyph: root.fromIcon; size: root.glyphSize; color: root.ink }
        Label { anchors.verticalCenter: parent.verticalCenter; text: root.fromText; role: "ui"; color: root.ink; Accessible.ignored: true }
    }
    Item {
        anchors.fill: parent
        opacity: Math.max(0, Math.min(1, (root.arrive - 0.45) / 0.5))
        clip: (root.reveal > 0 && root.reveal < 1) || root.arrive < 1
        Item {
            id: glyph
            readonly property color ink: root.ink
            width: root.glyphSize; height: width
            x: root.pad + ((root.height - width) / 2 - root.pad) * root.reveal
            anchors.verticalCenter: parent.verticalCenter
            // How far the open eye has given way to the struck one, whose outline it shares
            readonly property real turn: Math.max(0, Math.min(1, (root.reveal - 0.55) / 0.45))
            Icon { glyph: "eye"; size: root.glyphSize; color: glyph.ink; opacity: 1 - glyph.turn; visible: opacity > 0 }
            Icon { glyph: "eye-off"; size: root.glyphSize; color: glyph.ink; opacity: glyph.turn; visible: opacity > 0 }
            // eye-off's own slash, corner to corner, drawn ahead of the rest of it
            Rectangle {
                readonly property real unit: root.glyphSize / 24
                readonly property real drawn: Math.max(0, Math.min(1, (root.reveal - 0.25) / 0.6))
                visible: drawn > 0 && root.reveal < 1
                x: 2 * unit; y: 2 * unit - height / 2
                width: 20 * Math.SQRT2 * unit * drawn; height: 2 * unit; radius: height / 2
                transformOrigin: Item.Left
                rotation: 45
                color: glyph.ink
                antialiasing: true
            }
        }
        Label {
            id: caption
            x: glyph.x + glyph.width + theme.space(1.5)
            anchors.verticalCenter: parent.verticalCenter
            visible: opacity > 0
            opacity: Math.max(0, 1 - root.reveal / 0.22)
            text: root.label
            role: "ui"
            color: root.ink
        }
    }
}
