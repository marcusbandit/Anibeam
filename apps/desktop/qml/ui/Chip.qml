// A pill tag of glass, with an optional Lucide glyph before the text.
// `mono` (the default) sets the label in the ledger cut, tabular figures for counts and
// codes; off, the ui cut. `maxLabelWidth` is opt-in (-1, the default, leaves the label at
// its natural width): set it to cap the label and elide the middle instead of growing the
// chip past the room the caller has, a URL or path being the case that needs it.
// `dimmed` greys the chip out (a switch that is off: faint text, no fill); a state the
// chip cannot show by fill goes in the label itself.
// `dot` is a coloured dot before the words (a state: on disk, airing, complete) and `onPoster`
// sets the chip in dark glass with light writing, so it reads on any poster.
// `iconClickable` makes the glyph a second button of its own (`iconClicked`, `iconTip`), so
// one chip can show something on a click and switch it off from its check.
//
// A clickable chip is a button in a tag's clothes (#1798): it stands at Button's heights
// (small 24, else the control height), is a Tab stop that Space, Return and Enter press,
// draws the one focus ring, shows hover even while selected, and takes the pointer over at
// least theme.hitMin. A static tag keeps the height of its words.
import QtQuick
import com.marcusrosado.Anibeam

Corner {
    id: root
    // The words by message ID (#792), `msgArgs` filled in; `text` set directly wins
    property string msg: ""
    property var msgArgs: ({})
    property string text: msg ? words.t(msg, msgArgs) : ""
    property string icon: ""
    property color textColor: theme.text
    property bool small: false
    property bool mono: true
    property bool selected: false
    property bool clickable: false
    property bool dimmed: false
    property color dot: "transparent"
    property bool onPoster: false
    property real maxLabelWidth: -1
    // A count that belongs with the label (a facet's releases), set apart by space in its own
    // label, never joined into the text
    property string count: ""
    property bool iconClickable: false
    property string iconTip: ""
    // The pointer on the clickable glyph, so a tip on the whole chip can stand aside
    readonly property bool iconHovered: iconClickable && glyphTip.hovered
    signal clicked()
    signal iconClicked()
    property string accessibleName: ""
    Accessible.role: clickable ? Accessible.Button : Accessible.StaticText
    Accessible.name: theme.spokenName(accessibleName, text, root, icon)
    Accessible.onPressAction: if (clickable) clicked()
    Accessible.focusable: activeFocusOnTab
    activeFocusOnTab: clickable && enabled
    Keys.onSpacePressed: function(e) { if (!e.isAutoRepeat && root.clickable) root.clicked() }
    Keys.onReturnPressed: if (root.clickable) root.clicked()
    Keys.onEnterPressed: if (root.clickable) root.clicked()

    implicitWidth: content.implicitWidth + theme.space(small ? 2 : 2.5) * 2
    implicitHeight: clickable ? (small ? theme.textSpace(6) : theme.controlHeight)
                              : label.implicitHeight + theme.space(small ? 0.75 : 1.25) * 2
    radius: height / 2
    smoothing: theme.cornerSmoothing
    readonly property bool hovered: clickable && hover.containsMouse
    color: selected ? (hovered ? theme.tone(theme.accentSoft, theme.accent, 0.14) : theme.accentSoft)
         : hovered ? theme.glassPressed : dimmed ? "transparent"
         : onPoster ? theme.posterTag : theme.raised
    borderColor: selected ? (hovered ? theme.alpha(theme.accent, 0.8) : theme.accentEdge) : hovered ? theme.lineStrong : onPoster ? theme.artEdge : theme.line
    borderWidth: 1
    scale: theme.reducedMotion ? 1 : (hover.pressed ? 0.98 : 1)

    readonly property color ink: selected ? theme.accentInk : dimmed ? theme.textFaint : onPoster ? theme.onPoster : textColor
    Row {
        id: content
        anchors.centerIn: parent
        // Over the chip's own MouseArea, so a clickable glyph takes its click first
        z: 1
        spacing: theme.space(1)
        Rectangle {
            visible: root.dot.a > 0
            anchors.verticalCenter: parent.verticalCenter
            width: theme.space(root.small ? 1.75 : 2); height: width; radius: width / 2
            color: root.dot
        }
        Icon {
            visible: root.icon !== ""
            anchors.verticalCenter: parent.verticalCenter
            glyph: root.icon
            color: root.ink
            size: theme.space(root.small ? 3.5 : 4)
            Item {
                visible: root.iconClickable
                anchors.fill: parent
                // The glyph alone is 16 px; it takes the pointer over the click floor
                anchors.margins: -theme.hitPad(parent.width)
                Accessible.role: Accessible.Button
                Accessible.name: root.iconTip
                Accessible.onPressAction: root.iconClicked()
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.iconClicked() }
                Tooltip { id: glyphTip; text: root.iconTip }
            }
        }
        Label {
            id: label
            anchors.verticalCenter: parent.verticalCenter
            text: root.text
            color: root.ink
            role: root.mono ? "ledger" : "ui"
            font.pointSize: root.small ? theme.typeSmall : theme.typeNormal
            width: root.maxLabelWidth >= 0 ? Math.min(implicitWidth, root.maxLabelWidth) : implicitWidth
            elide: root.maxLabelWidth >= 0 ? Text.ElideMiddle : Text.ElideNone
        }
        Label {
            visible: root.count !== ""
            anchors.verticalCenter: parent.verticalCenter
            text: root.count
            color: root.selected ? root.ink : theme.textDim
            role: "ledger"
            font.pointSize: label.font.pointSize
        }
    }
    FocusRing {}
    MouseArea {
        id: hover
        anchors.centerIn: parent
        width: Math.max(parent.width, theme.hitMin)
        height: Math.max(parent.height, theme.hitMin)
        enabled: root.clickable
        hoverEnabled: root.clickable
        cursorShape: enabled ? Qt.PointingHandCursor : undefined
        onClicked: root.clicked()
    }
}
