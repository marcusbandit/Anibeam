// A square button with a text label and an optional Lucide glyph before it. At rest it is a
// raised pane of glass (edge and top highlight); `flat` sets it as resting glass without the
// highlight (a quieter button), `primary` fills it with the accent under ground-coloured
// ink, and `danger` sets the label and the soft fill in red. Hover lifts the fill one step, press one more and scales it to
// 0.98, both with exponential smoothing. Space and Return press it. `ghost` is a flat
// button set on art or a coloured band (the series band): white ink on a faint white fill,
// so it reads on any tone without taking the theme's surface colour onto the band.
//
// The one button (#1798). Three heights: `small` 24, the control height 32, `large` 44.
// `round` makes an icon-only button a circle as wide as it is tall; `bare` sets it with no
// fill or edge at rest, the glyph alone, the fill arriving on hover (a close x, the player's
// island glyphs, the clear in a field). Whatever it draws, the pointer takes it over at least
// theme.hitMin each way (`hitWidth`, `hitHeight`; a row sets them to its own height so the
// whole row height clicks). Focus is the one 2 px ring outside it (FocusRing.qml).
import QtQuick
import com.marcusrosado.Anibeam

Corner {
    id: root
    // The words by message ID (#792), `msgArgs` filled in; `text` set directly wins
    property string msg: ""
    property var msgArgs: ({})
    property string text: msg ? words.t(msg, msgArgs) : ""
    property string icon: ""
    property bool danger: false
    property bool flat: false
    property bool primary: false
    property bool ghost: false
    // Set on the series band, so the focus ring shows on it in either mode
    property bool onArt: false
    property bool small: false
    property bool large: false
    property bool round: false
    property bool bare: false
    // The glyph's colour when it should differ from the ink (the player's lit toggles)
    property color glyphColor: ink
    property real glyphSize: theme.space(large ? 5 : small ? 3.5 : 4.5)
    // Shown and hoverable but not in play: dimmed, clicks ignored, its tip still shows why.
    // `enabled: false` does the same and also drops the hover.
    property bool interactive: true
    // A bigger area that belongs to this button (the player header's whole tile for Back)
    // drives it from outside: it looks hovered or pressed as if the pointer were on it
    property bool hover: false
    property bool press: false
    readonly property bool hovered: mouse.containsMouse || hover
    // The pointer anywhere on the grown hit area, for a Tooltip on this button
    readonly property bool hitHovered: mouse.containsMouse
    readonly property Item hitArea: mouse
    readonly property bool pressed: mouse.pressed || press
    // The pointer's reach: at least hitMin each way, centred on the drawn button
    property real hitWidth: Math.max(width, theme.hitMin)
    property real hitHeight: Math.max(height, theme.hitMin)
    // Waiting on what the click asked for: the glyph turns into a spinning loader and
    // further clicks are ignored until it is cleared
    property bool busy: false
    // False for a button that must never hold the keyboard: the player's, where a focused
    // button would swallow Space and Return before the page's own keys see them, and Tab
    // would walk a focus ring through the island.
    property bool takesFocus: true
    // A primary button in a colour of the page's own (the home hero's poster tone) rather
    // than the theme's accent
    property color tint: theme.accent
    // What a screen reader says; empty takes the label, then the tip, then the glyph
    property string accessibleName: ""
    signal clicked()
    Accessible.role: Accessible.Button
    Accessible.name: theme.spokenName(accessibleName, text, root, icon)
    Accessible.focusable: takesFocus
    Accessible.onPressAction: if (!busy && enabled && interactive) clicked()

    implicitWidth: round ? implicitHeight : content.implicitWidth + theme.space(large ? 6 : small ? 3 : 4) * 2
    implicitHeight: large ? theme.textSpace(11) : small ? theme.textSpace(6) : theme.controlHeight
    radius: height / 2
    smoothing: theme.cornerSmoothing
    activeFocusOnTab: takesFocus
    readonly property real hoverPhase: Math.min(1, lift)
    readonly property real pressPhase: Math.max(0, lift - 1)
    scale: theme.reducedMotion ? 1 : (1 - pressPhase * 0.02)
    // A disabled button takes no clicks (its MouseArea inherits `enabled`); this says so.
    opacity: enabled && interactive ? 1 : theme.disabledOpacity

    // 0 rest, 1 hover, 2 press
    property real lift: 0
    readonly property real liftTarget: !interactive ? 0 : pressed ? 2 : (hovered ? 1 : 0)
    FrameAnimation {
        running: Math.abs(root.lift - root.liftTarget) > 0.002
        onTriggered: root.lift = theme.follow(root.lift, root.liftTarget, frameTime)
    }
    // Bright primary tints (like white on dark mode) rest slightly softened off-white so
    // hover illuminates cleanly up to pure white with zero dark-border shrink illusion.
    readonly property bool brightTint: theme.luminance(tint) > 0.55
    readonly property color restFill: danger ? theme.redSoft
                                    : primary ? (brightTint ? theme.tone(tint, theme.bg, 0.13) : tint)
                                    : ghost ? theme.videoFill : bare ? "transparent" : flat ? theme.tile : theme.raised
    readonly property color hoverFill: danger ? theme.tone(theme.redSoft, theme.red, 0.15)
                                     : primary ? (brightTint ? tint : theme.tone(tint, theme.inkLight, 0.16))
                                     : ghost ? theme.videoFillHover
                                     : bare ? theme.glassOf(0.1)
                                     : flat ? theme.tileHover : theme.raisedHover
    readonly property color pressFill: danger ? theme.tone(theme.redSoft, theme.red, 0.3)
                                     : primary ? (brightTint ? theme.tone(tint, theme.bg, 0.22) : theme.tone(tint, theme.inkLight, 0.28))
                                     : ghost ? theme.videoFillPressed
                                     : bare ? theme.glassOf(0.16)
                                     : theme.glassOf(theme.dark ? 0.12 : 0.15)
    color: lift < 1 ? theme.tone(restFill, hoverFill, lift) : theme.tone(hoverFill, pressFill, lift - 1)
    borderColor: primary || ghost || bare ? "transparent"
               : danger ? theme.edgeOf(theme.red)
               : hoverPhase > 0.01 ? theme.tone(theme.line, theme.lineStrong, hoverPhase) : theme.line
    borderWidth: 1
    highlight: !flat && !primary && !danger && !ghost && !bare ? theme.glassHighlight : "transparent"

    function press_() { if (!busy && interactive) clicked() }
    Keys.onSpacePressed: press_()
    Keys.onReturnPressed: press_()
    Keys.onEnterPressed: press_()
    onBusyChanged: if (!busy) glyphIcon.rotation = 0

    // Ink on a primary: the theme's pick of white or dark ink for the tint
    readonly property color ink: danger ? theme.red
                               : primary ? theme.inkOn(tint)
                               : ghost ? (lift < 0.5 ? theme.videoInkDim : theme.videoInk)
                               : ((flat || bare) && lift < 0.5 ? theme.textDim : theme.text)
    Row {
        id: content
        anchors.centerIn: parent
        spacing: theme.space(root.large ? 2 : 1.5)
        Icon {
            id: glyphIcon
            visible: root.icon !== "" || root.busy
            anchors.verticalCenter: parent.verticalCenter
            glyph: root.busy ? "loader-circle" : root.icon
            color: root.glyphColor
            size: root.glyphSize
            readonly property real nudgeDir: (root.icon === "arrow-right" || root.icon === "chevron-right") ? 1
                                           : (root.icon === "arrow-left" || root.icon === "chevron-left") ? -1 : 0
            transform: Translate { x: theme.reducedMotion || root.busy ? 0 : glyphIcon.nudgeDir * root.hoverPhase * 2.5 }
            RotationAnimation on rotation { running: root.busy; from: 0; to: 360; duration: theme.spinPeriod; loops: Animation.Infinite }
        }
        Label {
            id: label
            // An icon-only button has no label, and no spacing after its glyph either.
            visible: root.text !== ""
            anchors.verticalCenter: parent.verticalCenter
            text: root.text
            color: root.ink
            role: "ui"
            font.pointSize: root.small ? theme.typeSmall : theme.typeNormal
            font.weight: theme.roleWeight(root.primary ? "title" : "ui")
            font.variableAxes: ({ "wdth": 100, "wght": theme.roleWeight(root.primary ? "title" : "ui") })
        }
    }
    FocusRing { onArt: root.onArt }
    MouseArea {
        id: mouse
        anchors.centerIn: parent
        width: root.hitWidth
        height: root.hitHeight
        hoverEnabled: true
        cursorShape: root.interactive ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: { if (root.busy || !root.interactive) return; if (root.takesFocus) root.forceActiveFocus(); root.clicked() }
    }
}
