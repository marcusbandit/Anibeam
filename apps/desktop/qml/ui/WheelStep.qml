// A Flickable's wheel, scrolled the way a browser does it. Qt's own wheel moves 72 px a
// notch as a short glide, and the next notch cancels whatever that glide had left, so a
// fast spin barely went further than one notch. Here every notch adds 100 px to a target
// (per 120 of angle, so the compositor's scroll factor still applies) and the content
// glides there. A touchpad's pixels go on 1:1. A drag takes over the moment it starts.
// Windows reports a precision touchpad and a free-spin wheel as small angle steps with no
// phase, so there a step that is not a whole notch moves the content at once, as Chrome
// does, and the steps right after it do the same.
import QtQuick
import com.marcusrosado.Anibeam

WheelHandler {
    id: root
    required property Flickable flick
    readonly property real notch: 100
    // Windows only: until when a run of fine steps lasts (ms since the epoch)
    property real fineUntil: 0
    readonly property bool fineAngles: Qt.platform.os === "windows" // i18n: none
    function bound(y) { return Math.max(0, Math.min(y, Math.max(0, flick.contentHeight - flick.height))) }
    // Where the content is headed: the end of a glide under way, or where it is
    readonly property real target: glide.running ? glide.to : flick.contentY
    // The keys scroll through here too, so a key and a notch add to the same target
    function scrollTo(y) {
        flick.cancelFlick()
        glide.to = bound(y)
        glide.restart()
    }
    acceptedDevices: PointerDevice.AllDevices
    onWheel: function(ev) {
        // Qt's Wayland plugin calls a mouse wheel a touchpad, so the phase is what tells them
        // apart: a finger on a touchpad comes as a begin, update, end run, a notch with none.
        // A notch is its angle, 120 a notch, or failing that libinput's 15 px a notch.
        if (fineAngles && ev.phase === Qt.NoScrollPhase && ev.pixelDelta.y === 0 && ev.angleDelta.y !== 0) {
            var now = Date.now()
            if (ev.angleDelta.y % 120 !== 0 || now < fineUntil) {
                fineUntil = now + 250
                glide.stop()
                flick.cancelFlick()
                flick.contentY = bound(flick.contentY - ev.angleDelta.y / 120 * notch)
                return
            }
        }
        if (ev.phase === Qt.NoScrollPhase && (ev.angleDelta.y !== 0 || ev.pixelDelta.y !== 0)) {
            var notches = ev.angleDelta.y !== 0 ? ev.angleDelta.y / 120 : ev.pixelDelta.y / 15
            scrollTo(target - notches * notch)
        } else {
            glide.stop()
            flick.cancelFlick()
            flick.contentY = bound(flick.contentY - ev.pixelDelta.y)
        }
    }
    // A handler holds no children, so the glide and the drag hook are properties
    property NumberAnimation glide: NumberAnimation {
        target: root.flick
        property: "contentY"
        duration: theme.reducedMotion ? 0 : theme.motionNormal
        easing.type: Easing.OutCubic
    }
    property Connections dragHook: Connections {
        target: root.flick
        function onMovementStarted() { root.glide.stop() }
        // A page that grows or shrinks under a glide moves its end back inside the content
        function onContentHeightChanged() { if (root.glide.running && root.glide.to !== root.bound(root.glide.to)) root.scrollTo(root.glide.to) }
        function onHeightChanged() { onContentHeightChanged() }
    }
}
