// A switch in half a row of a SettingGrid: the switch, the icon and the name beside each other,
// and the whole half its button. `line` is a fact under the name, such as what it is
// connected to; `live` false greys it while nothing would answer the switch.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: flip
    property string label: ""
    // Another name settings search knows it by (SettingsTab.findTarget)
    property string title: ""
    property string line: ""
    // How many lines of it show; 0 for all, where the end is what matters
    property int lines: 2
    property string icon: ""
    // What the switch does, over the whole half; `tipSide` "top" keeps it off the switch below
    property string tip: ""
    property string tipSide: "bottom"
    property bool checked: false
    property bool live: true
    // An answer is on its way, or something else holds it: the switch waits, the words stay whole
    property bool busy: false
    property bool redactLabel: false
    property bool redactLine: false
    // False where a stray click would cost something: only the switch flips it, and a click on a
    // blurred name shows it
    property bool easy: true
    // A small button or two at the far end
    default property alias extra: extras.data
    signal toggled(bool on)
    readonly property bool settingTarget: true
    // Privacy mode hides the name now: theme.rowLabelOf must not speak it
    readonly property bool labelHidden: labelBlur.blurred
    property real flash: 0
    function pulse() { flashAnim.restart() }
    SequentialAnimation {
        id: flashAnim
        NumberAnimation { target: flip; property: "flash"; to: 1; duration: theme.motionFast }
        PauseAnimation { duration: theme.motionHold }
        NumberAnimation { target: flip; property: "flash"; to: 0; duration: theme.reducedMotion ? 0 : theme.motionSlow }
    }
    width: parent && parent.cellWidth !== undefined ? parent.cellWidth : theme.space(60)
    height: Math.max(theme.textSpace(12), names.height + theme.space(2.5) * 2)
    Rectangle {
        anchors.fill: parent
        radius: theme.radiusInner(theme.space(1.5))
        color: flip.flash > 0 ? theme.accentSoft : theme.raised
        opacity: flip.flash > 0 ? flip.flash : hov.hovered ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
    }
    // On the whole half: the switch and the buttons take the hover from an area beside them
    HoverHandler { id: hov; enabled: flip.live && flip.easy && !flip.busy }
    Icon { id: mark; visible: flip.icon !== ""; x: knob.x + knob.width + theme.space(3.5); anchors.verticalCenter: parent.verticalCenter; glyph: flip.icon || "type"; size: theme.space(4.5); color: theme.textDim; opacity: flip.live ? 1 : theme.disabledOpacity }
    Column {
        id: names
        opacity: flip.live ? 1 : theme.disabledOpacity
        x: mark.visible ? mark.x + mark.width + theme.space(2) : mark.x
        width: extras.x - x - theme.space(3)
        anchors.verticalCenter: parent.verticalCenter
        spacing: theme.space(0.5)
        PrivacyBlur {
            id: labelBlur
            active: flip.redactLabel
            width: blurred ? name.contentWidth : parent.width; height: name.implicitHeight
            Label { id: name; width: names.width; text: labelBlur.blurred ? labelBlur.mask(flip.label) : flip.label; role: "ui"; wrapMode: Text.Wrap; maximumLineCount: 3; elide: Text.ElideRight; Tooltip { text: flip.tip === "" && name.truncated && !labelBlur.blurred ? flip.label : "" } }
        }
        PrivacyBlur {
            id: lineBlur
            visible: flip.line !== ""
            active: flip.redactLine
            width: blurred ? fact.contentWidth : parent.width; height: fact.implicitHeight
            Label { id: fact; width: names.width; text: lineBlur.blurred ? lineBlur.mask(flip.line) : flip.line; role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim; wrapMode: Text.Wrap; maximumLineCount: flip.lines > 0 ? flip.lines : 99; elide: Text.ElideRight; Tooltip { text: fact.truncated && !lineBlur.blurred ? flip.line : "" } }
        }
    }
    // Over the words, and under them while privacy mode hides them: a click on a hidden name shows
    // it, as it does anywhere else, and never flips what it names
    MouseArea { z: labelBlur.blurred || lineBlur.blurred ? -1 : 0; anchors.fill: parent; enabled: flip.live && flip.easy && !flip.busy; cursorShape: Qt.PointingHandCursor; onClicked: { knob.forceActiveFocus(); flip.toggled(!flip.checked) } }
    Switch {
        id: knob
        x: theme.space(3.5)
        anchors.verticalCenter: parent.verticalCenter
        checked: flip.checked
        enabled: flip.live && !flip.busy
        opacity: enabled ? 1 : theme.disabledOpacity
        accessibleName: labelBlur.blurred ? words.t("privacy-hidden-name") : flip.label
        Accessible.description: lineBlur.blurred ? "" : flip.line
        onToggled: function(on) { flip.toggled(on) }
    }
    Row { id: extras; x: flip.width - width - (width > 0 ? theme.space(2.5) : 0); anchors.verticalCenter: parent.verticalCenter; spacing: theme.space(1) }
    Tooltip { text: flip.tip; side: flip.tipSide }
}
