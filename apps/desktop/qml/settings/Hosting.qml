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
    property var state: ({ background: false, enabled: false, active: "", service: "", linger: false, error: "", changed: false })
    property var devices: []
    // Where a change is going while it is on its way: 1 on, 0 off, -1 none
    property int pending: -1
    // The way the last change went, for Try again and the failure line
    property bool lastWant: true
    property bool read: false
    // Reads left while an enabled unit sits inactive after a change, so one stopped by hand
    // is not read forever; `activating` keeps being read until it lands on active or failed
    property int settleLeft: 0

    readonly property bool sharing: !!Door.preferences.share_over_tailscale
    // A host service this switch did not start (`anibeam-cli serve` by hand) holds the
    // library: the host is on, and only that service turns it off. While our enabled unit
    // is stopped, a service that answers is someone else's. A unit of ours that failed stays
    // ours, so its failure shows with a Try again that works.
    readonly property bool outside: state.service !== ""
        && !(state.background && state.enabled && state.active !== "inactive" && state.active !== "deactivating")
    // The window shares whenever the preference says so, unit or not
    readonly property bool on: pending >= 0 ? pending === 1 : outside || sharing || (state.background && state.enabled)
    // The switch waits for the first read: before it, nothing says whether a unit can start
    readonly property bool ready: read && pending < 0 && !outside
    readonly property bool failed: state.error !== "" || (state.background && state.enabled && state.active === "failed")
    // An enabled unit that stopped (by hand, or a clean exit) and is past settling: it will
    // not come back by itself, so it says so and offers Try again
    readonly property bool stopped: pending < 0 && settleLeft === 0 && state.background && state.enabled
        && state.active === "inactive" && state.service === ""
    readonly property bool running: state.background && state.enabled ? state.active === "active" : on
    readonly property string stateLine: pending === 1 ? words.t("settings-host-starting")
        : pending === 0 ? words.t("settings-host-stopping")
        : failed ? words.t(lastWant ? "settings-host-failed" : "settings-host-stop-failed",
            { reason: state.error !== "" ? state.error : words.t("settings-host-failed-unknown") })
        : !on ? ""
        : stopped ? words.t("settings-phone-not-running")
        : outside ? words.t("settings-phone-running")
        : !(state.background && state.enabled) ? words.t("settings-host-on-while-open")
        : running ? (state.linger ? words.t("settings-host-running") : words.t("settings-host-running-session"))
        : words.t("settings-host-starting")
    // Why an on host has no address yet (Tailscale down, the port taken), or answers the
    // devices as nobody's, in the host's words
    readonly property string waiting: on && pending < 0 && (host.urls.length === 0 || host.unread) ? (host.message || "") : ""
    // The devices the host answers, those online first
    readonly property var reach: devices.filter(function(d) { return d.trusted && !d.nobody })
        .sort(function(a, b) { return (b.online ? 1 : 0) - (a.online ? 1 : 0) || a.name.localeCompare(b.name) })
    // The MagicDNS address when Tailscale gave one, which is the last
    readonly property string address: host.enabled && host.urls.length > 0 ? host.urls[host.urls.length - 1] : ""

    // The same as a person types it on the phone: no scheme, and nothing for a host told to
    // listen everywhere (ANIBEAM_HOST_BIND), whose address reaches nobody
    readonly property string typedAddress: {
        var bare = address.replace(/^https?:\/\//, "")
        return /^(0\.0\.0\.0|\[::\])(:|$)/.test(bare) ? "" : bare
    }

    function reloadHost() { var r = Door.call("GetHost", {}); if (!r.error) host = r.reply.status }
    function reloadDevices() { var r = Door.call("ListTailnetDevices", {}); if (!r.error) devices = r.reply.devices }
    function reload() { reloadHost(); reloadDevices(); Shell.readHosting() }
    function setHost(want) {
        if (!ready) return
        // Read before `pending` moves `on`: only a switch that was off turns streaming on
        var fromOff = !on
        lastWant = want
        pending = want ? 1 : 0
        // Switching on from off turns streaming on too; a restart while on (Try again on a
        // stopped or failed unit) leaves Stream episodes as the person set it
        var prefs = !want ? { share_over_tailscale: false }
            : !fromOff ? { share_over_tailscale: true }
            : { share_over_tailscale: true, stream_over_tailscale: true }
        // A failed save retries the whole change, unit included, not the preferences alone
        // (onboarding's own Hosting may be gone by the time the toast's Try again is clicked)
        // Captured as values: once this Hosting is gone its ids no longer resolve
        var self = root, f = frame
        var r = f.setPrefs(prefs, function() {
            if (Qt.isQtObject(self) && self.ready) self.setHost(want)
            else f.setPrefs(prefs, true)
        })
        if (r && r.error) { pending = -1; return }
        if (state.background) { settleLeft = 8; Shell.setHosting(want) }
        else { pending = -1; reloadHost() }
    }
    function deviceIcon(d) {
        var os = String(d.os).toLowerCase()
        return os === "android" || os === "ios" ? "smartphone" : "monitor" // i18n: none
    }

    property Connections shellLink: Connections {
        target: Shell
        function onHostingRead(json) {
            var s = JSON.parse(json)
            // A read that set off before a change would end it early: only the change's own
            // answer ends it
            if (root.pending >= 0 && !s.changed) return
            root.state = s
            // Settled: a later stop by hand reads as stopped at once, not after the countdown
            if (s.active === "active" || s.active === "failed") root.settleLeft = 0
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
    // systemd is a beat behind `enable --now`: read a few more times after a change
    property Timer settle: Timer {
        interval: 1500
        repeat: true
        running: root.pending < 0 && root.state.background && root.state.enabled
            && (root.state.active === "activating" || root.state.active === "deactivating"
                || (root.state.active === "inactive" && root.settleLeft > 0))
        onTriggered: { if (root.state.active === "inactive") root.settleLeft--; Shell.readHosting() }
    }
}
