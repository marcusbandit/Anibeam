// Downloads: the source lists first, since nothing searches without one (#1003), then the
// torrent client (which one, which of the person's saved clients, where, the login, a test),
// then Rolling downloads and finished shows. Edits sit in a draft until Save: the password
// only crosses once, so a save is one deliberate act followed by a reconnect. While the draft differs, a bar floats at the
// foot of the section with Discard and Save, so the way to keep a change is never a scroll away from it.
// The empty password field says whether one is saved, its name's tip where; no row explains itself further.
import QtQuick
import QtQuick.Dialogs
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-downloads-title")
    footInset: theme.space(36)
    property var status: null
    property var draft: null
    // The settings the draft was made from: what differs from them is what was changed here
    property var base: null
    property string passwordText: ""
    property bool passwordTouched: false
    property bool dirty: false
    property bool saving: false
    property real testJob: -1
    property bool testing: false
    // How far the download of Anibeam's own qBittorrent is, while a connect or a test sets
    // it up the first time (#1726)
    property string setupLabel: ""
    function isSetup(kind) { return kind === "ConnectDownloads" || kind === "TestTorrentClient" }
    readonly property var settings: status ? status.settings : null
    readonly property var torrent: status ? status.torrent : null
    // Where a show not in the library yet downloads to (#1005): applied at once, not drafted
    readonly property var saveFolder: status && status.save_folder ? status.save_folder : ({ path: "", from: "Client", here: false })
    function setSaveFolder(folder) {
        var r = Door.call("SetSaveFolder", { folder: folder })
        if (r.error) frame.fail(r.error, function() { tab.setSaveFolder(folder) })
    }
    readonly property var roll: draft && draft.rolling ? draft.rolling : ({ big: true, ahead: 12, over: 30, delete_watched: true, keep_watched: 1 })
    readonly property var clients: [{ name: "qBittorrent", id: "Qbittorrent" }]
    readonly property string clientName: {
        for (var i = 0; i < clients.length; i++) if (draft && clients[i].id === draft.torrent_client) return clients[i].name
        return "qBittorrent"
    }
    readonly property bool mine: !!draft && draft.torrent_mode === "Existing"
    readonly property var savedClients: draft && draft.saved_clients ? draft.saved_clients : []
    readonly property int activeIndex: {
        for (var i = 0; i < savedClients.length; i++) if (savedClients[i].id === draft.active_client) return i
        return -1
    }
    readonly property var activeEntry: activeIndex >= 0 ? savedClients[activeIndex] : null
    readonly property bool hasPassword: activeEntry ? !!activeEntry.has_password : !!(settings && settings.has_torrent_password)

    function reload() {
        var r = Door.call("GetDownloads", {})
        if (r.error) { frame.fail(r.error, tab.reload); return }
        tab.status = r.reply.status
        tab.catchUp(r.reply.status.settings)
    }
    function copy(v) { return JSON.parse(JSON.stringify(v)) }
    function same(a, b) { return JSON.stringify(a) === JSON.stringify(b) }
    // The settings changed under the draft, by a client picked on the Downloads page or in the
    // walkthrough: what was changed here goes on top of what they are now (#2252)
    function catchUp(now) {
        if (!tab.dirty || !tab.draft) { tab.draft = tab.copy(now); tab.base = tab.copy(now); return }
        var next = tab.merged(tab.base || now, tab.copy(tab.draft), tab.copy(now))
        tab.base = tab.copy(now)
        if (!next.sameClient) tab.forgetPassword()
        if (!tab.same(next.settings, tab.draft)) tab.draft = next.settings
        tab.dirty = tab.passwordTouched || !tab.same(tab.draft, tab.base)
    }
    // `mine` was made from `was`, and the settings are `now`: each value changed in `mine` is
    // kept, the rest are as they are now. The client in use is one choice of its mode, its id
    // and its login, and the later one stands: `now` when it changed there. The core settling
    // Auto by itself, on its own client or on the one at the address saved, is nobody's choice:
    // a client or a login changed in `mine` stands then, and the entry the core made goes.
    // `sameClient` says a password typed for `mine` is still for the client in use.
    function merged(was, mine, now) {
        function pick(key, a, b, c) { return tab.same(b[key], a[key]) ? c[key] : b[key] }
        // A client added here and another added elsewhere can carry one id
        mine.saved_clients.forEach(function(c) {
            if (tab.entryOf(was, c.id) || !tab.entryOf(now, c.id)) return
            var n = 2
            while (tab.entryOf(mine, "c" + n) || tab.entryOf(now, "c" + n)) n++
            if (mine.active_client === c.id) mine.active_client = "c" + n
            c.id = "c" + n
        })
        var out = tab.copy(now), client = ["torrent_mode", "active_client", "torrent_url", "torrent_username", "saved_clients", "rolling"]
        for (var key in mine) if (client.indexOf(key) < 0) out[key] = pick(key, was, mine, now)
        if (mine.rolling) {
            var a = tab.rolling(tab.copy(was)), c = tab.rolling(tab.copy(now)), roll = tab.copy(c)
            for (var r in mine.rolling) roll[r] = pick(r, a, mine.rolling, c)
            if (now.rolling || !tab.same(roll, c)) out.rolling = roll
        }
        var settled = was.torrent_mode === "Auto" && (now.torrent_mode === "Managed" || (now.torrent_mode === "Existing" && now.torrent_url === was.torrent_url))
        var own = settled && (tab.passwordTouched || ["torrent_mode", "active_client", "torrent_url", "torrent_username"].some(function(k) { return mine[k] !== was[k] }))
        var picked = !own && (now.torrent_mode !== was.torrent_mode || now.active_client !== was.active_client)
        if (!picked) { out.torrent_mode = mine.torrent_mode; out.active_client = mine.active_client }
        var found = own && now.torrent_mode === "Existing" && !tab.entryOf(was, now.active_client) ? now.active_client : ""
        out.saved_clients = now.saved_clients.filter(function(c) {
            return c.id === out.active_client || tab.entryOf(mine, c.id) || (!tab.entryOf(was, c.id) && c.id !== found)
        }).map(function(c) {
            var before = tab.entryOf(was, c.id), edited = tab.entryOf(mine, c.id)
            if (before && edited) ["name", "url", "username"].forEach(function(k) { c[k] = pick(k, before, edited, c) })
            return c
        }).concat(mine.saved_clients.filter(function(c) { return !tab.entryOf(was, c.id) }))
        // The client in use was taken off the list elsewhere
        if (out.active_client !== "" && !tab.entryOf(out, out.active_client)) { out.torrent_mode = now.torrent_mode; out.active_client = now.active_client; picked = true }
        var entry = out.torrent_mode === "Existing" ? tab.entryOf(out, out.active_client) : null
        ;[["torrent_url", "url"], ["torrent_username", "username"]].forEach(function(k) {
            out[k[0]] = entry ? entry[k[1]] : picked ? now[k[0]] : own && out.torrent_mode !== now.torrent_mode ? mine[k[0]] : pick(k[0], was, mine, now)
        })
        return { settings: out, sameClient: out.torrent_mode === mine.torrent_mode && out.active_client === mine.active_client }
    }
    function edit(f) { var d = tab.copy(draft); f(d); draft = d; dirty = true }
    // Settings saved before rolling existed carry none; fill the defaults the core reads
    function rolling(d) { if (!d.rolling) d.rolling = { big: true, ahead: 12, over: 30, delete_watched: true, keep_watched: 1 }; return d.rolling }
    function entryOf(d, id) { for (var i = 0; i < d.saved_clients.length; i++) if (d.saved_clients[i].id === id) return d.saved_clients[i]; return null }
    // A field edit lands in the client in use too, so picking another keeps what was typed
    function setActive(d, key, value) { var c = d.torrent_mode === "Existing" ? entryOf(d, d.active_client) : null; if (c) c[key] = value }
    function use(d, c) { d.active_client = c.id; d.torrent_url = c.url; d.torrent_username = c.username }
    // A password typed for one client is never saved as another's
    function forgetPassword() { passwordText = ""; passwordTouched = false }
    function pickClient(i) { tab.edit(function(d) { tab.use(d, d.saved_clients[i]) }); forgetPassword() }
    function addClient() {
        tab.edit(function(d) {
            // Never the id of one saved before this edit, even one removed in it: the id names
            // a password, and a removed client's must not pass to the new one
            var n = 2
            while (tab.entryOf(d, "c" + n) || (tab.settings && tab.settings.saved_clients && tab.entryOf(tab.settings, "c" + n))) n++
            var c = { id: "c" + n, name: "", url: "http://localhost:8080", username: "admin", has_password: false }
            d.saved_clients.push(c)
            d.torrent_mode = "Existing"
            tab.use(d, c)
        })
        forgetPassword()
    }
    function removeClient() {
        tab.edit(function(d) {
            d.saved_clients = d.saved_clients.filter(function(c) { return c.id !== d.active_client })
            tab.use(d, d.saved_clients[0])
        })
        forgetPassword()
    }
    function save() {
        if (!draft) return
        // On top of the settings as they are at this moment
        var now = Door.call("GetDownloads", {})
        if (now.error) { frame.fail(now.error, tab.save); return }
        tab.status = now.reply.status
        tab.catchUp(tab.status.settings)
        if (!dirty) return
        var secrets = {}
        if (passwordTouched) secrets.torrent_password = passwordText
        // Another client makes the subscriptions read so far stale
        var switched = !settings || settings.torrent_url !== draft.torrent_url || settings.torrent_mode !== draft.torrent_mode
        var r = Door.setDownloadSettings(draft, secrets)
        if (r.error) { frame.fail(r.error, tab.save); return }
        if (switched) frame.forgetDownloadsRules()
        dirty = false
        passwordText = ""; passwordTouched = false
        // Bring the client back up on the new settings
        var c = Door.call("ConnectDownloads", {})
        if (c.error) frame.fail(c.error, tab.connect)
    }
    function discard() { dirty = false; passwordText = ""; passwordTouched = false; reload() }
    // Unsaved edits are saved first, then the test runs on them
    function test() {
        if (dirty) { save(); if (dirty) return }
        var r = Door.call("TestTorrentClient", {})
        if (r.error) { frame.fail(r.error, tab.test); return }
        tab.testJob = r.reply.job
        tab.testing = true
    }
    // A helper's or client's own words, one click away: the toast's Details opens and copies them
    function details(said, raw) { frame.toast(said, 10, "", null, raw) }
    function connect() {
        var r = Door.call("ConnectDownloads", {})
        if (r.error) frame.fail(r.error, tab.connect)
    }
    // What Delete watched would take, read from the series on disk as Downloaded reads it
    // (#1484), and again once a delete or a scan has changed what is there
    property var diskCards: []
    function loadDisk() { tab.diskCards = frame.diskCards() }
    readonly property var watched: frame.watchedOf(diskCards)
    readonly property real watchedBytes: watched.bytes
    Timer { id: diskDebounce; interval: 400; onTriggered: tab.loadDisk() }
    Connections {
        target: Door
        function onSeriesChanged() { diskDebounce.restart() }
        function onSeriesRemoved() { diskDebounce.restart() }
    }
    Connections {
        target: Door
        function onDownloadsStatusChanged(status) { tab.status = status; tab.catchUp(status.settings); tab.testing = false }
        function onJobFailed(job, kind, error) { if (tab.isSetup(kind)) tab.setupLabel = ""; if (job === tab.testJob) { tab.testing = false; frame.fail(error, tab.test) } }
        function onJobCancelled(job, kind) { if (tab.isSetup(kind)) tab.setupLabel = ""; if (job === tab.testJob) tab.testing = false }
        function onJobProgress(job, kind, done, total, label) { if (tab.isSetup(kind)) tab.setupLabel = label }
        function onJobFinished(job, kind, ok) { if (tab.isSetup(kind)) tab.setupLabel = "" }
    }
    // Edits not saved yet outlive a switch to another section or page: the frame keeps them
    // for this run, and they come back marked unsaved
    Component.onCompleted: {
        Shell.readMagnetHandler(false)
        reload()
        loadDisk()
        var kept = frame.settingsDrafts.downloads
        if (!kept) return
        draft = kept.draft
        base = kept.base
        passwordText = kept.passwordText; passwordTouched = kept.passwordTouched
        dirty = true
        frame.settingsDrafts = Object.assign({}, frame.settingsDrafts, { downloads: null })
        if (status) catchUp(status.settings)
    }
    Component.onDestruction: {
        if (!dirty) return
        frame.settingsDrafts = Object.assign({}, frame.settingsDrafts, { downloads: {
            draft: draft, base: base, passwordText: passwordText, passwordTouched: passwordTouched } })
    }

    readonly property string torrentLine: {
        if (!torrent) return ""
        if (tab.setupLabel !== "") return tab.setupLabel
        if (tab.testing) return words.t("settings-downloads-torrent-trying", { client: clientName })
        if (torrent.connected) return words.t("settings-downloads-torrent-answered", { client: clientName, version: torrent.version })
        return torrent.message ? words.t("settings-downloads-torrent-failed", { client: clientName }) : words.t("settings-downloads-torrent-untried")
    }
    readonly property bool managed: !!draft && draft.torrent_mode === "Managed"
    // One the search helper saved logs in as well as one saved here
    // Only for the client the status is about: one just picked or added has not been asked yet
    readonly property bool asSaved: !!draft && !!settings && draft.torrent_mode === settings.torrent_mode && draft.active_client === settings.active_client && draft.torrent_url === settings.torrent_url
    readonly property bool helperPassword: !tab.hasPassword && tab.asSaved && !!torrent && torrent.password_source === "anirss"
    readonly property string passwordLine: {
        if (!settings) return ""
        if (tab.hasPassword) return words.t("settings-downloads-password-saved")
        if (tab.helperPassword) return words.t("settings-downloads-password-anirss")
        return words.t("settings-downloads-password-none")
    }

    // The source lists first: nothing searches without one (#1003)
    EndpointReposPanel { id: sourceLists; grows: false; warns: frame.wantsSourceList(tab.status) }
    Panel {
        title: words.t("settings-downloads-torrent-title")
        bare: true
        Column {
            width: parent.width
            spacing: theme.grout
            Choice {
                objectName: "downloads-client-mode"
                width: parent.width
                spoken: words.t("settings-downloads-which-client")
                prefix: "downloads-client"
                options: [{ id: "Auto", msg: "settings-downloads-pick-for-me" }, { id: "Existing", msg: "settings-downloads-my-own" }, { id: "Managed", msg: "settings-downloads-built-in" }] // i18n: none
                current: tab.draft ? tab.draft.torrent_mode : ""
                onPicked: function(id) {
                    if (!tab.draft || id === tab.draft.torrent_mode) return
                    tab.edit(function(d) {
                        d.torrent_mode = id
                        // Mine is the saved client used last, else the first
                        var c = id === "Existing" ? (tab.entryOf(d, d.active_client) || d.saved_clients[0]) : null
                        if (c) tab.use(d, c)
                    })
                    tab.forgetPassword()
                }
                // Anibeam's window with the download client inside it, a client of the person's
                // own beside it, or the two side by side and the better one taken
                picture: Component {
                    Choice.Screen {
                        id: desk
                        readonly property string option: parent ? parent.option : "Auto"
                        Pane { visible: desk.option === "Managed"; u: desk.u; anchors.centerIn: parent; width: u * 24; height: u * 17; glyph: "play"
                            Pane { u: desk.u; x: u * 11; y: u * 5; width: u * 11; height: u * 10; glyph: "download"; lit: true } }
                        Pane { visible: desk.option === "Existing"; u: desk.u; x: u * 4; y: (desk.height - height) / 2; width: u * 12; height: u * 11; glyph: "play" }
                        Rectangle { visible: desk.option === "Existing"; x: desk.u * 16; width: desk.u * 8; height: Math.max(1, desk.u * 0.5); y: (desk.height - height) / 2; color: theme.accent }
                        Pane { visible: desk.option === "Existing"; u: desk.u; x: u * 24; y: (desk.height - height) / 2; width: u * 12; height: u * 11; glyph: "download"; lit: true }
                        Repeater {
                            model: desk.option === "Auto" ? 2 : 0
                            Pane { required property int index; u: desk.u; x: u * (index ? 21.5 : 5.5); y: (desk.height - height) / 2; width: u * 13; height: u * 12; glyph: "download"; lit: index === 1; opacity: index ? 1 : 0.55 }
                        }
                        Rectangle { visible: desk.option === "Auto"; x: desk.u * 31.5; y: desk.height / 2 - desk.u * 8.4; width: desk.u * 5.4; height: width; radius: width / 2; color: theme.accent
                            Icon { anchors.centerIn: parent; glyph: "check"; size: parent.width * 0.7; color: theme.bg } }
                    }
                }
            }
            Rectangle {
                width: parent.width
                height: clientBody.height + theme.space(1.5) * 2
                radius: theme.radiusTile
                color: theme.tile
                Column {
                    id: clientBody
                    x: theme.space(5); y: theme.space(1.5)
                    width: parent.width - x * 2
                    // One pill to a saved client, the one in use lit
                    Item {
                        visible: tab.mine
                        width: parent.width
                        height: savedFlow.height + theme.space(3) + theme.space(1)
                        Flow {
                            id: savedFlow
                            y: theme.space(3)
                            width: parent.width
                            spacing: theme.space(2)
                            Repeater {
                                // Counted, not listed: an edit replaces the list, and a chip that stays
                                // keeps the keyboard
                                model: tab.savedClients.length
                                PrivacyBlur {
                                    id: savedBlur
                                    required property int index
                                    readonly property var client: tab.savedClients[index] || ({})
                                    readonly property string shown: client.name || client.url || ""
                                    width: savedChip.width; height: savedChip.height
                                    Chip {
                                        id: savedChip
                                        objectName: "downloads-client-pick-" + savedBlur.index
                                        height: theme.controlHeight
                                        mono: false; clickable: true
                                        icon: "hard-drive"
                                        text: savedBlur.blurred ? savedBlur.mask(savedBlur.shown) : savedBlur.shown
                                        maxLabelWidth: theme.space(60)
                                        selected: savedBlur.index === Math.max(0, tab.activeIndex)
                                        // It takes the keyboard first: a field being edited saves for the client it is about
                                        onClicked: { savedChip.forceActiveFocus(); if (savedBlur.index !== tab.activeIndex) tab.pickClient(savedBlur.index) }
                                    }
                                }
                            }
                            Button { objectName: "downloads-client-add"; msg: "settings-downloads-add-client"; icon: "plus"; flat: true; onClicked: tab.addClient() }
                            Button { objectName: "downloads-client-remove"; msg: "action-remove"; icon: "trash-2"; flat: true; visible: tab.savedClients.length > 1; onClicked: tab.removeClient() }
                        }
                    }
                    SettingGrid {
                        // Anibeam's own listens at the address too: it is where its port is changed
                        id: login
                        SettingCell {
                            visible: tab.mine
                            inset: login.reach
                            icon: "pencil"; label: words.t("settings-downloads-name")
                            PrivacyBlur {
                                id: clientNameBlur
                                width: parent.width; height: clientNameField.height
                                Field { id: clientNameField; objectName: "downloads-client-name"; width: parent.width; accessibleName: words.t("settings-downloads-name"); text: clientNameBlur.blurred ? clientNameBlur.mask(tab.activeEntry ? tab.activeEntry.name : "") : (tab.activeEntry ? tab.activeEntry.name : ""); placeholder: words.t("settings-downloads-name-placeholder")
                                        onEdited: function(t) { if (clientNameBlur.blurred) return; tab.edit(function(d) { tab.setActive(d, "name", t) }) } }
                            }
                        }
                        SettingCell {
                            inset: login.reach
                            icon: "link"; label: words.t("settings-downloads-address")
                            PrivacyBlur {
                                id: clientUrlBlur
                                width: parent.width; height: clientUrlField.height
                                Field { id: clientUrlField; objectName: "downloads-client-url"; width: parent.width; accessibleName: words.t("settings-downloads-address"); text: clientUrlBlur.blurred ? clientUrlBlur.mask(tab.draft ? tab.draft.torrent_url : "") : (tab.draft ? tab.draft.torrent_url : ""); mono: true; placeholder: "http://localhost:8080"; onEdited: function(t) { if (clientUrlBlur.blurred) return; tab.edit(function(d) { d.torrent_url = t; tab.setActive(d, "url", t) }) } }
                            }
                        }
                        SettingCell {
                            visible: !tab.managed
                            inset: login.reach
                            icon: "user"; label: words.t("settings-downloads-username")
                            PrivacyBlur {
                                id: clientUserBlur
                                width: parent.width; height: clientUserField.height
                                Field { id: clientUserField; width: parent.width; accessibleName: words.t("settings-downloads-username"); text: clientUserBlur.blurred ? clientUserBlur.mask(tab.draft ? tab.draft.torrent_username : "") : (tab.draft ? tab.draft.torrent_username : ""); mono: true; onEdited: function(t) { if (clientUserBlur.blurred) return; tab.edit(function(d) { d.torrent_username = t; tab.setActive(d, "username", t) }) } }
                            }
                        }
                        SettingCell {
                            visible: !tab.managed
                            inset: login.reach
                            icon: "lock"; label: words.t("settings-downloads-password")
                            tip: tab.passwordLine
                            Field { objectName: "downloads-client-password"; width: parent.width; accessibleName: words.t("settings-downloads-password"); text: tab.passwordText; secret: true; mono: true; placeholder: tab.hasPassword || tab.helperPassword ? words.t("settings-downloads-secret-saved") : words.t("settings-downloads-secret-unset")
                                    // Empty while one is saved: Return in it untouched must not clear that one
                                    onEdited: function(t) { if (!typed) return; tab.passwordText = t; tab.passwordTouched = true; tab.dirty = true } }
                        }
                    }
                    SettingAct {
                        x: -theme.space(3.5); width: parent.width + theme.space(7)
                        clickable: false
                        readonly property bool up: !!tab.torrent && tab.torrent.connected === true
                        readonly property bool failed: !!tab.torrent && !up && !tab.testing && !!tab.torrent.message
                        icon: failed ? "triangle-alert" : up ? "circle-check" : "activity"
                        loud: up
                        label: words.t("settings-downloads-connection")
                        line: tab.torrentLine
                        Button { visible: parent.parent.failed; msg: "settings-downloads-details"; icon: "info"; flat: true; onClicked: tab.details(words.t("settings-downloads-details-torrent", { client: tab.clientName }), tab.torrent.message) }
                        Button { text: tab.testing ? words.t("settings-downloads-test-trying") : tab.dirty ? words.t("settings-downloads-test-save") : words.t("settings-downloads-test"); icon: "check-check"; flat: true; busy: tab.testing; enabled: !tab.testing; onClicked: tab.test() }
                    }
                    SettingAct {
                        objectName: "downloads-save-to-choose"
                        x: -theme.space(3.5); width: parent.width + theme.space(7)
                        visible: tab.saveFolder.here
                        icon: "folder-open"
                        label: words.t("settings-downloads-save-to")
                        line: tab.saveFolder.path || words.t("settings-downloads-save-to-client")
                        path: true; redactLine: !!tab.saveFolder.path
                        onClicked: saveFolderDialog.open()
                        Button { visible: tab.saveFolder.from === "Chosen"; icon: "rotate-ccw"; round: true; bare: true; accessibleName: words.t("settings-downloads-save-to-reset"); onClicked: tab.setSaveFolder(null); Tooltip { msg: "settings-downloads-save-to-reset" } }
                    }
                }
            }
        }
    }
    Panel {
        title: words.t("settings-downloads-roll-title")
        SettingGrid {
            id: rolls
            SettingFlip { objectName: "downloads-roll-big"; icon: "refresh-cw"; label: words.t("settings-downloads-roll-big"); checked: tab.roll.big !== false; onToggled: function(on) { tab.edit(function(d) { tab.rolling(d).big = on }) } }
            SettingFlip { objectName: "downloads-roll-watched"; icon: "trash-2"; title: words.t("settings-downloads-roll-watched"); label: words.t("settings-downloads-roll-delete"); checked: tab.roll.delete_watched !== false; onToggled: function(on) { tab.edit(function(d) { tab.rolling(d).delete_watched = on }) } }
            SettingCell {
                inset: rolls.reach
                icon: "list-video"; label: words.t("settings-downloads-roll-over")
                value: words.t("slider-row-readout", { value: String(tab.roll.over), unit: words.t("settings-downloads-unit-episodes") })
                changed: tab.roll.over !== 30
                onUndo: tab.edit(function(d) { tab.rolling(d).over = 30 })
                SettingDial { objectName: "downloads-roll-over"; name: words.t("settings-downloads-roll-over"); from: 12; to: 200; stepSize: 1; home: 30; held: tab.roll.over; onPicked: function(v) { tab.edit(function(d) { tab.rolling(d).over = Math.round(v) }) } }
            }
            SettingCell {
                readonly property int kept: tab.roll.keep_watched === undefined ? 1 : tab.roll.keep_watched
                visible: tab.roll.delete_watched !== false
                inset: rolls.reach
                icon: "archive"; label: words.t("settings-downloads-keep-behind")
                value: String(kept)
                changed: kept !== 1
                onUndo: tab.edit(function(d) { tab.rolling(d).keep_watched = 1 })
                SettingDial { objectName: "downloads-roll-keep"; name: words.t("settings-downloads-keep-behind"); from: 0; to: 12; stepSize: 1; home: 1; held: parent.parent.kept; onPicked: function(v) { tab.edit(function(d) { tab.rolling(d).keep_watched = Math.round(v) }) } }
            }
            SettingCell {
                inset: rolls.reach
                icon: "download"; label: words.t("settings-downloads-roll-ahead")
                value: words.t("slider-row-readout", { value: String(tab.roll.ahead), unit: words.t("settings-downloads-unit-episodes") })
                changed: tab.roll.ahead !== 12
                onUndo: tab.edit(function(d) { tab.rolling(d).ahead = 12 })
                SettingDial { objectName: "downloads-roll-ahead"; name: words.t("settings-downloads-roll-ahead"); from: 1; to: 52; stepSize: 1; home: 12; held: tab.roll.ahead; onPicked: function(v) { tab.edit(function(d) { tab.rolling(d).ahead = Math.round(v) }) } }
            }
        }
    }
    // Nothing seeds until it is turned on here (#2286): a source at a time, applied at once as
    // the source lists above are, and rooms with the rest of the draft
    readonly property var sources: sourceLists.installed
    function setSeeds(install, on) {
        var r = Door.call("SetEndpointSeeds", { install: install, seeds: on })
        if (r.error) { frame.fail(r.error, function() { tab.setSeeds(install, on) }); return }
        sourceLists.take(r)
    }
    Panel {
        title: words.t("settings-downloads-seeding-title")
        SettingGrid {
            Repeater {
                model: tab.sources
                SettingFlip {
                    required property var modelData
                    objectName: "downloads-seeds-" + modelData.install_id
                    icon: "rss"
                    label: modelData.name
                    checked: modelData.seeds === true
                    onToggled: function(on) { tab.setSeeds(modelData.install_id, on) }
                }
            }
            SettingFlip { objectName: "downloads-seed-rooms"; icon: "users"; label: words.t("settings-downloads-seeding-rooms"); checked: !!tab.draft && tab.draft.seed_rooms === true; onToggled: function(on) { tab.edit(function(d) { d.seed_rooms = on }) } }
        }
    }
    // Delete watched (#1484), the same choices and sheet as on Downloaded. The client's name
    // is the saved one, since the delete runs on what is saved, not on the draft. The button
    // also opens for a finished show whose files left on disk are none of them watched
    Panel {
        title: words.t("settings-downloads-disk-title")
        SettingAct {
            objectName: "downloads-settings-delete-watched"
            x: -theme.space(3.5); width: parent.width + theme.space(7)
            readonly property bool any: tab.watchedBytes > 0 || tab.watched.finished.length > 0
            clickable: false
            icon: "hard-drive"
            label: words.t("settings-downloads-watched-on-disk")
            line: tab.watchedBytes > 0 ? words.bytes(tab.watchedBytes) : any ? "" : words.t("settings-downloads-watched-none")
            Button {
                id: deleteWatchedButton
                objectName: "settings-delete-watched"
                visible: parent.parent.any || frame.deleteWatchedToken >= 0
                text: frame.deleteWatchedToken >= 0 ? words.t("downloads-deleting") : words.t("downloads-delete-watched")
                icon: "trash-2"
                danger: true
                enabled: frame.deleteWatchedToken < 0
                onClicked: frame.askDeleteWatched(deleteWatchedButton, function() { return tab.diskCards }, frame.clientNameOf(tab.settings))
            }
        }
    }
    // Who opens magnet links on this desktop (#1391); empty where it has no such setting, and
    // until the answer, read off the GUI thread, comes back
    property string magnetHandler: ""
    Connections { target: Shell; function onMagnetHandlerRead(answer) { tab.magnetHandler = answer } }
    readonly property string magnetLine: magnetHandler === "anibeam" ? words.t("settings-downloads-magnet-anibeam")
        : magnetHandler === "other" ? words.t("settings-downloads-magnet-other") : words.t("settings-downloads-magnet-none")
    Panel {
        title: words.t("settings-downloads-subscriptions-title")
        SettingGrid {
            SettingFlip { icon: "search"; label: words.t("settings-downloads-last-search"); checked: frame.prefs.keepDownloadsQuery; onToggled: function(on) { frame.prefs.keepDownloadsQuery = on } }
            SettingFlip { objectName: "downloads-prune-finished"; icon: "rss"; label: words.t("settings-downloads-prune"); checked: !!tab.draft && tab.draft.prune_finished_feeds !== false; onToggled: function(on) { tab.edit(function(d) { d.prune_finished_feeds = on }) } }
            SettingAct {
                objectName: "downloads-magnet"
                visible: tab.magnetHandler !== ""
                clickable: false
                icon: "link"
                loud: tab.magnetHandler === "anibeam"
                label: words.t("settings-downloads-magnet"); line: tab.magnetLine
                Button { objectName: "downloads-magnet-use"; visible: tab.magnetHandler !== "anibeam"; msg: "settings-downloads-magnet-use"; flat: true; small: true; onClicked: Shell.readMagnetHandler(true) }
            }
        }
    }

    // A window in the client pictures: its title bar's dots and what it is for
    component Pane: Rectangle {
        id: pane
        property real u: 1
        property string glyph: "play"
        property bool lit: false
        radius: u * 1.6
        color: lit ? Qt.tint(theme.bg, Qt.alpha(theme.accent, 0.22)) : Qt.tint(theme.bg, Qt.alpha(theme.text, 0.1))
        border.width: Math.max(1, u * 0.35)
        border.color: lit ? theme.accent : Qt.tint(theme.bg, Qt.alpha(theme.text, 0.34))
        Row { x: pane.u * 1.4; y: pane.u * 1.4; spacing: pane.u * 0.8; Repeater { model: 3; Rectangle { width: pane.u * 0.9; height: width; radius: width / 2; color: pane.border.color } } }
        Icon { x: pane.lit ? (pane.width - width) / 2 : Math.min((pane.width - width) / 2, pane.u * 3.2); anchors.verticalCenter: parent.verticalCenter; anchors.verticalCenterOffset: pane.u; glyph: pane.glyph; size: pane.u * 4.6; color: pane.lit ? theme.accentInk : theme.textDim }
    }
    FolderDialog {
        id: saveFolderDialog
        title: words.t("settings-downloads-save-to-pick")
        currentFolder: tab.saveFolder.path ? Fmt.fileUrl(tab.saveFolder.path) : ""
        onAccepted: tab.setSaveFolder(Fmt.localPath(String(selectedFolder)))
    }

    // The save bar: floats over the section's foot while the draft differs from what is saved
    Rectangle {
        objectName: "downloads-save-bar"
        parent: tab
        z: 10
        x: tab.blockX
        width: tab.blockWidth
        height: theme.space(18)
        y: tab.height - (tab.dirty ? height + theme.space(5) : -theme.space(2))
        Behavior on y { enabled: !Theme.reducedMotion; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        visible: y < tab.height
        radius: theme.radiusTile
        color: theme.glassFloat
        border.width: 1
        border.color: theme.accentEdge
        Label {
            anchors.left: parent.left; anchors.leftMargin: theme.space(6)
            anchors.right: saveRow.left; anchors.rightMargin: theme.space(4)
            anchors.verticalCenter: parent.verticalCenter
            msg: "settings-downloads-unsaved"; role: "title"; font.pointSize: theme.typeNormal
            elide: Text.ElideRight
        }
        Row {
            id: saveRow
            anchors.right: parent.right; anchors.rightMargin: theme.space(4)
            anchors.verticalCenter: parent.verticalCenter
            spacing: theme.space(2)
            Button { msg: "settings-downloads-discard"; flat: true; enabled: tab.dirty; onClicked: tab.discard() }
            Button { objectName: "downloads-save"; msg: "action-save"; icon: "check"; primary: true; enabled: tab.dirty; onClicked: tab.save() }
        }
    }
}
