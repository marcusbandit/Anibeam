// A Flickable's wheel, scrolled the way a browser does it. Qt's own wheel moves 72 px a
// notch as a short glide, and the next notch cancels whatever that glide had left, so a
// fast spin barely went further than one notch. Here every notch adds 100 px to a target
// (per 120 of angle, so the compositor's scroll factor still applies) and the content
// glides there. A touchpad moves the content at once, with no glide: by its pixels, or on
// Wayland by those scaled to what Firefox makes of them. A drag takes over the moment it
// starts.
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
    // Qt passes Wayland's raw axis value on as pixels, which browsers and GTK scale up first,
    // so a swipe went a quarter as far as in Firefox. Firefox moves 40 px for every 10 of it
    // (apz.gtk.pangesture.pixel_delta_mode_multiplier), and Qt calls those 10 an angle of 120.
    readonly property bool rawFingers: Qt.platform.pluginName.indexOf("wayland") === 0 // i18n: none
    readonly property real fingerNotch: 40
    function bound(v) {
        var max = horizontal ? Math.max(0, flick.contentWidth - flick.width)
                             : Math.max(0, flick.contentHeight - flick.height)
        return Math.max(0, Math.min(v, max))
    }
    function currentPos() { return horizontal ? flick.contentX : flick.contentY }
    function setPos(v) { if (horizontal) flick.contentX = v; else flick.contentY = v }
    // Where the content is headed: the end of a glide under way, or where it is
    readonly property real target: glide.running ? glide.to : (horizontal ? flick.contentX : flick.contentY)
    // The keys scroll through here too, so a key and a notch add to the same target
    function scrollTo(v) {
        flick.cancelFlick()
        glide.to = bound(v)
        glide.restart()
    }
    acceptedDevices: PointerDevice.AllDevices
    orientation: horizontal ? Qt.Horizontal : Qt.Vertical
    onWheel: function(ev) {
        var angle = horizontal ? ev.angleDelta.x : ev.angleDelta.y
        var pixel = horizontal ? ev.pixelDelta.x : ev.pixelDelta.y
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
            glide.stop()
            flick.cancelFlick()
            // The angle keeps the fractions Qt rounds off the pixels, so a slow finger moves smoothly
            setPos(bound(currentPos() - (rawFingers ? angle / 120 * fingerNotch : pixel)))
        }
    }
    // A handler holds no children, so the glide and the drag hook are properties
    property NumberAnimation glide: NumberAnimation {
        target: root.flick
        property: root.horizontal ? "contentX" : "contentY"
        duration: theme.reducedMotion ? 0 : theme.motionNormal
        easing.type: Easing.OutCubic
    }
    property Connections dragHook: Connections {
        target: root.flick
        function onMovementStarted() { root.glide.stop() }
        // A page that grows or shrinks under a glide moves its end back inside the content
        function onContentHeightChanged() { if (!root.horizontal && root.glide.running && root.glide.to !== root.bound(root.glide.to)) root.scrollTo(root.glide.to) }
        function onHeightChanged() { onContentHeightChanged() }
        function onContentWidthChanged() { if (root.horizontal && root.glide.running && root.glide.to !== root.bound(root.glide.to)) root.scrollTo(root.glide.to) }
        function onWidthChanged() { onContentWidthChanged() }
    }
}
