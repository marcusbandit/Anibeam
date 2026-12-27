// A poster, banner or photo in a rounded pane: the image decoded at `sourceSize` and drawn
// as the pane's own fill once it is ready, the plain pane until then, with `glyph` in its
// middle when one is given. The Image is the Corner's fillItem and never shown itself, so
// a missing or failed image leaves the pane and the glyph, never an empty hole.
import QtQuick
import com.marcusrosado.Anibeam

Corner {
    id: root
    property alias source: art.from
    property alias sourceSize: art.box
    property alias fillMode: art.fillMode
    property alias cache: art.cache
    property alias status: art.status
    readonly property bool ready: art.status === Image.Ready
    // The image itself, for a caller that reads its implicit size or samples it elsewhere
    readonly property alias image: art
    // Shown until the image is ready; empty shows none
    property string glyph: ""
    property real glyphSize: theme.space(5)
    property color glyphColor: theme.textFaint

    color: theme.tileSunken
    fillItem: ready ? art : null

    Picture {
        id: art
        visible: false
        width: root.width
        height: root.height
    }
    Icon {
        visible: root.glyph !== "" && !root.ready
        anchors.centerIn: parent
        glyph: root.glyph
        size: root.glyphSize
        color: root.glyphColor
    }
}
