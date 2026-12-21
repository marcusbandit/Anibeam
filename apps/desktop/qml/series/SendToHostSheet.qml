// Send to host (#1779): one episode of this device goes to a host this device reads, from the
// episode row's right-click menu. Its progress always goes; Copy the file sends the file too,
// straight to the host, so it then lives in both places. Copy starts on unless the host holds
// the episode already. Send starts the core's job and the sheet closes: the activity column
// shows how far the copy got, and a toast says when the host has it.
import QtQuick
import com.marcusrosado.Anibeam

Sheet {
    id: root
    objectName: "send-to-host-sheet"
    kind: "sheet"
    focusBack: "prev"
    property var file: ({})
    property string rowTitle: ""
    // The host it goes to, as `ListTargets` gives it: { id, device }
    property var host: ({ id: "", device: "" })
    property bool copy: true
    property var error: null
    readonly property real pad: theme.space(6)

    function openFor(ep, title, host) {
        root.file = ep || {}
        root.rowTitle = title || ""
        root.host = host
        root.error = null
        // The host holds this episode already: the progress is what is worth sending
        var places = (ep && ep.places) || []
        root.copy = !places.some(function(p) { return p.holder === "Host" && p.device === host.device })
        root.present()
        sendButton.forceActiveFocus()
    }
    function send() {
        var r = Door.call("SendToHost", { file: Number(root.file.file), to: { holder: "Host", id: root.host.id, device: root.host.device }, copy: root.copy })
        if (r.error) { root.error = r.error; return }
        frame.sendingToHost(r.reply.job, root.host.device)
        root.close()
    }
    function step(dir) {
        var stops = [closeButton, copySwitch, cancelButton, sendButton].filter(function(b) { return b.visible && b.enabled })
        var at = -1
        for (var i = 0; i < stops.length; i++) if (stops[i].activeFocus) at = i
        var next = at < 0 ? (dir > 0 ? 0 : stops.length - 1) : (at + dir + stops.length) % stops.length
        stops[next].forceActiveFocus(dir > 0 ? Qt.TabFocusReason : Qt.BacktabFocusReason)
    }

    panelWidth: fitWidth(theme.space(130))
    panelHeight: fitHeight(body.implicitHeight + root.pad * 2)
    // Tab is caught on each stop too: the focus chain moves on from the item that has the
    // focus before the sheet hears the key
    Keys.onTabPressed: function(e) { root.step(1); e.accepted = true }
    Keys.onBacktabPressed: function(e) { root.step(-1); e.accepted = true }
    Keys.onEscapePressed: root.close()
    Keys.onReturnPressed: root.send()
    Keys.onEnterPressed: root.send()
    Keys.onPressed: function(e) { e.accepted = true }

    Column {
        id: body
        x: root.pad; y: root.pad
        width: panel.width - root.pad * 2
        spacing: theme.space(5)

        Item {
            width: parent.width
            height: Math.max(head.implicitHeight, closeButton.height)
            Label {
                id: head
                objectName: "send-to-host-title"
                width: parent.width - closeButton.width - theme.space(4)
                anchors.verticalCenter: parent.verticalCenter
                text: words.t("send-to-host-title", { episode: root.rowTitle, device: root.host.device })
                role: "heading"
                wrapMode: Text.Wrap
            }
            Button {
                id: closeButton
                Keys.onTabPressed: function(e) { root.step(1); e.accepted = true }
                Keys.onBacktabPressed: function(e) { root.step(-1); e.accepted = true }
                objectName: "send-to-host-close"
                anchors.right: parent.right
                anchors.top: parent.top
                flat: true
                icon: "x"
                text: ""
                accessibleName: words.t("action-close")
                onClicked: root.close()
            }
        }

        // What goes: the progress always, the file when the switch is on
        Column {
            width: parent.width
            spacing: theme.space(3)
            Row {
                spacing: theme.space(4)
                Item {
                    width: copySwitch.width; height: theme.space(6)
                    Icon { anchors.centerIn: parent; glyph: "check"; size: theme.space(4.5); color: theme.accent }
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: words.t("send-to-host-progress")
                    role: "title"; font.pointSize: theme.typeNormal
                }
            }
            Item {
                width: parent.width
                height: Math.max(copySwitch.height, copyLabel.implicitHeight, theme.hitMin)
                PressArea {
                    anchors.fill: parent
                    takesFocus: false; ring: false
                    Accessible.ignored: true
                    onActivated: copySwitch.toggle()
                }
                Switch {
                    id: copySwitch
                    Keys.onTabPressed: function(e) { root.step(1); e.accepted = true }
                    Keys.onBacktabPressed: function(e) { root.step(-1); e.accepted = true }
                    objectName: "send-to-host-copy"
                    anchors.verticalCenter: parent.verticalCenter
                    accessibleName: copyLabel.text
                    checked: root.copy
                    onToggled: function(on) { root.copy = on; root.error = null }
                }
                Label {
                    id: copyLabel
                    anchors.left: copySwitch.right; anchors.leftMargin: theme.space(4)
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: words.t("send-to-host-copy")
                    role: "title"; font.pointSize: theme.typeNormal
                    elide: Text.ElideRight
                }
            }
        }

        ErrorLine {
            objectName: "send-to-host-error"
            width: parent.width
            text: root.error ? frame.errorText(root.error) : ""
        }

        Item {
            width: parent.width
            height: theme.controlHeight
            Row {
                anchors.right: parent.right
                spacing: theme.space(2)
                Button {
                    id: cancelButton
                    Keys.onTabPressed: function(e) { root.step(1); e.accepted = true }
                    Keys.onBacktabPressed: function(e) { root.step(-1); e.accepted = true }
                    objectName: "send-to-host-cancel"
                    flat: true
                    msg: "action-cancel"
                    onClicked: root.close()
                }
                Button {
                    id: sendButton
                    Keys.onTabPressed: function(e) { root.step(1); e.accepted = true }
                    Keys.onBacktabPressed: function(e) { root.step(-1); e.accepted = true }
                    objectName: "send-to-host-send"
                    primary: true
                    icon: "send"
                    msg: "send-to-host-send"
                    onClicked: root.send()
                }
            }
        }
    }
}
