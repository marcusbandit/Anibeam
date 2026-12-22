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
    // On screen or not, and whether getting there is a motion or at once
    property bool shown: true
    property bool moves: true
    readonly property int scatter: 6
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
    // { count, dots }: how many modules each way, and the dots in modules, scattered over a few
    // paths so each can come in at its own moment. By place alone, so a dot never changes path
    function draw(url) {
        var none = { count: 1, dots: [] }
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
        var dots = Array(root.scatter).fill("")
        runs.forEach(function(r) {
            for (var y = r[1] / unit - 4; y < (r[1] + r[3]) / unit - 4; y++)
                for (var x = r[0] / unit - 4; x < (r[0] + r[2]) / unit - 4; x++) {
                    var corner = (x < 7 && y < 7) || (x >= n - 7 && y < 7) || (x < 7 && y >= n - 7)
                    if (corner) continue
                    var h = Math.imul(x * 73 + y * 151 + 7, 0x9E3779B1)
                    dots[(h >>> 16) % root.scatter] += root.rounded(x + 0.1, y + 0.1, 0.8, 0.4)
                }
        })
        return { count: n, dots: dots }
    }

    // A corner square, seven modules wide: a ring round a filled middle
    readonly property string ringPath: source === "" ? "" : rounded(0, 0, 7, 2.3) + rounded(1, 1, 5, 1.3) + rounded(2, 2, 3, 1.1)

    // The room code's own motion (RoomCode.qml): in after a wait, out at once
    component Arrive: SequentialAnimation {
        id: arrive
        property int at: 0
        property bool coming: true
        PauseAnimation { duration: arrive.coming ? arrive.at : 0 }
        NumberAnimation { duration: arrive.coming ? 420 : 140; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] }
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
        // The dots grow as one but clear up a touch out of step, in a few scattered lots, and
        // each corner ring grows where it stands, one after the other
        Item {
            id: dots
            property real there: root.shown ? 1 : 0
            Behavior on there { id: dotsMove; enabled: root.moves; Arrive { at: 150; coming: dotsMove.targetValue === 1 } }
            width: root.drawn.count; height: width
            // By hand: centerIn rounds to a whole pixel, and the dots would land half a pixel off
            x: (soft.width - width) / 2; y: (soft.height - height) / 2
            scale: soft.cell * (0.9 + 0.1 * there)
            Repeater {
                model: root.scatter
                Shape {
                    id: lot
                    required property int index
                    opacity: root.shown ? 1 : 0
                    Behavior on opacity { id: lotMove; enabled: root.moves; Arrive { at: 150 + lot.index * 16; coming: lotMove.targetValue === 1 } }
                    width: dots.width; height: dots.height
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeWidth: -1
                        fillColor: theme.tone(theme.glassFloat, theme.text, press.containsMouse ? 0.95 : 0.72)
                        PathSvg { path: root.drawn.dots[lot.index] || "" }
                    }
                }
            }
        }
        Repeater {
            model: [[0, 0], [1, 0], [0, 1]]
            Shape {
                id: ring
                required property int index
                required property var modelData
                property real there: root.shown ? 1 : 0
                Behavior on there { id: ringMove; enabled: root.moves; Arrive { at: 110 + ring.index * 60; coming: ringMove.targetValue === 1 } }
                width: 7; height: 7
                // Placed by its middle, which it grows from
                x: (modelData[0] ? soft.width - soft.cell * 3.5 : soft.cell * 3.5) - 3.5
                y: (modelData[1] ? soft.height - soft.cell * 3.5 : soft.cell * 3.5) - 3.5
                scale: soft.cell * (0.4 + 0.6 * there)
                opacity: there
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: -1
                    fillRule: ShapePath.OddEvenFill
                    fillColor: theme.tone(theme.glassFloat, theme.accent, 0.92)
                    PathSvg { path: root.ringPath }
                }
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
