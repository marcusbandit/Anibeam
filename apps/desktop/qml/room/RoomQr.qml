// The room's QR code (#1844), in two looks a click moves between. The soft one, shown first,
// is drawn from the same modules in the pane's own colours: a dot for each, the three corner
// squares as rounded rings. The plain one is black on a white card, for a camera that will
// not read light on dark.
//
// The modules come out of the SVG Shell.qrCode makes, which holds one rect per dark run after
// a quiet zone of four, so the two looks can never say different things.
import QtQuick
import QtQuick.Shapes
import com.marcusrosado.Anibeam

Item {
    id: root
    property string link: ""
    property bool takesFocus: true
    property bool plain: false
    readonly property string source: link !== "" ? Shell.qrCode(compact(link)) : ""
    readonly property var drawn: draw(source)

    // The scheme and host in capitals, which mean the same to a browser. A QR code packs capitals
    // and digits into 5.5 bits each and anything with a small letter into 8, so the room's link
    // takes 25 modules a side instead of 29. A relay's own path keeps its case.
    function compact(url) {
        return url.replace(/^[a-z]+:\/\/[^\/@]+(?=\/|$)/i, function(m) { return m.toUpperCase() })
    }
    function rounded(x, y, w, r) {
        var s = w - 2 * r, a = "a" + r + " " + r + " 0 0 1 "
        return "M" + (x + r) + " " + y + "h" + s + a + r + " " + r + "v" + s + a + (-r) + " " + r
            + "h" + (-s) + a + (-r) + " " + (-r) + "v" + (-s) + a + r + " " + (-r) + "z"
    }
    // { count, dots, rings }: how many modules each way, and the two paths in modules
    function draw(url) {
        var none = { count: 1, dots: "", rings: "" }
        var at = url.indexOf("base64,")
        if (at < 0) return none
        var svg = String(Qt.atob(Array.from(url.slice(at + 7), function(c) { return c.charCodeAt(0) })))
        var box = /viewBox="0 0 (\d+)/.exec(svg)
        var rect = /M(\d+) (\d+)h(\d+)v(\d+)/g, runs = [], m
        while ((m = rect.exec(svg)) !== null) runs.push([+m[1], +m[2], +m[3], +m[4]])
        // The first run is the top left corner square's, right after the quiet zone
        var unit = runs.length ? runs[0][0] / 4 : 0
        if (!box || unit <= 0) return none
        var n = Math.round(+box[1] / unit) - 8
        var dots = ""
        runs.forEach(function(r) {
            for (var y = r[1] / unit - 4; y < (r[1] + r[3]) / unit - 4; y++)
                for (var x = r[0] / unit - 4; x < (r[0] + r[2]) / unit - 4; x++) {
                    var corner = (x < 7 && y < 7) || (x >= n - 7 && y < 7) || (x < 7 && y >= n - 7)
                    if (!corner) dots += root.rounded(x + 0.1, y + 0.1, 0.8, 0.4)
                }
        })
        var rings = [[0, 0], [n - 7, 0], [0, n - 7]].map(function(c) {
            return root.rounded(c[0], c[1], 7, 2.3) + root.rounded(c[0] + 1, c[1] + 1, 5, 1.3) + root.rounded(c[0] + 2, c[1] + 2, 3, 1.1)
        }).join("")
        return { count: n, dots: dots, rings: rings }
    }

    Item {
        id: soft
        objectName: "room-panel-qr-soft"
        // A whole number of screen pixels to a module, so every dot comes out the same
        readonly property real dpr: Window.window && Window.window.devicePixelRatio > 0 ? Window.window.devicePixelRatio : 1
        readonly property real cell: Math.max(1, Math.floor(root.width * dpr / root.drawn.count)) / dpr
        anchors.centerIn: parent
        width: cell * root.drawn.count; height: width
        opacity: root.plain ? 0 : 1
        visible: opacity > 0
        Behavior on opacity { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        Shape {
            width: root.drawn.count; height: width
            scale: soft.cell
            transformOrigin: Item.TopLeft
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: -1
                fillColor: theme.tone(theme.glassFloat, theme.text, press.containsMouse ? 0.95 : 0.72)
                PathSvg { path: root.drawn.dots }
            }
            ShapePath {
                strokeWidth: -1
                fillRule: ShapePath.OddEvenFill
                fillColor: theme.tone(theme.glassFloat, theme.accent, 0.92)
                PathSvg { path: root.drawn.rings }
            }
        }
    }
    Rectangle {
        id: card
        objectName: "room-panel-qr-plain"
        anchors.fill: parent
        radius: theme.radiusMd
        color: theme.inkLight
        opacity: root.plain ? 1 : 0
        visible: opacity > 0
        scale: root.plain || theme.reducedMotion ? 1 : 0.94
        Behavior on opacity { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        Behavior on scale { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        Image {
            anchors.fill: parent
            anchors.margins: theme.space(1)
            source: root.source
            sourceSize: Qt.size(Math.round(width * 2), Math.round(height * 2))
            fillMode: Image.PreserveAspectFit
            smooth: false
        }
    }
    PressArea {
        id: press
        objectName: "room-panel-qr-toggle"
        anchors.fill: parent
        takesFocus: root.takesFocus
        ringRadius: theme.radiusMd
        Accessible.name: words.t(root.plain ? "room-panel-qr-soft" : "room-panel-qr-plain")
        onActivated: root.plain = !root.plain
        Tooltip { msg: root.plain ? "room-panel-qr-soft" : "room-panel-qr-plain" }
    }
}
