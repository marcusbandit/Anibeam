// The Host switch's state and its one action (#1777), shared by Settings, Connections
// (`HostPanel.qml`) and the first-run step. On, it turns on Share over Tailscale and Stream
// episodes and, where the desktop can (Linux with a systemd user manager), starts the host
// service as a user unit that keeps running after logout (`hosting.rs`, through
// Shell.setHosting). Off turns sharing and the unit off again. Elsewhere it shares while the
// window is open, and `stateLine` says so.
import QtQuick
import com.marcusrosado.Anibeam

QtObject {
    id: root
    property var host: ({ enabled: false, urls: [], message: "" })
    property var state: ({ background: false, enabled: false, active: "", service: "", linger: false, error: "" })
    property var devices: []
    // Where a change is going while it is on its way: 1 on, 0 off, -1 none
    property int pending: -1
    property bool read: false

    readonly property bool sharing: !!Door.preferences.share_over_tailscale
    readonly property bool on: pending >= 0 ? pending === 1 : state.background ? state.enabled : sharing
    readonly property bool failed: state.error !== "" || (state.background && state.enabled && state.active === "failed")
    readonly property bool running: state.background ? state.active === "active" : sharing
    readonly property string stateLine: pending === 1 ? words.t("settings-host-starting")
        : pending === 0 ? words.t("settings-host-stopping")
        : failed ? words.t("settings-host-failed", { reason: state.error !== "" ? state.error : words.t("settings-host-failed-unknown") })
        : !on ? ""
        : !state.background ? words.t("settings-host-on-while-open")
        : running ? (state.linger ? words.t("settings-host-running") : words.t("settings-host-running-session"))
        : words.t("settings-host-starting")
    // The devices the host answers, those online first
    readonly property var reach: devices.filter(function(d) { return d.trusted && !d.nobody })
        .sort(function(a, b) { return (b.online ? 1 : 0) - (a.online ? 1 : 0) || a.name.localeCompare(b.name) })
    // The MagicDNS address when Tailscale gave one, which is the last
    readonly property string address: host.enabled && host.urls.length > 0 ? host.urls[host.urls.length - 1] : ""

    function reloadHost() { var r = Door.call("GetHost", {}); if (!r.error) host = r.reply.status }
    function reloadDevices() { var r = Door.call("ListTailnetDevices", {}); if (!r.error) devices = r.reply.devices }
    function reload() { reloadHost(); reloadDevices(); Shell.readHosting() }
    function setHost(want) {
        pending = want ? 1 : 0
        var prefs = want ? { share_over_tailscale: true, stream_over_tailscale: true } : { share_over_tailscale: false }
        var r = frame.setPrefs(prefs, true)
        if (r && r.error) { pending = -1; return }
        if (state.background) Shell.setHosting(want)
        else { pending = -1; reloadHost() }
    }
    function deviceIcon(d) {
        var os = String(d.os).toLowerCase()
        return os === "android" || os === "ios" ? "smartphone" : "monitor" // i18n: none
    }

    property Connections shellLink: Connections {
        target: Shell
        function onHostingRead(json) {
            root.state = JSON.parse(json)
            root.read = true
            root.pending = -1
            root.reloadHost()
        }
    }
    property Connections doorLink: Connections {
        target: Door
        function onHostChanged(status) { root.host = status }
        function onTailnetDevicesChanged(devices, people) { root.devices = devices }
    }
    // systemd is a beat behind `enable --now`: read again until the unit has settled
    property Timer settle: Timer {
        interval: 1500
        repeat: true
        running: root.pending < 0 && root.state.background && root.state.enabled
            && (root.state.active === "activating" || root.state.active === "inactive")
        onTriggered: Shell.readHosting()
    }
}
