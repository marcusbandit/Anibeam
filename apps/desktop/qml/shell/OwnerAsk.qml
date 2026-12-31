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

    function take(b) { tagged = !!b.tagged; users = b.users || [] }
    // The tailnet is asked only while this computer shares; the fresh read comes as an event.
    // Tailscale may start after Anibeam, so it is asked again with each change to the sharing
    // until it says the computer is tagged
    function follow(status) {
        if (status.enabled && !tagged) {
            var r = Door.call("ListTailnetDevices", {})
            if (!r.error) take(r.reply)
        }
        sharing = status.enabled
    }
    readonly property var names: frame.userNames(users)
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
        // Privacy mode hides the names until they are asked for, and nobody is picked unread
        PrivacyBlur {
            id: veil
            objectName: "owner-ask-names"
            width: body.width
            height: people.implicitHeight
            Flow {
                id: people
                width: veil.width
                spacing: theme.space(2)
                Repeater {
                    model: root.users
                    Button {
                        required property var modelData
                        required property int index
                        readonly property string name: root.names[index] || ""
                        objectName: "owner-ask-user"
                        icon: "user"
                        text: veil.blurred ? veil.mask(name) : name
                        onClicked: root.pick(modelData.id)
                    }
                }
            }
        }
    }
}
