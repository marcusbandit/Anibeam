// Something to do or open, as half a row of a SettingGrid: the icon and the name beside each
// other, `line` a fact under the name, `trailingIcon` right after it where the click leaves the
// page, and the whole half its button. Buttons of its own go at the far end; `clickable` false
// leaves only those.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: act
    property string label: ""
    // Another name settings search knows it by (SettingsTab.findTarget)
    property string title: ""
    property string line: ""
    property string icon: ""
    property string trailingIcon: ""
    property string tip: ""
    property bool clickable: true
    property bool live: true
    // The one thing the page is there for: its icon in the accent
    property bool loud: false
    property bool redactLabel: false
    property bool redactLine: false
    // A path or an address: cut in the middle, where the least is lost
    property bool path: false
    // Alone across its card: the line is read in full, and buttons that would leave the words too
    // little room go under them
    property bool whole: false
    readonly property bool stacked: whole && extras.width > 0 && width - names.x - extras.width - theme.space(5.5) < theme.space(60)
    default property alias extra: extras.data
    signal clicked()
    readonly property bool settingTarget: true
    // Privacy mode hides the name now: theme.rowLabelOf must not speak it
    readonly property bool labelHidden: labelBlur.blurred
    property real flash: 0
    function pulse() { flashAnim.restart() }
    SequentialAnimation {
        id: flashAnim
        NumberAnimation { target: act; property: "flash"; to: 1; duration: theme.motionFast }
        PauseAnimation { duration: theme.motionHold }
        NumberAnimation { target: act; property: "flash"; to: 0; duration: theme.reducedMotion ? 0 : theme.motionSlow }
    }
    // On the whole half: the buttons at the far end take the hover from the area beside them
    HoverHandler { id: hov; enabled: act.clickable && act.live }
    readonly property bool lit: hov.hovered && clickable && live
    width: parent && parent.cellWidth !== undefined ? parent.cellWidth : theme.space(60)
    height: Math.max(theme.textSpace(12), names.height + theme.space(2.5) * 2 + (stacked ? extras.height + theme.space(2.5) : 0))
    Rectangle {
        id: wash
        anchors.fill: parent
        radius: theme.radiusInner(theme.space(1.5))
        color: act.flash > 0 ? theme.accentSoft : theme.raised
        opacity: act.flash > 0 ? act.flash : act.lit ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
    }
    Icon { id: mark; visible: act.icon !== ""; x: theme.space(3.5); anchors.verticalCenter: names.verticalCenter; glyph: act.icon || "type"; size: theme.space(5); color: act.lit || act.loud ? theme.accentInk : theme.textDim; opacity: act.live ? 1 : theme.disabledOpacity }
    Column {
        id: names
        opacity: act.live ? 1 : theme.disabledOpacity
        x: mark.visible ? mark.x + mark.width + theme.space(3) : mark.x
        width: (act.stacked ? act.width - theme.space(0.5) : extras.x) - x - theme.space(3)
        y: act.stacked ? theme.space(2.5) : (act.height - height) / 2
        spacing: theme.space(0.5)
        Item {
            width: parent.width; height: name.implicitHeight
            PrivacyBlur {
                id: labelBlur
                active: act.redactLabel
                width: name.contentWidth; height: parent.height
                // As wide as there is room, never by its own words: a name cut at the end would
                // measure itself by the cut. What stands after it goes by contentWidth
                Label { id: name; width: names.width - (out.visible ? out.width + theme.space(2) : 0); text: labelBlur.blurred ? labelBlur.mask(act.label) : act.label; role: "ui"; wrapMode: act.path && act.line === "" ? Text.NoWrap : Text.Wrap; maximumLineCount: act.path && act.line === "" ? 1 : 2; elide: act.path && act.line === "" ? Text.ElideMiddle : Text.ElideRight; Tooltip { text: act.tip !== "" ? act.tip : name.truncated && !labelBlur.blurred ? act.label : "" } }
            }
            Icon { id: out; visible: act.trailingIcon !== ""; x: name.contentWidth + theme.space(2); anchors.verticalCenter: parent.verticalCenter; glyph: act.trailingIcon || "type"; size: theme.space(3.5); color: act.lit ? theme.accentInk : theme.textFaint }
        }
        PrivacyBlur {
            id: lineBlur
            visible: act.line !== ""
            active: act.redactLine
            width: blurred ? fact.contentWidth : parent.width; height: fact.implicitHeight
            Label { id: fact; width: names.width; text: lineBlur.blurred ? lineBlur.mask(act.line) : act.line; role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim; wrapMode: act.path ? Text.NoWrap : Text.Wrap; maximumLineCount: act.path ? 1 : act.whole ? 99 : 2; elide: act.path ? Text.ElideMiddle : Text.ElideRight; Tooltip { text: fact.truncated && !lineBlur.blurred ? act.line : "" } }
        }
    }
    // Over the words, and under them while privacy mode hides them: a click on a hidden name shows
    // it, as it does anywhere else, and never does what the half does
    PressArea {
        id: press
        z: labelBlur.blurred || lineBlur.blurred ? -1 : 0
        visible: act.clickable
        enabled: act.clickable && act.live
        anchors.fill: parent
        anchors.margins: 0
        // The wash has its own handler, and the names under this keep their tips
        hoverEnabled: false
        ringRadius: wash.radius
        Accessible.name: labelBlur.blurred ? words.t("privacy-hidden-name") : act.label
        Accessible.description: lineBlur.blurred ? "" : act.line
        // A screen reader's press asks no `enabled`
        // It takes the keyboard first, as a Button does: a field being edited saves itself then
        onActivated: if (act.live) { press.forceActiveFocus(); act.clicked() }
    }
    Row { id: extras; x: act.stacked ? names.x : act.width - width - (width > 0 ? theme.space(2.5) : 0); y: act.stacked ? names.y + names.height + theme.space(2.5) : (act.height - height) / 2; spacing: theme.space(1) }
}
