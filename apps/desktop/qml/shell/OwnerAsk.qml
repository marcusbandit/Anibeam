// Whose computer this is (#1830). One that is tagged in the tailnet belongs to nobody there,
// so while it shares and nobody is picked the host lets other devices read its library and
// no more. One island at the top centre, like a pairing, with a button per person the tailnet
// names. The x puts it away for good: Settings, Advanced holds the same pick.
// The same island says so when Tailscale's status cannot be read, which leaves the devices as
// little and has nobody to pick. The x puts that away until it is read again.
import QtQuick
import QtQuick.Controls.Basic as QC
import QtCore
import com.marcusrosado.Anibeam

Frost {
    id: root
    objectName: "owner-ask"
    readonly property bool asking: sharing && tagged && users.length > 0 && !Door.preferences.tailnet_owner && !kept.putAway
    readonly property bool telling: !asking && unread !== "" && !kept.told
    visible: !held && (asking || telling)
    radius: theme.radiusTile
    readonly property real pad: theme.space(4)
    width: Math.min(parent ? parent.width - theme.space(8) : theme.space(120), theme.space(104))
    height: body.implicitHeight + pad * 2

    // Something on screen it should wait for
    property bool held: false
    property bool sharing: false
    property bool tagged: false
    // What the host says while the status cannot be read
    property string unread: ""
    // Each a TailnetPerson: { id, name, login, ... }
    property var users: []

    Settings {
        id: kept
        location: Shell.settingsUrl
        category: "owner-ask"
        property bool putAway: false
        property bool told: false
    }

    function take(b) {
        tagged = !!b.tagged
        users = b.users || []
        // The status was read, so the next time it cannot be is news
        if ((b.devices || []).length > 0) kept.told = false
    }
    // The tailnet is asked only while this computer shares; the fresh read comes as an event.
    // Tailscale may start after Anibeam, so it is asked again with each change to the sharing
    // until it says the computer is tagged
    function follow(status) {
        if (status.enabled && !tagged) {
            var r = Door.call("ListTailnetDevices", {})
            if (!r.error) take(r.reply)
        }
        sharing = status.enabled
        unread = status.unread ? status.message : ""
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
                text: root.telling ? root.unread : words.t("owner-ask-question")
                role: "ui"
                wrapMode: Text.Wrap
            }
            Button {
                id: away
                objectName: "owner-ask-later"
                anchors.right: parent.right
                flat: true
                icon: "x"
                onClicked: if (root.telling) kept.told = true; else kept.putAway = true
                Tooltip { msg: "action-close" }
            }
        }
        // Privacy mode hides the names until they are asked for, and nobody is picked unread
        PrivacyBlur {
            id: veil
            objectName: "owner-ask-names"
            visible: root.asking
            width: body.width
            height: list.height
            // A big tailnet names more people than the window has room for
            Flickable {
                id: list
                objectName: "owner-ask-list"
                width: veil.width
                height: Math.min(contentHeight, root.parent ? root.parent.height / 2 : contentHeight)
                contentWidth: width
                contentHeight: people.implicitHeight
                interactive: contentHeight > height
                clip: interactive
                boundsBehavior: Flickable.StopAtBounds
                QC.ScrollBar.vertical: ThinScrollBar {}
                WheelStep { id: wheel; flick: list }
                // Tab may land on a name out of view
                function reveal(it) {
                    var top = it.y, bottom = it.y + it.height
                    if (top < wheel.target) wheel.scrollTo(top)
                    else if (bottom > wheel.target + height) wheel.scrollTo(bottom - height)
                }
                Flow {
                    id: people
                    // Clear of the scroll bar
                    width: list.width - theme.space(3)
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
                            onActiveFocusChanged: if (activeFocus) list.reveal(this)
                            onClicked: root.pick(modelData.id)
                        }
                    }
                }
            }
        }
    }
}
