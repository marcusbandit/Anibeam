// The one confirmation every removal on the downloads page goes through: a small sheet by
// the button that asked, saying what always goes, with up to two check marks for what can
// go with it. Unsubscribing always takes the feed and its rule; "Also remove the torrents"
// takes the client's torrents (the files stay); "Also delete the files" moves the files to
// the trash and takes the torrents with it, so ticking it ticks and locks the first. Without
// a subscription the base is the torrents and only the files can be added. Files on this
// computer go to the trash, on their own drive; a torrent client on another computer deletes
// its own for good, and `filesText` then says so.
//
// Opened through frame.askRemoval(anchor, spec, done). `spec`: { heading, base, rule (bool),
// names, torrentCount, canFiles, filesText, filesOn, choices, picked }; `done` gets { torrents,
// files, picked }. `names` lists what goes when it is several. `choices` ({ text } each) is a
// list to pick one from, such as the subscription of a show that stays while the others go
// (#1496); `picked` is the one picked first, and Up and Down move it. With no choices the
// arrows, Page Up, Page Down, Home and End scroll the names. A click outside,
// Escape or Cancel closes it without a word; Return confirms.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Item {
    id: root
    anchors.fill: parent
    visible: false
    property var spec: ({})
    property var done: null
    // What held the keyboard before the sheet took it, to hand it back
    property Item prevFocus: null
    property bool torrents: false
    property bool files: false
    property int picked: 0
    readonly property var choices: spec.choices || []
    // Where the asking button sat when the sheet opened, in the sheet's own coordinates: the
    // sheet is placed again whenever its height settles, and the button may be gone by then.
    property var anchorRect: null
    readonly property bool rule: spec.rule === true
    readonly property int torrentCount: spec.torrentCount || 0
    readonly property bool canTorrents: rule && torrentCount > 0
    readonly property bool canFiles: spec.canFiles === true
    readonly property string confirmText: {
        if (spec.confirmText) return spec.confirmText
        if (rule) return files ? words.t("remove-unsubscribe-delete") : torrents ? words.t("remove-unsubscribe-torrents") : words.t("remove-unsubscribe")
        return files ? words.t("remove-delete-files") : words.t("remove-torrents", { count: torrentCount })
    }

    function openAt(anchor, s, cb) {
        root.spec = s || {}
        root.done = cb
        root.torrents = false
        root.files = s && s.filesOn === true
        root.picked = s && s.picked >= 0 ? s.picked : 0
        root.prevFocus = frame.hostWindow ? frame.hostWindow.activeFocusItem : null
        if (anchor) {
            var p = anchor.mapToItem(root, 0, 0)
            root.anchorRect = { x: p.x, y: p.y, width: anchor.width, height: anchor.height }
        } else root.anchorRect = null
        namesWheel.stop()
        namesPane.contentY = 0
        root.visible = true
        panel.place()
        frame.escapeStack.push("sheet", root)
        panel.forceActiveFocus()
    }
    function close() {
        if (!root.visible) return
        root.visible = false
        root.done = null
        frame.escapeStack.pop(root)
        frame.focusPage(root, root.prevFocus)
        root.prevFocus = null
    }
    // Without a subscription the torrents are what goes, ticked or not; the check that adds
    // them is only there beside a subscription.
    function confirm() {
        var cb = root.done, choice = { torrents: !root.rule || root.torrents || root.files, files: root.files, picked: root.picked }
        root.close()
        if (cb) cb(choice)
    }

    // A press anywhere else closes it, and stops there
    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: root.close(); onWheel: function(w) { root.close(); w.accepted = false } }

    Frost {
        id: panel
        width: Math.min(theme.space(120), root.width - theme.space(8))
        height: body.implicitHeight + theme.space(5) * 2
        radius: theme.radiusTile
        focus: true
        Keys.onReturnPressed: root.confirm()
        Keys.onEnterPressed: root.confirm()
        Keys.onEscapePressed: root.close()
        Keys.onPressed: function(e) {
            // A Mac's arrows, and the keypad's, come with the keypad flag
            if ((e.modifiers & ~Qt.KeypadModifier) !== Qt.NoModifier) return
            var k = e.key
            if (root.choices.length) {
                if (k !== Qt.Key_Up && k !== Qt.Key_Down) return
                root.picked = Math.max(0, Math.min(root.choices.length - 1, root.picked + (k === Qt.Key_Up ? -1 : 1)))
            } else {
                var paged = namesPane.height - theme.space(10)
                var to = k === Qt.Key_Down ? namesWheel.target + namesWheel.notch
                       : k === Qt.Key_Up ? namesWheel.target - namesWheel.notch
                       : k === Qt.Key_PageDown ? namesWheel.target + paged
                       : k === Qt.Key_PageUp ? namesWheel.target - paged
                       : k === Qt.Key_Home ? 0
                       : k === Qt.Key_End ? namesPane.contentHeight
                       : undefined
                if (to === undefined || !namesPane.visible) return
                namesWheel.scrollTo(to)
            }
            e.accepted = true
        }
        // Below the anchor, or above it when the window ends first; never over it unless
        // neither fits, and always wholly inside the window. Placed again when the height
        // settles: the Column reports its height only once it has laid out, so the first
        // placement can see a short sheet and pick a slot the real one runs out of.
        onHeightChanged: if (root.visible) place()
        function place() {
            var w = root.width, h = root.height, a = root.anchorRect, edge = theme.space(4)
            if (!a) { x = (w - width) / 2; y = Math.max(edge, (h - height) / 2); return }
            // From the anchor's left edge when the room is there, else ending at its right
            var left = a.x + width <= w - edge ? a.x : a.x + a.width - width
            x = Math.max(edge, Math.min(left, w - width - edge))
            var below = a.y + a.height + theme.space(2), above = a.y - height - theme.space(2)
            var top = below + height <= h - edge ? below : above >= edge ? above : h - height - edge
            y = Math.max(edge, top)
        }
        // A press inside stays inside, and so does a scroll: a touchpad's starts with a step of
        // nothing, which the names leave alone
        MouseArea { anchors.fill: parent; onWheel: function(w) { w.accepted = true } }

        Column {
            id: body
            x: theme.space(5)
            y: theme.space(5)
            width: parent.width - theme.space(10)
            spacing: theme.space(3)
            Label { width: parent.width; text: root.spec.heading || ""; role: "title"; font.pointSize: theme.typeNormal; wrapMode: Text.Wrap }
            Label { width: parent.width; visible: text !== ""; text: root.spec.base || ""; role: "ui"; color: theme.textDim; wrapMode: Text.Wrap }
            // Each one that goes, scrolled when they are many
            Flickable {
                id: namesPane
                objectName: "remove-sheet-names-pane"
                visible: goes.text !== ""
                width: parent.width
                height: Math.min(goes.implicitHeight, theme.space(60))
                contentHeight: goes.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                QC.ScrollBar.vertical: ThinScrollBar {}
                WheelStep { id: namesWheel; flick: namesPane }
                Label { id: goes; objectName: "remove-sheet-names"; width: parent.width - theme.space(3); text: (root.spec.names || []).join("\n"); role: "ui"; color: theme.text; wrapMode: Text.Wrap }
            }
            Repeater {
                model: root.choices
                Pick {
                    required property var modelData
                    required property int index
                    objectName: "remove-sheet-choice-" + index
                    text: modelData.text || ""
                    checked: root.picked === index
                    onToggled: root.picked = index
                }
            }
            Check {
                visible: root.canTorrents
                checked: root.torrents || root.files
                locked: root.files
                text: words.t(root.files ? "remove-also-torrents" : "remove-also-torrents-keep-files", { count: root.torrentCount })
                onToggled: root.torrents = !root.torrents
            }
            Check {
                objectName: "remove-sheet-files"
                visible: root.canFiles
                checked: root.files
                text: root.spec.filesText || ""
                onToggled: root.files = !root.files
            }
            Item {
                width: parent.width
                height: theme.controlHeight
                Row {
                    anchors.right: parent.right
                    spacing: theme.space(2)
                    Button { objectName: "remove-sheet-cancel"; text: root.spec.keepText || words.t("action-cancel"); flat: true; onClicked: root.close() }
                    Button { objectName: "remove-sheet-confirm"; text: root.confirmText; icon: root.files ? "trash-2" : root.rule ? "rss" : "x"; danger: true; onClicked: root.confirm() }
                }
            }
        }
    }

    // One of the choices: a round mark in the accent, since the picked one is what stays
    component Pick: Item {
        id: pick
        property bool checked: false
        property string text: ""
        signal toggled()
        width: parent ? parent.width : 0
        height: Math.max(ring.height, pickLine.implicitHeight) + theme.space(1)
        Rectangle {
            id: ring
            y: theme.space(0.25)
            width: theme.space(5); height: width
            radius: width / 2
            color: "transparent"
            border.color: pick.checked ? theme.accent : (pm.containsMouse ? theme.textDim : theme.lineStrong)
            border.width: 1
            Rectangle { visible: pick.checked; anchors.centerIn: parent; width: parent.width * 0.5; height: width; radius: width / 2; color: theme.accent }
        }
        Label {
            id: pickLine
            anchors.left: ring.right
            anchors.leftMargin: theme.space(2.5)
            anchors.right: parent.right
            text: pick.text; role: "ui"; color: theme.text; wrapMode: Text.Wrap
        }
        // Up and Down on the sheet move the pick, so the choices are no Tab stops of their own
        PressArea { id: pm; anchors.fill: parent; takesFocus: false; onActivated: pick.toggled(); Accessible.role: Accessible.RadioButton; Accessible.name: pick.text; Accessible.checkable: true; Accessible.checked: pick.checked }
    }

    // A check mark with its line
    component Check: Item {
        id: check
        property bool checked: false
        property bool locked: false
        property string text: ""
        signal toggled()
        width: parent ? parent.width : 0
        height: Math.max(box.height, checkLine.implicitHeight) + theme.space(1)
        opacity: locked ? theme.disabledOpacity : 1
        Rectangle {
            id: box
            y: theme.space(0.25)
            width: theme.space(5); height: width
            radius: theme.radiusSm
            color: check.checked ? theme.red : "transparent"
            border.color: check.checked ? theme.red : (cm.containsMouse ? theme.textDim : theme.lineStrong)
            border.width: 1
            Icon { visible: check.checked; anchors.centerIn: parent; glyph: "check"; size: theme.space(3.5); color: theme.inkOn(theme.red) }
        }
        Label {
            id: checkLine
            anchors.left: box.right
            anchors.leftMargin: theme.space(2.5)
            anchors.right: parent.right
            text: check.text; role: "ui"; color: theme.text; wrapMode: Text.Wrap
        }
        // A Tab stop: Space ticks it
        PressArea { id: cm; anchors.fill: parent; ringRadius: theme.radiusSm; enabled: !check.locked; onActivated: check.toggled(); Accessible.role: Accessible.CheckBox; Accessible.name: theme.nameNear(parent); Accessible.checkable: true; Accessible.checked: check.checked }
    }
}
