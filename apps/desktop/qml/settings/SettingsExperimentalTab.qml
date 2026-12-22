// Experimental: features that work but are not finished, shown once "Experimental features"
// is on in Advanced. Profiles (#562): every person the host answers with a profile of their
// own, with the devices it serves them and the trackers they connected, and on a computer
// tagged in the tailnet's ACLs the pick of whose computer this is (#663).
//
// The devices are tailnet devices. LAN-paired devices (#557, #558) count here once a paired
// device carries a profile: the core adds them to `devices` in `ListProfiles`, and this tab
// needs no change.
import QtQuick
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-section-experimental")

    property var profiles: []
    property bool tagged: false
    property var users: []
    property string ownerUser: ""
    function reload() {
        var r = Door.call("ListProfiles", {})
        if (r.error) { frame.fail(r.error, tab.reload); return }
        profiles = r.reply.profiles
        tagged = r.reply.tagged
        users = r.reply.users
        ownerUser = r.reply.owner_user
    }
    function pickOwner(i) {
        var user = i === 0 ? "" : tab.users[i - 1].id
        var r = Door.call("SetTailnetOwner", { user: user })
        if (r.error) frame.fail(r.error, function() { tab.pickOwner(i) })
        tab.reload()
    }
    function profileLine(p) {
        var parts = []
        if (p.login && p.login !== p.name) parts.push(p.login)
        parts.push(words.t("settings-experimental-profile-devices", { count: p.devices }))
        var trackers = []
        if (p.anilist) trackers.push("AniList") // i18n: none
        if (p.mal) trackers.push("MyAnimeList") // i18n: none
        parts.push(trackers.length === 2 ? words.t("frame-delete-and", { first: trackers[0], second: trackers[1] })
                   : trackers.length === 1 ? trackers[0] : words.t("settings-experimental-profile-no-trackers"))
        return words.join(parts)
    }

    Component.onCompleted: reload()
    Connections {
        target: Door
        function onTailnetDevicesChanged(devices, people) { tab.reload() }
        function onTrackersChanged() { tab.reload() }
    }

    Panel {
        objectName: "experimental-profiles"
        title: words.t("settings-experimental-profiles")
        SettingRow {
            objectName: "experimental-owner"
            visible: tab.tagged
            label: words.t("settings-experimental-owner")
            Dropdown {
                objectName: "experimental-owner-pick"
                options: [words.t("settings-experimental-owner-nobody")].concat(tab.users.map(function(u) { return u.name }))
                index: 1 + tab.users.map(function(u) { return u.id }).indexOf(tab.ownerUser)
                onPicked: function(i) { tab.pickOwner(i) }
            }
        }
        SettingGrid {
            Repeater {
                model: tab.profiles
                SettingAct {
                    required property var modelData
                    clickable: false
                    icon: "user"
                    loud: modelData.owner
                    label: modelData.name || words.t("settings-phone-own-profile")
                    line: words.join([modelData.owner && modelData.name !== "" ? words.t("settings-phone-own-profile") : "", tab.profileLine(modelData)].filter(Boolean))
                    redactLabel: true; redactLine: true
                }
            }
        }
    }
}
