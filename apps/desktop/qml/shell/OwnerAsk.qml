// Whose computer this is (#1830). One that is tagged in the tailnet belongs to nobody there,
// so while it shares and nobody is picked the host lets other devices read its library and
// no more. One island at the top centre, like a pairing, with a button per person the tailnet
// names. The x puts it away for good: Settings, Advanced holds the same pick.
import QtQuick
import QtCore
import com.marcusrosado.Anibeam

Frost {
    id: root
    objectName: "owner-ask"
    visible: !held && sharing && tagged && users.length > 0 && !Door.preferences.tailnet_owner && !kept.putAway
    radius: theme.radiusTile
    readonly property real pad: theme.space(4)
    width: Math.min(parent ? parent.width - theme.space(8) : theme.space(120), theme.space(104))
    height: body.implicitHeight + pad * 2

    // Something on screen it should wait for
    property bool held: false
    property bool sharing: false
    property bool tagged: false
    // Each a TailnetPerson: { id, name, login, ... }
    property var users: []

    Settings {
        id: kept
        location: Shell.settingsUrl
        category: "owner-ask"
        property bool putAway: false
    }
    PrivacyBlur { id: veil; visible: false }

    function take(b) { tagged = !!b.tagged; users = b.users || [] }
    // The tailnet is asked only while this computer shares; the fresh read comes as an event
    function follow(status) {
        if (status.enabled && !sharing) {
            var r = Door.call("ListTailnetDevices", {})
            if (!r.error) take(r.reply)
        }
        sharing = status.enabled
    }
    // Two people of one name are told apart by their login
    function nameOf(p) {
        var same = users.filter(function(q) { return q.name === p.name }).length > 1
        return same && p.login ? p.login : p.name
    }
    function pick(id) {
        var r = Door.call("SetTailnetOwner", { user: id })
        if (r.error) frame.fail(r.error, function() { root.pick(id) })
    }
    Component.onCompleted: { var r = Door.call("GetHost", {}); if (!r.error) follow(r.reply.status) }
    Connections {
        target: Door
        function onHostChanged(status) { root.follow(status) }
        function onEvent(envelope) { if (envelope.kind === "TailnetDevicesChanged") root.take(envelope.body) }
    }

    Column {
        id: body
        x: root.pad; y: root.pad
        width: root.width - root.pad * 2
        spacing: theme.space(3)
        Item {
            width: body.width
            height: Math.max(question.implicitHeight, away.height)
            Label {
                id: question
                objectName: "owner-ask-text"
                anchors.verticalCenter: parent.verticalCenter
                width: away.x - theme.space(3)
                msg: "owner-ask-question"
                role: "ui"
                wrapMode: Text.Wrap
            }
            Button {
                id: away
                objectName: "owner-ask-later"
                anchors.right: parent.right
                flat: true
                icon: "x"
                onClicked: kept.putAway = true
                Tooltip { msg: "action-close" }
            }
        }
        Flow {
            width: body.width
            spacing: theme.space(2)
            Repeater {
                model: root.users
                Button {
                    required property var modelData
                    objectName: "owner-ask-user"
                    icon: "user"
                    text: veil.privacyOn ? veil.mask(root.nameOf(modelData)) : root.nameOf(modelData)
                    onClicked: root.pick(modelData.id)
                }
            }
        }
    }
}
