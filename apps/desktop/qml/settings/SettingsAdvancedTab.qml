// Advanced: Usage log, Tailnet (Phone app host service, home network sharing, addresses,
// people, and trusted devices), Watch together relay, Developer options, and Setup & Help.
import QtQuick
import QtQuick.Dialogs
import QtCore
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-advanced-title")

    // ---- Usage log (#1532)
    property var usage: ({ text: "", days: 0, events: 0, enabled: true })
    property bool confirmingUsageClear: false
    property bool sendingUsage: false
    property real usageToken: -1
    property string lastUsageFile: ""
    readonly property string downloadsDir: Fmt.localPath(String(StandardPaths.writableLocation(StandardPaths.DownloadLocation)))
    function usageFile() { return tab.downloadsDir + "/anibeam-usage-" + new Date().toISOString().slice(0, 10) + ".json" } // i18n: none
    function loadUsage() { var r = Door.call("GetUsage", {}); if (!r.error) usage = r.reply.usage; return r }
    function setUsageLog(on) {
        frame.setPrefs({ usage_log: on }, function() { tab.setUsageLog(on) })
        tab.loadUsage()
    }
    function saveUsage(path, text) {
        var r = Door.call("ExportUsage", { path: path, text: text === undefined ? null : text })
        if (r.error) { frame.fail(r.error, function() { tab.saveUsage(path, text) }); return false }
        tab.loadUsage()
        return true
    }
    function previewUsage() {
        var r = tab.loadUsage()
        if (r.error) { frame.fail(r.error, tab.previewUsage); return }
        usagePreview.openWith(tab.usage.text)
    }
    function sendUsage() {
        var path = tab.usageFile()
        var shown = usagePreview.text
        if (!tab.saveUsage(path, shown)) return
        var t = frame.callAsync("SendUsage", { text: shown }, function(reply) {
            if (t !== tab.usageToken) return
            tab.usageToken = -1
            tab.sendingUsage = false
            usagePreview.close()
            tab.loadUsage()
            if (reply.error) frame.toast(words.t("settings-usage-send-failed", { error: reply.error.plain || reply.error.message || "" }))
            else frame.toast(words.t("settings-usage-sent"), 0, "", null, words.t("settings-usage-saved", { path: tab.lastUsageFile }))
        }, tab)
        if (t < 0) { frame.toast(words.t("settings-usage-send-not-started", { path: path })); return }
        tab.usageToken = t
        tab.sendingUsage = true
        tab.lastUsageFile = path
    }
    function clearUsage() {
        var r = Door.call("ClearUsage", {})
        if (r.error) { frame.fail(r.error, tab.clearUsage); return }
        tab.loadUsage()
        frame.toast(words.t("settings-usage-cleared"))
    }
    function path(url) { return Fmt.localPath(String(url)) }

    // ---- Tailnet / Phone app details
    property var host: ({ enabled: false, urls: [], message: "" })
    readonly property string enableCommand: "systemctl --user enable --now anibeam-host" // i18n: none
    property string service: ""
    property var devices: []
    property var people: []
    // Tagged in the tailnet's ACLs, so whose computer this is comes from a pick (#663) among
    // the people the tailnet names
    property bool tagged: false
    property var users: []
    readonly property string ownerUser: Door.preferences.tailnet_owner || ""
    function takeUsers(b) { tagged = !!b.tagged; users = b.users || [] }
    function pickOwner(i) { if (i !== ownerPick.index) setOwner(i === 0 ? "" : tab.users[i - 1].id) }
    function setOwner(id) {
        var r = Door.call("SetTailnetOwner", { user: id })
        if (r.error) frame.fail(r.error, function() { tab.setOwner(id) })
        reloadDevices()
    }
    function reloadHost() { var r = Door.call("GetHost", {}); if (r.error) frame.fail(r.error, tab.reloadHost); else host = r.reply.status }
    function reloadDevices() {
        var r = Door.call("ListTailnetDevices", {})
        if (r.error) return
        devices = r.reply.devices
        people = r.reply.people || []
        takeUsers(r.reply)
    }
    function setTrusted(device, on) {
        var r = Door.call("SetTailnetDeviceTrust", { device: device, trusted: on })
        if (r.error) frame.fail(r.error, function() { tab.setTrusted(device, on) })
        reloadDevices()
    }
    function deviceLine(d) {
        var names = { linux: "Linux", windows: "Windows", android: "Android", ios: "iOS", macos: "macOS", freebsd: "FreeBSD", openbsd: "OpenBSD" } // i18n: none
        var os = names[d.os.toLowerCase()] || d.os
        var parts = []
        if (os !== "") parts.push(os)
        parts.push(d.online ? words.t("settings-phone-online") : words.t("settings-phone-offline"))
        if (d.person) parts.push(d.person)
        if (d.nobody) parts.push(words.t("settings-phone-nobody"))
        else if (!d.trusted) parts.push(words.t("settings-phone-untrusted"))
        return words.join(parts)
    }
    function personLine(p) {
        var parts = []
        if (p.login && p.login !== p.name) parts.push(p.login)
        parts.push(words.t(p.owner ? "settings-phone-person-own-devices" : "settings-phone-person-devices", { count: p.devices }))
        return words.join(parts)
    }
    function readPhone() { reloadHost(); reloadDevices(); reloadPaired(); service = Shell.hostService() }

    // ---- Paired devices (#557)
    property var paired: []
    function reloadPaired() { var r = Door.call("ListPairedDevices", {}); if (!r.error) paired = r.reply.devices }
    function unpair(key) {
        var r = Door.call("UnpairDevice", { key: key })
        if (r.error) { frame.fail(r.error, function() { tab.unpair(key) }); return }
        paired = r.reply.devices
    }
    function pairedLine(d) {
        if (!d.paired_at) return ""
        return words.t("settings-paired-since", { date: Qt.formatDate(new Date(d.paired_at * 1000), Qt.locale().dateFormat(Locale.ShortFormat)) })
    }

    Component.onCompleted: loadUsage()
    // Once the page stands. A Timer goes with a page left at once; Qt.callLater would still run
    Timer { interval: 0; running: true; onTriggered: tab.readPhone() }
    Connections {
        target: Door
        function onTailnetDevicesChanged(devices, people) { tab.devices = devices; tab.people = people }
        function onHostChanged(status) { tab.host = status }
        function onEvent(envelope) {
            if (envelope.kind === "PairedDevicesChanged") tab.paired = envelope.body.devices
            else if (envelope.kind === "TailnetDevicesChanged") tab.takeUsers(envelope.body)
        }
    }

    Panel {
        objectName: "usage-log"
        title: words.t("settings-about-usage")
        SettingGrid {
            SettingFlip { objectName: "usage-keep"; icon: "activity"; label: words.t("settings-usage-keep"); checked: Door.preferences.usage_log !== false; onToggled: function(on) { tab.setUsageLog(on) } }
            SettingAct {
                icon: "file-sliders"
                clickable: false
                label: tab.usage.events > 0 ? words.t("settings-usage-summary", { days: tab.usage.days, events: tab.usage.events }) : words.t("settings-usage-empty")
                Button { objectName: "usage-clear"; visible: !tab.confirmingUsageClear && tab.usage.events > 0; round: true; bare: true; icon: "trash-2"; accessibleName: words.t("settings-usage-clear"); onClicked: tab.confirmingUsageClear = true; Tooltip { msg: "settings-usage-clear" } }
            }
            SettingAct { objectName: "usage-download"; icon: "file-down"; label: words.t("settings-usage-download"); onClicked: usageDialog.open() }
            SettingAct { objectName: "usage-send"; icon: "send"; loud: true; live: !tab.sendingUsage; label: words.t("settings-usage-send"); onClicked: tab.previewUsage() }
        }
        Item {
            visible: tab.confirmingUsageClear
            width: parent.width
            height: visible ? clearAsk.height + theme.space(5) : 0
            InlineConfirm {
                id: clearAsk
                y: theme.space(2.5)
                visible: tab.confirmingUsageClear
                maxWidth: parent.width
                question: words.t("settings-usage-clear-confirm")
                confirmText: words.t("settings-usage-clear")
                onAccepted: { tab.confirmingUsageClear = false; tab.clearUsage() }
                onKept: tab.confirmingUsageClear = false
            }
        }
    }
    Panel {
        objectName: "settings-tailnet"
        title: words.t("settings-advanced-tailnet")
        SettingRow {
            objectName: "tailnet-owner"
            visible: tab.tagged
            label: words.t("settings-tailnet-owner")
            PrivacyBlur {
                id: ownerBlur
                // The list opens outside the pill, so the pointer leaves it to pick
                held: ownerPick.pop !== null && ownerPick.pop.visible
                width: ownerPick.width
                height: ownerPick.height
                Dropdown {
                    id: ownerPick
                    objectName: "tailnet-owner-pick"
                    options: [words.t("settings-tailnet-owner-nobody")].concat(frame.userNames(tab.users).map(function(n) { return ownerBlur.blurred ? ownerBlur.mask(n) : n }))
                    index: 1 + tab.users.map(function(u) { return u.id }).indexOf(tab.ownerUser)
                    onPicked: function(i) { tab.pickOwner(i) }
                }
            }
        }
        SettingGrid {
            SettingFlip { objectName: "share-home-network"; icon: "house"; label: words.t("settings-tailnet-home-network"); checked: !!Door.preferences.share_on_home_network; onToggled: function(on) { frame.setPrefs({ share_on_home_network: on }, true) } }
            SettingAct {
                objectName: "settings-host-service"
                readonly property bool runs: tab.service !== ""
                clickable: !runs
                icon: runs ? "circle-check" : "circle-x"
                loud: runs
                label: words.t("settings-phone-host-service")
                line: runs ? words.t("settings-phone-running") : words.t("settings-phone-not-running")
                Button { visible: tab.service === ""; msg: "settings-phone-copy-command"; icon: "copy"; flat: true; small: true; onClicked: frame.copyText(tab.enableCommand, words.t("settings-phone-command-copied")) }
                onClicked: frame.copyText(tab.enableCommand, words.t("settings-phone-command-copied"))
            }
            Repeater {
                model: tab.host.enabled ? tab.host.urls : []
                SettingAct {
                    required property var modelData
                    icon: "link"
                    label: modelData
                    path: true; redactLabel: true
                    trailingIcon: "copy"
                    onClicked: frame.copyText(modelData, words.t("settings-phone-address-copied"))
                }
            }
        }
    }
    Panel {
        objectName: "settings-tailnet-people"
        visible: tab.people.length > 0
        title: words.t("settings-phone-people")
        SettingGrid {
            Repeater {
                model: tab.people
                SettingAct {
                    required property var modelData
                    clickable: false
                    icon: "user"
                    loud: modelData.owner
                    label: modelData.name
                    line: words.join([modelData.owner ? words.t("settings-phone-own-profile") : "", tab.personLine(modelData)].filter(Boolean))
                    redactLabel: true; redactLine: true
                }
            }
        }
    }
    Panel {
        objectName: "settings-tailnet-devices"
        visible: tab.devices.length > 0
        title: words.t("settings-phone-devices")
        SettingGrid {
            Repeater {
                model: tab.devices
                SettingFlip {
                    required property var modelData
                    icon: /^(android|ios)$/i.test(modelData.os) ? "smartphone" : "monitor"
                    label: modelData.name
                    line: tab.deviceLine(modelData)
                    redactLabel: true; redactLine: true
                    // Trust hands over the library
                    easy: false
                    checked: modelData.trusted
                    onToggled: function(on) { tab.setTrusted(modelData.id, on) }
                }
            }
        }
    }
    Panel {
        objectName: "settings-paired"
        title: words.t("settings-paired-title")
        SettingGrid {
            SettingAct { visible: tab.paired.length === 0; clickable: false; icon: "smartphone"; label: words.t("settings-paired-none") }
            Repeater {
                model: tab.paired
                SettingAct {
                    required property var modelData
                    clickable: false
                    icon: "smartphone"
                    label: modelData.name
                    line: tab.pairedLine(modelData)
                    redactLabel: true
                    Button { objectName: "settings-unpair"; msg: "settings-paired-unpair"; icon: "unlink"; flat: true; small: true; onClicked: tab.unpair(modelData.key) }
                }
            }
        }
    }
    Panel {
        title: words.t("settings-playback-together")
        SettingGrid {
            id: relayGrid
            columns: 1
            SettingCell {
                inset: relayGrid.reach
                icon: "radio"
                label: words.t("settings-playback-room-relay")
                // The one a fresh install starts with (ROOM_RELAY in the contract)
                readonly property string first: "https://rooms.anibeam.app"
                changed: (Door.preferences.room_relay || first) !== first
                onUndo: frame.room.setRelay(first)
                PrivacyBlur {
                    id: roomRelayBlur
                    width: parent.width; height: roomRelayField.height
                    Field { id: roomRelayField; objectName: "settings-room-relay"; text: roomRelayBlur.blurred ? roomRelayBlur.mask(Door.preferences.room_relay || "") : (Door.preferences.room_relay || ""); mono: true; width: parent.width
                        accessibleName: words.t("settings-playback-room-relay")
                        onEdited: function(t) { if (roomRelayBlur.blurred) return; if (t.trim() !== (Door.preferences.room_relay || "")) frame.room.setRelay(t) } }
                }
            }
        }
    }
    Panel {
        objectName: "help"
        title: words.t("settings-about-help")
        SettingGrid {
            SettingAct { objectName: "about-run-setup"; icon: "rotate-ccw"; title: words.t("settings-about-setup"); label: words.t("settings-about-run-setup"); onClicked: frame.openOnboarding(0) }
            SettingAct { objectName: "about-run-tour"; icon: "sparkles"; title: words.t("settings-about-tour"); label: words.t("settings-about-run-tour"); onClicked: { frame.go("home"); Qt.callLater(function() { frame.startTour(true) }) } }
            SettingAct { objectName: "help-folders"; icon: "folder"; label: words.t("settings-help-folders"); trailingIcon: "external-link"; onClicked: frame.openLink("https://anibeam.app/wiki/library/#naming") } // i18n: none
            SettingAct { objectName: "help-report"; icon: "bug"; title: words.t("settings-help-more"); label: words.t("settings-help-report"); trailingIcon: "external-link"
                         onClicked: frame.openLink("https://github.com/marcusbandit/Anibeam/issues/new?template=2-bug-report.yml&version=" + encodeURIComponent(Shell.release)) }
        }
    }
    Panel {
        objectName: "experimental"
        SettingGrid {
            SettingFlip { objectName: "experimental-on"; icon: "flask-conical"; label: words.t("settings-about-experimental"); checked: frame.experimentalKept.enabled; onToggled: function(on) { frame.experimentalKept.enabled = on; if (on) frame.go("settings", { tab: "experimental" }) } }
            SettingFlip { objectName: "data-developer"; visible: !Dev.forced; icon: "wrench"; label: words.t("settings-about-developer"); checked: frame.devKept.enabled; onToggled: function(on) { frame.devKept.enabled = on; frame.devApply(); if (on) frame.go("settings", { tab: "developer" }) } }
        }
    }

    FileDialog {
        id: usageDialog
        title: words.t("settings-usage-download")
        fileMode: FileDialog.SaveFile
        defaultSuffix: "json"
        currentFile: Fmt.fileUrl(tab.usageFile())
        nameFilters: [words.t("settings-usage-filter")]
        onAccepted: { var path = tab.path(selectedFile); if (tab.saveUsage(path)) frame.toast(words.t("settings-usage-saved", { path: path })) }
    }
    UsagePreview {
        id: usagePreview
        parent: frame.overlay
        anchors.centerIn: parent
        sending: tab.sendingUsage
        onSend: tab.sendUsage()
    }
    Blocker {
        parent: frame.overlay
        anchors.fill: parent
        z: -1
        visible: usagePreview.visible
        dismissOnPress: true
        onDismissed: usagePreview.close()
    }
}
