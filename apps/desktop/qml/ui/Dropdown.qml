// A pill of glass showing the current value; opens a floating pane listing the
// options, rows highlighted on hover, the current one in the accent. No chevron: an appended
// arrow on a control is a killed idiom (DESIGN.md), the hover edge and the accent focus
// edge say it opens.
//
// The list opens scrolled to the current row, under the pill, or above it when the window has
// more room there, and never taller than the room it has, so it never runs off the window.
// Up and Down move the highlight, Return or Enter picks, Escape closes the list alone (the
// popup takes the key, the frame never sees it). Closing hands key focus back to the pill,
// unless the press that closed it gave focus to something else. Picking emits `picked`; the
// owner sets `index`. While open the list is a popover on the frame's escape stack, so the
// frame's other layers (tooltips) know a popover is up.
//
// `dividerAfter` draws a rule under that row (0 sets the first entry apart); -1, the default,
// draws none. Rows keep their option indexes, so keys and `picked` ignore the rule.
//
// `interactive`, not the root's own `enabled`: `enabled` cascades to every child, so turning
// it off would take the popup's own focus and hover handling with it for no visual gain
// beyond what the caller's own row opacity already gives.
import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Corner {
    id: root
    property var options: []
    property int index: 0
    property real minWidth: theme.space(40)
    property bool interactive: true
    property int dividerAfter: -1
    // A list that stays up after a pick (a sort, tried one after another): only a press on the
    // pill again, a press outside, or Escape closes it
    property bool keepOpen: false
    // A dim word inside the pill before the value ("Sort", "Group"), so the pill names what it
    // sets without a label beside it; the list shows the values alone
    property string prefix: ""
    // Optional clickable glyph inside the pill's right end (e.g. sort direction arrow)
    property string trailingIcon: ""
    property string trailingTip: ""
    property string trailingObjectName: ""
    signal trailingClicked()
    signal picked(int i)
    property string accessibleName: ""
    Accessible.role: Accessible.ComboBox
    Accessible.name: theme.spokenName(accessibleName, prefix, root, "")
    Accessible.description: current
    Accessible.focusable: interactive
    Accessible.onPressAction: open()

    readonly property string current: options.length > index && index >= 0 ? String(options[index]) : ""
    // The list, made when it is first opened: a page holds a dozen pills and opens one
    property var pop: null
    readonly property bool opened: pop !== null && pop.opened
    readonly property real trailingWidth: trailingIcon !== "" ? theme.space(7) : 0
    implicitWidth: Math.max(minWidth, (prefixLabel.visible ? prefixLabel.implicitWidth + theme.space(2) : 0) + label.implicitWidth + trailingWidth + theme.space(4) * 2)
    scale: theme.reducedMotion ? 1 : (hover.pressed ? 0.98 : 1)
    implicitHeight: theme.controlHeight
    radius: height / 2
    smoothing: theme.cornerSmoothing
    color: hover.containsMouse || root.opened ? theme.raised : theme.tile
    borderColor: root.opened ? theme.focusRing : hover.containsMouse ? theme.lineStrong : theme.line
    borderWidth: 1
    activeFocusOnTab: root.interactive
    FocusRing { shown: root.activeFocus && !root.opened }

    function open() {
        if (!root.interactive || root.options.length === 0) return
        if (!pop) pop = list.createObject(root)
        pop.hi = Math.max(0, Math.min(root.index, root.options.length - 1))
        place()
        pop.open()
    }
    function pick(i) {
        if (i < 0 || i >= root.options.length) return
        if (!root.keepOpen) pop.close()
        root.picked(i)
    }

    // Under the pill when the list fits there, else on whichever side has more room, cut to
    // that room. Worked out on open (and on a window resize while open), not bound: the pill's
    // window position is a mapToItem, which no binding tracks.
    function place() {
        var win = root.Window.window
        if (!win) return
        var top = root.mapToItem(null, 0, 0).y
        var below = win.height - (top + root.height) - pop.gap - pop.edge
        var above = top - pop.gap - pop.edge
        var up = below < pop.wanted && above > below
        pop.height = Math.max(pop.rowHeight + pop.inset * 2, Math.min(pop.wanted, up ? above : below))
        pop.up = up
        pop.y = up ? -pop.height - pop.gap : root.height + pop.gap
        // As wide as the longest option, so no name is cut ("Tokyo Night Storm" in a pill
        // sized for the current one); never narrower than the pill, never past the window.
        var widest = 0
        for (var i = 0; i < root.options.length; i++) { pop.metrics.text = String(root.options[i]); widest = Math.max(widest, pop.metrics.advanceWidth) }
        var left = root.mapToItem(null, 0, 0).x
        pop.width = Math.min(win.width - pop.edge * 2, Math.max(root.width, Math.ceil(widest) + theme.space(3) * 2 + pop.inset * 2 + 2))
        pop.x = Math.min(0, win.width - pop.edge - (left + pop.width))
    }
    Connections {
        target: root.Window.window
        enabled: root.opened
        function onHeightChanged() { root.place() }
    }

    Keys.onSpacePressed: open()
    Keys.onReturnPressed: open()
    Keys.onEnterPressed: open()
    Keys.onDownPressed: open()

    Label {
        id: prefixLabel
        visible: root.prefix !== ""
        anchors.left: parent.left
        anchors.leftMargin: theme.space(4)
        anchors.verticalCenter: parent.verticalCenter
        text: root.prefix
        role: "ui"
        color: theme.textDim
    }
    Label {
        id: label
        anchors.left: prefixLabel.visible ? prefixLabel.right : parent.left
        anchors.leftMargin: prefixLabel.visible ? theme.space(2) : theme.space(4)
        anchors.right: trailingBtn.visible ? trailingBtn.left : parent.right
        anchors.rightMargin: trailingBtn.visible ? theme.space(1.5) : theme.space(4)
        anchors.verticalCenter: parent.verticalCenter
        text: root.current
        role: "ui"
        elide: Text.ElideRight
    }
    MouseArea {
        id: hover
        anchors.fill: parent
        enabled: root.interactive
        hoverEnabled: root.interactive
        cursorShape: enabled ? Qt.PointingHandCursor : undefined
        onClicked: { root.forceActiveFocus(); root.opened ? root.pop.close() : root.open() }
    }
    // The value cut short in the pill is said in full in its tip; the trailing button's own
    // tip takes over while the pointer is on it
    Tooltip { text: label.truncated && !(trailingBtn.item && trailingBtn.item.hitHovered) ? root.current : "" }
    // The trailing glyph (the sort direction): a bare round Button inside the pill, taking the
    // pointer over the pill's full height (#1798)
    Loader {
        id: trailingBtn
        active: root.trailingIcon !== ""
        visible: active
        anchors.right: parent.right
        anchors.rightMargin: theme.space(1)
        anchors.verticalCenter: parent.verticalCenter
        sourceComponent: Button {
            objectName: root.trailingObjectName
            takesFocus: root.interactive
            // Out of play with the pill, not dimmed on top of the row that dims it
            interactive: root.interactive
            opacity: 1
            accessibleName: root.trailingTip || theme.glyphWords(root.trailingIcon)
            small: true
            round: true
            bare: true
            icon: root.trailingIcon
            glyphSize: theme.space(3.75)
            hitHeight: Math.max(root.height, theme.hitMin)
            onClicked: root.trailingClicked()
            Tooltip { text: root.trailingTip }
        }
    }

    Component {
        id: list
        QC.Popup {
            id: pop
            property int hi: 0
            readonly property TextMetrics metrics: TextMetrics {
                font.family: theme.fontFamily
                font.pointSize: theme.roleSize("ui")
                font.weight: theme.roleWeight("ui")
                font.variableAxes: theme.roleAxes("ui")
            }
            readonly property real rowHeight: theme.controlHeight
            readonly property real inset: theme.space(1.5)
            readonly property real gap: theme.space(1)
            // Kept clear of the window's edge, the grout's width
            readonly property real edge: theme.space(2)
            readonly property real rule: root.dividerAfter >= 0 && root.dividerAfter < root.options.length - 1 ? theme.space(2) : 0
            readonly property real wanted: Math.min(root.options.length, 8) * rowHeight + rule + inset * 2
            y: root.height + gap
            height: wanted
            // Qt's own positioner as the backstop for anything place() missed (x, mostly)
            margins: edge
            padding: 0
            focus: true
            background: null
            closePolicy: QC.Popup.CloseOnEscape | QC.Popup.CloseOnPressOutsideParent

            // A classic drop-down: the list is revealed from the edge that faces the pill (its top,
            // or its bottom when it opens upward) and covered again on close. `grow` (0 closed, 1
            // open) drives the fade and the height of the window over it
            property bool up: false
            property real grow: 0
            enter: Transition {
                NumberAnimation { property: "opacity"; from: 0; to: 1; duration: theme.motionFast; easing.type: theme.easeOut }
                NumberAnimation { target: pop; property: "grow"; from: 0; to: 1; duration: theme.motionNormal; easing.type: theme.easeOut }
            }
            exit: Transition {
                NumberAnimation { property: "opacity"; to: 0; duration: theme.motionNormal; easing.type: theme.easeOut }
                NumberAnimation { target: pop; property: "grow"; to: 0; duration: theme.motionNormal; easing.type: theme.easeInOut }
            }

            onOpened: {
                rows.positionViewAtIndex(pop.hi, ListView.Center)
                rows.forceActiveFocus()
                if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.push("popover", pop)
            }
            onClosed: {
                if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.pop(pop)
                // After the press that closed it has been delivered: a field it landed in keeps
                // the focus; focus left inside the list, on nothing, or on the window comes home.
                Qt.callLater(function() {
                    var win = root.Window.window
                    if (!win || !root.visible) return
                    var f = win.activeFocusItem
                    for (var p = f; p; p = p.parent) if (p === rows) { f = null; break }
                    if (!f || f === win.contentItem || (typeof frame !== "undefined" && f === frame)) root.forceActiveFocus()
                })
            }
            Component.onDestruction: if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.pop(pop)

            // A reveal: the list sits where it will stay and a window over it opens from the edge
            // that faces the pill, uncovering the rows in place (nothing scales or moves)
            contentItem: Item {
              Item {
                id: reveal
                clip: true
                width: parent.width
                height: pop.height * pop.grow
                y: pop.up ? parent.height - height : 0
              Corner {
                id: panel
                width: reveal.width; height: pop.height
                y: pop.up ? reveal.height - pop.height : 0
                // A named Dropdown names its list "<name>-popup" and rows "<name>-option-<i>",
                // for a --drive script; the popup lives under the window's overlay, not here.
                objectName: root.objectName !== "" ? root.objectName + "-popup" : ""
                radius: theme.radiusTile
                smoothing: theme.cornerSmoothing
                color: theme.glassFloat
                borderColor: theme.lineStrong
                borderWidth: 1
                highlight: theme.glassHighlight
                ListView {
                    id: rows
                    anchors.fill: parent
                    anchors.margins: pop.inset
                    clip: true
                    model: root.options
                    currentIndex: pop.hi
                    keyNavigationEnabled: false
                    boundsBehavior: Flickable.StopAtBounds
                    // Past eight rows the list scrolls, natively, with the thin bar
                    QC.ScrollBar.vertical: ThinScrollBar {}
                    WheelStep { flick: rows }
                    function move(to) { pop.hi = Math.max(0, Math.min(root.options.length - 1, to)); positionViewAtIndex(pop.hi, ListView.Contain) }
                    Keys.onUpPressed: move(pop.hi - 1)
                    Keys.onDownPressed: move(pop.hi + 1)
                    Keys.onPressed: function(e) {
                        if (e.key === Qt.Key_PageUp) { move(pop.hi - 8); e.accepted = true }
                        else if (e.key === Qt.Key_PageDown) { move(pop.hi + 8); e.accepted = true }
                        else if (e.key === Qt.Key_Home) { move(0); e.accepted = true }
                        else if (e.key === Qt.Key_End) { move(root.options.length - 1); e.accepted = true }
                    }
                    Keys.onReturnPressed: root.pick(pop.hi)
                    Keys.onEnterPressed: root.pick(pop.hi)
                    Keys.onSpacePressed: root.pick(pop.hi)
                    // Tab out of an open list closes it rather than walking the page behind it
                    Keys.onTabPressed: pop.close()
                    Keys.onBacktabPressed: pop.close()
                    delegate: Item {
                        id: slot
                        required property int index
                        required property var modelData
                        readonly property bool ruled: pop.rule > 0 && index === root.dividerAfter
                        width: rows.width
                        height: pop.rowHeight + (ruled ? pop.rule : 0)
                        Rectangle {
                            visible: slot.ruled
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.leftMargin: theme.space(3)
                            anchors.rightMargin: theme.space(3)
                            y: pop.rowHeight + (pop.rule - 1) / 2
                            height: 1
                            color: theme.lineStrong
                        }
                        Corner {
                            objectName: root.objectName !== "" ? root.objectName + "-option-" + slot.index : ""
                            width: parent.width
                            height: pop.rowHeight
                            radius: theme.radiusInner(pop.inset)
                            smoothing: theme.cornerSmoothing
                            color: slot.index === root.index ? (slot.index === pop.hi ? theme.accentSoftHover : theme.accentSoft) : slot.index === pop.hi ? theme.floatHover : "transparent"
                            Label {
                                anchors.left: parent.left
                                anchors.leftMargin: theme.space(3)
                                anchors.right: parent.right
                                anchors.rightMargin: theme.space(3)
                                anchors.verticalCenter: parent.verticalCenter
                                text: String(slot.modelData)
                                elide: Text.ElideRight
                                role: "ui"
                                color: slot.index === root.index ? theme.accentInk : theme.text
                            }
                            PressArea {
                                // The list owns Up, Down and Return; its rows are not Tab stops
                                takesFocus: false
                                ring: false
                                Accessible.role: Accessible.MenuItem
                                Accessible.name: String(slot.modelData)
                                Accessible.checkable: true
                                Accessible.checked: slot.index === root.index
                                anchors.fill: parent
                                onEntered: pop.hi = slot.index
                                onActivated: root.pick(slot.index)
                            }
                        }
                    }
                }
              }
              }
            }
        }
    }
}
