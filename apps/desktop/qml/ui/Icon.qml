// One glyph, tinted. `glyph` is a name: `lucide:snowflake`, or a bare Lucide name. The
// `Icons` singleton finds it (src/icons.rs): the app's own glyphs, then the person's and
// add-ons' folders, then the cache, then a one-time fetch from the provider. A glyph being
// fetched shows nothing for that moment; a name nothing has shows a faint dashed square.
// This is the same public call any add-on makes; the default UI has no other way in.
//
// The SVGs carry a black stroke (QtSvg does not read currentColor; fetched ones are rewritten
// on the way in), and ColorImage recolours every opaque pixel, so `color` is the whole tint.
// ColorImage, not IconImage: IconImage's load runs QIconLoader's icon-theme search over the
// filesystem and runs again on every geometry change, which was most of the prototype's
// start-up and re-layout time (55 percent of a perf profile of the first three seconds).
// `size` is the box, a text-height glyph by default.
import QtQuick
import QtQuick.Controls.impl
import com.marcusrosado.Anibeam

ColorImage {
    id: root
    property string glyph: ""
    property real size: theme.space(5)

    source: Icons.source(glyph, Icons.revision)
    color: theme.text
    sourceSize: Qt.size(size, size)
    width: size
    height: size
    fillMode: Image.PreserveAspectFit
    smooth: true
}
