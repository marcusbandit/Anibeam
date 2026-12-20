// Connections: Discord (Rich Presence and blocked users) and the Host switch
// (`HostPanel.qml`, #1777). Tailscale addresses, people and trusted devices live in Advanced.
import QtQuick
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-connections-title")

    // ---- Discord
    property bool discordAvailable: false
    property bool presenceFailed: false
    property var discordProblem: null
    property bool discordConnected: false
    property var discordBlocked: []
    function setDiscord(on) {
        frame.setPrefs({ discord_presence: on }, true)
    }
    function readPresence() {
        var presence = Door.call("GetPresence", {})
        presenceFailed = !!presence.error
        if (!presence.error) { discordAvailable = presence.reply.available; discordConnected = presence.reply.connected; discordProblem = presence.reply.problem || null }
    }
    readonly property string discordState: !Door.preferences.discord_presence ? ""
        : discordProblem === "NoDiscord" ? words.t("settings-playback-discord-no-discord")
        : discordProblem && discordProblem.Refused ? words.t("settings-playback-discord-refused", { reason: discordProblem.Refused.message })
        : discordConnected ? words.t("settings-playback-discord-connected") : words.t("settings-playback-discord-not-connected")
    function readBlocked() {
        var r = Door.call("DiscordBlocked", {})
        if (!r.error) discordBlocked = r.reply.people || []
    }
    function clearBlocked() {
        var r = Door.call("DiscordUnblock", { user_id: null })
        if (r.error) { frame.fail(r.error); return }
        discordBlocked = r.reply.people || []
    }

    Component.onCompleted: { readPresence(); readBlocked() }
    Connections { target: Door; function onPresenceChanged() { tab.readPresence() } }

    Panel {
        title: "Discord" // i18n: none
        SettingRow { label: words.t("settings-playback-discord")
            status: tab.presenceFailed ? words.t("settings-playback-discord-check-failed")
                : !tab.discordAvailable ? words.t("settings-playback-discord-unavailable")
                : tab.discordState
            Row { spacing: theme.space(2)
                Button { visible: tab.presenceFailed; msg: "action-try-again"; icon: "refresh-cw"; flat: true; small: true; onClicked: tab.readPresence() }
                Switch { objectName: "settings-discord-switch"; enabled: tab.discordAvailable; opacity: enabled ? 1 : theme.disabledOpacity; checked: !!Door.preferences.discord_presence; onToggled: function(on) { tab.setDiscord(on) } } } }
        SettingRow { label: words.t("settings-playback-discord-blocked")
            visible: tab.discordAvailable
            status: tab.discordBlocked.map(function(p) { return p.name }).join(", ")
            redactStatus: tab.discordBlocked.length > 0
            Button { objectName: "settings-discord-unblock"; msg: "action-clear"; flat: true; small: true
                enabled: tab.discordBlocked.length > 0; opacity: enabled ? 1 : theme.disabledOpacity
                onClicked: tab.clearBlocked() } }
    }
    HostPanel {}
}
