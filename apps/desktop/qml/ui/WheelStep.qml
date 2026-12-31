// A Flickable's wheel, scrolled the way a browser does it. Qt's own wheel moves 72 px a
// notch as a short glide, and the next notch cancels whatever that glide had left, so a
// fast spin barely went further than one notch. Here every notch adds 100 px to a target
// (per 120 of angle, so the compositor's scroll factor still applies) and the content
// glides there. A touchpad moves the content at once. macOS and Windows send the momentum
// after a swipe themselves. Wayland sends only the fingers, every browser adds the rest, and
// Qt does not, so there this does what Firefox does, number for number. A drag takes over
// the moment it starts.
// Windows reports a precision touchpad and a free-spin wheel as small angle steps with no
// phase, so there a step that is not a whole notch moves the content at once, as Chrome
// does.
import QtQuick
import com.marcusrosado.Anibeam

WheelHandler {
    id: root
    required property Flickable flick
    property bool horizontal: false
    readonly property real notch: 100
    readonly property bool fineAngles: Qt.platform.os === "windows" // i18n: none
    // Wayland's raw axis value, which Qt passes on as pixels. Firefox moves 40 px for every 10
    // of it (apz.gtk.pangesture.pixel_delta_mode_multiplier), and Qt calls those 10 an angle
    // of 120.
    readonly property bool rawFingers: Qt.platform.pluginName.indexOf("wayland") === 0 // i18n: none
    readonly property real fingerNotch: 40
    function bound(v) {
        // A list with a header starts above 0
        var min = horizontal ? flick.originX : flick.originY
        var max = min + (horizontal ? Math.max(0, flick.contentWidth - flick.width)
                                    : Math.max(0, flick.contentHeight - flick.height))
        return Math.max(min, Math.min(v, max))
    }
    function currentPos() { return horizontal ? flick.contentX : flick.contentY }
    function setPos(v) { if (horizontal) flick.contentX = v; else flick.contentY = v }
    // Where the content is headed: the end of a glide under way, or where it is
    readonly property real target: glide.running ? glide.to : (horizontal ? flick.contentX : flick.contentY)
    // The keys scroll through here too, so a key and a notch add to the same target
    function scrollTo(v) {
        fling.stop()
        flick.cancelFlick()
        glide.to = bound(v)
        glide.restart()
    }
    function stop() {
        glide.stop()
        fling.stop()
        flick.cancelFlick()
    }
    // The fingers' speed, as Firefox's SimpleVelocityTracker has it: a sample for each step
    // that comes over 5 ms after the last, the newest five kept, and at the lift the mean of
    // those under 100 ms old
    property int swipe: 0
    property var samples: []
    property real sampledAt: 0
    property real unsampled: 0
    function track(moved) {
        if (swipe !== Keyboard.swipe()) forget()
        if (moved === 0) return
        var now = Keyboard.wheelTime()
        unsampled += moved
        if (sampledAt === 0) { sampledAt = now; return }
        if (now - sampledAt <= 5) return
        samples.push({ at: now, v: unsampled / (now - sampledAt) })
        if (samples.length > 5) samples.shift()
        sampledAt = now
        unsampled = 0
    }
    function forget() { swipe = Keyboard.swipe(); samples = []; sampledAt = 0; unsampled = 0 }
    function lift() {
        if (swipe !== Keyboard.swipe()) forget()
        var now = Keyboard.wheelTime()
        var fresh = samples.filter(function(s) { return now - s.at < 100 })
        var v = fresh.reduce(function(sum, s) { return sum + s.v }, 0) / Math.max(1, fresh.length)
        forget()
        // apz.fling_min_velocity_threshold, which Firefox counts in the screen's own pixels
        if (Math.abs(v) * Keyboard.wheelScale() <= 0.5) return
        fling.velocity = v
        fling.at = currentPos()
        fling.restart()
    }
    acceptedDevices: PointerDevice.AllDevices
    orientation: horizontal ? Qt.Horizontal : Qt.Vertical
    onWheel: function(ev) {
        var angle = horizontal ? ev.angleDelta.x : ev.angleDelta.y
        var pixel = horizontal ? ev.pixelDelta.x : ev.pixelDelta.y
        if (rawFingers && ev.phase === Qt.ScrollEnd) {
            lift()
            ev.accepted = !horizontal
            return
        }
        // Horizontal rail: leave pure vertical or vertically dominant wheel events to the page scroll
        if (horizontal && ((angle === 0 && pixel === 0)
            || Math.abs(ev.angleDelta.y) > Math.abs(ev.angleDelta.x)
            || (ev.pixelDelta.y !== 0 && Math.abs(ev.pixelDelta.y) > Math.abs(ev.pixelDelta.x)))) {
            ev.accepted = false
            return
        }
        // Windows: a touchpad or free-spin step, less than a notch, moves at once. It starts
        // from the target, so what is left of a notch's glide is never lost.
        if (fineAngles && ev.phase === Qt.NoScrollPhase && pixel === 0 && angle % 120 !== 0) {
            var from = target
            glide.stop()
            flick.cancelFlick()
            setPos(bound(from - angle / 120 * notch))
            return
        }
        // Qt's Wayland plugin calls a mouse wheel a touchpad, so the phase is what tells them
        // apart: a finger on a touchpad comes as a begin, update, end run, a notch with none.
        // A notch is its angle, 120 a notch, or failing that libinput's 15 px a notch.
        if (ev.phase === Qt.NoScrollPhase && (angle !== 0 || pixel !== 0)) {
            var notches = angle !== 0 ? angle / 120 : pixel / 15
            scrollTo(target - notches * notch)
        } else {
            stop()
            var before = currentPos()
            // The angle keeps the fractions Qt rounds off the pixels, so a slow finger moves smoothly
            setPos(bound(before - (rawFingers ? angle / 120 * fingerNotch : pixel)))
            if (rawFingers) track(currentPos() - before)
        }
    }
    // A handler holds no children, so the glide and the drag hook are properties
    property NumberAnimation glide: NumberAnimation {
        target: root.flick
        property: root.horizontal ? "contentX" : "contentY"
        duration: theme.reducedMotion ? 0 : theme.motionNormal
        easing.type: Easing.OutCubic
    }
    // The momentum after a lift: Firefox's DesktopFlingPhysics, apz.fling_friction 0.002 a
    // millisecond until apz.fling_stopped_threshold. Reduced motion keeps it, as it keeps the
    // momentum macOS and Windows send: the hand gave the page that speed.
    property FrameAnimation fling: FrameAnimation {
        property real velocity: 0    // px a millisecond
        property real at: 0
        onTriggered: {
            // Something else moved the content, the scroll bar or a jump: it wins. A page that is
            // left stops where it was.
            if (!root.flick.visible || Math.abs(root.currentPos() - at) > 0.5) { stop(); return }
            var ms = frameTime * 1000
            velocity *= Math.pow(1 - 0.002, ms)
            var to = at + velocity * ms
            at = root.bound(to)
            root.setPos(at)
            if (at !== to || Math.abs(velocity) <= 0.01) stop()
        }
    }
    // A press or a new scroll over the content stops it, whichever item inside answers that,
    // and so does a key that moves the focus or opens a menu, or its card would slide away
    property Connections handHook: Connections {
        target: Keyboard
        enabled: root.fling.running
        function onTouched(x, y) { if (root.flick.contains(root.flick.mapFromItem(null, x, y))) root.fling.stop() }
        function onSteered() { root.fling.stop() }
    }
    property Connections dragHook: Connections {
        target: root.flick
        function onMovementStarted() { root.glide.stop(); root.fling.stop() }
        // A page that grows or shrinks under a glide moves its end back inside the content
        function onContentHeightChanged() { if (!root.horizontal && root.glide.running && root.glide.to !== root.bound(root.glide.to)) root.scrollTo(root.glide.to) }
        function onHeightChanged() { onContentHeightChanged() }
        function onContentWidthChanged() { if (root.horizontal && root.glide.running && root.glide.to !== root.bound(root.glide.to)) root.scrollTo(root.glide.to) }
        function onWidthChanged() { onContentWidthChanged() }
    }
}
