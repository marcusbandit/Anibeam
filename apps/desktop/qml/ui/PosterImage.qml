// A poster, banner or photo in a rounded pane: the image decoded at `sourceSize` and drawn
// as the pane's own fill once it is ready, the plain pane until then, with `glyph` in its
// middle when one is given. The Image is the Corner's fillItem and never shown itself, so
// a missing or failed image leaves the pane and the glyph, never an empty hole.
import QtQuick
import com.marcusrosado.Anibeam

Corner {
    id: root
    property alias source: art.source
    property alias sourceSize: art.sourceSize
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

    Image {
        id: art
        visible: false
        width: root.width
        height: root.height
        sourceSize: theme.posterDecodeSize
        fillMode: Image.PreserveAspectCrop
        smooth: true
        asynchronous: true
        cache: true
    }
    Icon {
        visible: root.glyph !== "" && !root.ready
        anchors.centerIn: parent
        glyph: root.glyph
        size: root.glyphSize
        color: root.glyphColor
    }
}
