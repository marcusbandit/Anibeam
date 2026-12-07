// Endpoint repos (#143) on the desktop: adding one first, in one step (SourceAttach, #1003:
// the address, then Add turns on every source in it that asks for nothing), the repos added
// with each one's key fingerprint, the sources that wait for a value installed one at a time,
// and endpoints added by hand beside them for a site no repo carries (one through
// Jackett). What is installed goes into Anibeam's own anirss, so the search sees it; one
// anirss already has from its own config.toml keeps its place and the row says so.
// The calls that fetch or store a secret run off the Qt thread (Door.callAsync), so a slow or
// dead repo never freezes the window; the tab refreshes the repos each time it opens.
// A source list link (#1406, frame.repoLink) shows first: the list's host and address with
// Add and Cancel, and nothing is added until Add, which runs the same step as the field.
// Sources the search helper's own config.toml names, and Anibeam did not put there, show
// after the installed ones, locked, under the file's path (#1434): set up by hand in that
// file, so only that file changes them.
import QtQuick
import com.marcusrosado.Anibeam

Panel {
    id: root
    objectName: "endpoint-repos"
    title: words.t("endpoint-repos-panel-title"); icon: "archive"; grows: true

    property var catalog: null
    property string error: ""
    property bool busy: false
    // An install or update waiting for values: { call, args, fields, values, title, note },
    // title and note each a message as { id, args }, and action the button's message ID.
    property var asking: null

    // The Downloads status, for the search helper's own sources
    property var helper: null
    // The file names a path only for the sidecar: a helper someone else runs reads its own
    // config on its own machine
    readonly property bool localHelper: !!helper && !!helper.settings && helper.settings.anirss_mode === "Sidecar"
    readonly property string configPath: localHelper && helper.anirss && helper.anirss.config_path ? helper.anirss.config_path : ""
    // What the running search helper lists that no installed source accounts for. anirss
    // names an installed one by its id; the name is checked too. Nothing on Anibeam itself:
    // that engine never reads the helper's config. Nothing before the catalog is read, or
    // every installed source would pass for one of the file's, nor one just removed here
    // that the helper still lists until its list is read again.
    readonly property var fromConfig: {
        if (!catalog || !helper || !helper.settings || helper.settings.engine === "Native") return []
        if (!helper.anirss || helper.anirss.state !== "Ready") return []
        var ours = {}
        for (var i = 0; i < installed.length; i++) { ours[installed[i].id] = true; ours[installed[i].name] = true }
        return (helper.endpoints || []).filter(function(e) { return !ours[e.name] && !gone[e.name] })
    }
    // Installed sources removed here (one, or a list's), by id and name, until the helper's
    // list no longer names them
    property var gone: ({})
    property var lastInstalled: []
    onInstalledChanged: {
        if (!catalog) return
        var now = {}, g = Object.assign({}, gone)
        for (var i = 0; i < installed.length; i++) { now[installed[i].id] = true; now[installed[i].name] = true }
        for (var j = 0; j < lastInstalled.length; j++) {
            var e = lastInstalled[j]
            if (!now[e.id]) { g[e.id] = true; g[e.name] = true }
        }
        gone = g
        lastInstalled = installed
    }
    onHelperChanged: {
        var listed = {}, g = {}
        var list = helper && helper.endpoints ? helper.endpoints : []
        for (var i = 0; i < list.length; i++) listed[list[i].name] = true
        for (var k in gone) if (listed[k]) g[k] = true
        gone = g
    }
    // The host alone: no scheme, path or login
    function hostOf(url) { return String(url).replace(/^[a-z][a-z0-9+.-]*:\/\//i, "").split(/[\/?#]/)[0].replace(/^.*@/, "") }
    readonly property var repos: catalog ? catalog.repos : []
    readonly property var installed: catalog ? catalog.installed : []
    readonly property var offered: {
        if (!catalog) return []
        var out = []
        for (var i = 0; i < catalog.offered.length; i++) if (!catalog.offered[i].installed) out.push(catalog.offered[i])
        return out
    }

    function replyOf(r, name) { return r && r.kind === name ? r.reply : null }
    function take(r) {
        root.busy = false
        var c = replyOf(r, "EndpointCatalog")
        if (c) { root.catalog = c.catalog; root.error = ""; return true }
        if (r && r.error) { root.error = frame.plainText(r.error); root.errorFix = r.error.fix }
        return false
    }
    function later(call, args, done) {
        if (frame.callAsync(call, args, done, root) < 0) { root.busy = false; root.error = words.t("endpoint-repos-panel-could-not-start"); root.errorFix = "retry" }
    }
    // What the error line's Try again runs: the last load, refresh or change
    property var again: null
    // The bridge's fix for the error shown: Try again only where trying again can help
    property var errorFix: undefined
    function load() { root.again = root.load; take(Door.call("ListRepoEndpoints", {})) }
    function refresh() { root.again = root.refresh; root.busy = true; later("RefreshEndpointRepos", {}, root.take) }
    function remove(url) { root.again = function() { root.remove(url) }; root.take(Door.call("RemoveEndpointRepo", { url: url })) }
    function hostLine(e) { return e.host + "  " + e.kind + (e.lang ? "  " + e.lang : "") }
    function run(call, args) {
        root.again = function() { root.run(call, args) }
        root.busy = true
        later(call, args, function(r) { if (root.take(r)) root.asking = null })
    }
    function install(o) {
        if (o.auth.length === 0) { run("InstallEndpoint", { repo: o.repo_url, id: o.id, credentials: [] }); return }
        root.asking = { call: "InstallEndpoint", args: { repo: o.repo_url, id: o.id }, fields: o.auth, values: o.auth.map(function() { return "" }),
                        title: { id: "endpoint-repos-panel-needs-value", args: { name: o.name } }, note: { id: "endpoint-repos-panel-secret-note", args: {} } }
    }
    function update(e) {
        if (!e.update_asks) { run("UpdateEndpoint", { install: e.install_id, credentials: [] }); return }
        var fields = e.auth
        for (var i = 0; i < root.catalog.offered.length; i++) {
            var o = root.catalog.offered[i]
            if (o.repo_url === e.repo_url && o.id === e.id) fields = o.auth
        }
        root.asking = { call: "UpdateEndpoint", action: "endpoint-repos-panel-update", args: { install: e.install_id }, fields: fields, values: fields.map(function() { return "" }),
                        title: { id: "endpoint-repos-panel-asks-again", args: { name: e.name, version: String(e.update) } },
                        note: e.update_host ? { id: "endpoint-repos-panel-update-sends-to", args: { host: e.update_host } } : { id: "endpoint-repos-panel-fields-changed", args: {} } }
    }
    // The values an installed endpoint is missing, or with `all` every one, to change: a
    // field left empty keeps what is stored.
    function fill(e, all) {
        var fields = all ? e.auth : e.auth.filter(function(a) { return e.missing.indexOf(a.key) >= 0 })
        root.asking = { call: "SetEndpointCredentials", args: { install: e.install_id }, fields: fields, values: fields.map(function() { return "" }),
                        action: "action-save", title: { id: all ? "endpoint-repos-panel-values-of" : "endpoint-repos-panel-needs-value", args: { name: e.name } },
                        note: { id: all ? "endpoint-repos-panel-secret-note-keep" : "endpoint-repos-panel-secret-note", args: {} } }
    }
    function confirm() {
        var a = root.asking, creds = []
        for (var i = 0; i < a.fields.length; i++) creds.push({ key: a.fields[i].key, value: a.values[i] })
        var args = JSON.parse(JSON.stringify(a.args)); args.credentials = creds
        run(a.call, args)
    }
    function installedNote(e) {
        if (e.missing.length > 0) return words.t("endpoint-repos-panel-needs-fields", { fields: e.auth.filter(function(a) { return e.missing.indexOf(a.key) >= 0 }).map(function(a) { return a.label }).join(", ") })
        if (e.desktop_note) return e.desktop_note + "."
        if (!e.offered) return words.t("endpoint-repos-panel-no-longer-offered")
        if (e.update_host) return words.t("endpoint-repos-panel-update-requests-to", { host: e.update_host })
        return ""
    }

    Component.onCompleted: {
        load()
        if (repos.length > 0) refresh()
    }

    // A source list link asks here, above everything, and only Add adds it
    readonly property var link: frame.repoLink
    function refusedText(why) {
        return words.t(why === "not-https" ? "endpoint-repos-panel-link-not-https" : why === "not-a-url" ? "endpoint-repos-panel-link-not-a-url" : "endpoint-repos-panel-link-no-url")
    }
    Column {
        objectName: "repo-link-ask"
        readonly property bool hairline: true
        visible: !!root.link && !root.link.refused
        width: parent ? parent.width : theme.space(100)
        topPadding: theme.space(2.5)
        bottomPadding: theme.space(0.5)
        Note { text: words.t("endpoint-repos-panel-link-ask"); color: theme.text }
        SettingRow {
            label: root.link ? root.link.host : ""
            status: root.link ? root.link.url : ""
            Row {
                spacing: theme.space(1.5)
                // Waits while the field's own Add runs, since attach() takes one at a time
                Button { objectName: "repo-link-add"; msg: "endpoint-repos-panel-add"; icon: "plus"; primary: true
                         enabled: !attach.busy
                         onClicked: { if (attach.busy) return; var u = root.link.url; frame.repoLink = null; attach.attach(u) } }
                Button { objectName: "repo-link-cancel"; msg: "action-cancel"; flat: true; onClicked: frame.repoLink = null }
            }
        }
    }
    Item {
        objectName: "repo-link-refused"
        readonly property bool hairline: true
        visible: !!root.link && !!root.link.refused
        width: parent ? parent.width : theme.space(100)
        height: refusedRow.height + theme.space(5)
        Row {
            id: refusedRow
            y: theme.space(2.5)
            width: parent.width
            spacing: theme.space(2)
            Note { width: Math.min(implicitWidth, parent.width - refusedClose.width - theme.space(2)); text: root.link && root.link.refused ? root.refusedText(root.link.refused) : ""; color: theme.red; anchors.verticalCenter: parent.verticalCenter }
            Button { id: refusedClose; objectName: "repo-link-close"; msg: "action-close"; flat: true; small: true; onClicked: frame.repoLink = null }
        }
    }

    // Adding a list: the one step, first, so it is the first thing the panel offers
    Item {
        readonly property bool hairline: true
        width: parent ? parent.width : theme.space(100)
        height: attach.height + theme.space(5)
        SourceAttach {
            id: attach
            y: theme.space(2.5)
            width: parent.width
            catalog: root.catalog
            showWaiting: false
            onAttached: function(c) { root.catalog = c; root.error = "" }
        }
    }
    // The repos.
    Repeater {
        model: root.repos
        SettingRow {
            required property var modelData
            label: modelData.name + (modelData.nsfw ? "  (18+)" : "")
            line: words.t("endpoint-repos-panel-fingerprint", { fingerprint: modelData.fingerprint })
            status: modelData.error ? modelData.url + "\n" + words.t("endpoint-repos-panel-unreadable") : modelData.url
            Button { msg: "action-remove"; icon: "trash-2"; flat: true; small: true; onClicked: root.remove(modelData.url) }
        }
    }
    Row {
        visible: root.error !== ""
        width: parent ? parent.width : theme.space(100)
        spacing: theme.space(2)
        Note { width: Math.min(implicitWidth, parent.width - (retry.visible ? retry.width + theme.space(2) : 0)); text: root.error; color: theme.red; anchors.verticalCenter: parent.verticalCenter }
        Button { id: retry; objectName: "repos-try-again"; visible: !!root.again && !root.busy && (root.errorFix === undefined || root.errorFix === "retry"); msg: "action-try-again"; icon: "refresh-cw"; flat: true; small: true; onClicked: root.again() }
    }

    // What an install asks for.
    Column {
        visible: !!root.asking
        width: parent ? parent.width : theme.space(100)
        spacing: theme.space(1)
        Note { text: root.asking ? words.t(root.asking.title.id, root.asking.title.args) : ""; color: theme.text }
        Note { text: root.asking ? words.t(root.asking.note.id, root.asking.note.args) : "" }
        Repeater {
            model: root.asking ? root.asking.fields : []
            SettingRow {
                required property var modelData
                required property int index
                label: modelData.label
                // The source's own words on where to get the value: a fact it ships, not ours
                status: modelData.help + (modelData.help_url ? "\n" + modelData.help_url : "")
                Field { secret: modelData.secret; mono: true; width: theme.space(44); placeholder: modelData.label
                        onEdited: function(t) { root.asking.values[index] = t } }
            }
        }
        Row {
            spacing: theme.space(1.5)
            Button { text: root.busy ? words.t("endpoint-repos-panel-saving") : words.t(root.asking && root.asking.action ? root.asking.action : "endpoint-repos-panel-install"); primary: true; busy: root.busy; onClicked: root.confirm() }
            Button { msg: "action-cancel"; flat: true; onClicked: root.asking = null }
        }
    }

    // Installed, in search order.
    Repeater {
        model: root.installed
        SettingRow {
            required property var modelData
            label: modelData.name
            line: modelData.host + "  " + modelData.kind + "  " + (modelData.custom ? words.t("endpoint-repos-panel-added-by-you") : words.t("endpoint-repos-panel-version", { version: String(modelData.version) }))
            status: root.installedNote(modelData)
            Row {
                spacing: theme.space(1.5)
                Button { visible: modelData.update !== null && modelData.update !== undefined; text: words.t("endpoint-repos-panel-update-to", { version: String(modelData.update) }); small: true; primary: true; onClicked: root.update(modelData) }
                Button { visible: modelData.missing.length > 0 && !(modelData.update !== null && modelData.update !== undefined); msg: "endpoint-repos-panel-add-value"; small: true; primary: true; onClicked: root.fill(modelData, false) }
                Button { visible: modelData.auth.length > 0 && modelData.missing.length === 0 && (modelData.update === null || modelData.update === undefined); text: words.t("endpoint-repos-panel-change", { fields: modelData.auth.map(function(a) { return a.label }).join(", ") }); small: true; flat: true; onClicked: root.fill(modelData, true) }
                Switch { anchors.verticalCenter: parent.verticalCenter; checked: modelData.enabled; onToggled: function(on) { root.take(Door.call("SetEndpointEnabled", { install: modelData.install_id, enabled: on })) } }
                Button { msg: "action-remove"; icon: "trash-2"; flat: true; small: true; onClicked: root.later("RemoveEndpoint", { install: modelData.install_id }, root.take) }
            }
        }
    }
    // Set up in the search helper's own config: shown, locked, with where to change them
    SettingRow {
        objectName: "config-sources"
        visible: root.fromConfig.length > 0
        label: words.t("endpoint-repos-panel-config-head")
        status: root.configPath !== "" ? words.t("endpoint-repos-panel-config-why", { path: root.configPath }) : ""
        Button { objectName: "config-sources-open"; visible: root.configPath !== ""; msg: "action-open"; icon: "external-link"; flat: true; small: true
                 onClicked: frame.openLink(Fmt.fileUrl(root.configPath)) }
    }
    Repeater {
        model: root.fromConfig
        SettingRow {
            required property var modelData
            objectName: "config-source"
            label: modelData.name
            line: root.hostOf(modelData.url) + "  " + modelData.kind
            Row {
                spacing: theme.space(1.5)
                Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "lock"; size: theme.space(4); color: theme.textDim }
                Chip { anchors.verticalCenter: parent.verticalCenter; text: words.t("endpoint-repos-panel-config-locked"); small: true; color: theme.raised }
            }
        }
    }
    // Offered, not installed.
    Repeater {
        model: root.offered
        SettingRow {
            required property var modelData
            label: modelData.name + (modelData.nsfw ? "  (18+)" : "")
            line: root.hostLine(modelData)
            status: modelData.auth.length > 0 ? words.t("endpoint-repos-panel-asks-for", { fields: modelData.auth.map(function(a) { return a.label }).join(", ") }) : ""
            Button { msg: "endpoint-repos-panel-install"; icon: "download"; small: true; onClicked: root.install(modelData) }
        }
    }

    // By hand.
    SettingRow {
        label: words.t("endpoint-repos-panel-by-hand")
        hairline: false
        CustomAdd {
            onAdded: function(c) { root.catalog = c }
            onNotStarted: { root.busy = false; root.error = words.t("endpoint-repos-panel-could-not-start"); root.errorFix = "retry" }
        }
    }
    // A source added by hand (AddCustomEndpoint, off the Qt thread): a name and an address
    // here, or with `fromHost` the address alone, named after its host, the way onboarding
    // asks for an RSS search feed, with a busy Add, the sources guide and a line once it is in.
    // The name and address here count once edited, as the panel always has.
    component CustomAdd: Column {
        id: add
        property bool fromHost: false
        property string name: ""
        property string address: ""
        property bool busy: false
        property string error: ""
        property string addedName: ""
        // The catalog with the source in
        signal added(var catalog)
        // The call could not start
        signal notStarted()
        function submit() {
            var u = (fromHost ? url.text : address).trim()
            if (fromHost && (u === "" || busy)) return
            var host = u.match(/^https?:\/\/([^\/:?#]+)/i)
            var n = !fromHost ? name.trim() : host ? host[1].replace(/^www\./i, "") : "RSS" // i18n: none
            error = ""
            addedName = ""
            busy = fromHost
            var t = frame.callAsync("AddCustomEndpoint", { name: n, url: u, credentials: [] }, function(reply) {
                add.busy = false
                if (reply && reply.kind === "EndpointCatalog") {
                    nameField.text = ""; url.text = ""; add.name = ""; add.address = ""
                    if (add.fromHost) add.addedName = n
                    add.added(reply.reply.catalog)
                } else if (reply && reply.error) add.error = add.fromHost ? reply.error.plain || frame.errorText(reply.error) : frame.plainText(reply.error)
            }, add)
            if (t < 0) {
                busy = false
                if (fromHost) error = words.t("endpoint-repos-panel-could-not-start"); else notStarted()
            }
        }
        spacing: fromHost ? theme.space(2) : theme.space(1)
        Flow {
            id: flow
            // Here one row that never wraps; in onboarding the field takes what the buttons leave
            width: add.fromHost ? parent.width : undefined
            spacing: add.fromHost ? theme.space(2) : theme.space(1.5)
            readonly property real beside: width - addBtn.width - wikiBtn.width - spacing * 2
            Field { id: nameField; visible: !add.fromHost; objectName: "custom-name"; width: theme.space(28); placeholder: words.t("endpoint-repos-panel-name"); onEdited: function(t) { add.name = t } }
            Field {
                id: url
                objectName: add.fromHost ? "onboarding-rss-url" : "custom-url"
                width: !add.fromHost ? theme.space(40) : flow.beside >= theme.space(55) ? flow.beside : Math.max(theme.space(30), flow.width - addBtn.width - flow.spacing)
                mono: true
                placeholder: add.fromHost ? "https://example.com/rss?q={query}" : "http://...{query}..." // i18n: none
                accessibleName: add.fromHost ? words.t("onboarding-search-tab-rss") : ""
                onEdited: function(t) { add.address = t }
                Keys.onReturnPressed: function(e) { if (add.fromHost) add.submit(); else e.accepted = false }
                Keys.onEnterPressed: function(e) { if (add.fromHost) add.submit(); else e.accepted = false }
            }
            Button {
                id: addBtn
                objectName: add.fromHost ? "onboarding-rss-add" : ""
                primary: add.fromHost
                icon: "plus"
                text: add.busy ? words.t("endpoint-repos-panel-checking") : words.t("endpoint-repos-panel-add")
                busy: add.busy
                enabled: add.fromHost ? !add.busy && url.text.trim() !== "" : add.name.trim() !== "" && add.address.trim() !== ""
                onClicked: add.submit()
            }
            Button { id: wikiBtn; visible: add.fromHost; msg: "source-attach-what"; icon: "book-open"; flat: true; onClicked: frame.openLink("https://anibeam.app/wiki/sources/") } // i18n: none
        }
        Label { visible: add.addedName !== ""; width: parent.width; text: words.t("onboarding-search-rss-added", { name: add.addedName }); font.pointSize: theme.typeSmall; color: theme.green; wrapMode: Text.WordWrap }
        Label { visible: add.fromHost && add.error !== ""; width: parent.width; text: add.error; font.pointSize: theme.typeSmall; color: theme.red; wrapMode: Text.WordWrap }
        Note { visible: !add.fromHost && add.error !== ""; width: theme.space(60); text: add.error; color: theme.red }
    }
    foot: Row {
        spacing: theme.space(1.5)
        Button { text: root.busy ? words.t("endpoint-repos-panel-refreshing") : words.t("endpoint-repos-panel-refresh"); icon: "refresh-cw"; flat: true; small: true; busy: root.busy; enabled: root.repos.length > 0 && !root.busy; onClicked: root.refresh() }
    }
}
