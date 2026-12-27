// Endpoint repos (#143) on the desktop: adding one first, in one step (SourceAttach, #1003:
// the address, then Add turns on every source in it that asks for nothing), the repos added
// with each one's key fingerprint, the sources that wait for a value installed one at a time,
// and endpoints added by hand beside them for a site no repo carries (one through
// Jackett). What is installed is what the search asks.
// The calls that fetch or store a secret run off the Qt thread (Door.callAsync), so a slow or
// dead repo never freezes the window; the tab refreshes the repos each time it opens.
// A source list link (#1406, frame.repoLink) shows first: the list's host and address with
// Add and Cancel, and nothing is added until Add, which runs the same step as the field.
import QtQuick
import com.marcusrosado.Anibeam

Panel {
    id: root
    objectName: "endpoint-repos"
    title: words.t("endpoint-repos-panel-title"); icon: "archive"; grows: true

    property var catalog: null
    property string error: ""
    // A refresh of the lists, and an install, update or save: each may run while the other does,
    // so each knows only its own end
    property bool refreshing: false
    property bool changing: false
    // An install or update waiting for values: { call, args, fields, values, title }, title
    // a message as { id, args }, and action the button's message ID.
    property var asking: null

    readonly property var repos: catalog ? catalog.repos : []
    readonly property var installed: catalog ? catalog.installed : []
    readonly property var offered: {
        if (!catalog) return []
        var out = []
        for (var i = 0; i < catalog.offered.length; i++) if (!catalog.offered[i].installed) out.push(catalog.offered[i])
        return out
    }

    function replyOf(r, name) { return r && r.kind === name ? r.reply : null }
    // The error line is one, and a refresh runs on its own each time the page opens: it neither
    // clears nor covers what a change of the person's said. `again` is what Try again runs
    property bool errorListed: false
    function take(r, again, listing) {
        var c = replyOf(r, "EndpointCatalog")
        if (c) { root.catalog = c.catalog; if (!listing || root.errorListed) root.error = ""; return true }
        if (r && r.error) root.fail(frame.plainText(r.error), r.error.fix, again, listing)
        return false
    }
    function fail(text, fix, again, listing) {
        if (listing && root.error !== "" && !root.errorListed) return
        root.error = text; root.errorFix = fix; root.again = again || null; root.errorListed = !!listing
    }
    function notStarted(again, listing) { root.fail(words.t("endpoint-repos-panel-could-not-start"), "retry", again, listing) }
    // Whether it started; `done` gets the reply once it is in
    function later(call, args, done, again, listing) {
        if (frame.callAsync(call, args, done, root) >= 0) return true
        root.notStarted(again, listing)
        return false
    }
    // What the error line's Try again runs: the last load, refresh or change
    property var again: null
    // The bridge's fix for the error shown: Try again only where trying again can help
    property var errorFix: undefined
    function load() { root.take(Door.call("ListRepoEndpoints", {}), root.load, true) }
    function refresh() {
        if (root.refreshing) return
        root.refreshing = true
        if (!later("RefreshEndpointRepos", {}, function(r) { root.refreshing = false; root.take(r, root.refresh, true) }, root.refresh, true)) root.refreshing = false
    }
    function remove(url) { root.take(Door.call("RemoveEndpointRepo", { url: url }), function() { root.remove(url) }) }
    function uninstall(id) { var again = function() { root.uninstall(id) }; later("RemoveEndpoint", { install: id }, function(r) { root.take(r, again) }, again) }
    function hostLine(e) { return words.join([e.host, e.kind, e.lang]) }
    function run(call, args) {
        if (root.changing) return
        var again = function() { root.run(call, args) }
        root.changing = true
        if (!later(call, args, function(r) { root.changing = false; if (root.take(r, again)) root.asking = null }, again)) root.changing = false
    }
    function install(o) {
        if (o.auth.length === 0) { run("InstallEndpoint", { repo: o.repo_url, id: o.id, credentials: [] }); return }
        root.asking = { call: "InstallEndpoint", args: { repo: o.repo_url, id: o.id }, fields: o.auth, values: o.auth.map(function() { return "" }),
                        title: { id: "endpoint-repos-panel-needs-value", args: { name: o.name } } }
    }
    function update(e) {
        if (!e.update_asks) { run("UpdateEndpoint", { install: e.install_id, credentials: [] }); return }
        var fields = e.auth
        for (var i = 0; i < root.catalog.offered.length; i++) {
            var o = root.catalog.offered[i]
            if (o.repo_url === e.repo_url && o.id === e.id) fields = o.auth
        }
        root.asking = { call: "UpdateEndpoint", action: "endpoint-repos-panel-update", args: { install: e.install_id }, fields: fields, values: fields.map(function() { return "" }),
                        title: { id: "endpoint-repos-panel-asks-again", args: { name: e.name, version: String(e.update) } } }
    }
    // The values an installed endpoint is missing, or with `all` every one, to change: a
    // field left empty keeps what is stored.
    function fill(e, all) {
        var fields = all ? e.auth : e.auth.filter(function(a) { return e.missing.indexOf(a.key) >= 0 })
        root.asking = { call: "SetEndpointCredentials", args: { install: e.install_id }, fields: fields, values: fields.map(function() { return "" }),
                        action: "action-save", title: { id: all ? "endpoint-repos-panel-values-of" : "endpoint-repos-panel-needs-value", args: { name: e.name } } }
    }
    function confirm() {
        var a = root.asking, creds = []
        for (var i = 0; i < a.fields.length; i++) creds.push({ key: a.fields[i].key, value: a.values[i] })
        var args = JSON.parse(JSON.stringify(a.args)); args.credentials = creds
        run(a.call, args)
    }
    function installedNote(e) {
        if (e.missing.length > 0) return words.t("endpoint-repos-panel-needs-fields", { fields: e.auth.filter(function(a) { return e.missing.indexOf(a.key) >= 0 }).map(function(a) { return a.label }).join(", ") })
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
        Label { width: parent.width; text: words.t("endpoint-repos-panel-link-ask"); font.pointSize: theme.typeSmall; wrapMode: Text.Wrap }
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
            Label { width: Math.min(implicitWidth, parent.width - refusedClose.width - theme.space(2)); text: root.link && root.link.refused ? root.refusedText(root.link.refused) : ""; font.pointSize: theme.typeSmall; color: theme.red; wrapMode: Text.Wrap; anchors.verticalCenter: parent.verticalCenter }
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
    SettingGrid {
        visible: root.repos.length > 0
        Repeater {
            model: root.repos
            SettingAct {
                required property var modelData
                icon: "archive"
                clickable: false
                label: modelData.nsfw ? words.t("endpoint-repos-panel-adult-name", { name: modelData.name }) : modelData.name
                // What to compare by eye, so it is there to read and not only in the tip
                readonly property string key: words.t("endpoint-repos-panel-fingerprint", { fingerprint: modelData.fingerprint })
                line: modelData.error ? words.t("endpoint-repos-panel-unreadable") : key
                tip: modelData.url + "\n" + key
                IconAct { icon: "trash-2"; tip: words.t("action-remove"); onClicked: root.remove(modelData.url) }
            }
        }
        SettingAct {
            objectName: "endpoint-repos-refresh"
            icon: "refresh-cw"
            live: !root.refreshing
            label: root.refreshing ? words.t("endpoint-repos-panel-refreshing") : words.t("endpoint-repos-panel-refresh")
            onClicked: { root.error = ""; root.refresh() }
        }
    }
    Row {
        visible: root.error !== ""
        width: parent ? parent.width : theme.space(100)
        spacing: theme.space(2)
        Label { width: Math.min(implicitWidth, parent.width - (retry.visible ? retry.width + theme.space(2) : 0)); text: root.error; font.pointSize: theme.typeSmall; color: theme.red; wrapMode: Text.Wrap; anchors.verticalCenter: parent.verticalCenter }
        Button { id: retry; objectName: "repos-try-again"; visible: !!root.again && !root.refreshing && !root.changing && (root.errorFix === undefined || root.errorFix === "retry"); msg: "action-try-again"; icon: "refresh-cw"; flat: true; small: true; onClicked: root.again() }
    }

    // What an install asks for.
    Column {
        visible: !!root.asking
        width: parent ? parent.width : theme.space(100)
        spacing: theme.space(1)
        Label { width: parent.width; text: root.asking ? words.t(root.asking.title.id, root.asking.title.args) : ""; font.pointSize: theme.typeSmall; wrapMode: Text.Wrap }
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
            Button { text: root.changing ? words.t("endpoint-repos-panel-saving") : words.t(root.asking && root.asking.action ? root.asking.action : "endpoint-repos-panel-install"); primary: true; busy: root.changing; onClicked: root.confirm() }
            Button { msg: "action-cancel"; flat: true; onClicked: root.asking = null }
        }
    }

    // Installed, in search order.
    SettingGrid {
        visible: root.installed.length > 0
        Repeater {
            model: root.installed
            SettingFlip {
                id: source
                required property var modelData
                readonly property bool newer: modelData.update !== null && modelData.update !== undefined
                icon: "rss"
                label: modelData.name
                // A note ends in what it is about, such as the host an update moves to: never cut
                lines: 0
                line: root.installedNote(modelData) ? modelData.host + "\n" + root.installedNote(modelData) : words.join([newer ? words.t("endpoint-repos-panel-update-to", { version: String(modelData.update) }) : "", modelData.host, modelData.kind, modelData.custom ? words.t("endpoint-repos-panel-added-by-you") : words.t("endpoint-repos-panel-version", { version: String(modelData.version) })])
                checked: modelData.enabled
                onToggled: function(on) { root.take(Door.call("SetEndpointEnabled", { install: modelData.install_id, enabled: on })) }
                IconAct { visible: source.newer; icon: "arrow-up"; bare: false; primary: true; tip: words.t("endpoint-repos-panel-update-to", { version: String(source.modelData.update) }); enabled: !root.changing; onClicked: root.update(source.modelData) }
                IconAct { visible: source.modelData.missing.length > 0 && !source.newer; icon: "pencil"; bare: false; primary: true; tip: words.t("endpoint-repos-panel-add-value"); onClicked: root.fill(source.modelData, false) }
                IconAct { visible: source.modelData.auth.length > 0 && source.modelData.missing.length === 0 && !source.newer; icon: "pencil"; tip: words.t("endpoint-repos-panel-change", { fields: source.modelData.auth.map(function(a) { return a.label }).join(", ") }); onClicked: root.fill(source.modelData, true) }
                IconAct { icon: "trash-2"; tip: words.t("action-remove"); onClicked: root.uninstall(source.modelData.install_id) }
            }
        }
    }
    // Offered, not installed: a click installs it.
    SettingGrid {
        visible: root.offered.length > 0
        Repeater {
            model: root.offered
            SettingAct {
                required property var modelData
                icon: "plus"
                live: !root.changing
                label: modelData.nsfw ? words.t("endpoint-repos-panel-adult-name", { name: modelData.name }) : modelData.name
                line: root.hostLine(modelData) + (modelData.auth.length > 0 ? "\n" + words.t("endpoint-repos-panel-asks-for", { fields: modelData.auth.map(function(a) { return a.label }).join(", ") }) : "")
                tip: words.t("endpoint-repos-panel-install")
                onClicked: root.install(modelData)
            }
        }
    }

    component IconAct: Button {
        id: iconAct
        property string tip: ""
        round: true
        bare: true
        accessibleName: tip
        Tooltip { text: iconAct.tip }
    }
    // By hand.
    SettingRow {
        label: words.t("endpoint-repos-panel-by-hand")
        hairline: false
        CustomAdd {
            onAdded: function(c) { root.catalog = c }
            onNotStarted: root.notStarted()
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
        Label { visible: !add.fromHost && add.error !== ""; width: theme.space(60); text: add.error; font.pointSize: theme.typeSmall; color: theme.red; wrapMode: Text.Wrap }
    }
}
