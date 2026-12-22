// A word that something happened, just below the item that was clicked: "Room link copied"
// under the button that copied it, where a toast would sit at the foot of the window. It
// floats over whatever is there, follows its item, and goes by itself.
//
// The file that uses it gives it a parent that nothing clips (a sheet's root) and calls
// `at(item, text)`. A Tooltip on that item should give no text while `on` is the item: a tip
// opens in the same place.
import QtQuick
import com.marcusrosado.Anibeam

Frost {
    id: root
    property Item on: null
    property string text: ""
    // Whether it worked: a green tick, or a yellow mark for what could not be done
    property bool good: true
    property bool up: false
    readonly property real gap: theme.space(2)
    readonly property real edge: theme.space(2)
    // Below the item, or above it at the foot of the window
    property bool over: false
    property point spot: Qt.point(0, 0)

    function at(item, words, worked) {
        good = worked !== false
        // A click while it is already up: all of it hops a little, so the click is felt.
        // `shown` is never set by hand, or it would stop following `up` and stay
        if (up && on === item && !theme.reducedMotion) hop.restart()
        on = item
        text = words
        place()
        up = true
        stay.restart()
        frame.hideTip()
    }
    function done() { stay.stop(); up = false }
    function place() {
        if (!on || !parent) return
        var p = on.mapToItem(parent, 0, 0)
        over = p.y + on.height + gap + height > parent.height - edge
        spot = Qt.point(Math.round(Math.max(edge, Math.min(p.x + on.width / 2 - width / 2, parent.width - width - edge))),
                        Math.round(over ? p.y - gap - height : p.y + on.height + gap))
    }

    property real lift: 0
    property real shown: up ? 1 : 0
    Behavior on shown {
        enabled: !theme.reducedMotion
        NumberAnimation { duration: root.up ? 320 : 160; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] }
    }
    onShownChanged: if (shown === 0 && !up) on = null
    objectName: "said"
    z: 1000
    visible: shown > 0
    opacity: shown
    // Out of the item it belongs to
    x: spot.x
    y: spot.y + (over ? 1 : -1) * theme.space(1.5) * (1 - shown) - lift
    radius: theme.radiusTile
    borderColor: theme.lineStrong
    width: row.implicitWidth + theme.space(5); height: row.implicitHeight + theme.space(3)
    Accessible.role: Accessible.AlertMessage
    Accessible.name: text

    Row {
        id: row
        anchors.centerIn: parent
        spacing: theme.space(1.5)
        Icon { anchors.verticalCenter: parent.verticalCenter; glyph: root.good ? "check" : "circle-alert"; size: theme.space(4); color: root.good ? theme.green : theme.yellow }
        Label { anchors.verticalCenter: parent.verticalCenter; text: root.text; role: "ui"; font.pointSize: theme.typeSmall }
    }
    // From wherever it is, so quick clicks run on from each other
    SequentialAnimation {
        id: hop
        NumberAnimation { target: root; property: "lift"; to: theme.space(1); duration: 80; easing.type: Easing.OutCubic }
        NumberAnimation { target: root; property: "lift"; to: 0; duration: 300; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] }
    }
    Timer { id: stay; interval: 1800; onTriggered: root.done() }
    // The item can move under it (a tile opening); one that is gone takes it along
    FrameAnimation {
        running: root.visible
        onTriggered: if (root.on && root.on.visible) root.place(); else root.done()
    }
}
