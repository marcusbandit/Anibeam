// One Lucide glyph, tinted. The SVGs under assets/icons carry a black stroke (QtSvg does not
// read currentColor), and ColorImage recolours every opaque pixel, so `color` is the whole
// tint. ColorImage, not IconImage: IconImage's load runs QIconLoader's icon-theme search
// over the filesystem and runs again on every geometry change, which was most of the
// prototype's start-up and re-layout time (55 percent of a perf profile of the first three
// seconds). `glyph` is the Lucide name; `size` is the box, a text-height glyph by default.
//
// The path is relative to this file, so it finds assets/icons beside qml/ wherever the QML
// came from: the compiled resources, or the checkout when a dev build loads QML from disk,
// where a new SVG shows once a QML file is saved and the page reloads, with no rebuild.
// Adding an SVG alone starts no reload, and an edited one can keep its cached image.
import QtQuick
import QtQuick.Controls.impl
import com.marcusrosado.Anibeam

ColorImage {
    id: root
    property string glyph: ""
    property real size: theme.space(5)

    source: glyph !== "" ? Qt.resolvedUrl("../../assets/icons/" + glyph + ".svg") : ""
    color: theme.text
    sourceSize: Qt.size(size, size)
    width: size
    height: size
    fillMode: Image.PreserveAspectFit
    smooth: true
}
