// A slider as wide as the cell it stands in, with a notch at the value Anibeam ships with
// (`home`). A drag that comes near the notch lands on it. The handle is drawn from `held`, the
// owner's value, so it is where the value is and never where the pointer went past it.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

QC.Slider {
    id: dial
    property real held: 0
    property real home: 0
    property string name: ""
    signal picked(real v)
    readonly property real frac: to > from ? Math.max(0, Math.min(1, (held - from) / (to - from))) : 0
    readonly property real homeFrac: (home - from) / (to - from)
    property real drawn: frac
    Behavior on drawn { enabled: !dial.pressed; NumberAnimation { duration: theme.reducedMotion ? 0 : 420; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] } }
    width: parent ? parent.width : theme.space(60)
    height: theme.controlHeight
    padding: 0
    value: held
    Accessible.name: name
    onMoved: picked(pressed && Math.abs(value - home) < (to - from) * 0.04 ? home : value)
    HoverHandler { cursorShape: Qt.PointingHandCursor }
    readonly property real thumb: theme.space(4)
    background: Item {
        Rectangle {
            x: dial.thumb / 2 + dial.homeFrac * (dial.width - dial.thumb) - width / 2
            y: dial.height / 2 - height / 2
            width: 2; height: theme.space(3.5); radius: 1
            color: theme.lineStrong
        }
        Rectangle { y: dial.height / 2 - height / 2; width: dial.width; height: theme.space(1); radius: height / 2; color: theme.glassEdgeStrong }
        Rectangle { y: dial.height / 2 - height / 2; width: dial.thumb / 2 + dial.drawn * (dial.width - dial.thumb); height: theme.space(1); radius: height / 2; color: theme.accent }
    }
    handle: Rectangle {
        x: dial.drawn * (dial.width - width)
        y: dial.height / 2 - height / 2
        width: dial.thumb; height: width; radius: width / 2
        color: theme.accent
        scale: theme.reducedMotion ? 1 : dial.pressed ? 0.88 : dial.hovered ? 1.12 : 1
        Behavior on scale { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        FocusRing { shown: dial.visualFocus }
    }
}
