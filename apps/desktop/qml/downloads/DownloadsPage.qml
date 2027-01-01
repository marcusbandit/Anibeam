// Downloads: search, subscriptions and the torrent client, shows first. Two columns: the page, and Activity at the right
// (ActivityColumn: the rate, what is moving, what finished, today's lines of the log), so a
// click anywhere has somewhere to show its result.
//
// The head names the page and says how the search and the torrent client stand. Under it one
// wide field: typing lists shows (the library's first, then AniList's), Return searches
// release names the old way (the table, filters, Subscribe), asking every source that is
// switched on. A magnet link in the field (pasted, typed, or opened from the desktop) searches
// nothing: it lists the name it carries, the shows that name matches (the library's first,
// the best one picked) and Film, and Return downloads it there (#1391). Under the field the
// sources: a chip per provider, lit when on and greyed when off, a click flips it. A plain endpoint is on by default; an on-demand one (a site reached
// through a pod behind Jackett) is on only while it runs. Clicking it while it does not run asks, in a
// small sheet, whether to start Jackett; Anibeam starts it on that confirm and never before,
// and the core refuses a search that would start it behind your back.
//
// With nothing searched the page is four lenses: Gaps in your library (aired episodes not
// on disk), Airing, Following (the subscriptions, in sections by where the show stands) and
// Downloaded (everything on disk, a show at a time: the torrents by what the client does with
// them, then every other series with files here). Downloaded opens on how much of the disk is
// watched, with Delete watched beside it; right-clicking a show there or on Gaps deletes its
// watched episodes or all of it (#266). Every show, wherever it is clicked, opens the
// show view (GetShow): its providers, a click on one fetches what it has, its releases as a
// grid of episode cubes, and a plan that says what Get and Follow will do. Opening a show
// never downloads anything. A subscription or a downloaded show opens the older ShowDetail,
// with its feed and torrents. Every removal goes through the frame's removal sheet.
//
// With a host on the tailnet that takes downloads from this device (#1779), the head also
// says where they go: This device, or the host. The pick is remembered, and every Get,
// Follow and download on the page goes there; one sent to the host lands in its library.
//
// The subscriptions are the frame's (it reads them for the rail's badge); this page asks
// for a fresh read on open. The transfers are the one place in the app that polls: every
// two seconds while something is downloading and the page is up, every fifteen while
// nothing is.
import QtQuick
import QtCore
import com.marcusrosado.Anibeam

Item {
    id: page
    objectName: "downloads-page"
    property var props: ({})
    property string title: words.t("downloads-title")
    property alias scrollY: scroll.contentY
    // Escape closes the show, then the search; out of a release list that came from a show's
    // grid, it goes back to the grid
    function escapePressed() {
        if (page.magnetMode) { search.text = ""; return true }
        if (page.searching) { page.cancelSearch(); return true }
        if (page.detail !== null) { page.closeDetail(); return true }
        if (page.getShow !== null) { page.closeGet(); return true }
        if (page.state !== null && page.gridReturn !== null) { page.backToGrid(); return true }
        if (page.state !== null || page.searchError !== "") { page.clearSearch(); return true }
        return false
    }
    // With no source yet the search field is hidden, and the field that adds a list stands in
    function focusSearch() { scroll.contentY = 0; if (page.noSources) noSourcesAttach.focusInput(); else search.focusInput() }

    // ---- The connection
    property var status: null
    readonly property var torrent: status ? status.torrent : null
    // Searches, subscriptions and the rules list can go ahead once the status is read:
    // Anibeam itself searches, so nothing else has to start first (#549, #1418)
    readonly property bool searchReady: !!status
    readonly property bool torrentOn: !!torrent && torrent.connected
    readonly property var endpoints: status && status.endpoints ? status.endpoints : []
    // Searches could run and there is nothing to search: no source list added yet. The search
    // field gives way to the one step that adds one (#1003)
    readonly property bool noSources: searchReady && endpoints.length === 0
    // Whether the search's source has a feed a subscription can follow (#507)
    readonly property bool followable: {
        var name = page.state ? page.state.endpoint : ""
        for (var i = 0; i < endpoints.length; i++) if (endpoints[i].name === name) return endpoints[i].followable !== false
        return true
    }
    readonly property string clientName: status && status.settings ? (status.settings.torrent_client === "Qbittorrent" ? "qBittorrent" : String(status.settings.torrent_client)) : "qBittorrent"
    readonly property var savedClients: status && status.settings && status.settings.saved_clients ? status.settings.saved_clients : []
    // The client in use by the name it was saved under, once there is more than one to
    // tell apart (the saved ones and Anibeam's own); with one, plain "qBittorrent"
    // ---- Where downloads go (#1779): this device, or a host that takes them from it. The
    // hosts come from the last read of the host libraries; with none, the page is as it was
    property var hosts: []
    function readTargets() {
        var r = Door.call("ListTargets", {})
        if (!r.error && r.reply) page.hosts = r.reply.hosts || []
    }
    // The picked host, by its stable id; the name is for what is said while it is away
    Settings { id: targetPref; location: Shell.settingsUrl; category: "downloads"; property string hostId: ""; property string hostName: "" }
    // The hosts to pick from: each that takes downloads, and the picked one even while it is
    // away, so a download never lands on this device in its place without a word. The core
    // says the host is away when it does not answer
    readonly property var downloadHosts: {
        var out = page.hosts.filter(function(h) { return h.downloads })
        if (targetPref.hostId !== "" && !out.some(function(h) { return h.id === targetPref.hostId })) {
            var known = page.hosts.filter(function(h) { return h.id === targetPref.hostId })
            out.push(known.length ? known[0] : { id: targetPref.hostId, device: targetPref.hostName })
        }
        return out
    }
    // The picked host, or null for this device
    readonly property var target: {
        for (var i = 0; i < downloadHosts.length; i++) if (downloadHosts[i].id === targetPref.hostId) return downloadHosts[i]
        return null
    }
    function pickTarget(host) {
        page.heldAway = false
        targetPref.hostName = host ? host.device : ""
        targetPref.hostId = host ? host.id : ""
    }
    // Who takes a download, read once when it is sent: `to` as a call names it (an empty
    // list is this device), and `name`, the host or this device's torrent client. A retry,
    // the follow after a Get and what is said at the end use the same one, whatever is picked
    // by then.
    function taker() {
        return page.target ? { to: [{ holder: "Host", id: page.target.id, device: page.target.device }], name: page.target.device }
                           : { to: [], name: page.clientName }
    }
    // What the picked host holds of the open show, from the last reads of it: { read, series,
    // episodes, downloading }, or null for this device. `read` is false when the host was not
    // found, or has not said yet what it is downloading (#1829): what it has is not known, and
    // nothing is picked or sent until it is
    property var held: null
    // Whether the last read found the host, so one that is only slow is not said to be away
    property bool heldFound: false
    readonly property bool heldUnread: held !== null && !held.read
    property bool heldAway: false
    onHeldUnreadChanged: { heldAway = false; if (!heldUnread) readTargets() }
    // Asking has the core look for the host again
    Timer { interval: 2000; repeat: true; running: page.visible && page.heldUnread; onTriggered: { page.readHeld(); page.heldAway = page.heldUnread && !page.heldFound } }
    function readHeld() {
        var next = null, show = page.getShow
        if (page.target && show) {
            var names = show.names && show.names.length ? show.names : (show.queries || []).concat([show.title || ""])
            var r = Door.call("TargetHas", { to: page.taker().to[0], series: show.seriesId >= 0 ? show.seriesId : null, anilist: show.anilistId > 0 ? show.anilistId : null, names: names.filter(function(n) { return !!n }).map(String) })
            page.heldFound = !r.error && !!r.reply && r.reply.read
            next = page.heldFound ? { read: page.hostTold, series: r.reply.series, episodes: r.reply.episodes || [], downloading: r.reply.downloading || [] } : { read: false, series: null, episodes: [], downloading: [] }
        }
        if (JSON.stringify(next) !== JSON.stringify(page.held)) page.held = next
    }
    onTargetChanged: readHeld()
    // By its id: each read of the hosts makes the same one anew, and what it said still holds
    readonly property string targetId: target ? target.id : ""
    onTargetIdChanged: { hostNow = null; hostTold = false; hostAsked = ""; readHeld(); pollHost() }
    onGetShowChanged: readHeld()
    // What the picked host is downloading (#1978), for Activity: { torrents, transfer, shows
    // by series id }, or null while it has not said
    property var hostNow: null
    // Whether it answered at all since it was picked: until then nothing is said of it
    property bool hostTold: false
    // The host a read is out to, so a slow one is not asked twice over
    property string hostAsked: ""
    function pollHost() {
        if (!page.target || page.hostAsked === page.target.id) return
        var id = page.target.id
        page.hostAsked = id
        if (Door.call("ListTargetTorrents", { to: page.taker().to[0] }).error) page.hostAsked = ""
    }
    function hostRead(told) {
        if (!page.target || told.target !== page.target.id) return
        page.hostAsked = ""
        page.hostTold = true
        page.readHeld()
        if (!told.now) { page.hostNow = null; return }
        var m = {}
        told.now.shows.forEach(function(s) { m[s.series_id] = s })
        page.hostNow = { torrents: told.now.torrents, transfer: told.now.transfer, shows: m }
    }
    // Asks again though a read is out: what was just sent is not in that one
    function pollHostNow() { page.hostAsked = ""; page.pollHost() }
    readonly property bool hostMoving: hostNow !== null && hostNow.torrents.some(function(t) { return activity.moving(t) && !activity.isBroken(t) })
    Timer { interval: page.hostMoving ? 2000 : 5000; repeat: true; triggeredOnStart: true; running: page.visible && Door.ready && page.target !== null; onTriggered: page.pollHost() }
    Connections {
        target: Door
        function onEvent(envelope) { if (envelope.kind === "TargetTorrentsRead") page.hostRead(envelope.body) }
        function onReadyChanged() { page.hostAsked = "" }
    }
    readonly property string activeClientName: {
        var s = status ? status.settings : null
        if (!s || savedClients.length === 0) return clientName
        if (s.torrent_mode === "Managed") return words.t("downloads-builtin-client")
        if (savedClients.length < 2) return clientName
        for (var i = 0; i < savedClients.length; i++) if (savedClients[i].id === s.active_client) return savedClients[i].name
        return clientName
    }
    property real connectJob: -1
    property bool connecting: false
    // The client did not answer, said once a connect has ended without it or a read lost it:
    // held through a reconnect, so the words asking for one do not blink away while it tries.
    // A host picked as the target answers for itself
    property bool clientFailed: false
    // It answered on this visit and then stopped: the poll keeps asking, so the page finds it
    // again by itself. One that never answered waits for Reconnect, which may have to set it up
    property bool clientLost: false
    readonly property bool clientDown: clientFailed && !target
    // However the page hears of it: a failed read, or a status from a connect started elsewhere.
    // During its own connect the end of that judges (connectEnded)
    onTorrentOnChanged: {
        if (torrentOn) { clientFailed = false; clientLost = false }
        else if (!connecting) { clientFailed = true; clientLost = true }
    }
    // Whether the client answered when the connect began: gone by its end, it is lost
    property bool heldBefore: false
    function connectEnded() {
        page.connecting = false
        page.clientFailed = !page.torrentOn
        if (page.clientFailed && page.heldBefore) page.clientLost = true
        page.heldBefore = false
    }
    // Nothing is left to search and the person switched a source off. One that only waits to be
    // started is no fault: it is off until a search needs it
    readonly property var switchedOff: { var m = frame.downloadsSources; return endpoints.filter(function(e) { return m[e.name] === false }) }
    readonly property bool sourcesOff: switchedOff.length > 0 && enabledEndpoints.length === 0
    readonly property int brokenCount: torrents.filter(function(t) { return t.state === "missingFiles" }).length
    readonly property int failedCount: torrents.filter(function(t) { return t.state === "error" }).length
    // How far the download of Anibeam's own qBittorrent is, while a connect or a test sets
    // it up the first time (#1726): the only progress those two jobs report
    property string setupLabel: ""
    readonly property bool settingUp: setupLabel !== ""
    function isSetup(kind) { return kind === "ConnectDownloads" || kind === "TestTorrentClient" }
    // Set by a connect: the list is read once the client answers, not at the poll timer's
    // next turn
    property bool repoll: false

    // ---- The sources: which providers a search may ask. A plain endpoint is on unless
    // switched off; an on-demand one is on only while it runs, and switching it on while it
    // does not asks first (askStart). The flips live in the frame for the session.
    function endpointNamed(name) { for (var i = 0; i < endpoints.length; i++) if (endpoints[i].name === name) return endpoints[i]; return null }
    function sourceOn(name) {
        var e = page.endpointNamed(name)
        if (e && e.on_demand && e.running !== true) return false
        var o = frame.downloadsSources[name]
        return o !== undefined ? o : true
    }
    function storeSource(name, on) {
        var m = JSON.parse(JSON.stringify(frame.downloadsSources))
        m[name] = on
        frame.downloadsSources = m
    }
    // Switching on a service that is down does not switch it on: it opens the sheet that
    // asks whether to start it. Everything else flips at once.
    function setSource(name, on) {
        var e = page.endpointNamed(name)
        if (on && e && e.on_demand && e.running !== true) { page.askStart(name); return }
        page.storeSource(name, on)
    }
    // From the sources row under a search: switched on, a source is asked at once; switched
    // off, what it found leaves the search, and the next source with releases goes up
    function switchOnSource(name) {
        var up = page.searchUp()
        page.setSource(name, true)
        if (page.sourceOn(name)) page.askToo(name, up)
    }
    // Read before the switch: switching a source on clears the all-off line (clearAllOff)
    function searchUp() { return page.state !== null || page.searching || page.searchError !== "" }
    // A source just switched on joins the search on screen, or starts one when only a line
    // about it was up
    function askToo(name, up) {
        if (!up) return
        if (page.state !== null || page.searching) page.searchMore(name)
        else page.runSearch([name])
    }
    function switchOffSource(name) {
        page.storeSource(name, false)
        var jobs = Object.assign({}, page.searchJobs), stop = []
        for (var j in jobs) if (jobs[j] === name) { stop.push(Number(j)); delete jobs[j] }
        page.searchJobs = jobs
        stop.forEach(function(job) { Door.call("CancelJob", { job }) })
        var res = Object.assign({}, page.searchResults); delete res[name]; page.searchResults = res
        if (page.adoptedFrom === name) {
            // A Narrow still running on it goes too, or its answer lands on no state
            if (page.searchJob >= 0) { var refining = page.searchJob; page.searchJob = -1; Door.call("CancelJob", { job: refining }) }
            page.adoptedFrom = ""
            page.state = null
            page.history = []
            page.selected = {}
            page.preview = null
            page.notice = ""
            // Another source still out keeps the search up rather than dropping to the home
            if (page.pendingNames().length) { page.searching = true; page.searchEndpoint = ""; page.retarget() }
        }
        page.settleSearch()
        // The last source on switched off: the line says so, with the row under it to undo it
        if (page.state === null && !page.searching && page.searchError === "" && page.enabledEndpoints.length === 0)
            page.sayOnSearch(words.t("downloads-search-all-off"), "", "", null, true)
    }
    readonly property var enabledEndpoints: { var m = frame.downloadsSources; return endpoints.filter(function(e) { return page.sourceOn(e.name) }) }
    property real checkJob: -1
    function checkSources() {
        var r = Door.call("CheckEndpoints", {})
        if (r.error) { frame.fail(r.error, page.checkSources); return }
        page.checkJob = r.reply.job
    }

    // ---- Starting an on-demand source's service: ask, then the core starts it
    property real startJob: -1
    property string startName: ""
    function askStart(name) {
        var at = -1
        for (var i = 0; i < page.endpoints.length; i++) if (page.endpoints[i].name === name) at = i
        var chip = at >= 0 ? sourceChips.itemAt(at) : null
        if (chip && !chip.visible) chip = null
        var sheet = startSheet.need()
        if (page.startJob < 0) sheet.error = ""
        sheet.openAt(chip, name)
    }
    function startService(name) {
        var r = Door.call("StartEndpoint", { name: name }), sheet = startSheet.need()
        if (r.error) { sheet.error = page.errorWords(r.error); sheet.detail = page.detailOf(r.error); return }
        page.startJob = r.reply.job
        page.startName = name
        sheet.error = ""
        sheet.detail = ""
        sheet.busy = true
    }
    function startDone(ok, error) {
        var name = page.startName
        page.startJob = -1
        page.startName = ""
        if (startSheet.item) startSheet.item.busy = false
        if (ok) {
            var up = page.searchUp()
            page.storeSource(name, true)
            page.askToo(name, up)
            startSheet.close()
            frame.toast(words.t("downloads-start-done", { name: name }))
        } else if (startSheet.visible) { startSheet.item.error = page.errorWords(error); startSheet.item.detail = page.detailOf(error) }
        else frame.fail(error, function() { page.askStart(name) })
    }

    // ---- The library, for the lenses and the suggestions
    property var libCards: []
    property bool libRead: false
    // Every series the library knows, on disk or not, the watched and hidden ones too
    property int libTotal: 0
    property var folders: []
    // Why there is no library at all, in the states LibraryEmpty tells apart; "" with one
    readonly property string libEmpty: {
        if (libTotal > 0) return ""
        if (folders.length === 0) return "none"
        var jobs = Door.runningJobs
        for (var i = 0; i < jobs.length; i++) if (String(jobs[i].kind) === "Scan") return "scanning"
        return folders.every(function(f) { return f.available === false }) ? "missing" : "nothing"
    }
    // Every series with a file on disk (#266), the watched and hidden ones too, which the
    // All tab leaves out: what Downloaded lists and the usage line counts
    property var diskCards: []
    function loadLibrary() {
        var r = Door.call("ListLibrary", { tab: "All", query: "", sort: "LastViewed", direction: "Desc", reveal_hidden: false })
        page.libRead = !r.error
        if (r.error) frame.fail(r.error, page.loadLibrary)
        else {
            page.libCards = r.reply.series || []
            page.libTotal = r.reply.counts.all + r.reply.counts.watched + r.reply.counts.hidden
        }
        page.diskCards = frame.diskCards(r)
        var f = Door.call("ListSources", {})
        page.folders = f.error ? [] : f.reply.sources
    }
    // A delete, a scan or a rescan changes what is on disk: read again, once the burst is over
    Timer { id: libDebounce; interval: 400; onTriggered: page.loadLibrary() }
    Connections {
        target: Door
        enabled: page.visible
        // A read of the host libraries says so in series changes: the targets may have too
        function onSeriesChanged() { libDebounce.restart(); page.readTargets(); page.readHeld() }
        function onSeriesRemoved() { libDebounce.restart(); page.readHeld() }
    }
    readonly property var diskById: { var m = {}; for (var i = 0; i < diskCards.length; i++) m[diskCards[i].id] = diskCards[i]; return m }
    // The library series a torrent group is of, when it has files here
    function cardOfGroup(g) { return g && g.show && g.show.series_id !== undefined && g.show.series_id !== null ? page.diskById[g.show.series_id] || null : null }
    // The series on disk no torrent in the client is of, the biggest first
    readonly property var diskOnly: {
        var taken = {}
        for (var i = 0; i < showGroups.length; i++) { var c = page.cardOfGroup(showGroups[i]); if (c) taken[c.id] = true }
        return diskCards.filter(function(c) { return !taken[c.id] }).sort(function(a, b) { return (b.bytes_on_disk || 0) - (a.bytes_on_disk || 0) })
    }
    readonly property real diskBytes: diskCards.reduce(function(n, c) { return n + (c.bytes_on_disk || 0) }, 0)
    readonly property var watched: frame.watchedOf(diskCards)
    readonly property real watchedBytes: watched.bytes
    // A show's line in Downloaded: how many episodes, how big, how much of it is watched
    function diskLedger(c) {
        var parts = [c.kind === "Movie" ? words.t("downloads-disk-film") : words.t("count-episodes", { count: c.episodes_on_disk || 0 }), words.bytes(c.bytes_on_disk || 0)]
        if (c.watched_bytes > 0 && c.watched_bytes < c.bytes_on_disk) parts.push(words.t("downloads-disk-watched", { size: words.bytes(c.watched_bytes) }))
        else if (c.watched_bytes > 0) parts.push(words.t("downloads-disk-all-watched"))
        return parts.join(", ")
    }

    // ---- Right-click on a torrent group (#266): the frame adds the series' deletes when
    // the group is of one; this adds taking the torrents out of the client
    property var hoverGroup: null
    property Item hoverGroupItem: null
    function hoverOn(item, g, on) {
        if (on) { page.hoverGroupItem = item; page.hoverGroup = g }
        else if (page.hoverGroupItem === item) { page.hoverGroupItem = null; page.hoverGroup = null }
    }
    function contextItems() {
        // A line of the activity column (#1004): its torrent's folder
        // Only for a client that keeps its files on this machine: another's paths are its own
        var line = activity.visible ? activity.hoverTorrent : null
        if (line) {
            var here = page.target === null && !!page.status && !!page.status.save_folder && page.status.save_folder.here
            var folder = here ? activity.saveFolderOf(line) : ""
            return folder === "" ? [] : [{ text: words.t("frame-open-folder"), icon: "folder-open", action: function() { frame.openLink(Fmt.fileUrl(folder)) } }]
        }
        var g = page.hoverGroup, anchor = page.hoverGroupItem
        if (!g || !anchor || !page.home || page.lens !== "downloaded") return []
        return [{ text: words.t("downloads-remove-group-torrents", { count: g.torrents.length }), icon: "x",
                  action: function() { page.askRemoveGroup(anchor, g) } }]
    }
    function hasGap(c) {
        var s = String(c.cubes || "")
        return c.kind === "Show" && !c.hidden && (s.indexOf("m") >= 0 || (s.indexOf("g") >= 0 && /[dlw]/.test(s)))
    }
    readonly property var gapCards: libCards.filter(hasGap)
    readonly property var airingCards: libCards.filter(function(c) { return c.kind === "Show" && !c.hidden && (c.status === "Releasing" || !!c.next_airing) })
    // "Episodes 4 and 7 missing, 8 to 12 not downloaded"
    function runs(ns) {
        if (!ns.length) return ""
        var parts = [], a = ns[0], b = ns[0]
        for (var i = 1; i <= ns.length; i++) {
            if (i < ns.length && ns[i] === b + 1) { b = ns[i]; continue }
            parts.push(a === b ? String(a) : words.t("downloads-run-span", { from: a, to: b }))
            if (i < ns.length) { a = ns[i]; b = ns[i] }
        }
        if (parts.length === 2) return words.t("downloads-run-pair", { first: parts[0], second: parts[1] })
        return parts.join(", ")
    }
    function gapWords(c) {
        var s = String(c.cubes || ""), miss = [], tail = []
        for (var i = 0; i < s.length; i++) { if (s[i] === "m") miss.push(i + 1); else if (s[i] === "g") tail.push(i + 1) }
        var out = []
        if (miss.length) out.push(words.t("downloads-gap-missing", { count: miss.length, runs: page.runs(miss) }))
        if (tail.length) out.push(out.length ? words.t("downloads-gap-then-not-downloaded", { runs: page.runs(tail) }) : words.t("downloads-gap-not-downloaded", { count: tail.length, runs: page.runs(tail) }))
        return out.join(", ")
    }
    property string lens: frame.downloadsLens
    onLensChanged: { frame.downloadsLens = lens; see(lens) }
    // The lenses looked at on this visit: a lens builds its cards when it is first shown (#1914)
    property var lensSeen: ({})
    function see(lens) { if (lens === "" || page.lensSeen[lens]) return; var m = Object.assign({}, page.lensSeen); m[lens] = true; page.lensSeen = m }
    // The first visit opens on the first lens with something in it, not on an empty one
    readonly property string firstLens: gapCards.length > 0 ? "gaps" : diskCards.length > 0 ? "downloaded" : airingCards.length > 0 ? "airing" : "gaps"

    // ---- The suggestions under the field: library shows, then AniList's
    property var aniHits: []
    property real aniJob: -1
    // Whether AniList has said what it has for the text in the field: "out" until then,
    // "done", or "failed" when it could not be asked, a magnet with no name among them
    property string aniState: "out"
    // Index 0 is the release search row, there only while a source is on; the shows start at 1
    readonly property bool canSearchReleases: enabledEndpoints.length > 0 && !magnetMode
    readonly property int suggestFirst: canSearchReleases ? 0 : 1
    // The row a person stepped to, by its own key, so it stays the picked one when others
    // come in above it; "" while nobody has, and the page picks
    property string suggestKey: ""
    readonly property int suggestIndex: {
        var at = suggestKey === "" ? -1 : suggestKeys.indexOf(suggestKey)
        return at >= 0 ? at : magnetMode ? magnetPick : suggestFirst
    }
    property bool suggestClosed: false
    readonly property string query: search.text.trim()
    // ---- A magnet link in the field: what it names, read by the core
    readonly property bool magnetMode: /^magnet:\?/i.test(page.query)
    readonly property var magnet: {
        if (!page.magnetMode) return null
        var r = Door.call("ReadMagnet", { link: page.query })
        return r.error ? { hash: "", name: "", show: "", episode: null, batch: false } : r.reply.magnet
    }
    readonly property bool magnetOk: !!page.magnet && page.magnet.hash !== ""
    // A magnet is offered only the shows its own name finds: what an earlier query found
    // goes at once, and an answer still out for it is dropped
    function dropAniHits() { page.aniHits = []; page.aniJob = -1; page.aniState = "out" }
    onMagnetModeChanged: page.dropAniHits()
    onMatchTextChanged: if (page.magnetMode) page.dropAniHits()
    // What the shows are matched by: the show the magnet's name is a release of
    readonly property string matchText: page.magnetMode ? (page.magnet ? page.magnet.show : "") : page.query
    // How well a show's names match a magnet's: 2 when one is the show, 1 when one holds the
    // other in whole words ("Air" is in "Air Example", never in "Fairy Example"), else 0.
    // Chinese and Japanese put no spaces between words, so there it is held anywhere
    function magnetScore(names) {
        var want = page.norm(page.matchText), best = 0
        if (want.length < 2) return 0
        names.forEach(function(n) {
            var k = page.norm(n)
            if (!k) return
            if (k === want) best = 2
            else if ((" " + k + " ").indexOf(" " + want + " ") >= 0 || (" " + want + " ").indexOf(" " + k + " ") >= 0) best = Math.max(best, 1)
            else {
                var part = k.length < want.length ? k : want, whole = part === k ? want : k
                if (part.length > 1 && /[\u3040-\u30ff\u3400-\u9fff]/.test(part) && whole.indexOf(part) >= 0) best = Math.max(best, 1)
            }
        })
        return best
    }
    // The magnet names an episode or a batch of them, so it is no film
    readonly property bool magnetNumbered: !!magnet && (magnet.batch || (magnet.episode !== null && magnet.episode !== undefined))
    readonly property var libHits: {
        var q = page.query.toLowerCase()
        if (q.length < 2) return []
        var out = []
        for (var i = 0; i < libCards.length && out.length < 5; i++) {
            var c = libCards[i], t = c.titles || {}
            var hay = [c.title, t.romaji, t.english, t.native, t.folder].join(" ").toLowerCase()
            if (hay.indexOf(q) >= 0) out.push(c)
        }
        return out
    }
    readonly property var aniOnly: {
        var ids = {}
        for (var i = 0; i < libCards.length; i++) if (libCards[i].match_info && libCards[i].match_info.anilist_id) ids[libCards[i].match_info.anilist_id] = libCards[i]
        return aniHits.filter(function(h) { return !ids[h.id] })
    }
    // { key, lib | ani, exact, near }: the library's first, and for a magnet an exact name, the
    // library's or AniList's, before every one that only overlaps
    readonly property var suggestRows: {
        function ofLib(c) { return { key: "lib" + c.id, lib: c } }
        function ofAni(h) { return { key: "ani" + h.id, ani: h } }
        if (!page.magnetMode) return libHits.map(ofLib).concat(aniOnly.slice(0, 5).map(ofAni))
        var named = {}, near = {}
        aniHits.forEach(function(h) { (page.magnetScore(page.namesOfHit(h)) === 2 ? named : near)[h.id] = true })
        var libs = [[], [], []], anis = [[], [], []], known = Object.keys(named).length > 0
        // The exact ones: whom AniList says the name is, then by a name, then by the folder alone
        var exact = [[], [], []]
        libCards.forEach(function(c) {
            var id = c.match_info ? c.match_info.anilist_id : 0
            var byName = page.magnetScore(page.namesOfCard(c)), row = ofLib(c)
            var score = id && named[id] ? 2 : Math.max(byName, page.magnetScore([(c.titles || {}).folder]))
            // AniList found it by the magnet's name, so it is offered, first of those that overlap.
            // It is another show when AniList has one of that very name, whatever its folder says
            row.near = !!(id && near[id])
            if (row.near && (score === 0 || known)) score = 1
            if (score === 2) exact[id && named[id] ? 0 : byName === 2 ? 1 : 2].push(row)
            else if (row.near) libs[score].unshift(row)
            else libs[score].push(row)
        })
        libs[2] = exact[0].concat(exact[1], exact[2])
        aniOnly.forEach(function(h) { anis[named[h.id] ? 2 : 1].push(ofAni(h)) })
        libs[2].concat(anis[2]).forEach(function(r) { r.exact = true })
        return libs[2].concat(anis[2], libs[1].slice(0, 5), anis[1].slice(0, 5))
    }
    readonly property var suggestKeys: ["search"].concat(suggestRows.map(function(r) { return r.key }), magnetOk ? ["film"] : [])
    // The row Return takes for a magnet nobody has stepped from: the series of its exact name,
    // or Film once AniList has answered and the name is no show's. 0 is none: a name that only
    // overlaps, and Film while AniList cannot be reached or found a library show by the name,
    // are a person's to pick
    readonly property int magnetPick: {
        var film = suggestRows.length + 1, exact = false
        for (var i = 0; i < suggestRows.length; i++) {
            var r = suggestRows[i]
            if (!r.exact) continue
            exact = true
            if (r.lib ? r.lib.kind !== "Movie" : String(r.ani.format).toUpperCase() !== "MOVIE") return i + 1
        }
        if (!exact && suggestRows.some(function(r) { return r.near && r.lib.kind !== "Movie" })) return 0
        return magnetOk && !magnetNumbered && aniState === "done" ? film : 0
    }
    // Every row a key can step to: the shows, and for a magnet Film after them
    readonly property int suggestCount: suggestRows.length + (magnetOk ? 1 : 0)
    readonly property bool suggesting: !suggestClosed && query.length >= 2 && (search.editing || magnetMode) && page.state === null && !page.searching
    Timer {
        id: aniDebounce
        interval: 300
        onTriggered: {
            if (page.matchText.length < 2) { page.aniHits = []; page.aniState = page.magnetMode ? "failed" : "done"; return }
            var r = Door.call("SearchProvider", { provider: "Anilist", query: page.matchText, limit: 8 })
            if (r.error) page.aniState = "failed"
            else page.aniJob = r.reply.job
        }
    }
    // The row at `index` (1 and up) as Return or a click takes it
    function pickAt(index) {
        if (index < 1 || index > page.suggestCount) return
        if (index <= page.suggestRows.length) page.pickSuggestion(page.suggestRows[index - 1])
        else page.pickSuggestion({ film: true })
    }
    function pickSuggestion(row) {
        if (!row) return
        if (page.magnetMode) { page.getMagnet(row); return }
        page.suggestClosed = true
        if (row.lib) page.openGet(page.showFromCard(row.lib, page.query))
        else page.openGet(page.showFromHit(row.ani, page.query))
    }

    // ---- Which name a show goes by here. The one that was typed, when it is one of its
    // names (search "Kino no Tabi" with the app in English and Kino no Tabi is what shows);
    // otherwise the app's title language. Releases are searched by the romaji name, which is
    // what release files carry, and by its other names when that finds nothing.
    function norm(t) { return String(t || "").toLowerCase().replace(/[^a-z0-9\u00c0-\uffff]+/g, " ").trim() }
    function namesOfHit(h) { return [h.romaji, h.english, h.title, h.native].concat(h.synonyms || []).filter(function(n) { return !!n }) }
    function namesOfCard(c) { var t = c.titles || {}; return [t.romaji, t.english, c.title, t.native].filter(function(n) { return !!n }) }
    function preferredOfHit(h) {
        var lang = Door.preferences.title_language || "Romaji"
        if (lang === "Native" && h.native) return h.native
        return lang === "English" ? (h.english || h.romaji || h.title) : (h.romaji || h.title || h.english)
    }
    function typedName(names, typed) {
        var q = page.norm(typed)
        if (q.length < 2) return ""
        for (var i = 0; i < names.length; i++) if (page.norm(names[i]) === q) return names[i]
        for (var j = 0; j < names.length; j++) { var n = page.norm(names[j]); if (n.indexOf(q) === 0 || (q.length >= 4 && n.indexOf(q) >= 0)) return names[j] }
        return ""
    }
    function nameOfHit(h, typed) { return page.typedName(page.namesOfHit(h), typed) || page.preferredOfHit(h) }
    function nameOfCard(c, typed) { return page.typedName(page.namesOfCard(c), typed) || c.title }
    // The release queries, best first: the romaji, then whatever else it is called, then
    // each name cut before a subtitle that follows a numeral (Clevatess II from "Clevatess
    // II: Majuu no Ou to ..."), as release groups write a sequel. grid.rs `search_names`
    function queriesOf(names, first) {
        var out = [], seen = {}
        function add(n) { var k = page.norm(n); if (n && k && !seen[k]) { seen[k] = true; out.push(String(n)) } }
        ;[first].concat(names).forEach(add)
        out.slice().forEach(function(n) {
            var m = /^(.*?\S\s(?:II|III|IV|VI|VII|VIII|IX|XI|XII))(?::\s|\s-\s)/.exec(n)
            if (m) add(m[1].trim())
        })
        return out
    }

    // ---- A magnet downloads where its row says: into a library show's folder, under the
    // name the show view would give a show not in the library yet, or into the films' folder.
    // The core checks it for a video once the client knows its files
    function takeMagnet(link) {
        page.closeGet()
        page.clearSearch()
        search.text = link
        page.suggestClosed = false
        page.suggestKey = ""
        scroll.contentY = 0
        // Once the field it just showed is up
        Qt.callLater(search.focusInput)
    }
    function getMagnet(row) {
        if (!page.magnetOk) return
        var link = page.query, m = page.magnet, download
        if (row.film) download = { film: link, needsVideo: true }
        else {
            var show = row.lib ? page.showFromCard(row.lib, m.show) : page.showFromHit(row.ani, m.show)
            // Never rolling: a pasted magnet is fetched whole, as it was asked for
            var options = { needs_video: true, rolling: false }
            if (row.lib) options.series = row.lib.id
            download = { items: [{ title: m.name || m.hash, link: link }], name: show.folderName || show.saveName || show.title, options: options }
        }
        frame.downloadSends.send({ title: m.name || m.show || m.hash, key: "", taker: page.taker(), magnet: link, download: download, follow: null })
        search.text = ""
    }

    // ---- What was sent (#2252). It lives in the frame and goes on without this page; the
    // page tells the end of what belongs to the show or the list it has up, and the frame
    // tells the rest in a toast
    function showKey(show) { return !show ? "" : show.seriesId >= 0 ? "s" + show.seriesId : show.anilistId > 0 ? "a" + show.anilistId : "n" + (page.norm(show.title) || show.title) }
    readonly property string getKey: showKey(getShow)
    readonly property string listUp: state !== null && detail === null && getShow === null && items.length > 0 ? listKey : ""
    function pendingFor(key) { return key !== "" && frame.downloadSends.sending(key) }
    // The magnet a refusal put back in the field, until the field says something else
    property string magnetBack: ""
    // Whether the end of `s` was shown here
    function tell(s) {
        // What was taken is no longer ticked, whether or not its list is up
        if (s.added && s.links && s.key === page.listKey) {
            var left = Object.assign({}, page.selected)
            s.links.forEach(function(l) { delete left[l] })
            page.selected = left
        }
        if (!page.visible) return false
        if (s.subscribed) page.loadRules()
        // A magnet refused at once is back in its field, until another try of it goes through
        if (s.magnet && s.refused && search.text === "") { search.text = s.magnet; page.magnetBack = s.magnet }
        else if (s.magnet && !s.error && page.magnetBack === s.magnet) {
            page.magnetBack = ""
            if (search.text === s.magnet) search.text = ""
        }
        if (s.key === "") return false
        if (s.key === page.getKey) {
            page.getLine = frame.downloadSends.said(s)
            page.failGet(s.error ? frame.downloadSends.half(s) : null, function() { page.getLine = ""; page.failGet(null); frame.downloadSends.again(s) })
            return true
        }
        if (s.key !== page.listUp) return false
        page.listEnd(s.title, s.error, s.added && !s.added.pending && !s.follow ? words.t("downloads-added-torrents", { count: s.added.count }) : frame.downloadSends.said(s),
                     function() { frame.downloadSends.again(s) }, s.of)
        // A host's rule lives there: its result names no folder, and there is nothing here to
        // open. A failure told on the list keeps it up
        if (s.subscribed && s.subscribed.save_path && page.listEnds.every(function(e) { return e.ok })) page.watchSubscription(s.subscribed)
        return true
    }

    // ---- The show view: a show, its providers' releases, the plan
    property var getShow: null
    property var getResults: ({})
    property string getActive: ""
    property var getJobs: ({})
    readonly property bool getActing: pendingFor(getKey)
    property string getLine: ""
    property string getError: ""
    property string getErrorDetail: ""
    // The Get error's button: { label, act }
    property var getFix: ({})
    function failGet(e, retry) {
        page.getError = e ? page.errorWords(e) : ""
        page.getErrorDetail = e ? page.detailOf(e) : ""
        page.getFix = e ? page.fixOf(e, retry) : ({})
    }
    // The torrents that fill a show: linked to its series, or saved under a folder named
    // as it is (a show not scanned into the library yet)
    function keyOf(s) { return String(s || "").toLowerCase().replace(/[^a-z0-9]+/g, "") }
    function torrentsOfShow(show) {
        if (!show) return []
        var want = [keyOf(show.folderName), keyOf(show.saveName), keyOf(show.title)].filter(function(k) { return k !== "" })
        var named = show.hashes || []
        return torrents.filter(function(t) {
            if (show.seriesId >= 0 && t.series_id === show.seriesId) return true
            if (named.indexOf(t.hash) >= 0) return true
            var k = keyOf(Fmt.baseName(t.save_path || "")), c = keyOf(Fmt.baseName(t.content_path || ""))
            return want.indexOf(k) >= 0 || want.indexOf(c) >= 0
        })
    }
    function showFromCard(c, typed) {
        var t = c.titles || {}
        var queries = page.queriesOf(page.namesOfCard(c), t.romaji || c.title)
        return { title: page.nameOfCard(c, typed || ""), query: queries[0], queries: queries, poster: c.poster || "", cubes: c.cubes || "", here: c.episodes_here || null, total: c.total_episodes || 0,
                 names: page.namesOfCard(c), anilistId: c.match_info && c.match_info.anilist_id ? c.match_info.anilist_id : 0, seriesId: c.id, status: c.status || "", format: c.format || "", year: c.year || 0, nextAiring: c.next_airing || null,
                 airing: c.status === "Releasing" || !!c.next_airing, folderName: Fmt.baseName(c.path || "") }
    }
    function showFromHit(h, typed) {
        var queries = page.queriesOf(page.namesOfHit(h), h.romaji || h.title)
        var title = page.nameOfHit(h, typed || "")
        // A show not in the library is saved under its own name, but never the native one:
        // the library links folders by their latin titles
        return { title: title, saveName: title === h.native ? (h.romaji || h.english || h.title) : title, query: queries[0], queries: queries, poster: h.cover_url || "", cubes: h.episodes ? "g".repeat(Math.min(h.episodes, 400)) : "", total: h.episodes || 0,
                 names: [h.romaji, h.english, h.title, h.native].filter(function(n) { return !!n }), anilistId: h.id || 0, seriesId: -1, status: "", format: h.format || "", year: h.year || 0, nextAiring: null, airing: false, folderName: "" }
    }
    function showFromLink(s) {
        for (var i = 0; i < libCards.length; i++) if (libCards[i].id === s.series_id) return page.showFromCard(libCards[i])
        return { title: s.title, query: s.title, poster: s.poster || "", cubes: s.cubes || "", total: s.total_episodes || 0, seriesId: s.series_id,
                 status: s.status || "", format: "", year: 0, nextAiring: s.next_airing || null, airing: s.status === "Releasing" || !!s.next_airing, folderName: Fmt.baseName(s.path || "") }
    }
    // A show made from a torrent the library does not know: the name as a release title says
    // it, cut down to the show, unless the folder it saves into is named for the show
    function showName(name) {
        var n = String(name || "").replace(/\.(mkv|mp4|avi)$/i, "")
        n = n.replace(/\[[^\]]*\]|\([^)]*\)/g, " ").replace(/[._]/g, " ")
        n = n.replace(/\sS\d{1,2}(E\d{1,4})?\b.*$/i, " ").replace(/\s-\s\d{1,4}(v\d)?\b.*$/, " ")
        n = n.replace(/\b(batch|complete|2160p|1080p|720p|480p|web-?dl|bluray|bd|x264|x265|hevc|aac|multi-?sub).*$/i, " ")
        return n.replace(/\s+/g, " ").replace(/[\s-]+$/, "").trim()
    }
    function showFromTorrent(t) {
        // A folder that several shows share says nothing of this one
        var folder = page.sharedFolders[page.folderOf(t.save_path)] ? "" : Fmt.baseName(t.save_path || "")
        var title = page.showName(t.name)
        if (folder !== "" && keyOf(folder) !== "" && keyOf(t.name).indexOf(keyOf(folder)) >= 0) title = folder
        if (title === "") title = folder !== "" ? folder : String(t.name || "")
        var total = 0, files = t.files || []
        for (var i = 0; i < files.length; i++) if (files[i].episode !== null && files[i].episode !== undefined) total = Math.max(total, files[i].episode)
        if (t.episode !== null && t.episode !== undefined) total = Math.max(total, t.episode)
        return { title: title, query: title, poster: "", cubes: "", total: total, seriesId: -1, status: "", format: "", year: 0, nextAiring: null, airing: false,
                 folderName: folder, hashes: [t.hash] }
    }
    // An Activity row: the show it fills, or one made from the torrent's name and folder
    function openFromTorrent(t) {
        var shows = activity.shows
        if (t.series_id !== null && t.series_id !== undefined && shows[t.series_id]) page.openGet(page.showFromLink(shows[t.series_id]))
        else page.openGet(page.showFromTorrent(t))
    }
    // `searchAtOnce` (a list entry's click, #734) asks the first source that is on for the
    // releases without a click on it: one source, so the shared limiter sees one search.
    function openGet(show, searchAtOnce) {
        page.dropGet()
        page.getShow = show
        page.getResults = ({})
        page.getActive = ""
        page.getLine = ""
        page.failGet(null)
        page.gridReturn = null
        page.dropSearches()
        page.state = null
        page.startList("", false)
        page.detail = null
        page.history = []
        scroll.contentY = 0
        page.searchFirst = searchAtOnce === true
        page.fetchFirst()
    }
    property bool searchFirst: false
    function fetchFirst() {
        if (!page.searchFirst || !page.getShow) return
        var on = page.enabledEndpoints
        if (!on.length) return
        page.searchFirst = false
        page.fetchGet(on[0].name)
    }
    // The sources may arrive after the page opens on a show: the search waits for them. A
    // source switched on also clears the line that said none was
    onEnabledEndpointsChanged: { page.clearAllOff(); page.fetchFirst() }
    function closeGet() { page.dropGet(); page.searchFirst = false; page.getShow = null; page.getResults = ({}); page.getActive = "" }
    // Left running, they would hold the next search back at the same source's pace
    function dropGet() {
        var jobs = page.getJobs
        page.getJobs = ({})
        for (var job in jobs) Door.call("CancelJob", { job: Number(job) })
    }
    Component.onDestruction: { if (frame.downloadSends.page === page) frame.downloadSends.page = null; page.dropGet(); page.dropSearches() }
    function setResult(name, r) { var m = Object.assign({}, page.getResults); m[name] = r; page.getResults = m }
    function fetchGet(name) {
        if (!page.getShow || !page.sourceOn(name)) return
        page.getActive = name
        var have = page.getResults[name]
        if (have && (have.state === "done" || have.state === "searching")) return
        page.searchGetAs(name, 0)
    }
    // One provider's search by the show's `at`th name; an empty answer moves on to the next
    function searchGetAs(name, at) {
        var qs = page.getShow.queries || [page.getShow.query]
        var r = Door.searchReleases(qs[at], name)
        if (r.error) { page.setResult(name, { state: "error", error: page.errorWords(r.error), detail: page.detailOf(r.error) }); return }
        var j = Object.assign({}, page.getJobs); j[r.reply.job] = name; page.getJobs = j
        page.setResult(name, { state: "searching", label: at > 0 ? words.t("downloads-trying-query", { query: qs[at] }) : "", elapsed: 0, start: Date.now(), at: at })
    }
    Timer {
        interval: 500; repeat: true
        running: { for (var k in page.getResults) if (page.getResults[k].state === "searching") return true; return false }
        onTriggered: {
            var m = Object.assign({}, page.getResults)
            for (var k in m) if (m[k].state === "searching") m[k] = Object.assign({}, m[k], { elapsed: (Date.now() - m[k].start) / 1000 })
            page.getResults = m
        }
    }
    function getAndFollow(plan) {
        page.getLine = ""
        page.failGet(null)
        var options = plan.options || {}
        frame.downloadSends.send({
            title: page.getShow.title, key: page.getKey, taker: page.taker(),
            download: plan.items.length ? { items: plan.items, name: plan.name, options: options } : null,
            follow: plan.follow ? { query: plan.followQuery, endpoint: plan.endpoint, items: plan.followItems, name: plan.name,
                                    wire: plan.query !== plan.followQuery ? plan.query : "", series: options.series != null ? options.series : -1 } : null
        })
    }
    // The release list a show's grid opens is a step away from the grid: the show, what each
    // provider found and the field's text are kept, so Back to the grid puts them back
    property var gridReturn: null
    function listFromGet(name) {
        var res = page.getResults[name]
        if (!res || !res.search) return
        var kept = {}
        for (var k in page.getResults) if (page.getResults[k].state === "done") kept[k] = page.getResults[k]
        page.gridReturn = { show: page.getShow, results: kept, active: page.getActive, text: search.text }
        search.text = res.query
        page.closeGet()
        page.startList(res.query, false)
        // What the show's other sources found is of this show too, a click on its chip away
        var found = {}
        for (var n in kept) if (kept[n].search && kept[n].search.endpoint === n) found[n] = { state: "done", search: kept[n].search }
        found[name] = { state: "done", search: res.search }
        page.searchResults = found
        page.adoptFrom(name)
        scroll.contentY = 0
    }
    function backToGrid() {
        var back = page.gridReturn
        if (!back) return
        search.text = back.text
        page.openGet(back.show)
        page.getResults = back.results
        page.getActive = back.active
    }

    // ---- The search: the state the core asks the page to hold, and the trail for Back
    property var state: null
    property var history: []
    // A release search asks every source that is on, a job each. `searchJobs` is job to
    // source; `searchResults` is source to { state: "searching" | "done" | "error" | "idle",
    // search, error }, kept so a click on a source's chip shows what it found. `state` holds
    // the one on screen; narrowing it is a step on that source alone (`searchJob`).
    property var searchJobs: ({})
    property var searchResults: ({})
    property string adoptedFrom: ""
    property real searchJob: -1
    // What the list on screen is a search for: another source is asked the same, whatever the
    // field says by then. `listTyped` is false for a show's own list, opened from its grid,
    // and `listKey` tells this list's sends from those of one before it
    property string listQuery: ""
    property bool listTyped: false
    property string listKey: ""
    property int listCount: 0
    // Another show's list, or none: a folder name typed, a show dismissed and what was sent
    // were the last one's
    function startList(query, typed) {
        page.listQuery = query
        page.listTyped = typed
        page.listCount += 1
        page.listKey = query === "" ? "" : "l" + page.feedEpoch + "." + page.listCount
        page.nameText = ""
        page.showDismissed = false
        page.listEnds = []
    }
    property bool searching: false
    property string notice: ""
    property string searchError: ""
    // The search error's Details and its button: { detail, label, act }
    property var searchFix: ({})
    // A search error in plain words, with the button that does the fix (#538)
    // `allOff` marks an error that says no source is on: whichever control switches one on
    // clears it
    function sayOnSearch(text, detail, label, act, allOff) {
        page.searchFix = { detail: detail || "", label: act ? label : "", act: act || null, allOff: !!allOff }
        page.searchError = text
    }
    function clearAllOff() {
        if (page.searchError === "" || !page.searchFix.allOff || page.enabledEndpoints.length === 0) return
        page.searchError = ""
        page.searchFix = ({})
    }
    property var selected: ({})
    property int hoveredGroup: -1
    property string nameText: ""
    property var preview: null
    property real previewJob: -1
    // How each thing sent from this list ended, and a preview that failed:
    // { of, title, ok, text, detail, label, act }, `of` what was sent and "" for a preview
    property var listEnds: []
    readonly property bool acting: pendingFor(listKey)
    function listEnd(title, error, text, retry, of) {
        var end = { of: of || "", title: title, ok: !error, text: error ? page.errorWords(error) : text, detail: error ? page.detailOf(error) : "" }
        var fix = error ? page.fixOf(error, retry ? function() { page.dropEnd(end); retry() } : null) : ({})
        end.label = fix.label || ""
        end.act = fix.act || null
        page.listEnds = page.listEnds.concat([end])
    }
    function dropNotes() { page.listEnds = page.listEnds.filter(function(e) { return e.of !== "" }) }
    function dropEnd(end) { page.listEnds = page.listEnds.filter(function(e) { return e !== end }) }
    // Sent from the list. What went well is old news once nothing is under way, and so are a
    // preview that failed and the last try of the same thing; another one's failure stays until
    // it is tried again
    function sendFromList(what) {
        what.of = what.follow ? "follow:" + what.title : (what.download.film ? "film:" : "get:") + what.links.join(" ")
        page.listEnds = page.listEnds.filter(function(e) { return e.of !== "" && (e.ok ? page.acting : e.of !== what.of) })
        frame.downloadSends.send(Object.assign({ key: page.listKey, taker: page.taker(), download: null, follow: null }, what))
    }
    // The button an error offers, read the way frame.fail reads it (#538): a settings fix
    // opens that tab, a retry runs `retry` again, and an error with no fix offers nothing
    function fixOf(e, retry) {
        var fix = String(e && e.fix !== undefined ? e.fix : "retry")
        if (fix.indexOf("settings:") === 0) {
            var tab = fix.slice(9)
            return { label: words.t("action-open-settings"), act: function() { frame.go("settings", { tab: tab }) } }
        }
        return fix === "retry" && retry ? { label: words.t("action-try-again"), act: retry } : ({})
    }
    // A search error from a call, with its button
    function failSearch(e, retry) { var f = page.fixOf(e, retry); page.sayOnSearch(page.errorWords(e), page.detailOf(e), f.label, f.act) }
    readonly property var items: state && state.items ? state.items : []
    readonly property var groups: state && state.groups ? state.groups : []
    readonly property int selectedCount: { var n = 0; for (var k in selected) if (selected[k]) n++; return n }
    // Dismissed, the show the search guessed is out of everything: the strip, what is on disk
    // and what is missing were its own
    readonly property var facts: {
        var all = state && state.facts ? state.facts : []
        return showDismissed ? all.map(function(f) { return f ? Object.assign({}, f, { on_disk: false, other_on_disk: false }) : f }) : all
    }
    readonly property var searchShow: state && state.show && !showDismissed ? state.show : null
    // The search's own progress: the phase the core reports, the seconds since it began,
    // the ceiling an on-demand endpoint's start has (0 for any other), the endpoint asked
    property string searchLabel: ""
    property real searchTotal: 0
    property real searchStartMs: 0
    property real searchElapsed: 0
    property string searchEndpoint: ""
    Timer { interval: 250; repeat: true; running: page.searching; onTriggered: page.searchElapsed = (Date.now() - page.searchStartMs) / 1000 }
    // What the core read off the endpoint's own feed: link -> entry and title -> entry,
    // gathered over the whole search (a step back keeps its dates)
    property var extras: ({})
    property var extrasByTitle: ({})
    property string datesState: "loading"
    property string sortKey: ""
    property bool sortDesc: true
    property bool showDismissed: false
    readonly property real selectedBytes: {
        var n = 0
        for (var i = 0; i < items.length; i++) if (selected[items[i].link]) {
            var f = facts[i], e = extras[items[i].link]
            n += f && f.size_bytes ? f.size_bytes : e && e.size_bytes ? e.size_bytes : 0
        }
        return n
    }
    // The releases for the episodes the library lacks: for each episode in the list that is
    // not on disk, the one with the most seeders
    readonly property var missingPicks: {
        if (!searchShow) return []
        var best = {}
        for (var i = 0; i < items.length; i++) {
            var f = facts[i]
            if (!f || f.batch || f.on_disk || f.other_on_disk || f.episode === null || f.episode === undefined) continue
            var k = String(f.episode), seeds = items[i].seeders
            if (seeds === null || seeds === undefined) { var e = extras[items[i].link]; seeds = e && e.seeders !== null && e.seeders !== undefined ? e.seeders : -1 }
            if (!(k in best) || seeds > best[k].seeds) best[k] = { i: i, seeds: seeds }
        }
        var out = []
        for (var key in best) out.push(best[key].i)
        return out
    }
    readonly property int onDiskCount: { var n = 0; for (var i = 0; i < facts.length; i++) if (facts[i] && facts[i].on_disk) n++; return n }
    readonly property int otherOnDiskCount: { var n = 0; for (var i = 0; i < facts.length; i++) if (facts[i] && facts[i].other_on_disk) n++; return n }

    // ---- The lists
    readonly property var rules: frame.downloadsRules
    readonly property bool rulesLoaded: frame.downloadsRulesRead
    readonly property string rulesError: frame.downloadsRulesError
    property var torrents: []
    property var transfer: null
    // The last read while a removal's question is open, kept off the page until it closes: a
    // fresh list would rebuild what the question was opened from
    property var heldTorrents: []
    // Series id to the ShowLink the last torrents read named
    property var shows: ({})
    property bool torrentsRead: false
    property string torrentsError: ""
    property string torrentsErrorDetail: ""
    property var torrentsFix: ({})
    function failTorrents(e) {
        page.torrentsError = page.errorWords(e)
        page.torrentsErrorDetail = page.detailOf(e)
        page.torrentsFix = page.fixOf(e, page.pollTorrents)
    }
    // What is being removed, by key: "r:" a rule name, "g:" a group key, "t:" a hash
    property var removing: ({})
    // Removals waiting their turn ({ target, choice, keys, client }), and the one running.
    // `client` is the torrent client the question was about
    property var queue: []
    property var running: null
    property real runningJob: -1
    // Shows' rules being cut to one (#1496), by job: the card's leading rule and the
    // marks of the rules the job removes
    property var keepJobs: ({})
    function keeping(name) { for (var j in page.keepJobs) if (page.keepJobs[j].lead === name) return true; return false }
    property real nowMs: Date.now()
    Timer { interval: 30000; repeat: true; running: page.visible && !frame.removalOpen; onTriggered: page.nowMs = Date.now() }
    // A removal's marks stay until the read after it no longer lists what it took
    onRulesChanged: page.pruneRemoving()
    onTorrentsChanged: page.pruneRemoving()

    // ---- The show open inside the page: { key, rule, folder, seriesId, title }
    property var detail: null
    // Its feed as last read: { url, entries, loading, error }
    property var feed: null

    function reload() {
        var r = Door.call("GetDownloads", {})
        if (r.error) { frame.fail(r.error, page.reload); return }
        page.status = r.reply.status
    }
    function connect() {
        var r = Door.call("ConnectDownloads", {})
        if (r.error) { frame.fail(r.error, page.connect); return }
        page.connectJob = r.reply.job !== undefined ? r.reply.job : -1
        page.connecting = true
        page.heldBefore = page.torrentOn
        page.repoll = true
    }
    function loadRules() { frame.readDownloadsRules() }
    // The client chip's menu: every saved client and Anibeam's own, the one in use ticked,
    // then the settings. A pick switches the downloads to it and reconnects.
    function clientMenu() {
        var s = page.status ? page.status.settings : null
        var items = []
        for (var i = 0; i < page.savedClients.length; i++) {
            var c = page.savedClients[i]
            var inUse = !!s && s.torrent_mode === "Existing" && c.id === s.active_client
            items.push({ text: c.name, icon: inUse ? "check" : "hard-drive", action: page.useClient.bind(null, c.id) })
        }
        var own = !!s && s.torrent_mode === "Managed"
        items.push({ text: words.t("downloads-builtin-client"), icon: own ? "check" : "play", action: page.useClient.bind(null, "") })
        items.push({ text: words.t("downloads-client-settings"), icon: "settings", action: function() { frame.go("settings", { tab: "downloads" }) } })
        return items
    }
    function useClient(id) {
        var r = Door.call("UseTorrentClient", { id: id || null })
        if (r.error) { frame.fail(r.error, function() { page.useClient(id) }); return }
        frame.forgetDownloadsRules()
        page.torrents = []
        page.clientLost = false
        page.connect()
        // What answered was the client before this one
        page.heldBefore = false
    }
    function pollTorrents() {
        var r = Door.call("ListTorrents", {})
        if (r.error) page.failTorrents(r.error)
    }
    // A call error in plain words with what to do next (#538): the bridge's own sentences,
    // never the core's message alone; that stays one click away, under Details
    function errorWords(e) {
        if (e && e.plain) return e.plain + (e.next ? " " + e.next : "")
        var m = String(e && e.message ? e.message : "")
        return m === "" ? words.t("downloads-error-unknown") : m
    }
    // The core's own message for Details, when it says more than the plain words
    function detailOf(e) {
        var m = String(e && e.message ? e.message : "")
        return m !== "" && m !== page.errorWords(e) ? m : ""
    }

    // ---- The search
    function pendingNames() { var out = []; for (var k in page.searchResults) if (page.searchResults[k].state === "searching") out.push(k); return out }
    // Cancels what is still out and forgets what came back; the state on screen stays
    function dropSearches() {
        for (var j in page.searchJobs) Door.call("CancelJob", { job: Number(j) })
        if (page.searchJob >= 0) { var refining = page.searchJob; page.searchJob = -1; Door.call("CancelJob", { job: refining }) }
        page.searching = false
        page.searchJobs = ({})
        page.searchResults = ({})
        page.adoptedFrom = ""
    }
    function clearSearch() {
        page.dropSearches()
        page.startList("", false)
        page.state = null
        page.history = []
        page.searchError = ""
        page.notice = ""
    }
    // What one more source is asked: the list on screen, or just gone from it while nothing is
    // typed. Sources that all failed leave no list
    function listAsked() {
        var typed = search.text.trim()
        var up = page.state !== null || page.searching || Object.keys(page.searchResults).some(function(n) {
            var st = page.searchResults[n].state
            return st === "searching" || st === "done"
        })
        return page.listQuery !== "" && (up || typed === "") ? page.listQuery : typed
    }
    // One search per source that is on (or per name in `only`), all at once
    function runSearch(only) {
        var q = only ? page.listAsked() : search.text.trim()
        if (q === "") { search.focusInput(); return }
        var names = only && only.length ? only : page.enabledEndpoints.map(function(e) { return e.name })
        if (!names.length) {
            page.suggestClosed = true
            // What was typed is asked once a source is on, not the list from before
            if (page.state === null) page.startList("", false)
            if (page.endpoints.length) {
                var first = page.endpoints[0].name
                page.sayOnSearch(words.t("downloads-search-all-off"), "", words.t("downloads-turn-on", { name: first }), function() {
                    page.setSource(first, true)
                    // A source that runs now searches at once; one to start asks first
                    if (page.sourceOn(first)) page.runSearch()
                }, true)
            } else page.sayOnSearch(words.t("downloads-search-no-sources"), "", words.t("action-open-settings"), function() { frame.go("settings", { tab: "downloads" }) }, true)
            return
        }
        page.closeGet()
        page.suggestClosed = true
        var jobs = {}, results = {}, failed = []
        for (var i = 0; i < names.length; i++) {
            var r = Door.searchReleases(q, names[i])
            if (r.error) { results[names[i]] = { state: "error", error: page.errorWords(r.error), detail: page.detailOf(r.error) }; failed.push(r.error); continue }
            jobs[r.reply.job] = names[i]
            results[names[i]] = { state: "searching" }
        }
        // The same search again, or on another source, is still the same show's list. Another
        // one that no source took leaves the list on screen as it is
        var started = Object.keys(jobs).length > 0, same = q === page.listQuery
        if (started || same) {
            if (!same) { page.gridReturn = null; page.startList(q, true) }
            else if (!only) { page.showDismissed = false; page.listTyped = true }
            page.dropSearches()
            page.searchJobs = jobs
            page.searchResults = results
        }
        if (!started) {
            if (failed.length === 1) page.failSearch(failed[0], function() { page.runSearch(only) })
            else page.sayOnSearch(words.t("downloads-search-none-started"),
                failed.map(function(e) { return String(e.message || "") }).join("\n"), words.t("action-try-again"), function() { page.runSearch(only) })
            return
        }
        page.searching = true
        page.searchStartMs = Date.now()
        page.searchElapsed = 0
        page.searchEndpoint = ""
        page.searchLabel = ""
        page.retarget()
        page.extras = ({})
        page.extrasByTitle = ({})
        page.datesState = "loading"
        // The column sort a person picked stays for the next search
        page.searchError = ""
        page.notice = ""
        page.detail = null
        page.history = []
        page.state = null
        page.selected = {}
        page.preview = null
        if (page.listTyped) frame.downloadsQuery = q
    }
    // The progress card follows one source: an on-demand one still coming up, else the first
    // still out
    function retarget() {
        if (page.searchJob >= 0) return
        var pend = page.pendingNames(), pick = pend.length ? pend[0] : ""
        for (var i = 0; i < pend.length; i++) { var e = page.endpointNamed(pend[i]); if (e && e.on_demand) { pick = pend[i]; break } }
        if (pick === page.searchEndpoint) return
        page.searchEndpoint = pick
        var picked = page.endpointNamed(pick)
        page.searchTotal = picked && picked.on_demand ? picked.on_demand : 0
        page.searchLabel = ""
    }
    // Puts one source's result on screen, with the trail for Back starting afresh
    function adoptFrom(name) {
        var r = page.searchResults[name]
        if (!r || r.state !== "done") return
        var s = r.search
        page.adoptedFrom = name
        page.history = []
        page.adopt(s, s.fetched_query || s.query)
        page.notice = s.auto_resolution ? words.t("downloads-auto-resolution", { resolution: s.auto_resolution }) : ""
    }
    // After a source answers, fails or is cancelled: the first result with releases goes up
    // (in the sources' order), and when none has any, the first that answered
    function settleSearch() {
        var pend = page.pendingNames().length, withItems = "", firstDone = "", errors = []
        for (var i = 0; i < page.endpoints.length; i++) {
            var n = page.endpoints[i].name, r = page.searchResults[n]
            if (!r) continue
            if (r.state === "error") errors.push(n + ": " + (r.detail || r.error))
            if (r.state !== "done") continue
            if (firstDone === "") firstDone = n
            if (withItems === "" && r.search.items.length > 0) withItems = n
        }
        var cur = page.state
        if (withItems !== "" && (cur === null || (cur.items.length === 0 && page.history.length === 0 && page.adoptedFrom !== withItems))) page.adoptFrom(withItems)
        else if (cur === null && pend === 0 && firstDone !== "") page.adoptFrom(firstDone)
        if (page.searchJob < 0 && (page.state !== null || pend === 0)) page.searching = false
        if (page.state === null && pend === 0 && errors.length)
            page.sayOnSearch(errors.length === 1 ? words.t("downloads-search-one-failed", { name: errors[0].split(": ")[0] })
                : words.t("downloads-search-all-failed"), errors.join("\n"), words.t("action-try-again"), function() { page.runSearch() })
        page.retarget()
    }
    function refine(op) {
        if (!page.state || page.searching) return
        var r = Door.refineReleases(page.state.query, page.state.endpoint, page.state.items, op)
        if (r.error) { page.failSearch(r.error, function() { page.refine(op) }); return }
        page.searchJob = r.reply.job
        page.searching = true
        page.searchStartMs = Date.now()
        page.searchElapsed = 0
        page.searchLabel = words.t("downloads-narrowing-on", { name: page.state.endpoint })
        page.searchTotal = 0
        page.searchEndpoint = page.state.endpoint
        page.searchError = ""
    }
    function narrow(text) {
        var t = text.trim()
        if (t === "") return
        if (t.charAt(0) === "-" && t.length > 1) refine({ type: "exclude", term: t.slice(1).trim() })
        else refine({ type: "term", term: t })
    }
    // `wire` is the query the endpoint itself was last asked: a search's own, a refetch's,
    // and a step the engine took on its side keeps the one before it
    function adopt(s, wire) {
        page.state = { query: s.query, endpoint: s.endpoint, items: s.items || [], groups: s.groups || [], bestFit: s.best_fit || { available: false }, clientSide: !!s.client_side,
                       facts: s.facts || [], show: s.show || null, wireQuery: wire || s.query }
        page.selected = {}
        page.preview = null
        page.hoveredGroup = -1
    }
    function back() {
        if (!page.history.length) return
        var h = page.history.slice()
        page.state = h.pop()
        page.history = h
        page.selected = {}
        page.preview = null
        page.notice = ""
    }
    // The endpoint a feed belongs to, by its host; empty when none matches
    function endpointFor(url) {
        var host = frame.feedHost(url)
        for (var i = 0; i < page.endpoints.length; i++) if (frame.feedHost(page.endpoints[i].url) === host) return page.endpoints[i].name
        return ""
    }
    function cancelSearch() {
        // A source asked with results already up runs without the progress card
        if (!page.searching && !page.pendingNames().length) return
        for (var j in page.searchJobs) Door.call("CancelJob", { job: Number(j) })
        if (page.searchJob >= 0) Door.call("CancelJob", { job: page.searchJob })
    }
    // One more source asked with the search on screen: what the others found stays
    function searchMore(name) {
        var q = page.listAsked()
        if (q === "") return
        if (q !== page.listQuery) { page.runSearch([name]); return }
        var res = Object.assign({}, page.searchResults)
        var r = Door.searchReleases(q, name)
        if (r.error) { res[name] = { state: "error", error: page.errorWords(r.error), detail: page.detailOf(r.error) }; page.searchResults = res; return }
        var jobs = Object.assign({}, page.searchJobs); jobs[r.reply.job] = name; page.searchJobs = jobs
        res[name] = { state: "searching" }
        page.searchResults = res
        if (page.state === null && !page.searching) {
            page.searching = true
            page.searchStartMs = Date.now()
            page.searchElapsed = 0
            page.searchEndpoint = ""
            page.searchLabel = ""
            page.searchError = ""
            page.searchFix = ({})
        }
        page.retarget()
    }
    // A source's chip, or a Try button: its result when it has one, else a search on it alone
    function searchOn(name) {
        var have = page.searchResults[name]
        if (have && have.state === "done") { page.adoptFrom(name); return }
        page.cancelSearch()
        Qt.callLater(function() { page.runSearch([name]) })
    }
    function sortBy(key) {
        if (page.sortKey === key) page.sortDesc = !page.sortDesc
        // Names sort A to Z first, numbers biggest first
        else { page.sortKey = key; page.sortDesc = key !== "title" && key !== "group" }
    }
    function toggleAll(on) {
        var s = {}
        if (on) for (var i = 0; i < page.items.length; i++) s[page.items[i].link] = true
        page.selected = s
    }
    function selectMissing() {
        var s = {}
        for (var i = 0; i < page.missingPicks.length; i++) s[page.items[page.missingPicks[i]].link] = true
        page.selected = s
    }
    // The search's groups, sorted into what a person picks by: release groups, quality, the rest
    property bool moreFilters: false
    readonly property var facets: {
        var out = { groups: [], quality: [], other: [] }
        var quality = /^(\d{3,4}p|4k|hevc|avc|x26[45]|h\.?26[45]|10-?bit|8-?bit|aac|flac|opus|ac3|eac3|ddp?|web-?dl|webrip|web|bd|bdrip|bluray|remux|cr|nf|amzn|dsnp|hidive|multi-?subs?|multisub|dual(-audio)?|s\d{1,2}|batch|hdr|dv)/i
        for (var i = 0; i < groups.length; i++) {
            var g = groups[i], label = String(g.label || "")
            var entry = { index: i, label: label.replace(/\+/g, " "), count: g.member_count }
            if (label.charAt(0) === "[") out.groups.push(entry)
            else if (quality.test(label)) out.quality.push(entry)
            else out.other.push(entry)
        }
        var byCount = function(a, b) { return b.count - a.count }
        out.groups.sort(byCount); out.quality.sort(byCount); out.other.sort(byCount)
        return out
    }
    function reasonWords(reason) {
        if (reason === "zero_results") return words.t("downloads-refine-zero")
        if (reason === "no_match") return words.t("downloads-refine-no-match")
        if (reason === "empty_term") return words.t("downloads-refine-empty")
        return words.t("downloads-refine-no-change")
    }
    function toggle(item) {
        var s = JSON.parse(JSON.stringify(page.selected))
        if (s[item.link]) delete s[item.link]; else s[item.link] = true
        page.selected = s
    }
    function selectedItems() { return page.items.filter(function(i) { return page.selected[i.link] === true }) }
    function subscribe() {
        var s = page.state, name = page.nameText
        if (!s) return
        page.sendFromList({ title: name || s.query, follow: { query: s.query, endpoint: s.endpoint, items: s.items, name: name, wire: s.wireQuery && s.wireQuery !== s.query ? s.wireQuery : "", series: -1 } })
    }
    function download(items) {
        if (!items.length) return
        page.sendFromList({ title: items.length === 1 ? items[0].title : page.nameText || page.state.query, links: items.map(function(i) { return i.link }), download: { items: items, name: page.nameText, options: { provider: page.state.endpoint } } })
    }
    function movie() {
        var one = selectedItems()
        if (one.length !== 1) { page.dropNotes(); page.listEnds = page.listEnds.concat([{ of: "", title: "", ok: false, text: words.t("downloads-movie-tick-one"), detail: "", label: "", act: null }]); return }
        page.sendFromList({ title: one[0].title, links: [one[0].link], download: { film: one[0].link, provider: page.state.endpoint } })
    }
    function previewSubscription() {
        if (!page.state) return
        page.dropNotes()
        var r = Door.call("PreviewSubscription", { query: page.state.query, endpoint: page.state.endpoint, items: page.state.items })
        if (r.error) { page.listEnd("", r.error, "", page.previewSubscription); return }
        page.previewJob = r.reply.job
    }

    // ---- Folders and shows. A torrent and a rule meet on the series their folder fills,
    // or on the folder itself when the library has no series for it.
    function folderOf(path) { return String(path || "").replace(/[\\/]+$/, "") }
    function torrentKey(t) { return t.series_id !== null && t.series_id !== undefined ? "s" + t.series_id : "p" + folderOf(t.save_path) }
    // A rule with neither a show nor a folder goes by its name
    function ruleKey(r) { var f = folderOf(r.save_path); return r.show ? "s" + r.show.series_id : f !== "" ? "p" + f : "r" + r.name }
    function titleOf(r) { return r.show ? r.show.title : r.name }
    function ruleForSeries(id) { for (var i = 0; i < followed.length; i++) if (followed[i].show && followed[i].show.series_id === id) return followed[i]; return null }
    // Folders that are no single show's own (#2252): the one downloads go to, a library
    // folder, one that holds the folders of several shows, and one the torrents or the rules
    // of several shows, or any film, save into. A torrent or a rule is never told to be a show's
    // by such a folder alone.
    readonly property var sharedFolders: {
        var shared = { "": true }, used = {}, rulesIn = {}
        if (status && status.save_folder) shared[page.folderOf(status.save_folder.path)] = true
        page.folders.forEach(function(f) { shared[page.folderOf(f.path)] = true })
        torrents.forEach(function(t) {
            var f = page.folderOf(t.save_path), of = page.torrentKey(t)
            if (used[f] !== undefined && used[f] !== of) shared[f] = true
            used[f] = of
            var show = page.shows[t.series_id]
            if (show && show.kind === "Movie") shared[f] = true
        })
        followed.forEach(function(lead, i) {
            page.rulesOf(lead).forEach(function(r) {
                var f = page.folderOf(r.save_path)
                if (rulesIn[f] !== undefined && rulesIn[f] !== i) shared[f] = true
                rulesIn[f] = i
            })
        })
        // What each folder holds, itself included, as shows. A season's folder is its show's
        var holds = {}, linked = {}
        rules.forEach(function(r) { if (r.show) linked[page.showFolder(page.folderOf(r.save_path))] = "s" + r.show.series_id })
        for (var u in used) if (used[u].charAt(0) === "s") linked[page.showFolder(u)] = used[u]
        Object.keys(used).concat(Object.keys(rulesIn)).forEach(function(f) {
            var home = page.showFolder(f), key = used[f] !== undefined && used[f].charAt(0) === "s" ? used[f] : linked[home] || "p" + home
            for (var at = f; at !== ""; at = page.above(at)) {
                if (holds[at] !== undefined && holds[at] !== key) shared[at] = true
                holds[at] = key
            }
        })
        return shared
    }
    // The show's folder for the folder of one of its seasons, else the folder itself
    function showFolder(folder) {
        return /^(season|series|saison|staffel|temporada|stagione|cour|part|s)[ ._-]*\d+$|^(specials?|extras?)$/i.test(Fmt.baseName(folder)) && page.above(folder) !== "" ? page.above(folder) : folder
    }
    // The folder a folder is in, "" at the top
    function above(folder) { return folder.replace(/[\\/]*[^\\/]*$/, "") }
    // The rule of a torrent group. A twin's folder leads to its show's card too
    readonly property var ruleByKey: {
        var m = {}
        for (var i = 0; i < followed.length; i++) {
            var f = followed[i]
            page.rulesOf(f).forEach(function(r) {
                var k = page.ruleKey(r)
                if (!m[k] && (r.show || !page.sharedFolders[page.folderOf(r.save_path)])) m[k] = f
            })
        }
        return m
    }

    // Active is what is moving or waiting to: not done, not stopped, not broken
    function rank(t) {
        var s = String(t.state || "")
        if (s === "error" || s === "missingFiles") return 3
        if (s.indexOf("paused") === 0 || s.indexOf("stopped") === 0) return (t.progress || 0) >= 1 ? 1 : 2
        return (t.progress || 0) >= 1 ? 1 : 0
    }
    function seeding(t) { var s = String(t.state || ""); return s === "uploading" || s === "stalledUP" || s === "forcedUP" || s === "queuedUP" }
    readonly property var activeTorrents: torrents.filter(function(t) { return page.rank(t) === 0 })
    readonly property var clientIndex: {
        var byHash = {}, byName = {}
        for (var i = 0; i < torrents.length; i++) { byHash[String(torrents[i].hash).toLowerCase()] = torrents[i]; byName[torrents[i].name] = torrents[i] }
        return { byHash: byHash, byName: byName }
    }
    // One group per show folder
    readonly property var showGroups: {
        var m = {}, order = []
        for (var i = 0; i < torrents.length; i++) {
            var t = torrents[i], k = page.torrentKey(t), g = m[k]
            if (!g) {
                var show = t.series_id !== null && t.series_id !== undefined ? (page.shows[t.series_id] || null) : null
                g = m[k] = { key: k, show: show, title: show ? show.title : Fmt.baseName(t.save_path || ""), folder: page.folderOf(t.save_path),
                             rule: page.ruleByKey[k] || null, torrents: [], size: 0, have: 0, active: 0, done: 0, broken: 0, failed: 0, seeding: 0,
                             dlspeed: 0, upspeed: 0, eta: 0, latest: 0 }
                order.push(g)
            }
            g.torrents.push(t)
            g.size += t.size || 0
            g.have += Math.round((t.size || 0) * (t.progress || 0))
            var r = page.rank(t)
            if (r === 0) { g.active++; if (t.eta > 0 && t.eta < 8640000) g.eta = Math.max(g.eta, t.eta) }
            if (r === 3) { if (t.state === "error") g.failed++; else g.broken++ }
            if ((t.progress || 0) >= 1) g.done++
            if (page.seeding(t)) g.seeding++
            g.dlspeed += t.dlspeed || 0
            g.upspeed += t.upspeed || 0
            g.latest = Math.max(g.latest, t.completion_on || 0, t.added_on || 0)
        }
        order.sort(function(a, b) { return b.latest - a.latest })
        return order
    }
    function groupState(g) {
        if (g.active > 0) return "downloading"
        if (g.broken > 0) return "broken"
        if (g.failed > 0) return "failed"
        if (g.seeding > 0) return "seeding"
        if (g.done === g.torrents.length) return "done"
        return "stopped"
    }
    // Whether its button cancels. One whose torrents had it all is removed, checked again or not
    function groupCancels(g) { return page.groupState(g) === "downloading" && !g.torrents.every(page.finished) }
    readonly property var downloading: showGroups.filter(function(g) { return page.groupState(g) === "downloading" })
    readonly property var dlSections: {
        // What needs a hand stands first, as Cannot follow does in Following
        var defs = [
            { key: "broken", title: words.t("downloads-group-broken"), dot: theme.red },
            { key: "failed", title: words.t("torrent-row-state-error"), dot: theme.red },
            { key: "downloading", title: words.t("downloads-group-downloading"), dot: theme.purple },
            { key: "seeding", title: words.t("downloads-group-seeding"), dot: theme.green },
            { key: "done", title: words.t("downloads-group-done"), dot: theme.textDim },
            { key: "stopped", title: words.t("downloads-group-stopped"), dot: theme.textFaint }
        ]
        var by = {}
        for (var i = 0; i < defs.length; i++) { defs[i].items = []; by[defs[i].key] = defs[i] }
        for (var j = 0; j < showGroups.length; j++) { var st = page.groupState(showGroups[j]); if (by[st]) by[st].items.push(showGroups[j]) }
        return defs.filter(function(d) { return d.items.length > 0 })
    }
    readonly property int downloadedCount: { var n = diskOnly.length; for (var i = 0; i < dlSections.length; i++) n += dlSections[i].items.length; return n }
    readonly property real downloadedSize: { var n = 0; for (var i = 0; i < torrents.length; i++) n += torrents[i].size || 0; return n }

    // The subscriptions, by where the show stands
    function subState(r) {
        // A rule on a source that answers JSON reads no feed, so nothing new comes (#536)
        if (r.followable === false) return "nofeed"
        var s = r.show
        if (!s) return "missing"
        if (s.complete) return "complete"
        if (s.next_airing || s.status === "Releasing" || s.status === "NotYetReleased" || s.status === "Hiatus") return "airing"
        return "incomplete"
    }
    // One card per show: rules that fill one show (an older app followed a show again beside
    // its first rule) are one subscription here, led by one that still fetches, and the rest
    // ride along as `twins` so unsubscribing takes them all (#1486). A rule with no library
    // show is told by its name, without the " @endpoint" an engine adds. A folder alone tells
    // nothing: rules made in the client can all save into one, or name none
    function leads(r) { return r.rule_enabled !== false && r.followable !== false }
    function plainName(r) { return String(r.name).replace(/ @\S+( \d+)?$/, "").toLowerCase() }
    readonly property var followed: {
        var m = {}, order = []
        for (var i = 0; i < rules.length; i++) {
            var r = rules[i], k = r.show ? page.ruleKey(r) : "n" + page.plainName(r), g = m[k]
            if (!g) { g = m[k] = { rule: r, twins: [] }; order.push(g) }
            else if (page.leads(r) && !page.leads(g.rule)) { g.twins.push(g.rule); g.rule = r }
            else g.twins.push(r)
        }
        return order.map(function(g) { return g.twins.length ? Object.assign({}, g.rule, { twins: g.twins }) : g.rule })
    }
    readonly property var completeRules: followed.filter(function(r) { return page.subState(r) === "complete" })
    readonly property var subSections: {
        var defs = [
            { key: "nofeed", title: words.t("downloads-sub-nofeed"), dot: theme.red },
            { key: "complete", title: words.t("downloads-sub-complete"), dot: theme.textDim },
            { key: "airing", title: words.t("downloads-sub-airing"), dot: theme.accent },
            { key: "incomplete", title: words.t("downloads-sub-incomplete"), dot: theme.yellow },
            { key: "missing", title: words.t("downloads-sub-missing"), dot: theme.textFaint }
        ]
        var by = {}
        for (var i = 0; i < defs.length; i++) { defs[i].items = []; by[defs[i].key] = defs[i] }
        for (var j = 0; j < followed.length; j++) by[page.subState(followed[j])].items.push(followed[j])
        by.airing.items.sort(function(a, b) {
            var an = a.show.next_airing ? a.show.next_airing.at : 1e12, bn = b.show.next_airing ? b.show.next_airing.at : 1e12
            return an - bn || page.titleOf(a).localeCompare(page.titleOf(b))
        })
        ;["nofeed", "complete", "incomplete", "missing"].forEach(function(k) { by[k].items.sort(function(a, b) { return page.titleOf(a).localeCompare(page.titleOf(b)) }) })
        return defs.filter(function(d) { return d.items.length > 0 })
    }
    // What Unsubscribe offers. Until the torrents are read, the core's count of what is in the
    // rule's folder
    function ruleCount(r) { return !page.torrents.length ? r.torrent_count || 0 : page.hashCount(page.targetsForRule(r)) }
    // What a rule's card and row say
    function ruleLedger(r) {
        var s = r.show
        if (!s) return words.t("downloads-torrents", { count: page.ruleCount(r) })
        if (s.kind === "Movie") return s.complete ? words.t("downloads-rule-film-on-disk") : words.t("downloads-disk-film")
        var total = s.total_episodes && !s.total_is_estimate ? s.total_episodes : 0, have = s.episodes_on_disk || 0
        if (s.complete) return words.t("downloads-rule-all-here", { total: total })
        if (s.next_airing && s.next_airing.at * 1000 > page.nowMs) {
            var next = { episode: s.next_airing.episode, through: s.next_airing.through, predicted: s.next_airing.predicted ? "yes" : "no", time: words.countdown(s.next_airing.at - page.nowMs / 1000) }
            return s.next_airing.through ? words.t("downloads-rule-next-span", next) : words.t("downloads-rule-next", next)
        }
        if (total > 0) return words.t("downloads-rule-have-of", { have: have, total: total })
        return words.t("downloads-rule-have", { count: have })
    }
    function ruleTag(r) {
        var st = page.subState(r)
        if (st === "nofeed") return words.t("downloads-sub-nofeed")
        if (st === "complete") return words.t("downloads-sub-complete")
        if (st === "airing") return r.rule_enabled === false ? words.t("status-paused") : words.t("downloads-sub-airing")
        // A show with no episode here was never downloaded, so it is not missing any (#735)
        // Missing is a hole before an episode that is here; what comes after the last one is
        // not downloaded yet (the show's cube row says which)
        if (st === "incomplete") {
            var cubes = String(r.show.cubes || ""), holes = (cubes.match(/m/g) || []).length
            if (!(r.show.episodes_on_disk > 0)) return words.t("downloads-tag-not-downloaded")
            if (holes > 0) return words.t("downloads-tag-missing", { count: holes })
            return r.show.missing && r.show.missing.length ? words.t("downloads-tag-n-not-downloaded", { count: r.show.missing.length }) : words.t("downloads-tag-unknown")
        }
        return ""
    }
    function ruleProgress(r) {
        var s = r.show
        if (!s || s.kind === "Movie" || !s.total_episodes || s.total_is_estimate) return -1
        return (s.episodes_on_disk || 0) / s.total_episodes
    }
    function groupLedger(g) {
        if (page.groupState(g) === "downloading") {
            var parts = [Math.round(100 * g.have / Math.max(1, g.size)) + "%"]
            if (g.dlspeed > 0) parts.push(words.t("downloads-speed-down", { speed: words.bytes(g.dlspeed) }))
            if (g.eta > 0) parts.push(words.t("downloads-time-left", { time: words.countdown(g.eta) }))
            return parts.join(", ")
        }
        return words.t("downloads-torrents", { count: g.torrents.length }) + ", " + words.bytes(g.size)
    }
    function stateDot(key) {
        // Complete is a done state, so a grey: red stays for what is broken
        return key === "broken" || key === "failed" || key === "nofeed" ? theme.red : key === "complete" ? theme.textDim : key === "downloading" ? theme.purple : key === "airing" ? theme.accent
             : key === "incomplete" ? theme.yellow : key === "seeding" ? theme.green : theme.textFaint
    }
    function groupWord(key) { return words.t(key === "downloading" ? "downloads-group-downloading" : key === "seeding" ? "downloads-group-seeding" : key === "done" ? "downloads-group-done" : key === "broken" ? "downloads-group-broken" : key === "failed" ? "torrent-row-state-error" : "downloads-group-stopped") }
    // Some of a show's torrents need a hand while the rest are fine
    function groupTrouble(g) {
        return g.broken > 0 && g.broken < g.torrents.length ? words.t("downloads-broken-some", { count: g.broken })
            : g.failed > 0 && g.failed < g.torrents.length ? words.t("torrent-row-state-error") : ""
    }

    // ---- The show inside the page
    function openRule(r) {
        page.feed = null
        page.feedAfterRules = false
        page.detail = { key: page.ruleKey(r), rule: r.name, folder: page.folderOf(r.save_path), seriesId: r.show ? r.show.series_id : -1, title: page.titleOf(r) }
        page.ruleView = null
        Door.call("ReadRule", { name: r.name })
        page.readFeed()
        scroll.contentY = 0
    }
    function openGroup(g) {
        page.feed = null
        page.feedAfterRules = false
        page.detail = { group: true, key: g.key, rule: g.rule ? g.rule.name : "", folder: g.folder, seriesId: g.show ? g.show.series_id : -1, title: g.title }
        page.readFeed()
        scroll.contentY = 0
    }
    function closeDetail() { page.detail = null; page.feed = null; page.feedAfterRules = false; page.ruleView = null; page.watchUntil = 0 }
    // ---- A fresh subscription: the show opens on it, and for a minute and a half the page
    // reads the torrents every two seconds and the rule every four, so what qBittorrent
    // takes from the feed shows up as it happens
    property var ruleView: null
    property real repairJob: -1
    property string repairLabel: ""
    function repairRule() {
        if (page.detail === null || !page.detail.rule) return
        var r = Door.call("RepairSubscription", { name: page.detail.rule })
        if (r.error) { frame.fail(r.error, page.repairRule); return }
        page.repairJob = r.reply.job
        page.repairLabel = words.t("downloads-repair-trying")
    }
    property real watchUntil: 0
    property real subscribedAt: 0
    readonly property bool watching: watchUntil > nowTick
    property real nowTick: Date.now()
    Timer { interval: 2000; repeat: true; running: page.watchUntil > Date.now() || page.watching; onTriggered: { page.nowTick = Date.now(); if (page.watching && page.detail && page.detail.rule) Door.call("ReadRule", { name: page.detail.rule }) } }
    function watchSubscription(result) {
        page.feed = null
        page.feedAfterRules = false
        // The new rule's own page: the library show its folder fills is named once the rules say so
        page.detail = { key: "p" + page.folderOf(result.save_path), rule: result.name, folder: page.folderOf(result.save_path), seriesId: -1, title: result.name }
        page.ruleView = null
        // The event names no feed, whose address can hold a login and a key: the feed is
        // read from the new rule, from whichever of the rule read and the rule list read
        // below answers first. Set after the show opens, so a rule of the same name still
        // in the old list is never read for it.
        page.feed = { url: "", tag: "", entries: [], loading: true, error: "" }
        page.feedAfterRules = true
        page.subscribedAt = Date.now()
        page.watchUntil = Date.now() + 90000
        page.nowTick = Date.now()
        Door.call("ReadRule", { name: result.name })
        page.loadRules()
        page.pollTorrents()
        scroll.contentY = 0
    }
    readonly property var detailRule: {
        if (!detail || !detail.rule) return null
        for (var i = 0; i < followed.length; i++) if (followed[i].name === detail.rule) return followed[i]
        for (var j = 0; j < rules.length; j++) if (rules[j].name === detail.rule) return rules[j]
        return null
    }
    // The torrents of a rule: its show's, or those its own folder holds
    function torrentsForRule(r) { return torrentsOf(ownKey(r)) }
    function torrentsOf(key) { return torrents.filter(function(t) { return page.torrentKey(t) === key }) }
    // "" for a rule whose folder is not its own. The library can know a fresh subscription's
    // show, and link its torrents, before the rules are read again
    function ownKey(r) {
        if (r.show) return page.ruleKey(r)
        var folder = page.folderOf(r.save_path)
        if (page.sharedFolders[folder]) return ""
        for (var i = 0; i < torrents.length; i++) {
            var show = page.folderOf(torrents[i].save_path) === folder ? page.shows[torrents[i].series_id] : null
            if (show && Fmt.baseName(show.path || "") === Fmt.baseName(folder)) return "s" + show.series_id
        }
        return "p" + folder
    }
    // What the page of a rule, or of a torrent group, is about: a group is what its card says
    readonly property string detailKey: {
        if (!detail) return ""
        if (detail.group && (detail.key.charAt(0) === "s" || torrentsOf(detail.key).length)) return detail.key
        return ownKey(detailRule || { name: detail.rule, save_path: detail.folder, show: null })
    }
    readonly property var detailShow: detailRule && detailRule.show ? detailRule.show : detailKey.charAt(0) === "s" ? shows[detailKey.slice(1)] || null : null
    readonly property var detailTorrents: torrentsOf(detailKey).sort(function(a, b) { return String(a.name).localeCompare(String(b.name)) })
    function readFeed() {
        var r = page.detailRule
        if (!r || !r.feed_url) { if (!page.watching) page.feed = null; return }
        page.askFeed(r.feed_url, page.feed && page.feed.url === r.feed_url ? page.feed.entries : [])
    }
    // Every read gets its own tag, and the answer comes back under it: the event never
    // names the feed, whose address can hold a login and a key, so the tag is how a late
    // answer for a feed since closed or since replaced is told apart. The page is made
    // anew on every visit, so the tag starts from the time it was made, not from 1.
    readonly property string feedEpoch: String(Date.now())
    property int feedAsks: 0
    function askFeed(url, entries) {
        page.feedAsks += 1
        var tag = page.feedEpoch + "." + page.feedAsks
        page.feed = { url: url, tag: tag, entries: entries, loading: true, error: "" }
        var res = Door.call("ReadFeed", { url, tag })
        if (res.error) page.feed = { url: url, tag: tag, entries: [], loading: false, error: page.errorWords(res.error), detail: page.detailOf(res.error) }
    }
    // A rule whose feed changed under the open show, a repair's shorter search say, is
    // read again from the rule the page holds, and so is one a repair just settled, once
    // the rule list read after it arrives.
    property bool feedAfterRules: false
    onDetailRuleChanged: {
        if (!page.feed || !page.detailRule || !page.detailRule.feed_url) return
        if (!page.feedAfterRules && page.detailRule.feed_url === page.feed.url) return
        page.feedAfterRules = false
        page.readFeed()
    }
    function downloadEntry(e) {
        var name = page.detailRule ? page.detailRule.name : Fmt.baseName(page.detail.folder || "")
        var item = { title: e.title, link: e.link, seeders: e.seeders, leechers: e.leechers, downloads: e.downloads, size: e.size, page: e.page }
        var taker = page.taker(), options = { provider: page.detailRule ? page.endpointFor(page.detailRule.feed_url) : "" }
        if (taker.to.length) options.series = page.detailShow ? page.detailShow.series_id : null
        frame.downloadSends.send({ title: item.title, key: "", taker: taker, follow: null,
            download: { items: [item], name: name, options: options } })
    }
    function control(hash, action) { controlMany([hash], action) }
    // The lowest episode a torrent carries, skipped files aside, so the show view and
    // Activity both list torrents in episode order; one that names none goes last
    function firstEpisode(t) {
        var n = Infinity
        if (t.episode !== null && t.episode !== undefined) n = t.episode
        var files = t.files || []
        for (var i = 0; i < files.length; i++) {
            var e = files[i].episode
            if (e !== null && e !== undefined && files[i].priority !== 0) n = Math.min(n, e)
        }
        return n === Infinity ? 1e9 : n
    }
    // Several torrents at once (Stop all and Start all). The client takes a moment: each
    // button spins until a read shows the change
    function controlMany(hashes, action) {
        if (!hashes.length) return
        var r = Door.controlTorrents(hashes, action, false)
        if (r.error) { frame.fail(r.error, function() { page.controlMany(hashes, action) }); return }
        var p = Object.assign({}, page.pending), now = Date.now()
        hashes.forEach(function(h) { p[h] = { action: action, at: now } })
        page.pending = p
        Door.call("ListTorrents", {})
    }
    // ---- Torrent actions on their way: hash -> { action, at }, cleared by the read that
    // shows them done, or after 20 s so a button never spins forever
    property var pending: ({})
    function stoppedNow(t) { var st = String(t.state || ""); return st.indexOf("paused") === 0 || st.indexOf("stopped") === 0 }
    function landed(action, t) {
        if (action === "Stop") return page.stoppedNow(t)
        if (action === "Start" || action === "Seed") return !page.stoppedNow(t)
        if (action === "Sequential" || action === "Unsequential") return !!t.seq_dl === (action === "Sequential")
        if (action === "FirstLast" || action === "UnFirstLast") return !!t.f_l_piece_prio === (action === "FirstLast")
        return true
    }
    function settlePending() {
        var keys = Object.keys(page.pending)
        if (!keys.length) return
        var by = {}
        for (var i = 0; i < page.torrents.length; i++) by[page.torrents[i].hash] = page.torrents[i]
        var p = {}, now = Date.now()
        keys.forEach(function(h) { var e = page.pending[h], t = by[h]; if (t && now - e.at < 20000 && !page.landed(e.action, t)) p[h] = e })
        page.pending = p
    }
    // What a torrent's buttons wait on: "Stop", "Start", "Cancel" (its removal is queued or
    // running), or nothing
    function busyOf(hash) { return page.pending[hash] ? page.pending[hash].action : page.isRemoving("t:" + hash) ? "Cancel" : "" }
    Timer { interval: 700; repeat: true; running: Object.keys(page.pending).length > 0 && page.visible; onTriggered: Door.call("ListTorrents", {}) }

    // ---- Removals: one sheet asks, a queue runs them one at a time
    function sumSize(list) { var n = 0; for (var i = 0; i < list.length; i++) n += list[i].size || 0; return n }
    function targetForRule(r) {
        var ts = page.torrentsForRule(r)
        return { title: page.titleOf(r), rule: r.name, hashes: ts.map(function(t) { return t.hash }), series: r.show ? r.show.series_id : -1,
                 rkey: "r:" + r.name, tkeys: ts.map(function(t) { return "t:" + t.hash }), size: page.sumSize(ts), folder: r.show ? r.show.path || "" : "" }
    }
    // A show's rule and the twins beside it: each twin goes on its own, with the torrents of
    // its folder that the show's rule does not take already
    function targetsForRule(r) {
        var lead = page.targetForRule(r), seen = {}
        lead.hashes.forEach(function(h) { seen[h] = true })
        return [lead].concat((r.twins || []).map(function(twin) {
            var ts = page.torrentsForRule(twin).filter(function(t) { return !seen[t.hash] })
            ts.forEach(function(t) { seen[t.hash] = true })
            return { title: lead.title, rule: twin.name, hashes: ts.map(function(t) { return t.hash }), series: -1, rkey: "r:" + twin.name,
                     tkeys: ts.map(function(t) { return "t:" + t.hash }), size: page.sumSize(ts), folder: "" }
        }))
    }
    // A show older builds followed more than once: its rules, the one leading the card first.
    // The picker names each, with what tells them apart: its source, its search, its torrents.
    function rulesOf(r) { return [r].concat(r.twins || []) }
    function ruleFacts(r) {
        var f = [r.name, page.endpointFor(r.feed_url) || frame.feedHost(r.feed_url)]
        if (r.query) f.push(r.query)
        f.push(words.t("downloads-torrents", { count: r.torrent_count || 0 }))
        if (r.followable === false) f.push(words.t("downloads-sub-nofeed"))
        else if (r.rule_enabled === false) f.push(words.t("status-paused"))
        return f.join(", ")
    }
    function askKeep(anchor, r) {
        var all = page.rulesOf(r)
        frame.askRemoval(anchor, {
            heading: words.t("downloads-keep-heading", { title: page.titleOf(r) }),
            rule: true, torrentCount: 0, canFiles: false,
            choices: all.map(function(x) { return { text: page.ruleFacts(x) } }),
            picked: 0,
            confirmText: words.t("downloads-keep-confirm", { count: all.length - 1 })
        }, function(choice) { page.keepRule(page.titleOf(r), all, choice.picked) })
    }
    function keepRule(title, all, i) {
        if (page.keeping(all[0].name)) return
        var keep = all[i].name, others = all.filter(function(x, j) { return j !== i }).map(function(x) { return x.name })
        var reply = Door.keepSubscription(title, keep, others)
        if (reply.error) { frame.fail(reply.error, function() { page.keepRule(title, all, i) }); return }
        var gone = others.map(function(n) { return "r:" + n }), jobs = Object.assign({}, page.keepJobs)
        jobs[reply.reply.job] = { lead: all[0].name, gone: gone }
        page.keepJobs = jobs
        page.mark(gone, true)
    }
    // Ends a keep job, true when it was one; the rules are read again either way, since a
    // failure can come after some of them went
    function keepDone(job) {
        var k = page.keepJobs[job]
        if (k === undefined) return false
        var jobs = Object.assign({}, page.keepJobs); delete jobs[job]; page.keepJobs = jobs
        page.mark(k.gone, false)
        page.loadRules()
        return true
    }
    function hashCount(ts) { var n = 0; for (var i = 0; i < ts.length; i++) n += ts[i].hashes.length; return n }
    function targetForGroup(g) {
        return { title: g.title, rule: "", hashes: g.torrents.map(function(t) { return t.hash }), series: g.show ? g.show.series_id : -1,
                 rkey: "", tkeys: ["g:" + g.key].concat(g.torrents.map(function(t) { return "t:" + t.hash })), size: g.size, folder: g.show ? g.show.path || "" : "" }
    }
    function targetForTorrent(t) {
        return { title: t.name, rule: "", hashes: [t.hash], series: -1, rkey: "", tkeys: ["t:" + t.hash], size: t.size || 0, folder: "" }
    }
    // Many torrents that go in one removal, or none for an empty list
    function targetsForTorrents(title, list) {
        if (!list.length) return []
        return [{ title: title, rule: "", hashes: list.map(function(t) { return t.hash }), series: -1, rkey: "",
                  tkeys: list.map(function(t) { return "t:" + t.hash }), size: page.sumSize(list), folder: "" }]
    }
    // What a removal of `list` is called: its show, else its first torrent
    function titleFor(list) { var show = page.shows[list[0].series_id]; return show ? show.title : list[0].name }
    // A client on another machine keeps its files there: it deletes them itself, for good, and
    // the trash cannot take them. The core says where it is
    readonly property bool filesHere: !status || !status.save_folder || status.save_folder.here !== false
    // The line of the question's files box. `wrote` is what the torrents wrote, in words, and
    // `folder` a folder on this machine that goes too; either can be ""
    function filesText(wrote, folder) {
        if (wrote === "" || page.filesHere)
            return words.t("remove-also-trash", { where: wrote !== "" && folder !== "" ? words.t("downloads-files-folder-and", { folder: folder, torrents: wrote }) : wrote || folder })
        return folder !== "" ? words.t("remove-also-delete-and-trash", { where: wrote, client: page.activeClientName, folder: folder })
            : words.t("remove-also-delete", { where: wrote, client: page.activeClientName })
    }
    function filesOf(count, folder) { return page.filesText(count > 0 ? words.t("downloads-files-torrents") : "", folder) }
    // A removal's sentence, with "The subscription stays." after it when the show has one
    function subscriptionStays(base, has) { return has ? words.t("downloads-subscription-stays", { base: base }) : base }
    function askUnsubscribe(anchor, r) {
        var ts = page.targetsForRule(r), t = ts[0], all = page.rulesOf(r)
        frame.askRemoval(anchor, {
            heading: words.t("downloads-unsubscribe-heading", { title: t.title }),
            base: words.t("downloads-unsubscribe-base", { client: page.clientName }),
            rule: true, torrentCount: page.hashCount(ts),
            names: all.length > 1 ? all.map(function(x) { return x.name }) : [],
            canFiles: page.hashCount(ts) > 0 || t.folder !== "",
            filesText: page.filesOf(page.hashCount(ts), t.folder)
        }, function(choice) { page.enqueue(ts, choice) })
    }
    function askUnsubscribeComplete(anchor) {
        var ts = [].concat.apply([], page.completeRules.map(page.targetsForRule)), n = page.hashCount(ts)
        frame.askRemoval(anchor, {
            heading: words.t("downloads-unsubscribe-complete-heading", { count: page.completeRules.length }),
            base: words.t("downloads-unsubscribe-complete-base", { client: page.clientName }),
            names: ts.map(function(t) { return t.rule }),
            rule: true, torrentCount: n, canFiles: true,
            filesText: n > 0 && page.filesHere ? words.t("remove-also-trash", { where: words.t("downloads-files-folders-and-torrents") }) : page.filesOf(n, words.t("downloads-files-their-folders"))
        }, function(choice) { page.enqueue(ts, choice) })
    }
    function askRemoveGroup(anchor, g) {
        var t = page.targetForGroup(g)
        // Still downloading: it is a cancel, as in the show view
        if (page.groupCancels(g)) {
            page.askCancel(anchor, g.torrents, {
                title: t.title, key: "g:" + g.key, heading: words.t("downloads-cancel-heading", { title: t.title }),
                base: function(n) { return words.t("downloads-cancel-group-base", { count: n, client: page.clientName }) },
                stays: !!g.rule, wrote: words.t("downloads-files-so-far-it"), confirmText: words.t("downloads-cancel-download")
            })
            return
        }
        frame.askRemoval(anchor, {
            heading: words.t("downloads-remove-heading", { title: t.title }),
            base: page.subscriptionStays(words.t("downloads-remove-group-base", { count: t.hashes.length, client: page.clientName }), !!g.rule),
            rule: false, torrentCount: t.hashes.length, canFiles: true,
            filesText: page.filesOf(t.hashes.length, t.folder)
        }, function(choice) { page.enqueue([t], choice) })
    }
    // Only the torrents whose files are missing: a show's others stay in the client
    function askRemoveBroken(anchor, groups) {
        var gone = [].concat.apply([], groups.map(function(g) { return g.torrents.filter(function(t) { return t.state === "missingFiles" }) }))
        frame.askRemoval(anchor, {
            heading: words.t("downloads-remove-missing-heading", { count: gone.length }),
            base: words.t("downloads-remove-missing-base", { count: gone.length, client: page.clientName }),
            rule: false, torrentCount: gone.length, canFiles: false
        }, function() { page.enqueue(page.targetsForTorrents(groups.length === 1 ? groups[0].title : words.t("downloads-torrents", { count: gone.length }), gone), { torrents: true, files: false }) })
    }
    function askRemoveTorrent(anchor, torrent) {
        var t = page.targetForTorrent(torrent)
        frame.askRemoval(anchor, {
            heading: words.t("downloads-remove-torrent-heading"),
            base: torrent.name,
            rule: false, torrentCount: 1, canFiles: true,
            filesText: page.filesText(words.t("downloads-files-it-downloaded"), "")
        }, function(choice) { page.enqueue([t], choice) })
    }
    // Stopping downloads part way: those torrents go, and what they wrote so far with them
    // unless unticked, since half an episode is no use to anyone. On another machine nothing
    // brings it back, so there it is ticked by hand. Those that have it all go out of the
    // client with the rest, their files left alone.
    function askCancel(anchor, list, ask) {
        var whole = list.filter(page.finished)
        var part = list.filter(function(t) { return !page.finished(t) })
        var base = ask.base(part.length)
        page.heldTorrents = []
        if (whole.length) base = words.t("downloads-cancel-many-finished", { base: base, count: whole.length, client: page.clientName })
        frame.askRemoval(anchor, {
            heading: ask.heading, base: page.subscriptionStays(base, ask.stays === true),
            rule: false, torrentCount: part.length, canFiles: true, filesOn: page.filesHere,
            filesText: page.filesText(ask.wrote, ""),
            confirmText: ask.confirmText, keepText: words.t("downloads-keep-downloading")
        }, function(choice) {
            // One can have finished while the question was open
            var now = {}
            page.heldTorrents.forEach(function(t) { now[t.hash] = t })
            var asked = list.map(function(t) { return now[t.hash] || t })
            var stop = page.targetsForTorrents(ask.title, asked.filter(function(t) { return !page.finished(t) }))
            var rest = page.targetsForTorrents(ask.title, asked.filter(page.finished))
            // The show's own page is done with once the last of them is gone
            if (ask.key) (rest[0] || stop[0]).tkeys.push(ask.key)
            page.enqueue(stop, choice)
            page.enqueue(rest, Object.assign({}, choice, { torrents: true, files: false }))
        })
    }
    // Whether a torrent had it all. One checked again, or missing a file, reads as less
    function finished(t) { return (t.progress || 0) >= 1 || t.state === "missingFiles" || t.state === "checkingUP" || (t.completion_on || 0) > 0 }
    function askCancelTorrent(anchor, torrent) {
        // One that has it all is taken out of the client, its files left alone
        if (page.finished(torrent)) { page.askRemoveTorrent(anchor, torrent); return }
        page.askCancel(anchor, [torrent], {
            title: torrent.name, heading: words.t("downloads-cancel-torrent-heading"), base: function() { return torrent.name },
            wrote: words.t("downloads-files-so-far-it"), confirmText: words.t("downloads-cancel-download")
        })
    }
    function askCancelTorrents(anchor, list) {
        if (list.length === 1) { page.askCancelTorrent(anchor, list[0]); return }
        var stops = list.filter(function(t) { return !page.finished(t) }).length
        if (!stops) { page.askRemoveFinished(anchor, list); return }
        page.askCancel(anchor, list, {
            title: page.titleFor(list), heading: words.t("downloads-cancel-many-heading", { count: stops }),
            base: function() { return words.t("downloads-cancel-many-base", { client: page.clientName }) },
            wrote: words.t("downloads-files-so-far-they"), confirmText: words.t("downloads-cancel-all")
        })
    }
    // A show's torrents, all of them finished: nothing is deleted unless ticked
    function askRemoveFinished(anchor, list) {
        var title = page.titleFor(list)
        frame.askRemoval(anchor, {
            heading: words.t("downloads-remove-heading", { title: title }),
            base: words.t("downloads-remove-group-base", { count: list.length, client: page.clientName }),
            rule: false, torrentCount: list.length, canFiles: true, filesText: page.filesOf(list.length, "")
        }, function(choice) { page.enqueue(page.targetsForTorrents(title, list), choice) })
    }
    function askRemoveDetail(anchor) {
        if (page.detail === null) return
        // Its library folder goes too, and only one the question can name
        var show = page.detailShow, folder = show ? show.path || "" : ""
        var t = { title: show ? show.title : page.detail.title, rule: "", hashes: page.detailTorrents.map(function(x) { return x.hash }), series: folder !== "" ? show.series_id : -1,
                  rkey: "", tkeys: ["g:" + page.detail.key].concat(page.detailTorrents.map(function(x) { return "t:" + x.hash })), size: page.sumSize(page.detailTorrents),
                  folder: folder }
        frame.askRemoval(anchor, {
            heading: words.t("downloads-remove-heading", { title: t.title }),
            base: page.subscriptionStays(words.t("downloads-remove-detail-base", { count: t.hashes.length, client: page.clientName }), !!page.detailRule),
            rule: false, torrentCount: t.hashes.length, canFiles: true, filesText: page.filesOf(t.hashes.length, folder)
        }, function(choice) { page.enqueue([t], choice) })
    }
    function mark(keys, on) {
        var o = JSON.parse(JSON.stringify(page.removing))
        for (var i = 0; i < keys.length; i++) { if (on) o[keys[i]] = true; else delete o[keys[i]] }
        page.removing = o
    }
    function isRemoving(key) { return page.removing[key] === true }
    function groupBusy(g) { return g.torrents.every(function(t) { return page.isRemoving("t:" + t.hash) }) }
    function pruneRemoving() {
        var names = {}, hashes = {}, groups = {}, live = {}
        for (var i = 0; i < rules.length; i++) names[rules[i].name] = true
        for (var j = 0; j < torrents.length; j++) { hashes[torrents[j].hash] = true; groups[page.torrentKey(torrents[j])] = true }
        if (page.running) page.running.keys.forEach(function(k) { live[k] = true })
        page.queue.forEach(function(q) { q.keys.forEach(function(k) { live[k] = true }) })
        var o = {}
        for (var k in page.removing) {
            var kind = k.slice(0, 2), v = k.slice(2)
            var still = kind === "r:" ? names[v] : kind === "t:" ? hashes[v] : groups[v]
            if (still || live[k]) o[k] = true
        }
        page.removing = o
    }
    function enqueue(targets, choice) {
        var q = page.queue.slice(), client = frame.downloadSends.clientOf(page.status)
        for (var i = 0; i < targets.length; i++) {
            var t = targets[i], keys = (t.rkey ? [t.rkey] : []).concat(choice.torrents || choice.files ? t.tkeys : [])
            q.push({ target: t, choice: choice, keys: keys, client: client })
            page.mark(keys, true)
        }
        page.queue = q
        page.startNext()
    }
    function startNext() {
        if (page.running !== null || !page.queue.length) return
        if (frame.downloadSends.switched(page.queue[0].client)) {
            page.stopRemovals({ code: "stopped", message: "", plain: words.t("downloads-client-switched"), next: "", fix: "" })
            return
        }
        var q = page.queue.slice(), next = q.shift()
        page.queue = q
        var t = next.target, c = next.choice
        var r = Door.removeShow(t.title, t.rule, t.hashes, c.torrents, c.files, t.series)
        if (r.error) {
            // Nothing of it was removed; Try again asks for it once more
            frame.fail(r.error, function() { page.queue = page.queue.concat([next]); page.mark(next.keys, true); page.startNext() }, t.title)
            retryUp.restart()
            page.mark(next.keys, false)
            page.startNext()
            return
        }
        page.running = next
        page.runningJob = r.reply.job
    }
    // A refusal's Try again runs here, so the page outlives the toast it is on
    Timer { id: retryUp; interval: 10000 }
    // A failure stops the run: what is left is not removed on a guess
    function stopRemovals(error) {
        var left = page.queue.reduce(function(n, q) { return n + (q.choice.torrents || q.choice.files ? Math.max(1, q.target.hashes.length) : 1) }, 0)
        var stopped = left ? words.t("downloads-removals-stopped", { count: left }) : ""
        frame.fail(Object.assign({}, error, { plain: error.plain || frame.errorText(error), next: [stopped, error.next].filter(Boolean).join(" ") }),
                   null, page.running ? page.running.target.title : "")
        page.queue.forEach(function(q) { page.mark(q.keys, false) })
        page.queue = []
        page.finishRunning(false)
    }
    function finishRunning(ok) {
        var done = page.running
        page.running = null
        page.runningJob = -1
        // A show that got another torrent meanwhile is there still, and its page with it
        if (done) page.mark(ok ? done.keys.filter(function(k) { return k.indexOf("g:") === 0 }) : done.keys, false)
        if (done && ok && page.detail !== null && ((done.target.rule !== "" && page.detail.rule === done.target.rule) || done.keys.indexOf("g:" + page.detail.key) >= 0)) page.closeDetail()
        page.startNext()
    }
    readonly property int queued: queue.length + (running !== null ? 1 : 0)

    // ---- The head's one line
    readonly property string summary: {
        if (!page.status) return words.t("downloads-summary-connecting")
        var t = page.torrentOn ? words.t("downloads-summary-client-on", { client: page.activeClientName, version: page.torrent.version }) : words.t("downloads-summary-client-off", { client: page.activeClientName })
        // Until the first connect has asked the client, there is nothing to say about it
        return page.connecting ? words.t("downloads-summary-native") : words.t("downloads-summary-native-with", { client: t })
    }

    Connections {
        target: Door
        function onSearchFinished(job, res) {
            if (job !== page.aniJob) return
            page.aniHits = res || []
            page.aniState = "done"
        }
        // A core started anew knows nothing of a connect the old one had going
        function onReadyChanged() { if (Door.ready && page.connecting) { page.reload(); page.connectEnded() } }
        function onDownloadsStatusChanged(status) {
            page.status = status
            page.checkJob = -1
            if (page.searchReady && !frame.downloadsRulesRead) page.loadRules()
            if (page.repoll && page.torrentOn) { page.repoll = false; page.pollTorrents() }
        }
        function onJobProgress(job, kind, done, total, label) {
            if (page.isSetup(kind)) { page.setupLabel = label; return }
            if (job === page.repairJob) { page.repairLabel = label; return }
            if (page.getJobs[job] !== undefined) {
                var n = page.getJobs[job], cur = page.getResults[n]
                if (cur && cur.state === "searching") page.setResult(n, Object.assign({}, cur, { label: label }))
                return
            }
            var sn = page.searchJobs[job]
            if (sn !== undefined) { if (sn === page.searchEndpoint && page.searchJob < 0) page.searchLabel = label; return }
            if (job !== page.searchJob || !page.searching) return
            page.searchLabel = label
        }
        function onJobFinished(job, kind, ok) {
            if (page.isSetup(kind)) page.setupLabel = ""
            if (job === page.startJob && ok) page.startDone(true, null)
            // The status it found comes right behind this
            if (job === page.connectJob && ok) Qt.callLater(page.connectEnded)
            if (ok) page.keepDone(job)
        }
        function onReleasesEnriched(query, endpoint, entries) {
            if (!page.state && !page.searching) return
            var byLink = JSON.parse(JSON.stringify(page.extras)), byTitle = JSON.parse(JSON.stringify(page.extrasByTitle))
            for (var i = 0; i < entries.length; i++) {
                if (entries[i].link) byLink[entries[i].link] = entries[i]
                if (entries[i].title) byTitle[entries[i].title] = entries[i]
            }
            page.extras = byLink
            page.extrasByTitle = byTitle
            page.datesState = "ready"
        }
        function onReleasesFound(job, search) {
            if (page.getJobs[job] !== undefined) {
                var name = page.getJobs[job]
                var j = Object.assign({}, page.getJobs); delete j[job]; page.getJobs = j
                // A fallback answered from another endpoint: none of it is this provider's
                var own = search.endpoint === name
                var tried = page.getResults[name] ? page.getResults[name].at || 0 : 0
                var qs = page.getShow ? page.getShow.queries || [] : []
                if ((!own || !search.items.length) && tried + 1 < qs.length) { page.searchGetAs(name, tried + 1); return }
                page.setResult(name, { state: "done", items: own ? search.items : [], facts: own ? search.facts : [], query: search.query, search: search })
                return
            }
            var from = page.searchJobs[job]
            if (from === undefined) return
            var rest = Object.assign({}, page.searchJobs); delete rest[job]; page.searchJobs = rest
            // A fallback answered from another endpoint: none of it is this source's, and the
            // source it fell back to is searched on its own anyway
            var shown = search.endpoint === from ? search : Object.assign({}, search, { endpoint: from, items: [], groups: [], facts: [], show: null, best_fit: { available: false } })
            var res = Object.assign({}, page.searchResults); res[from] = { state: "done", search: shown }; page.searchResults = res
            page.settleSearch()
        }
        function onReleasesRefined(job, refinement) {
            if (job !== page.searchJob) return
            page.searchJob = -1
            page.searching = false
            if (refinement.applied) {
                var h = page.history.slice(); h.push(page.state); page.history = h
                page.adopt(refinement, refinement.mode === "refetch" ? refinement.query : (page.state.wireQuery || page.state.query))
                page.notice = ""
            } else {
                page.notice = page.reasonWords(refinement.reason)
            }
        }
        function onSubscriptionPreviewed(job, spec) { if (job === page.previewJob) page.preview = spec }
        function onSubscriptionRepaired(job, name, mustContain, found) {
            if (job !== page.repairJob) return
            page.repairJob = -1
            page.repairLabel = ""
            frame.toast(mustContain ? words.t("downloads-repaired-keeps", { name: name, count: found, term: mustContain }) : words.t("downloads-repaired", { name: name, count: found }), 6)
            if (page.detail !== null && page.detail.rule === name) {
                // The feed is read once the rule list after the repair arrives, from the rule.
                page.feedAfterRules = true
                if (page.feed) page.feed = { url: page.feed.url, tag: "", entries: [], loading: true, error: "" }
                Door.call("ReadRule", { name })
                page.subscribedAt = Date.now()
                page.watchUntil = Date.now() + 90000
                page.nowTick = Date.now()
                page.pollTorrents()
            }
            page.loadRules()
        }
        function onRuleRead(rule) {
            if (page.detail === null || page.detail.rule !== rule.name) return
            page.ruleView = rule
            // A fresh subscription's feed, when the rule read beats the rule list.
            if (page.feedAfterRules && page.feed && page.feed.url === "") {
                page.feedAfterRules = false
                if (rule.feeds.length > 0) page.askFeed(rule.feeds[0], [])
                else page.feed = null
            }
        }
        // Whichever send it was, a picked host has more on the way than it last said
        function onTorrentsAdded() { page.pollHostNow() }
        function onTorrentsRead(torrents, transfer, shows) {
            if (frame.removalOpen) { page.heldTorrents = torrents; return }
            var m = {}
            for (var i = 0; i < shows.length; i++) m[shows[i].series_id] = shows[i]
            page.shows = m
            page.torrents = torrents
            page.transfer = transfer
            page.torrentsRead = true
            page.torrentsError = ""
            page.torrentsErrorDetail = ""
            if (!page.torrentOn) page.reload()
            page.settlePending()
        }
        function onFeedRead(tag, entries) {
            if (!page.feed || page.feed.tag !== tag) return
            var sorted = entries.slice().sort(function(a, b) { return (b.published || 0) - (a.published || 0) })
            page.feed = { url: page.feed.url, tag: tag, entries: sorted, loading: false, error: "" }
        }
        function onDownloadsUnavailable(what, error) {
            if (what === "dates") { if (page.datesState === "loading") page.datesState = "none"; return }
            if (what === "torrents") {
                page.failTorrents(error)
                // The client may be gone since the last status
                if (!page.connecting) { page.reload(); page.clientFailed = !page.torrentOn }
            }
            else if (what === "feed" && page.feed) page.feed = { url: page.feed.url, tag: page.feed.tag, entries: page.feed.entries, loading: false, error: page.errorWords(error), detail: page.detailOf(error) }
            // A fresh subscription whose rule could not be read has no feed to read yet. It
            // says so, and the other read, or the watch's next rule read, still fills it.
            else if ((what === "rule" || what === "subscriptions") && page.feedAfterRules && page.feed && page.feed.url === "")
                page.feed = { url: "", tag: "", entries: [], loading: false, error: page.errorWords(error), detail: page.detailOf(error) }
        }
        function onShowRemoved(job, title, rule, hashes, trashed) {
            if (job !== page.runningJob) return
            if (trashed.length) frame.toast(words.t("downloads-trashed-paths", { count: trashed.length, title: title }))
            page.finishRunning(true)
            page.pollTorrents()
        }
        function onTorrentsControlled(hashes, action) { page.pollTorrents() }
        function onJobFailed(job, kind, error) {
            if (page.isSetup(kind)) page.setupLabel = ""
            if (page.getJobs[job] !== undefined) {
                var gn = page.getJobs[job]
                var gj = Object.assign({}, page.getJobs); delete gj[job]; page.getJobs = gj
                page.setResult(gn, { state: "error", error: page.errorWords(error), detail: page.detailOf(error) })
                return
            }
            if (job === page.aniJob) { page.aniJob = -1; page.aniState = "failed"; return }
            if (job === page.checkJob) { page.checkJob = -1; frame.fail(error, page.checkSources); return }
            if (page.searchJobs[job] !== undefined) {
                var fn = page.searchJobs[job]
                var fj = Object.assign({}, page.searchJobs); delete fj[job]; page.searchJobs = fj
                var fr = Object.assign({}, page.searchResults); fr[fn] = { state: "error", error: page.errorWords(error), detail: page.detailOf(error) }; page.searchResults = fr
                page.settleSearch()
                return
            }
            if (job === page.startJob) { page.startDone(false, error); return }
            if (job === page.searchJob) { page.searchJob = -1; page.searching = false; page.failSearch(error, function() { page.runSearch() }) }
            else if (job === page.connectJob) { page.reload(); page.connectEnded(); if (page.visible) frame.fail(error, page.connect) }
            else if (job === page.previewJob) { page.previewJob = -1; frame.fail(error, page.previewSubscription) }
            else if (job === page.repairJob) { page.repairJob = -1; page.repairLabel = ""; frame.fail(error, page.repairRule) }
            else if (page.keepDone(job)) frame.fail(error)
            else if (job === page.runningJob) {
                page.stopRemovals(error)
            } else if (kind === "ControlTorrents") frame.fail(error)
        }
        function onJobCancelled(job, kind) {
            if (page.isSetup(kind)) page.setupLabel = ""
            if (job === page.aniJob) { page.aniJob = -1; page.aniState = "failed" }
            if (page.getJobs[job] !== undefined) { var cn = page.getJobs[job]; var cj = Object.assign({}, page.getJobs); delete cj[job]; page.getJobs = cj; page.setResult(cn, { state: "idle" }) }
            if (job === page.runningJob) { page.queue.forEach(function(q) { page.mark(q.keys, false) }); page.queue = []; page.finishRunning(false) }
            page.keepDone(job)
            if (page.searchJobs[job] !== undefined) {
                var sn = page.searchJobs[job]
                var sj = Object.assign({}, page.searchJobs); delete sj[job]; page.searchJobs = sj
                var sr = Object.assign({}, page.searchResults); sr[sn] = { state: "idle" }; page.searchResults = sr
                page.settleSearch()
            }
            if (job === page.startJob) { page.startJob = -1; page.startName = ""; if (startSheet.item) startSheet.item.busy = false }
            if (job === page.searchJob) { page.searchJob = -1; page.searching = false }
            else if (job === page.connectJob) page.connectEnded()
        }
    }
    // The one poll in the app: the transfers, while this page is up; quick only while
    // something moves and the client answers.
    Timer { interval: page.torrentOn && (page.activeTorrents.length || page.watching) ? 2000 : 15000; running: page.visible && Door.ready && (page.torrentOn || (page.clientLost && !page.connecting)); repeat: true; onTriggered: page.pollTorrents() }
    Component.onCompleted: {
        frame.downloadSends.page = page
        reload()
        readTargets()
        connect()
        loadRules()
        pollTorrents()
        loadLibrary()
        if (page.lens === "") page.lens = page.firstLens
        page.see(page.lens)
        var pasted = frame.takePendingMagnet()
        if (pasted) Qt.callLater(function() { page.takeMagnet(pasted) })
        else if (props.query) { search.text = props.query; Qt.callLater(page.runSearch) }
        // Back on the page: the last search again, unless Settings says to start empty
        else if (frame.prefs.keepDownloadsQuery && frame.downloadsQuery !== "" && props.series === undefined && !props.hit) {
            search.text = frame.downloadsQuery
            Qt.callLater(page.runSearch)
        }
        // A series page's Get episodes (#169): straight to that show's view
        if (props.series !== undefined && props.series !== null) page.openSeries(props.series, props.search === true)
        // Airing now's Get episodes (#202) for a show the library does not have: its view
        else if (props.hit) page.openGet(page.showFromHit(props.hit), props.search === true)
    }
    // Shown again: see Frame.qml, the pages. Kept only when it was left on its first screen with
    // nothing on its way: a search, an open show or a running job goes with the page. A connect
    // may still run, and ends while the page is hidden. Removals waiting their turn keep it
    // wherever it was left, since they go one by one from here
    readonly property bool underway: page.queued > 0 || retryUp.running
    readonly property bool keep: {
        function none(map) { return Object.keys(map).length === 0 }
        return page.underway || page.home && page.query === "" && !startSheet.visible
            && page.checkJob < 0 && page.startJob < 0 && page.repairJob < 0
            && none(page.getJobs) && none(page.searchJobs) && none(page.keepJobs) && none(page.pending)
    }
    function returned(changed) {
        page.nowMs = Date.now()
        frame.downloadSends.page = page
        if (frame.downloadsLens !== "") page.lens = frame.downloadsLens
        if (changed) page.reload()
        page.readTargets()
        if (!page.torrentOn && !page.connecting) page.connect()
        page.loadRules()
        page.pollTorrents()
        if (changed) page.loadLibrary()
        var pasted = frame.takePendingMagnet()
        if (pasted) page.takeMagnet(pasted)
    }
    function openSeries(id, searchAtOnce) {
        var r = Door.call("GetSeries", { series: id })
        if (r.error || !r.reply || !r.reply.detail) { frame.toast(words.t("downloads-show-gone")); return }
        page.openGet(page.showFromCard(r.reply.detail.card), searchAtOnce)
    }

    // ---- The geometry
    readonly property real gap: theme.space(4)
    readonly property real paneWidth: theme.space(90)
    // The actions stand beside the releases where the table still fits whole, else over them
    readonly property bool paneBeside: scroll.innerWidth >= table.fullWidth + gap + paneWidth
    readonly property real emptyHeight: theme.space(60)
    // In the grid a short section takes only its cards' width, so the next one stands beside
    // it instead of a screen further down; one with a button in its head keeps room for it
    function sectionWidth(count, buttoned, view) {
        var span = Math.max(count, buttoned ? 2 : 1)
        return view === "grid" && span < cols ? span * cardWidth + (span - 1) * tileGap : scroll.innerWidth
    }
    readonly property real tileGap: theme.grout
    readonly property int cols: theme.gridCols(scroll.innerWidth, theme.posterWidth, tileGap)
    readonly property real cardWidth: theme.cellWidth(scroll.innerWidth, cols, tileGap)
    // Gaps cards are short rows, poster at the side, so they share the width four across, fewer
    // only when a window is too narrow (#686). Airing and Following are poster cards and take
    // Downloaded's cardWidth (#1485)
    readonly property int lensCols: Math.min(4, theme.gridCols(scroll.innerWidth, theme.space(80), tileGap))
    readonly property real lensCardWidth: theme.cellWidth(scroll.innerWidth, lensCols, tileGap)
    readonly property bool home: page.detail === null && page.getShow === null && page.state === null && !page.searching && page.searchError === ""

    // ---- Activity at the right, while the window has the width for it. Narrower, it folds
    // to a slim strip: a button with what is moving, which slides the column in over the page
    readonly property bool activityShown: page.width >= theme.space(250)
    property bool activityOpen: false
    onActivityShownChanged: if (activityShown) activityOpen = false
    readonly property int movingCount: activity.torrents.filter(function(t) { return activity.moving(t) }).length
    Item {
        id: activityStrip
        objectName: "activity-strip"
        visible: !page.activityShown
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: visible ? theme.space(16) : 0
        Rectangle { anchors.left: parent.left; anchors.top: parent.top; anchors.bottom: parent.bottom; width: 1; color: theme.line }
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            y: theme.space(6)
            spacing: theme.space(2)
            Button {
                objectName: "activity-open"
                anchors.horizontalCenter: parent.horizontalCenter
                large: true
                round: true
                icon: "activity"
                primary: page.activityOpen
                onClicked: page.activityOpen = !page.activityOpen
                Tooltip { text: page.activityOpen ? words.t("downloads-activity-hide") : words.t("downloads-activity") }
            }
            Label {
                visible: page.movingCount > 0
                anchors.horizontalCenter: parent.horizontalCenter
                text: String(page.movingCount)
                role: "figure"; font.pointSize: theme.typeSmall; color: theme.textDim
                Tooltip { text: words.t("downloads-moving", { count: page.movingCount }) }
            }
        }
    }
    // Over the page, a click beside the column folds it away again
    MouseArea {
        // Nothing for a screen reader: the column has its own close
        Accessible.ignored: true
        visible: page.activityOpen && !page.activityShown
        z: 4
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.right: activityStrip.left
        onClicked: page.activityOpen = false
        onWheel: function(w) { w.accepted = false }
    }
    Rectangle {
        visible: activity.visible && !page.activityShown
        z: 5
        anchors.fill: activity
        color: theme.bg
    }
    ActivityColumn {
        id: activity
        onReconnect: page.connect()
        told: page.target !== null ? !page.hostTold : page.clientDown && page.home
        // With a host picked, what that host is doing: seen from here, stopped there
        afar: page.target !== null
        visible: page.activityShown || page.activityOpen
        z: 5
        anchors.right: page.activityShown ? parent.right : activityStrip.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: visible ? theme.space(88) : 0
        torrents: !afar ? page.torrents : page.hostNow ? page.hostNow.torrents : []
        transfer: !afar ? page.transfer : page.hostNow ? page.hostNow.transfer : null
        shows: !afar ? page.shows : page.hostNow ? page.hostNow.shows : ({})
        connected: afar ? page.hostNow !== null : page.torrentOn
        clientName: afar ? page.target.device : page.clientName
        busyOf: function(hash) { return page.busyOf(hash) }
        firstEpisode: function(t) { return page.firstEpisode(t) }
        onCancelTorrent: function(anchor, t) { page.askCancelTorrent(anchor, t) }
        onControl: function(hash, action) { page.control(hash, action) }
        onControlAll: function(hashes, action) { page.controlMany(hashes, action) }
        onCancelAll: function(anchor, list) { page.askCancelTorrents(anchor, list) }
        onOpenShow: function(t) { page.openFromTorrent(t) }
    }
    Rectangle { visible: activity.visible; z: 5; anchors.right: activity.left; anchors.top: parent.top; anchors.bottom: parent.bottom; width: 1; color: theme.line }

    PageScroll {
        id: scroll
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.right: page.activityShown ? activity.left : activityStrip.left

        // ---- The head: back (with a show open), the title, the two halves in plain words
        PageHead {
            id: pageHead
            // Room for the target beside the title: what only says all is well gives way, and
            // with a host picked so does this device's client
            readonly property bool tight: width < (page.downloadHosts.length > 0 ? theme.textSpace(260) : theme.textSpace(165))
            text: words.t("downloads-title")
            trailingSpacing: theme.space(4)
            leading: Button {
                objectName: "downloads-back"
                visible: page.getShow !== null
                round: true
                flat: true
                icon: "chevron-left"
                onClicked: page.closeGet()
                Tooltip { msg: "downloads-back" }
            }
            // Where downloads go, once a host takes them: this device or the host
            Seg {
                objectName: "downloads-target"
                visible: page.downloadHosts.length > 0
                anchors.verticalCenter: parent.verticalCenter
                small: true
                accessibleName: words.t("downloads-target")
                options: [{ text: words.t("downloads-target-here"), icon: "hard-drive", name: "here" }].concat(page.downloadHosts.map(function(h) { return { text: h.device, icon: "monitor", name: h.device } }))
                index: page.target ? page.downloadHosts.indexOf(page.target) + 1 : 0
                onPicked: function(i) { page.pickTarget(i === 0 ? null : page.downloadHosts[i - 1]) }
                Tooltip { msg: "downloads-target" }
            }
            Label {
                objectName: "downloads-search-chip"
                visible: !page.noSources && (page.sourcesOff || !(pageHead.tight && page.searchReady))
                anchors.verticalCenter: parent.verticalCenter
                text: page.sourcesOff ? words.t("downloads-chip-search-off") : page.searchReady ? words.t("downloads-chip-search-ready") : page.connecting ? words.t("downloads-chip-search-starting") : words.t("downloads-chip-search-off")
                role: "ledger"; font.pointSize: theme.typeNormal
                color: !page.sourcesOff && (page.searchReady || page.connecting) ? (searchChipMouse.containsMouse ? theme.text : theme.textDim) : theme.red
                font.underline: searchChipMouse.containsMouse
                // The words alone; the area reaches the click floor around them
                PressArea { id: searchChipMouse; anchors.fill: parent; onActivated: frame.go("settings", { tab: "downloads" }); Accessible.name: theme.nameNear(parent) }
                Tooltip { text: page.summary }
            }
            Label {
                objectName: "downloads-client-chip"
                visible: !page.target
                anchors.verticalCenter: parent.verticalCenter
                text: page.settingUp ? page.setupLabel : page.torrentOn ? words.t("downloads-chip-client-on", { client: page.activeClientName, version: page.torrent.version }) : words.t("downloads-chip-client-off", { client: page.activeClientName })
                role: "ledger"; font.pointSize: theme.typeNormal
                color: page.torrentOn || page.settingUp ? (clientChipMouse.containsMouse ? theme.text : theme.textDim) : theme.red
                font.underline: clientChipMouse.containsMouse
                // The words alone; the area reaches the click floor around them
                PressArea {
                    id: clientChipMouse
                    Accessible.name: theme.nameNear(parent)
                    anchors.fill: parent
                    onActivated: {
                        var p = parent.mapToItem(frame, 0, parent.height); frame.openMenu(p.x, p.y, page.clientMenu(), { from: parent })
                    }
                }
                Tooltip { text: (page.torrentOn ? (frame.prefs.privacyMode ? words.t("downloads-chip-client-private") : page.status.settings.torrent_url.replace(/\/\/[^\/@]*@/, "//")) : words.t("downloads-chip-client-not-connected", { client: page.activeClientName })) + "\n" + words.t("downloads-chip-client-switch") }
            }
            Button {
                readonly property string said: page.connecting || page.settingUp ? words.t("downloads-connecting") : words.t("downloads-reconnect")
                // With the client down the page says so with this same button (Need)
                visible: !page.target && !(page.clientDown && page.home)
                text: pageHead.tight ? "" : said
                accessibleName: said
                icon: "refresh-cw"
                flat: true
                enabled: !page.connecting && !page.settingUp
                onClicked: page.connect()
            }
        }

        // ---- The search row: one wide field (shows as you type, release names on Return or
        // its round button)
        SearchField {
            id: search
            objectName: "downloads-search"
            visible: !page.noSources || page.magnetMode
            large: true
            width: parent.width
            placeholder: words.t("downloads-search-placeholder")
            shortcut: ""
            goButton: true
            goBusy: page.searching
            goTip: page.enabledEndpoints.length ? words.t("downloads-search-go-tip", { names: page.enabledEndpoints.map(function(e) { return e.name }).join(", ") }) : words.t("downloads-search-go-off")
            onGo: page.magnetMode ? page.pickAt(page.suggestIndex) : page.runSearch()
            onAccepted: {
                if (page.magnetMode) page.pickAt(page.suggestIndex)
                else if (page.suggesting && page.suggestIndex > 0 && page.suggestRows.length >= page.suggestIndex) page.pickSuggestion(page.suggestRows[page.suggestIndex - 1])
                else page.runSearch()
            }
            onStepped: function(by) { if (page.suggesting) page.suggestKey = page.suggestKeys[Math.max(page.suggestFirst, Math.min(page.suggestCount, page.suggestIndex + by))] || "" }
            onTextChanged: {
                // A magnet searches nothing, so the last search's list makes way for its rows
                if (page.magnetMode && (page.state !== null || page.searchError !== "")) page.clearSearch()
                page.suggestClosed = false; page.suggestKey = ""; page.magnetBack = ""; page.aniState = "out"; aniDebounce.restart()
            }
            onCleared: { page.aniHits = [] }
        }

        // ---- Shows that match what is typed: the library's own, then AniList's
        Tile {
            id: suggestTile
            objectName: "downloads-suggestions"
            // With no source on and no show matched yet there is nothing to offer
            visible: page.suggesting && (page.suggestRows.length > 0 || page.canSearchReleases || page.magnetMode)
            width: parent.width
            implicitHeight: suggestBody.implicitHeight + padding * 2
            height: visible ? implicitHeight : 0
            padding: theme.space(2)
            lit: false
            Column {
                id: suggestBody
                width: parent.width
                // A magnet: the name it carries, or that it names no torrent
                Item {
                    objectName: "suggest-magnet"
                    visible: page.magnetMode
                    width: parent.width
                    height: visible ? magnetName.implicitHeight + theme.space(6) : 0
                    Label {
                        id: magnetName
                        x: theme.space(4)
                        width: parent.width - theme.space(8)
                        anchors.verticalCenter: parent.verticalCenter
                        text: !page.magnetOk ? words.t("downloads-magnet-invalid") : (page.magnet.name || page.magnet.hash)
                        role: page.magnetOk ? "ledger" : "ui"
                        color: page.magnetOk ? theme.text : theme.red
                        wrapMode: Text.WrapAnywhere
                        maximumLineCount: 2
                        elide: Text.ElideRight
                    }
                }
                Repeater {
                    model: page.suggestRows
                    Item {
                        id: srow
                        required property var modelData
                        required property int index
                        readonly property var c: modelData.lib || null
                        readonly property var h: modelData.ani || null
                        readonly property bool current: page.suggestIndex === index + 1
                        width: parent.width
                        height: theme.space(22)
                        Rectangle { anchors.fill: parent; radius: theme.radiusInner(suggestTile.padding); color: srow.current || sMouse.containsMouse ? theme.glassFloat : "transparent" }
                        // The search field walks these rows with the arrows and Return, so no Tab stop of their own
                        PressArea { id: sMouse; anchors.fill: parent; takesFocus: false; onActivated: page.pickSuggestion(srow.modelData); Accessible.name: theme.nameNear(parent) }
                        PosterImage {
                            id: sPoster
                            x: theme.space(3)
                            anchors.verticalCenter: parent.verticalCenter
                            width: theme.space(12); height: width * 1.45
                            radius: theme.radiusSm
                            smoothing: theme.cornerSmoothing
                            source: srow.c ? (srow.c.poster ? Fmt.fileUrl(srow.c.poster) : "") : (srow.h && srow.h.cover_url ? srow.h.cover_url : "")
                            glyph: "folder"
                            sourceSize: Qt.size(96, 140)
                        }
                        Column {
                            anchors.left: sPoster.right
                            anchors.leftMargin: theme.space(5)
                            anchors.right: sRight.left
                            anchors.rightMargin: theme.space(5)
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(1)
                            Label { width: parent.width; text: srow.c ? page.nameOfCard(srow.c, page.matchText) : page.nameOfHit(srow.h, page.matchText); role: "heading"; elide: Text.ElideRight }
                            Label {
                                width: parent.width
                                text: {
                                    if (srow.c) {
                                        var parts = []
                                        var na = srow.c.next_airing
                                        if (na) {
                                            var next = { episode: na.episode, through: na.through || 0, predicted: na.predicted ? "yes" : "no", time: words.countdown(na.at - page.nowMs / 1000) }
                                            parts.push((na.through || 0) > na.episode ? words.t("downloads-suggest-airing-span", next) : words.t("downloads-suggest-airing", next))
                                        }
                                        else if (srow.c.status === "Finished") parts.push(words.t("downloads-suggest-finished"))
                                        var gw = page.gapWords(srow.c)
                                        if (gw) parts.push(gw)
                                        return parts.join(". ")
                                    }
                                    var b = []
                                    if (srow.h.format) b.push(words.formatLabel(srow.h.format) || srow.h.format)
                                    if (srow.h.year) b.push(String(srow.h.year))
                                    if (srow.h.episodes) b.push(words.t("count-episodes", { count: srow.h.episodes }))
                                    return b.join(", ")
                                }
                                role: "ui"; color: theme.textDim; elide: Text.ElideRight
                            }
                        }
                        Column {
                            id: sRight
                            anchors.right: parent.right
                            anchors.rightMargin: theme.space(4)
                            anchors.verticalCenter: parent.verticalCenter
                            width: theme.space(60)
                            spacing: theme.space(1.5)
                            EpisodeCubes {
                                visible: srow.c !== null && String(srow.c.cubes || "") !== ""
                                anchors.right: parent.right
                                width: Math.min(implicitWidth, parent.width)
                                height: implicitHeight
                                codes: srow.c ? srow.c.cubes || "" : ""
                                cubeSize: theme.space(2)
                                minSize: 2
                                maxRows: 2
                                tipLimit: 0
                            }
                            Label { anchors.right: parent.right; text: srow.c ? words.t("downloads-suggest-in-library") : words.t("downloads-suggest-on-anilist"); role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim }
                            // A hit on AniList can go on the list from here, without opening it (#734)
                            Button {
                                objectName: "suggest-plan"
                                visible: !!srow.h
                                anchors.right: parent.right
                                small: true; flat: true; takesFocus: false
                                msg: "downloads-plan-to-watch"; icon: "bookmark"
                                onClicked: frame.planToWatch(srow.h.id, page.nameOfHit(srow.h, page.matchText))
                            }
                        }
                    }
                }
                // A magnet can be a film: it goes to the films' folder
                Item {
                    objectName: "suggest-film"
                    visible: page.magnetOk
                    width: parent.width
                    height: visible ? theme.space(14) : 0
                    readonly property bool current: page.suggestIndex === page.suggestRows.length + 1
                    Rectangle { anchors.fill: parent; radius: theme.radiusInner(suggestTile.padding); color: parent.current || filmRowMouse.containsMouse ? theme.glassFloat : "transparent" }
                    Label {
                        x: theme.space(4)
                        anchors.verticalCenter: parent.verticalCenter
                        msg: "downloads-magnet-film"
                        role: "ui"; color: theme.textDim
                    }
                    Label { visible: parent.current; anchors.right: parent.right; anchors.rightMargin: theme.space(4); anchors.verticalCenter: parent.verticalCenter; msg: "downloads-key-return"; role: "ledger"; color: theme.textFaint }
                    PressArea { id: filmRowMouse; anchors.fill: parent; takesFocus: false; onActivated: page.pickSuggestion({ film: true }); Accessible.name: theme.nameNear(parent) }
                }
                // Searching release names needs a source that is on; without one, Return
                // closes the box and says which source to turn on
                Item {
                    objectName: "suggest-release-search"
                    visible: page.canSearchReleases
                    width: parent.width
                    height: theme.space(14)
                    Rectangle { anchors.fill: parent; radius: theme.radiusInner(suggestTile.padding); color: page.suggestIndex === 0 || releaseRowMouse.containsMouse ? theme.glassFloat : "transparent" }
                    Label {
                        x: theme.space(4)
                        anchors.verticalCenter: parent.verticalCenter
                        text: words.t("downloads-suggest-release-search", { query: page.query, names: page.enabledEndpoints.map(function(e) { return e.name }).join(", ") })
                        role: "ui"; color: theme.textDim
                    }
                    Label { anchors.right: parent.right; anchors.rightMargin: theme.space(4); anchors.verticalCenter: parent.verticalCenter; msg: "downloads-key-return"; role: "ledger"; color: theme.textFaint }
                    PressArea { id: releaseRowMouse; anchors.fill: parent; takesFocus: false; onActivated: page.runSearch(); Accessible.name: theme.nameNear(parent) }
                }
            }
        }

        // ---- No sources yet: said plainly, with the step that adds a list in place of the search
        Tile {
            objectName: "downloads-no-sources"
            visible: page.noSources
            width: parent.width
            height: noSourcesWords.implicitHeight + padding * 2
            padding: theme.space(7)
            Column {
                id: noSourcesWords
                width: parent.width
                spacing: theme.space(5)
                Label { width: parent.width; msg: "downloads-no-sources"; role: "title"; font.pointSize: theme.typeHero; wrapMode: Text.Wrap }
                SourceAttach {
                    id: noSourcesAttach
                    width: parent.width
                    onAttached: page.reload()
                    onSettingsAsked: frame.go("settings", { tab: "downloads" })
                }
            }
        }

        // ---- What stops downloads, each with its fix; nothing here while all is well
        Column {
            objectName: "downloads-needs"
            visible: page.home && (page.clientDown || page.sourcesOff || (page.brokenCount + page.failedCount > 0 && page.lens !== "downloaded"))
            width: parent.width
            spacing: page.tileGap
            Need {
                objectName: "downloads-need-client"
                visible: page.clientDown
                text: words.t("downloads-client-off-title", { client: page.activeClientName })
                Button { objectName: "downloads-client-reconnect"; msg: "downloads-connect-again"; icon: "refresh-cw"; primary: true; busy: page.connecting || page.settingUp; onClicked: page.connect() }
                Button { msg: "action-open-settings"; icon: "settings"; flat: true; onClicked: frame.go("settings", { tab: "downloads" }) }
            }
            Need {
                objectName: "downloads-need-sources"
                visible: page.sourcesOff
                text: words.t("downloads-search-go-off")
                Repeater {
                    model: page.sourcesOff ? page.switchedOff.slice(0, 2) : []
                    Button { required property var modelData; text: words.t("downloads-turn-on", { name: modelData.name }); icon: "plus"; onClicked: page.setSource(modelData.name, true) }
                }
            }
            Need {
                objectName: "downloads-need-files"
                visible: page.brokenCount > 0 && page.lens !== "downloaded"
                text: words.t("downloads-need-files", { count: page.brokenCount })
                Button { msg: "downloads-need-show"; icon: "arrow-right"; onClicked: page.lens = "downloaded" }
            }
            Need {
                objectName: "downloads-need-errors"
                visible: page.failedCount > 0 && page.lens !== "downloaded"
                text: words.t("downloads-need-errors", { count: page.failedCount })
                Button { msg: "downloads-need-show"; icon: "arrow-right"; onClicked: page.lens = "downloaded" }
            }
        }

        // ---- The search up: the query line, the groups, Narrow and Best match, then the
        // releases and the actions pane
        Column {
            visible: page.detail === null && (page.state !== null || page.searching || page.searchError !== "")
            width: parent.width
            spacing: theme.space(3)
            Row {
                visible: !!page.state || page.gridReturn !== null || page.history.length > 0 || searchNotice.visible
                width: parent.width
                height: theme.controlHeight
                spacing: theme.space(3)
                Button {
                    objectName: "downloads-back-to-grid"
                    visible: page.gridReturn !== null
                    msg: "downloads-back-to-grid"
                    icon: "layout-grid"
                    small: true
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: page.backToGrid()
                    Tooltip { text: page.gridReturn ? words.t("downloads-back-to-grid.tip", { title: page.gridReturn.show.title }) : "" }
                }
                Button { msg: "action-back"; icon: "arrow-left"; flat: true; small: true; visible: page.history.length > 0; anchors.verticalCenter: parent.verticalCenter; onClicked: page.back() }
                Label { visible: !!page.state; text: page.state ? page.state.query : ""; role: "title"; font.pointSize: theme.typeNormal; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideMiddle; width: Math.min(implicitWidth, parent.width * 0.5) }
                Label { visible: !!page.state; text: page.state ? words.t("downloads-releases-on", { count: page.items.length, name: page.state.endpoint }) : ""; role: "ledger"; color: theme.textDim; anchors.verticalCenter: parent.verticalCenter }
                // The last in the row, so it gets what is left of it and elides there
                Label {
                    id: searchNotice
                    visible: page.notice !== "" && !page.searching
                    text: page.notice
                    role: "ui"
                    color: theme.textDim
                    anchors.verticalCenter: parent.verticalCenter
                    elide: Text.ElideRight
                    width: Math.max(0, Math.min(implicitWidth, parent.width - x))
                    Tooltip { text: searchNotice.truncated ? page.notice : "" }
                }
            }
            // On a line of its own: the words wrap and Details opens under them
            ErrorLine {
                objectName: "downloads-search-error"
                width: parent.width
                text: page.searchError
                detail: page.searchFix.detail || ""
                actionText: page.searchFix.label || ""
                action: page.searchFix.act || null
            }
            // While it runs: what it is doing, for how long, and the ways out
            SearchProgress {
                visible: page.searching
                width: parent.width
                label: page.searchLabel
                elapsed: page.searchElapsed
                total: page.searchTotal
                endpoint: page.searchEndpoint
                // The other sources that are on and not asked yet: a slow one can be left for them
                others: page.enabledEndpoints.map(function(e) { return e.name }).filter(function(n) { return n !== page.searchEndpoint && page.searchResults[n] === undefined })
                onCancel: page.cancelSearch()
                onSwitchTo: function(name) { page.searchOn(name) }
            }
            // Every source, where the search is: what each one found, and a click shows it. The
            // check switches a source off for this search and the next; a source that is off
            // is asked on a click, and an on-demand one that is down asks to start first
            Flow {
                objectName: "downloads-search-sources"
                // One source on its own needs no row, unless it is off and the search said so
                visible: page.endpoints.length > 0 && (page.state !== null || page.searching || page.searchError !== "")
                    && (page.endpoints.length > 1 || page.enabledEndpoints.length === 0)
                width: parent.width
                spacing: theme.space(2)
                // Label and Check stand as tall as the chips beside them
                readonly property real chipHeight: sourceChips.count > 0 && sourceChips.itemAt(0) ? sourceChips.itemAt(0).height : theme.space(6)
                Label { height: parent.chipHeight; verticalAlignment: Text.AlignVCenter; msg: "downloads-sources"; role: "ui"; color: theme.textDim; rightPadding: theme.space(1) }
                Repeater {
                    id: sourceChips
                    model: page.endpoints
                    Chip {
                        id: found
                        required property var modelData
                        readonly property string name: modelData.name
                        readonly property var res: page.searchResults[name]
                        readonly property bool on: page.sourceOn(name)
                        readonly property bool down: !!modelData.on_demand && modelData.running !== true
                        readonly property bool starting: page.startJob >= 0 && page.startName === name
                        objectName: "downloads-found-" + name
                        // The source's state rides in its label: a count once done, else a word
                        readonly property string stateWord: starting ? words.t("downloads-source-hint-starting")
                            : !on ? (down ? words.t("downloads-source-hint-down") : "")
                            : !res ? "" : res.state === "searching" ? words.t("downloads-found-searching") : res.state === "error" ? words.t("downloads-found-failed") : res.state === "idle" ? words.t("downloads-found-cancelled") : ""
                        text: on && res && res.state === "done" ? words.t("downloads-releases-on", { count: res.search.items.length, name: name })
                            : stateWord !== "" ? words.t("downloads-source-with-state", { name: name, state: stateWord }) : name
                        mono: false
                        small: true
                        icon: on ? "check" : "plus"
                        iconClickable: on
                        iconTip: {
                            var tip = words.t("downloads-source-tip-on", { name: name })
                            return modelData.on_demand ? tip : words.t("downloads-source-tip-url", { tip: tip, url: modelData.url })
                        }
                        onIconClicked: page.switchOffSource(name)
                        selected: on && page.adoptedFrom === name && page.state !== null
                        dimmed: !on || !res || res.state === "idle" || res.state === "error"
                        // A failed or cancelled source says so on the chip, the tip says why in
                        // plain words, and a click asks that source again
                        clickable: !on || !res || res.state !== "searching"
                        readonly property string why: res && res.state === "error" && res.error ? String(res.error) : ""
                        onClicked: {
                            if (!on) page.switchOnSource(name)
                            else if (res && res.state === "done") page.adoptFrom(name)
                            else page.searchMore(name)
                        }
                        Tooltip {
                            // The check has its own tip; one at a time
                            text: found.iconHovered ? "" : found.why !== "" ? words.t("downloads-found-retry-tip", { why: found.why })
                                : found.on ? "" : found.down ? words.t("downloads-source-tip-down", { name: found.name }) : words.t("downloads-source-tip-off", { name: found.name })
                        }
                    }
                }
                Button {
                    visible: page.endpoints.some(function(e) { return !!e.on_demand })
                    text: page.checkJob >= 0 ? words.t("downloads-check-busy") : words.t("downloads-check")
                    icon: "refresh-cw"
                    flat: true
                    small: true
                    enabled: page.checkJob < 0
                    onClicked: page.checkSources()
                    Tooltip { msg: "downloads-check.tip" }
                }
            }
            // The search's groups as filters, by kind: a click narrows to one
            Column {
                visible: page.groups.length > 0
                width: parent.width
                spacing: theme.space(1.5)
                FacetRow { title: words.t("downloads-facet-groups"); entries: page.facets.groups.slice(0, 14) }
                FacetRow { title: words.t("downloads-facet-quality"); entries: page.facets.quality.slice(0, 14) }
                FacetRow { visible: page.moreFilters; title: words.t("downloads-facet-words"); entries: page.facets.other.slice(0, 30) }
                Button {
                    visible: page.facets.other.length > 0
                    text: page.moreFilters ? words.t("downloads-filters-fewer") : words.t("downloads-filters-more", { count: page.facets.other.length })
                    icon: page.moreFilters ? "chevron-up" : "chevron-down"
                    flat: true
                    small: true
                    onClicked: page.moreFilters = !page.moreFilters
                }
            }
            Row {
                visible: !!page.state
                width: parent.width
                spacing: theme.space(2)
                Field {
                    id: narrow
                    objectName: "downloads-narrow"
                    width: Math.min(theme.space(90), parent.width - bestFit.width - parent.spacing)
                    placeholder: words.t("downloads-narrow-placeholder")
                    onEdited: function(t) { if (t.trim() !== "") { page.narrow(t); text = "" } }
                }
                Button {
                    id: bestFit
                    objectName: "downloads-best-fit"
                    msg: "downloads-best-match"
                    icon: "sparkles"
                    flat: true
                    enabled: !!page.state && page.state.bestFit.available && !page.searching
                    onClicked: page.refine({ type: "best_fit" })
                    Tooltip { text: page.state && page.state.bestFit.available ? words.t("downloads-best-match.tip", { query: page.state.bestFit.query }) : words.t("downloads-best-match-none") }
                }
            }
            // The show the search names, when the library has it
            Tile {
                visible: !!page.searchShow && !!page.state
                width: parent.width
                implicitHeight: theme.space(36)
                height: visible ? implicitHeight : 0
                padding: theme.space(4)
                lit: false
                PosterImage {
                    id: stripPoster
                    width: theme.space(18); height: width * 1.5
                    anchors.verticalCenter: parent.verticalCenter
                    radius: theme.radiusSm
                    source: page.searchShow && page.searchShow.poster ? Fmt.fileUrl(page.searchShow.poster) : ""
                    glyph: "folder"
                }
                Column {
                    anchors.left: stripPoster.right
                    anchors.leftMargin: theme.space(5)
                    anchors.right: stripButtons.left
                    anchors.rightMargin: theme.space(5)
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(1.5)
                    Label { msg: "downloads-suggest-in-library"; role: "ledger"; color: theme.textDim }
                    Label { width: parent.width; text: page.searchShow ? page.searchShow.title : ""; role: "title"; font.pointSize: theme.typeNormal; elide: Text.ElideRight }
                    Label {
                        width: parent.width
                        text: {
                            var s = page.searchShow
                            if (!s) return ""
                            var total = s.total_episodes && !s.total_is_estimate ? s.total_episodes : 0
                            var disk = total ? words.t("downloads-strip-have-of", { have: s.episodes_on_disk, total: total }) : words.t("downloads-strip-have", { count: s.episodes_on_disk })
                            var na = s.next_airing, more = ""
                            if (na && na.at * 1000 > page.nowMs) {
                                var next = { episode: na.episode, through: na.through || 0, predicted: na.predicted ? "yes" : "no", time: words.countdown(na.at - page.nowMs / 1000) }
                                more = (na.through || 0) > na.episode ? words.t("downloads-strip-next-span", next) : words.t("downloads-strip-next", next)
                            }
                            else if (s.complete) more = words.t("downloads-strip-complete")
                            return more !== "" ? words.t("downloads-strip-line-more", { disk: disk, more: more }) : words.t("downloads-sentence", { text: disk })
                        }
                        role: "ui"
                        color: theme.textDim
                        elide: Text.ElideRight
                    }
                    Label {
                        width: parent.width
                        text: {
                            if (page.onDiskCount + page.otherOnDiskCount === 0) return words.t("downloads-strip-none-on-disk")
                            var a = page.onDiskCount > 0 ? words.t("downloads-strip-on-disk", { count: page.onDiskCount }) : ""
                            var b = page.otherOnDiskCount > 0 ? words.t("downloads-strip-other-on-disk", { count: page.otherOnDiskCount }) : ""
                            return a !== "" && b !== "" ? words.t("downloads-strip-both", { first: a, second: b }) : words.t("downloads-sentence", { text: a || b })
                        }
                        role: "ui"
                        font.pointSize: theme.typeSmall
                        color: theme.textDim
                        elide: Text.ElideRight
                    }
                }
                Row {
                    id: stripButtons
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(2)
                    Button {
                        objectName: "downloads-select-missing"
                        visible: page.missingPicks.length > 0
                        text: words.t("downloads-tick-missing", { count: page.missingPicks.length })
                        icon: "check-check"
                        primary: true
                        onClicked: page.selectMissing()
                        Tooltip { msg: "downloads-tick-missing.tip" }
                    }
                    Button { msg: "downloads-open-in-library"; icon: "layers"; flat: true; onClicked: frame.go("series", { id: page.searchShow.series_id }, page.searchShow.title) }
                    Button { icon: "x"; flat: true; round: true; onClicked: page.showDismissed = true; Tooltip { msg: "downloads-not-this-show" } }
                }
            }
            // The releases as a table at the left, the actions at the right, keeping in view
            Item {
                id: resultsArea
                visible: !!page.state
                width: parent.width
                height: page.items.length === 0 ? noReleases.height : page.paneBeside ? Math.max(table.implicitHeight, pane.implicitHeight) : table.y + table.implicitHeight
                ReleaseTable {
                    id: table
                    visible: page.items.length > 0
                    y: page.paneBeside ? 0 : pane.height + page.gap
                    width: page.paneBeside ? parent.width - page.paneWidth - page.gap : parent.width
                    items: page.items
                    facts: page.facts
                    extras: page.extras
                    extrasByTitle: page.extrasByTitle
                    datesState: page.datesState
                    selected: page.selected
                    highlight: page.hoveredGroup >= 0 && page.groups[page.hoveredGroup] ? page.groups[page.hoveredGroup].members : []
                    sortKey: page.sortKey
                    sortDesc: page.sortDesc
                    nowMs: page.nowMs
                    opacity: page.searching ? theme.disabledOpacity : 1
                    onToggled: function(item) { page.toggle(item) }
                    onToggledAll: function(on) { page.toggleAll(on) }
                    onSortBy: function(key) { page.sortBy(key) }
                    onDownloadOne: function(item) { page.download([item]) }
                }
                Item {
                    id: noReleases
                    visible: !!page.state && page.items.length === 0 && !page.searching
                    width: parent.width
                    height: visible ? page.emptyHeight : 0
                    EmptyState {
                        icon: "search"
                        title: words.t("downloads-no-releases")
                        Repeater {
                            model: page.state ? page.endpoints.map(function(e) { return e.name }).filter(function(n) { return n !== page.state.endpoint }) : []
                            Button { required property string modelData; text: words.t("downloads-try-source", { name: modelData }); icon: "search"; flat: true; onClicked: page.searchOn(modelData) }
                        }
                    }
                }
                Tile {
                    id: pane
                    visible: page.items.length > 0
                    x: parent.width - width
                    // Keeps in view while the table scrolls past
                    y: {
                        if (!page.paneBeside) return 0
                        var top = resultsArea.mapToItem(scroll.contentItem, 0, 0).y
                        return Math.max(0, Math.min(scroll.contentY - top + theme.space(4), resultsArea.height - height))
                    }
                    width: page.paneBeside ? page.paneWidth : parent.width
                    implicitHeight: paneBody.implicitHeight + padding * 2
                    height: implicitHeight
                    padding: theme.space(4)
                    lit: false
                    Grid {
                        id: paneBody
                        readonly property real part: page.paneBeside ? width : (width - columnSpacing) / 2
                        width: parent.width
                        columns: page.paneBeside ? 1 : 2
                        rowSpacing: theme.space(5)
                        columnSpacing: theme.space(8)
                        Column {
                            width: paneBody.part
                            spacing: theme.space(2.5)
                            // What is ticked
                            Label { text: page.selectedCount ? words.t("downloads-ticked", { count: page.selectedCount }) : words.t("downloads-nothing-ticked"); role: "title"; font.pointSize: theme.typeNormal }
                            Label {
                                visible: text !== ""
                                width: parent.width
                                text: page.selectedCount && page.selectedBytes > 0 ? words.t("downloads-ticked-size", { size: words.bytes(page.selectedBytes) }) : ""
                                role: "ui"
                                font.pointSize: theme.typeSmall
                                color: theme.textDim
                                wrapMode: Text.Wrap
                            }
                            Row {
                                spacing: theme.space(2)
                                Button { msg: "downloads-tick-all"; flat: true; small: true; enabled: page.items.length > 0 && page.selectedCount < page.items.length; onClicked: page.toggleAll(true) }
                                Button { msg: "action-clear"; flat: true; small: true; enabled: page.selectedCount > 0; onClicked: page.toggleAll(false) }
                            }
                            Button {
                                objectName: "downloads-download"
                                width: parent.width
                                // All means every row the table shows, never the rows past its end
                                readonly property var shown: table.order.slice(0, table.cap).map(function(i) { return page.items[i] })
                                text: page.acting ? words.t("downloads-working") : page.selectedCount > 0 ? words.t("downloads-download-ticked", { count: page.selectedCount })
                                    : shown.length < page.items.length ? words.t("downloads-download-shown", { count: shown.length }) : words.t("downloads-download-all", { count: shown.length })
                                icon: "download"
                                primary: true
                                enabled: !!page.state && page.items.length > 0 && !page.acting && !page.searching
                                onClicked: page.download(page.selectedCount > 0 ? page.selectedItems() : shown)
                            }
                            Button {
                                width: parent.width
                                msg: "downloads-download-movie"
                                icon: "clapperboard"
                                flat: true
                                enabled: page.selectedCount === 1 && !page.acting
                                onClicked: page.movie()
                                Tooltip { msg: "downloads-download-movie.tip" }
                            }
                        }
                        // Keeping the show coming
                        Column {
                            width: paneBody.part
                            spacing: theme.space(2.5)
                            Label { msg: "downloads-subscribe"; role: "title"; font.pointSize: theme.typeNormal }
                            Field {
                                objectName: "downloads-name"
                                width: parent.width
                                placeholder: page.searchShow ? page.searchShow.title : words.t("downloads-name-placeholder")
                                text: page.nameText
                                onEdited: function(t) { page.nameText = t }
                            }
                            Button {
                                objectName: "downloads-subscribe"
                                width: parent.width
                                text: page.acting ? words.t("downloads-working") : page.followable ? words.t("downloads-subscribe-search") : words.t("downloads-subscribe-no-feed")
                                icon: "rss"
                                enabled: !!page.state && page.items.length > 0 && !page.acting && !page.searching && page.followable
                                onClicked: page.subscribe()
                            }
                            Button {
                                width: parent.width
                                text: page.preview ? words.t("downloads-preview-again") : words.t("downloads-preview-show")
                                icon: "eye"
                                flat: true
                                enabled: !!page.state && page.items.length > 0 && !page.searching && page.followable
                                onClicked: page.previewSubscription()
                            }
                            Column {
                                visible: !!page.preview
                                width: parent.width
                                spacing: theme.space(1)
                                Label { width: parent.width; text: page.preview ? (page.preview.endpoint_name ? words.t("downloads-preview-from-named", { host: frame.feedHost(page.preview.feed_url), name: page.preview.endpoint_name }) : words.t("downloads-preview-from", { host: frame.feedHost(page.preview.feed_url) })) : ""; role: "ledger"; color: theme.textDim; elide: Text.ElideRight }
                                Label { visible: !!(page.preview && page.preview.must_contain); width: parent.width; text: page.preview ? words.t("downloads-preview-must", { terms: page.preview.must_contain }) : ""; role: "ledger"; color: theme.textDim; wrapMode: Text.Wrap }
                                Label { visible: !!(page.preview && page.preview.must_not_contain); width: parent.width; text: page.preview ? words.t("downloads-preview-must-not", { terms: page.preview.must_not_contain }) : ""; role: "ledger"; color: theme.textDim; wrapMode: Text.Wrap }
                            }
                            Repeater {
                                model: page.listEnds
                                Column {
                                    id: end
                                    required property var modelData
                                    // Named once there is more than one, and always when it failed
                                    readonly property string said: modelData.title !== "" && (!modelData.ok || page.listEnds.length > 1)
                                        ? words.t("downloads-send-said", { title: modelData.title, text: modelData.text }) : modelData.text
                                    width: parent.width
                                    Label { objectName: "downloads-action-line"; visible: end.modelData.ok; width: parent.width; text: end.said; role: "ui"; font.pointSize: theme.typeSmall; color: theme.caughtUp; wrapMode: Text.Wrap }
                                    ErrorLine {
                                        objectName: "downloads-action-error"
                                        width: parent.width
                                        text: end.modelData.ok ? "" : end.said
                                        detail: end.modelData.detail
                                        actionText: end.modelData.label
                                        action: end.modelData.act
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // ---- A show to get: its providers, their releases, the plan
        Loader {
            active: page.getShow !== null
            visible: active
            width: parent.width
            height: active && item ? item.implicitHeight : 0
            sourceComponent: GetShow {
                objectName: "downloads-get"
                width: scroll.innerWidth
                show: page.getShow
                torrents: page.torrentsOfShow(page.getShow)
                busyOf: function(hash) { return page.busyOf(hash) }
                firstEpisode: function(t) { return page.firstEpisode(t) }
                endpoints: page.endpoints
                results: page.getResults
                active: page.getActive
                sourceOn: function(name) { var m = frame.downloadsSources; return page.sourceOn(name) }
                acting: page.getActing
                remoteClient: page.filesHere ? "" : page.activeClientName
                clientName: page.target ? page.target.device : page.activeClientName
                hostName: page.target ? page.target.device : ""
                held: page.held
                away: page.heldAway
                actionLine: page.getLine
                actionError: page.getError
                actionErrorDetail: page.getErrorDetail
                actionFixLabel: page.getFix.label || ""
                actionRetry: page.getFix.act || null
                nowMs: page.nowMs
                onBack: page.closeGet()
                onFetch: function(name) { page.fetchGet(name) }
                onSourceToggled: function(name, on) { page.setSource(name, on); if (on) page.fetchGet(name) }
                onCheckSources: page.checkSources()
                onOpenList: function(name) { page.listFromGet(name) }
                onGetAndFollow: function(plan) { page.getAndFollow(plan) }
                onControl: function(hash, action) { page.control(hash, action) }
                onCancelTorrent: function(anchor, t) { page.askCancelTorrent(anchor, t) }
                onControlAll: function(hashes, action) { page.controlMany(hashes, action) }
                onCancelAll: function(anchor, list) { page.askCancelTorrents(anchor, list) }
            }
        }

        // ---- The show, inside the page
        Loader {
            active: page.detail !== null
            visible: active
            width: parent.width
            height: active && item ? item.implicitHeight : 0
            sourceComponent: ShowDetail {
                width: scroll.innerWidth
                rule: page.detailRule
                show: page.detailShow
                title: page.detailShow ? page.detailShow.title : page.detail.title
                folder: page.detailRule ? page.folderOf(page.detailRule.save_path) : page.detail.folder
                torrents: page.detailTorrents
                feed: page.feed
                ruleView: page.ruleView
                source: page.detailRule ? page.endpointFor(page.detailRule.feed_url) : ""
                repairing: page.repairJob >= 0
                repairLabel: page.repairLabel
                onRepair: page.repairRule()
                watching: page.watching
                justSubscribed: page.subscribedAt > 0 && page.detail.rule !== "" && (Date.now() - page.subscribedAt) < 600000
                clientIndex: page.clientIndex
                nowMs: page.nowMs
                removing: (!!page.detailRule && page.isRemoving("r:" + page.detailRule.name)) || page.isRemoving("g:" + page.detail.key)
                onBack: page.closeDetail()
                onUnsubscribe: function(anchor) { page.askUnsubscribe(anchor, page.detailRule) }
                onRemoveAll: function(anchor) { page.askRemoveDetail(anchor) }
                onRemoveTorrent: function(torrent, anchor) { page.askRemoveTorrent(anchor, torrent) }
                onControl: function(hash, action) { page.control(hash, action) }
                onDownloadEntry: function(entry) { page.downloadEntry(entry) }
                onRefreshFeed: page.readFeed()
            }
        }

        // ---- The lenses: four ways into what there is to get
        Item {
            visible: page.home
            width: parent.width
            height: visible ? theme.space(14) : 0
            Seg { id: lensMeasure; visible: false; options: lensSeg.full }
            Seg {
                id: lensSeg
                objectName: "downloads-lens"
                anchors.left: parent.left
                anchors.bottom: parent.bottom
                readonly property var full: [
                    { name: "gaps", text: words.t("downloads-lens-gaps-count", { count: page.gapCards.length }) }, // i18n: none
                    { name: "airing", text: words.t("downloads-lens-airing-count", { count: page.airingCards.length }) }, // i18n: none
                    // The rail badge counts complete subscriptions; the dot, in the badge's accent, shows they live here
                    { name: "following", text: words.t("downloads-lens-following-count", { count: page.followed.length }), dot: page.completeRules.length ? theme.accent : "" }, // i18n: none
                    { name: "downloaded", text: words.t("downloads-lens-downloaded-count", { count: page.downloadedCount }) } // i18n: none
                ]
                // No room for the names and the grid switch beside them: only the lens up keeps its
                // name, whatever lens that is, so moving between them never changes which it is
                readonly property bool tight: lensMeasure.implicitWidth + theme.space(20.5) > parent.width
                readonly property var glyphs: ["folder-search", "radio", "rss", "hard-drive"] // i18n: none
                options: !tight ? full : full.map(function(o, i) { return i === lensSeg.index ? o : { name: o.name, icon: glyphs[i], tip: o.text, dot: o.dot || "" } })
                index: ["gaps", "airing", "following", "downloaded"].indexOf(page.lens)
                onPicked: function(i) { page.lens = ["gaps", "airing", "following", "downloaded"][i] }
            }
            // The grid or list switch of the lens up, once it has something to lay out
            Seg {
                readonly property bool subs: page.lens === "following"
                objectName: subs ? "downloads-sub-view" : "downloads-dl-view"
                visible: subs ? page.followed.length > 0 : page.lens === "downloaded" && page.downloadedCount > 0
                anchors.right: parent.right
                anchors.verticalCenter: lensSeg.verticalCenter
                small: true
                options: parent.width < lensSeg.width + theme.space(40) ? [{ name: "grid", icon: "layout-grid", tip: words.t("downloads-view-grid") }, { name: "list", icon: "list", tip: words.t("downloads-view-list") }] // i18n: none
                    : [{ name: "grid", icon: "layout-grid", text: words.t("downloads-view-grid") }, { name: "list", icon: "list", text: words.t("downloads-view-list") }] // i18n: none
                index: (subs ? frame.downloadsSubView : frame.downloadsDlView) === "list" ? 1 : 0
                onPicked: function(i) { var v = i === 1 ? "list" : "grid"; if (subs) frame.downloadsSubView = v; else frame.downloadsDlView = v }
            }
        }

        // ---- Gaps: aired episodes the library does not have, a show a row
        Column {
            visible: page.home && page.lens === "gaps"
            width: parent.width
            spacing: theme.space(4)
            // Every aired episode is on disk, or there is no library yet to have gaps
            Item {
                visible: page.gapCards.length === 0 && page.libRead
                width: parent.width
                height: visible ? page.emptyHeight : 0
                EmptyState {
                    objectName: "downloads-gaps-empty"
                    readonly property string bare: page.libEmpty
                    icon: bare === "" ? "circle-check" : "folder"
                    title: bare === "none" ? words.t("library-empty-none")
                        : bare === "scanning" ? words.t("library-empty-scanning", { count: page.folders.length })
                        : bare === "missing" ? words.t("library-empty-missing", { count: page.folders.length })
                        : bare === "nothing" ? words.t("library-empty-nothing", { count: page.folders.length })
                        : words.t("downloads-nothing-missing")
                    Button { visible: page.libEmpty !== "" && page.libEmpty !== "scanning"; msg: "library-empty-add-folder"; icon: "folder-plus"; primary: true; onClicked: frame.go("settings", { tab: "library" }) }
                }
            }
            Flow {
                width: parent.width + 0.5  // a hair wider so an exact row never wraps
                spacing: page.tileGap
                Repeater {
                    model: page.lensSeen.gaps ? page.gapCards : []
                    LazyTile {
                        id: gapTile
                        required property var modelData
                        width: page.lensCardWidth
                        height: theme.space(36)
                        sourceComponent: Corner {
                            id: gap
                            readonly property var modelData: gapTile.modelData
                            objectName: "gap-" + modelData.id
                            radius: theme.radiusTile
                            smoothing: theme.cornerSmoothing
                            color: gapMouse.containsMouse ? theme.raised : theme.tile
                            PressArea { id: gapMouse; anchors.fill: parent; onActivated: page.openGet(page.showFromCard(gap.modelData)); onContainsMouseChanged: frame.hoverCard(gap, gap.modelData, containsMouse); Accessible.name: theme.nameNear(parent) }
                            Component.onDestruction: frame.hoverCard(gap, null, false)
                            PosterImage {
                                id: gapPoster
                                x: theme.space(3); y: theme.space(3)
                                width: (parent.height - theme.space(6)) / 1.45; height: parent.height - theme.space(6)
                                radius: theme.radiusInner(theme.space(3))
                                smoothing: theme.cornerSmoothing
                                source: gap.modelData.poster ? Fmt.fileUrl(gap.modelData.poster) : ""
                                glyph: "folder"
                                sourceSize: Qt.size(160, 232)
                            }
                            Column {
                                anchors.left: gapPoster.right
                                anchors.leftMargin: theme.space(5)
                                anchors.right: parent.right
                                anchors.rightMargin: theme.space(5)
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: theme.space(2)
                                Label { width: parent.width; text: gap.modelData.title; role: "heading"; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; lineHeight: theme.lineTight }
                                Label { width: parent.width; text: page.gapWords(gap.modelData); role: "ui"; color: String(gap.modelData.cubes).indexOf("m") >= 0 ? theme.yellow : theme.textDim; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight }
                                EpisodeCubes { width: parent.width; height: implicitHeight; codes: gap.modelData.cubes || ""; cubeSize: theme.space(2.5); minSize: 2; maxRows: 2 }
                            }
                        }
                    }
                }
            }
        }

        // ---- Airing: the library's airing shows, posters with their cubes
        Column {
            visible: page.home && page.lens === "airing"
            width: parent.width
            spacing: theme.space(4)
            // None yet: why, and where they come from
            Item {
                visible: page.airingCards.length === 0
                width: parent.width
                height: visible ? page.emptyHeight : 0
                EmptyState {
                    icon: "calendar-clock"
                    title: words.t("downloads-lens-airing-none")
                    Button { msg: "downloads-airing-now"; icon: "radio"; onClicked: frame.go("airing") }
                }
            }
            Flow {
                width: parent.width + 0.5  // a hair wider so an exact row never wraps
                spacing: page.tileGap
                Repeater {
                    model: page.lensSeen.airing ? page.airingCards : []
                    LazyTile {
                        id: airingTile
                        required property var modelData
                        width: page.cardWidth
                        height: width * 1.5
                        sourceComponent: ShowCard {
                            readonly property var modelData: airingTile.modelData
                            poster: modelData.poster || ""
                            title: modelData.title
                            tag: { var r = page.ruleForSeries(modelData.id); return r ? words.t("downloads-lens-following") : "" }
                            tagDot: theme.green
                            ledger: {
                                var na = modelData.next_airing
                                if (!na) return words.t("downloads-sub-airing")
                                var next = { episode: na.episode, through: na.through || 0, predicted: na.predicted ? "yes" : "no", time: words.countdown(na.at - page.nowMs / 1000) }
                                return (na.through || 0) > na.episode ? words.t("downloads-card-next-span", next) : words.t("downloads-card-next", next)
                            }
                            cubes: modelData.cubes || ""
                            onOpened: page.openGet(page.showFromCard(modelData))
                        }
                    }
                }
            }
        }

        // ---- Following: the subscriptions, in sections by where the show stands
        Column {
            visible: page.home && page.lens === "following"
            width: parent.width
            spacing: theme.space(4)
            ErrorLine {
                objectName: "downloads-rules-error"
                width: parent.width
                text: page.rulesError !== "" ? words.t("downloads-rules-error") : ""
                detail: page.rulesError
                actionText: words.t("action-try-again")
                action: function() { frame.readDownloadsRules() }
            }
            Flow {
                width: parent.width + 0.5  // a hair wider so an exact row never wraps
                spacing: page.tileGap
                Repeater {
                    model: page.lensSeen.following ? page.subSections : []
                    Column {
                        id: subSection
                        required property var modelData
                        width: page.sectionWidth(modelData.items.length, modelData.key === "complete", frame.downloadsSubView)
                        spacing: theme.space(2)
                        GroupHead {
                            title: subSection.modelData.title
                            dot: subSection.modelData.dot
                            count: subSection.modelData.items.length
                            Button {
                                id: allButton
                                objectName: "downloads-unsubscribe-complete"
                                visible: subSection.modelData.key === "complete"
                                text: page.queued > 1 ? words.t("downloads-removing-to-go", { count: page.queued }) : words.t("downloads-unsubscribe-all", { count: subSection.modelData.items.length })
                                icon: "rss"
                                small: true
                                enabled: page.queued === 0
                                onClicked: page.askUnsubscribeComplete(allButton)
                            }
                        }
                        Flow {
                            visible: frame.downloadsSubView === "grid"
                            width: parent.width + 0.5  // a hair wider so an exact row never wraps
                            spacing: page.tileGap
                            Repeater {
                                model: frame.downloadsSubView === "grid" ? subSection.modelData.items : []
                                LazyTile {
                                    id: ruleTile
                                    required property var modelData
                                    width: page.cardWidth
                                    height: width * 1.5
                                    sourceComponent: ShowCard {
                                        readonly property var modelData: ruleTile.modelData
                                        // a feed with no library show is a full card too, so rows stay even
                                        poster: modelData.show && modelData.show.poster ? modelData.show.poster : ""
                                        title: page.titleOf(modelData)
                                        // A show followed more than once says so, and its action keeps one
                                        readonly property bool twice: !!modelData.twins
                                        tag: twice ? words.t("downloads-followed-times", { count: modelData.twins.length + 1 }) : page.ruleTag(modelData)
                                        tagDot: twice ? theme.yellow : page.stateDot(page.subState(modelData))
                                        ledger: page.ruleLedger(modelData)
                                        progress: page.ruleProgress(modelData)
                                        cubes: modelData.show && modelData.show.cubes ? modelData.show.cubes : ""
                                        actionText: twice ? words.t("downloads-keep-one") : words.t("downloads-unsubscribe")
                                        actionIcon: "rss"
                                        busy: page.isRemoving("r:" + modelData.name) || page.keeping(modelData.name)
                                        onOpened: page.openRule(modelData)
                                        onAction: function(anchor) { if (twice) page.askKeep(anchor, modelData); else page.askUnsubscribe(anchor, modelData) }
                                    }
                                }
                            }
                        }
                        Column {
                            visible: frame.downloadsSubView === "list"
                            width: parent.width
                            Repeater {
                                model: frame.downloadsSubView === "list" ? subSection.modelData.items : []
                                ShowRow {
                                    required property var modelData
                                    poster: modelData.show && modelData.show.poster ? modelData.show.poster : ""
                                    title: page.titleOf(modelData)
                                    readonly property bool twice: !!modelData.twins
                                    chips: {
                                        var c = []
                                        if (twice) c.push({ text: words.t("downloads-followed-times", { count: modelData.twins.length + 1 }), dot: theme.yellow })
                                        var tag = page.ruleTag(modelData)
                                        if (tag !== "") c.push({ text: tag, dot: page.stateDot(page.subState(modelData)) })
                                        if (modelData.rule_enabled === false && tag !== words.t("status-paused")) c.push({ text: words.t("status-paused"), dot: theme.textFaint })
                                        return c
                                    }
                                    facts: page.ruleLedger(modelData) + (modelData.show ? ", " + words.t("downloads-torrents", { count: page.ruleCount(modelData) }) : "")
                                    folder: modelData.save_path
                                    progress: page.ruleProgress(modelData)
                                    cubes: modelData.show && modelData.show.cubes ? modelData.show.cubes : ""
                                    actionText: twice ? words.t("downloads-keep-one") : words.t("downloads-unsubscribe")
                                    actionIcon: "rss"
                                    busy: page.isRemoving("r:" + modelData.name) || page.keeping(modelData.name)
                                    onOpened: page.openRule(modelData)
                                    onAction: function(anchor) { if (twice) page.askKeep(anchor, modelData); else page.askUnsubscribe(anchor, modelData) }
                                }
                            }
                        }
                    }
                }
            }
            Item {
                visible: page.rulesLoaded && page.rules.length === 0 && page.rulesError === ""
                width: parent.width
                height: visible ? page.emptyHeight : 0
                EmptyState {
                    icon: "rss"; title: words.t("downloads-no-rules")
                    Button { objectName: "downloads-no-rules-search"; msg: "downloads-search"; icon: "search"; primary: true; onClicked: page.focusSearch() }
                }
            }
        }

        // ---- Downloaded, in sections by what the client is doing with each show
        Column {
            visible: page.home && page.lens === "downloaded"
            width: parent.width
            spacing: theme.space(4)
            ErrorLine {
                objectName: "downloads-torrents-error"
                width: parent.width
                text: page.torrentOn ? page.torrentsError : ""
                detail: page.torrentsErrorDetail
                actionText: page.torrentsFix.label || ""
                action: page.torrentsFix.act || null
            }
            // How much of the disk is watched, counted by episode, and the button that clears it
            Item {
                objectName: "downloads-usage"
                visible: page.diskBytes > 0
                width: parent.width
                // The button goes under the bar once the legend has no room beside it
                readonly property bool stacked: usageBar.legendWidth + deleteWatched.width + theme.space(6) > width
                height: !visible ? 0 : stacked ? usageBar.implicitHeight + theme.space(3) + deleteWatched.height : Math.max(usageBar.implicitHeight, deleteWatched.height)
                UsageBar {
                    id: usageBar
                    width: parent.stacked ? parent.width : deleteWatched.x - theme.space(6)
                    y: parent.stacked ? 0 : (parent.height - height) / 2
                    parts: [
                        { label: words.t("downloads-usage-watched"), value: words.bytes(page.watchedBytes), amount: page.watchedBytes, color: theme.green },
                        { label: words.t("downloads-usage-not-watched"), value: words.bytes(page.diskBytes - page.watchedBytes), amount: page.diskBytes - page.watchedBytes, color: theme.accent }
                    ]
                }
                Button {
                    id: deleteWatched
                    objectName: "downloads-delete-watched"
                    anchors.right: parent.right
                    y: parent.stacked ? parent.height - height : (parent.height - height) / 2
                    text: frame.deleteWatchedToken >= 0 ? words.t("downloads-deleting") : page.watchedBytes > 0 ? words.t("downloads-delete-watched-frees", { size: words.bytes(page.watchedBytes) }) : words.t("downloads-delete-watched")
                    icon: "trash-2"
                    danger: page.watchedBytes > 0 || page.watched.finished.length > 0
                    enabled: frame.deleteWatchedToken < 0 && (page.watchedBytes > 0 || page.watched.finished.length > 0)
                    onClicked: frame.askDeleteWatched(deleteWatched, function() { return page.diskCards }, page.activeClientName)
                }
            }
            Flow {
                width: parent.width + 0.5  // a hair wider so an exact row never wraps
                spacing: page.tileGap
                Repeater {
                    model: page.lensSeen.downloaded ? page.dlSections : []
                    Column {
                        id: dlSection
                        required property var modelData
                        width: page.sectionWidth(modelData.items.length, modelData.key === "broken", frame.downloadsDlView)
                        spacing: theme.space(2)
                        GroupHead {
                            title: dlSection.modelData.title
                            dot: dlSection.modelData.dot
                            count: dlSection.modelData.items.length
                            Button {
                                id: brokenButton
                                objectName: "downloads-remove-broken"
                                visible: dlSection.modelData.key === "broken"
                                text: page.queued > 1 ? words.t("downloads-removing-to-go", { count: page.queued }) : words.t("downloads-remove-all", { count: dlSection.modelData.items.length })
                                icon: "x"
                                small: true
                                enabled: page.queued === 0
                                onClicked: page.askRemoveBroken(brokenButton, dlSection.modelData.items)
                            }
                        }
                        GroupList { groups: dlSection.modelData.items; state: dlSection.modelData.key; grid: frame.downloadsDlView === "grid" }
                    }
                }
            }
            // Every other series with files here: in the library, no torrent in the client
            Column {
                visible: page.diskOnly.length > 0
                width: parent.width
                spacing: theme.space(2)
                GroupHead {
                    title: words.t("downloads-on-disk")
                    dot: theme.textDim
                    count: page.diskOnly.length
                }
                DiskList { cards: page.lensSeen.downloaded ? page.diskOnly : []; grid: frame.downloadsDlView === "grid" }
            }
            Item {
                // The client is read, or there is none to read: its tile above says so, or with a
                // host picked, which hides that tile, this does
                visible: (page.torrentsRead || page.clientFailed) && page.showGroups.length === 0 && page.diskOnly.length === 0
                width: parent.width
                height: visible ? page.emptyHeight : 0
                EmptyState {
                    objectName: "downloads-nothing"
                    readonly property bool off: page.clientFailed && !!page.target
                    icon: off ? "circle-alert" : "download"
                    title: off ? words.t("downloads-client-off-title", { client: page.activeClientName }) : words.t("downloads-nothing-downloaded")
                    Button { visible: page.clientFailed && !!page.target; msg: "downloads-connect-again"; icon: "refresh-cw"; primary: true; busy: page.connecting || page.settingUp; onClicked: page.connect() }
                }
            }
        }
    }

    // The confirm before Anibeam starts a source's service; over everything on the page
    Later { id: startSheet; parent: page
        sheet: StartSourceSheet { z: 20; onStartRequested: function(name) { page.startService(name) } }
    }

    // One kind of filter: its name, then a chip per group with its count. Hovering a chip
    // lights its releases in the table; a click narrows to them.
    component FacetRow: Row {
        id: facet
        property string title: ""
        property var entries: []
        visible: entries.length > 0
        width: parent ? parent.width : 0
        spacing: theme.space(3)
        Label { id: facetTitle; width: theme.space(26); anchors.verticalCenter: parent.verticalCenter; text: facet.title; role: "ledger"; color: theme.textDim }
        Flow {
            width: facet.width - facetTitle.width - facet.spacing
            spacing: theme.space(1.5)
            Repeater {
                model: facet.entries
                Chip {
                    required property var modelData
                    text: modelData.label
                    count: String(modelData.count)
                    small: true
                    maxLabelWidth: theme.space(70)
                    clickable: !page.searching
                    selected: page.hoveredGroup === modelData.index
                    onClicked: page.refine({ type: "tokens", tokens: page.groups[modelData.index].tokens })
                    HoverHandler { onHoveredChanged: page.hoveredGroup = hovered ? modelData.index : (page.hoveredGroup === modelData.index ? -1 : page.hoveredGroup) }
                }
            }
        }
    }

    // Something that stops downloads, said once with the buttons that fix it
    component Need: Tile {
        id: need
        property string text: ""
        property bool alarm: true
        default property alias fixes: needFixes.data
        readonly property bool stacked: width < needText.implicitWidth + needFixes.width + theme.space(28)
        width: parent ? parent.width : 0
        height: visible ? implicitHeight : 0
        implicitHeight: (stacked ? needText.implicitHeight + needFixes.height + theme.space(3) : Math.max(needText.implicitHeight, needFixes.height)) + padding * 2
        padding: theme.space(4)
        lit: false
        Icon { id: needIcon; x: theme.space(1); y: (need.stacked ? needText.implicitHeight : need.height - need.padding * 2) / 2 - height / 2; glyph: need.alarm ? "circle-alert" : "info"; size: theme.space(5); color: need.alarm ? theme.red : theme.textDim }
        Label {
            id: needText
            x: needIcon.x + needIcon.width + theme.space(3)
            y: need.stacked ? 0 : (need.height - need.padding * 2 - implicitHeight) / 2
            width: Math.min(implicitWidth, parent.width - x - (need.stacked ? 0 : needFixes.width + theme.space(4)))
            text: need.text; role: "title"; font.pointSize: theme.typeNormal; wrapMode: Text.Wrap
        }
        Row {
            id: needFixes
            x: need.stacked ? needText.x : parent.width - width
            y: need.stacked ? needText.implicitHeight + theme.space(3) : (need.height - need.padding * 2 - height) / 2
            spacing: theme.space(2)
        }
    }

    // A section's head inside a band: a dot in the section's colour, the title, the count,
    // and anything handed to it at the right
    component GroupHead: Item {
        id: sec
        property string title: ""
        property color dot: theme.textFaint
        property int count: 0
        default property alias extra: extraRow.data
        width: parent ? parent.width : 0
        height: theme.space(10)
        Rectangle { id: secDot; anchors.verticalCenter: secTitle.verticalCenter; width: theme.space(2.5); height: width; radius: width / 2; color: sec.dot }
        Label { id: secTitle; anchors.left: secDot.right; anchors.leftMargin: theme.space(2); anchors.verticalCenter: parent.verticalCenter; text: sec.title; role: "title"; font.pointSize: theme.typeNormal }
        Label { id: secCount; anchors.left: secTitle.right; anchors.leftMargin: theme.space(2); anchors.baseline: secTitle.baseline; text: sec.count; role: "ledger"; color: theme.textDim }
        Row { id: extraRow; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: theme.space(2) }
    }

    // A section of downloaded shows, as posters or as rows
    component GroupList: Item {
        id: gl
        property var groups: []
        property string state: ""
        property bool grid: true
        width: parent ? parent.width : 0
        height: grid ? glFlow.implicitHeight : glColumn.implicitHeight
        Flow {
            id: glFlow
            visible: gl.grid
            width: parent.width + 0.5  // a hair wider so an exact row never wraps
            spacing: page.tileGap
            Repeater {
                model: gl.grid ? gl.groups : []
                LazyTile {
                    id: groupTile
                    required property var modelData
                    width: page.cardWidth
                    height: width * 1.5
                    sourceComponent: ShowCard {
                        readonly property var modelData: groupTile.modelData
                        // A folder with no show is still a full card (ShowCard's poster-less
                        // pane, its glyph centred), so the grid stays even
                        glyph: "folder"
                        poster: modelData.show && modelData.show.poster ? modelData.show.poster : ""
                        title: modelData.title
                        readonly property string trouble: page.groupTrouble(modelData)
                        tag: trouble || page.groupWord(gl.state)
                        tagDot: page.stateDot(trouble ? "broken" : gl.state)
                        ledger: page.groupLedger(modelData)
                        progress: gl.state === "downloading" ? modelData.have / Math.max(1, modelData.size) : -1
                        progressCode: "t"
                        cubes: gl.state !== "downloading" && modelData.show && modelData.show.cubes ? modelData.show.cubes : ""
                        actionText: page.groupCancels(modelData) ? words.t("action-cancel") : words.t("action-remove")
                        actionIcon: "x"
                        busy: page.groupBusy(modelData)
                        onOpened: page.openGroup(modelData)
                        onAction: function(anchor) { page.askRemoveGroup(anchor, modelData) }
                        GroupHover {}
                    }
                }
            }
        }
        Column {
            id: glColumn
            visible: !gl.grid
            width: parent.width
            Repeater {
                model: gl.grid ? [] : gl.groups
                ShowRow {
                    required property var modelData
                    glyph: "folder"
                    poster: modelData.show && modelData.show.poster ? modelData.show.poster : ""
                    title: modelData.title
                    chips: {
                        var c = [{ text: page.groupWord(gl.state), dot: page.stateDot(gl.state) }]
                        if (modelData.rule) c.push({ text: words.t("downloads-chip-subscribed"), dot: theme.accent })
                        if (modelData.show && modelData.show.complete) c.push({ text: words.t("downloads-sub-complete"), dot: theme.textDim })
                        return c
                    }
                    facts: page.groupLedger(modelData) + (gl.state === "downloading" ? ", " + words.t("downloads-torrents", { count: modelData.torrents.length }) : modelData.upspeed > 0 ? ", " + words.t("downloads-speed-up", { speed: words.bytes(modelData.upspeed) }) : "")
                    trouble: page.groupTrouble(modelData)
                    folder: modelData.folder
                    progress: gl.state === "downloading" ? modelData.have / Math.max(1, modelData.size) : -1
                    progressCode: "t"
                    cubes: gl.state !== "downloading" && modelData.show && modelData.show.cubes ? modelData.show.cubes : ""
                    actionText: page.groupCancels(modelData) ? words.t("action-cancel") : words.t("action-remove")
                    actionIcon: "x"
                    busy: page.groupBusy(modelData)
                    onOpened: page.openGroup(modelData)
                    onAction: function(anchor) { page.askRemoveGroup(anchor, modelData) }
                    GroupHover {}
                }
            }
        }
    }

    // A torrent group under the pointer names itself for the right-click menu: to the frame
    // as its library series, so the menu offers deleting its files, and to the page, which
    // offers taking its torrents out of the client. Sits inside the group's card or row.
    component GroupHover: HoverHandler {
        onHoveredChanged: {
            var it = parent, g = parent.modelData
            page.hoverOn(it, g, hovered)
            // Leaving always clears, even when a reload has dropped the group's series since
            var c = page.cardOfGroup(g)
            if (!hovered) frame.hoverCard(it, null, false)
            else if (c) frame.hoverCard(it, c, true)
        }
        Component.onDestruction: { page.hoverOn(parent, null, false); frame.hoverCard(parent, null, false) }
    }

    // The series on disk with no torrent, as posters or as rows. A click opens the series;
    // Delete, and a right-click, delete its files through the frame's removal sheet.
    component DiskList: Item {
        id: dl
        property var cards: []
        property bool grid: true
        width: parent ? parent.width : 0
        height: grid ? dlFlow.implicitHeight : dlColumn.implicitHeight
        Flow {
            id: dlFlow
            visible: dl.grid
            width: parent.width + 0.5  // a hair wider so an exact row never wraps
            spacing: page.tileGap
            Repeater {
                model: dl.grid ? dl.cards : []
                LazyTile {
                    id: diskTile
                    required property var modelData
                    width: page.cardWidth
                    height: width * 1.5
                    sourceComponent: ShowCard {
                        id: diskCard
                        readonly property var modelData: diskTile.modelData
                        objectName: "disk-" + modelData.id
                        glyph: "folder"
                        poster: modelData.poster || ""
                        title: modelData.title
                        tag: modelData.finished_watched ? words.t("downloads-tag-watched") : ""
                        tagDot: theme.green
                        ledger: page.diskLedger(modelData)
                        cubes: modelData.cubes || ""
                        actionText: words.t("action-delete")
                        actionIcon: "trash-2"
                        onOpened: frame.go("series", { id: modelData.id }, modelData.title)
                        onAction: function(anchor) { frame.askDeleteFiles(anchor, modelData, false, true) }
                        HoverHandler { onHoveredChanged: frame.hoverCard(diskCard, diskCard.modelData, hovered) }
                        Component.onDestruction: frame.hoverCard(diskCard, null, false)
                    }
                }
            }
        }
        Column {
            id: dlColumn
            visible: !dl.grid
            width: parent.width
            Repeater {
                model: dl.grid ? [] : dl.cards
                ShowRow {
                    id: diskRow
                    required property var modelData
                    glyph: "folder"
                    poster: modelData.poster || ""
                    title: modelData.title
                    chips: modelData.finished_watched ? [{ text: words.t("downloads-tag-watched"), dot: theme.green }] : []
                    facts: page.diskLedger(modelData)
                    folder: modelData.path
                    cubes: modelData.cubes || ""
                    actionText: words.t("action-delete")
                    actionIcon: "trash-2"
                    onOpened: frame.go("series", { id: modelData.id }, modelData.title)
                    onAction: function(anchor) { frame.askDeleteFiles(anchor, modelData, false, true) }
                    HoverHandler { onHoveredChanged: frame.hoverCard(diskRow, diskRow.modelData, hovered) }
                    Component.onDestruction: frame.hoverCard(diskRow, null, false)
                }
            }
        }
    }
}
