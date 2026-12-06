// A series, flat (DESIGN.md, the flat home pass). The head (#1452) fills the window's width
// with the backdrop (#1475), or the poster blurred when there is none, washed into the poster's
// own tone under the words and faded into the page;
// on it the poster, the logo or the title, the facts and the genres as pills, the studio,
// the progress, and one row of actions of one height. The other titles sit in their own
// section under the synopsis. Under it two columns on a wide window:
// at the left two tabs (#1454): the episodes (then the extras and the stray files) as flat
// rows, and the seasons and relations; at the right, beside every tab,
// the synopsis, the characters, the tags and the recommendations. One GetSeries draws it all;
// the seasons and relations come from GetFranchiseGraph and follow the crawl through
// graphChanged. An unmatched series draws the same head off its folder name, with the match
// where the synopsis would be.
import QtQuick
import QtCore
import QtQuick.Window
import com.marcusrosado.Anibeam

Item {
    id: page
    objectName: "series-page"
    property var props: ({})
    property alias scrollY: scroll.contentY
    property var detail: null
    property var graph: null
    readonly property var card: detail ? detail.card : ({})
    property string title: card.title || frame.nav.current.label
    // Guarded, not a bare relabel call: title falls back to nav.current.label itself
    // before the first GetSeries reply lands, so an unguarded write here relabels the
    // trail entry to the very value it already reads, which changes nav.current, which
    // is what this binding depends on for that same fallback branch, which QML sees as
    // the binding writing back into its own dependency mid-evaluation ("Binding loop
    // detected for property title"). Skipping the write when nothing would actually
    // change breaks that cycle; once the real title arrives, card.title short-circuits
    // the fallback branch, the dependency on nav.current drops, and this relabel is the
    // only write left standing.
    onTitleChanged: if (frame.nav.current.label !== title) frame.nav.relabel(title)
    // Escape leaves picking files to delete before it leaves the page
    function escapePressed() { if (page.deleting) { page.deleting = false; page.deleteError = ""; return true } return false }
    property bool spoilers: false
    // The body's tab: 0 the episodes, 1 the seasons and relations
    property int tab: 0
    // The episode stills, shown or hidden for every series at once (#1453), kept across launches
    Settings { id: kept; location: Shell.settingsUrl; category: "series"; property bool stills: true }
    readonly property bool stillsShown: kept.stills
    readonly property bool anyStill: Object.keys(frames).length > 0 || episodeRows.some(function(r) { return !!r.still })
    // The frames taken from the episodes' own files, by file id (#1653). Kept apart from detail:
    // while a long series is being framed its frames come in batches, and a read that brings
    // nothing else new only updates this, so the rows, their stills and a tick still on its way
    // to the tracker all stay as they are
    property var frames: ({})
    // Picking files to delete belongs to the Episodes tab and ends when it is left, or the
    // next Escape would go to a bar nobody can see
    onTabChanged: if (tab !== 0 && deleting) { deleting = false; deleteError = "" }
    property bool synopsisOpen: false
    property bool tagsOpen: false
    property real nowMs: Date.now()
    property real optimisticProgress: -1
    property var optimisticFile: -1
    property bool optimisticWatched: false
    // A film by our own kind or the provider's format; the core decides (card.film)
    readonly property bool isMovie: card.film === true || card.kind === "Movie"
    readonly property bool hasTracker: trackerSites !== ""
    // The connected trackers this series' writes reach, as a person names them
    readonly property string trackerSites: {
        var m = card.match_info, out = []
        if (m && m.anilist_id && frame.trackerOn("anilist")) out.push("AniList")
        if (m && m.mal_id && frame.trackerOn("mal")) out.push("MyAnimeList")
        return out.length === 2 ? words.t("series-trackers-both", { first: out[0], second: out[1] }) : out.join("")
    }
    readonly property bool matched: !!card.match_info
    // The site the record came from, named on the button that opens it
    readonly property string siteName: frame.providerName(card.match_info ? card.match_info.provider : "Anilist") || "AniList"
    readonly property var titles: card.titles || ({})
    // The show's other titles under the display one: romaji, english, then the native script,
    // each once and never the one already shown
    readonly property var otherTitles: [titles.romaji, titles.english, titles.native]
        .filter(function(s, i, all) { return !!s && s !== card.title && all.indexOf(s) === i })
    // The band's tone, read off the poster; kept as a string for old readers of `tone`
    readonly property string tone: String(toneOf.tone)

    // The episode count set by hand (#239); null clears it
    function setEpisodeCount(n) {
        var id = page.props.id
        var run = function() { return Door.call("SetEpisodeCount", { series: id, count: n }) }
        var said = n === null ? words.t("series-count-cleared") : words.t("series-count-set", { count: n })
        var r = run()
        if (r && r.error) frame.fail(r.error, page.retry(run, said))
        else frame.toast(said)
    }
    // A Try again that outlives the page, as the toast can: it keeps the call and what to
    // say after it, and nothing of the page. `said` is a line, or a function of the reply.
    function retry(run, said) {
        var fr = frame
        var again = function() {
            var r = run()
            if (r && r.error) { fr.fail(r.error, again); return }
            var line = typeof said === "function" ? said(r) : said
            if (line) fr.toast(line)
        }
        return again
    }
    // Schedule notes (#418): what the user told the schedule, for the card's season
    readonly property var scheduleNotes: detail && detail.schedule_notes ? detail.schedule_notes : []
    function openSchedule() {
        // The cells run over the card's season: what is out is faint, a few spare cells after
        var season = card.count_season === undefined ? null : card.count_season
        var rows = page.episodeRows.filter(function(r) { return season === null || (r.season || 1) === season })
        var top = 0, out = []
        rows.forEach(function(r) {
            top = Math.max(top, Math.floor(r.number))
            if (!r.upcoming) out.push(Math.floor(r.number))
        })
        var upTo = Math.max(card.total_episodes || 0, top + 8, 16)
        // What the record already says: each episode's air date, from the files, the aired
        // ones with no file, and the ones still to come
        var known = {}
        var noted = function(n) {
            return page.scheduleNotes.some(function(x) { return n >= x.first && n <= x.last })
        }
        var mark = function(n, at, guess) {
            // A date from the user's own notes is not the record's
            if (at === null || at === undefined || noted(Math.floor(n))) return
            known[Math.floor(n)] = { at: at, guess: !!guess }
        }
        ;(page.detail ? page.detail.episodes : []).forEach(function(e) { if (season === null || (e.season || 1) === season) mark(e.number, e.air_date, false) })
        ;(page.detail && page.detail.absent ? page.detail.absent : []).forEach(function(e) { if (season === null || (e.season || 1) === season) mark(e.number, e.air_date, false) })
        ;(page.detail && page.detail.upcoming ? page.detail.upcoming : []).forEach(function(e) { if (season === null || (e.season || 1) === season) mark(e.number, e.at, e.predicted) })
        var endAt = card.episodes_set === undefined || card.episodes_set === null ? 0 : card.episodes_set
        scheduleSheet.openFor(page.props.id, page.title, season, page.scheduleNotes, Math.max(upTo, endAt + 2), out, endAt, known, page.siteName)
    }
    // The notes without a date, in words: "Episodes 8 to 15 TBC in 2027"
    readonly property string heldLine: {
        var held = scheduleNotes.filter(function(n) { return n.at === null || n.at === undefined })
        if (!held.length) return ""
        var n = held[0]
        var one = n.first === n.last
        if (n.year === null || n.year === undefined)
            return words.t(one ? "series-held-one-undated" : "series-held-range-undated", { first: n.first, last: n.last })
        var when = n.month ? Qt.formatDate(new Date(n.year, n.month - 1, 1), words.t("series-held-month-format")) : String(n.year)
        return words.t(one ? "series-held-one-due" : "series-held-range-due", { first: n.first, last: n.last, when: when })
    }
    // Fixes (#283): every way to correct what the page shows, in one menu
    // Three questions (#432): how many episodes and when, what each file is, which show this is
    function fixItems() {
        var items = []
        if (!page.isMovie)
            items.push({ text: words.t("series-fix-schedule"), icon: "calendar-clock", action: page.openSchedule })
        items.push(page.filesHere > 0
            ? { text: words.t("series-fix-files"), icon: "folder", action: function() { page.openFix(page.detail ? page.detail.suggested_fix : null, false) } }
            : { text: words.t("series-fix-rescan-folder"), icon: "refresh-cw", action: page.rescan })
        items.push({ text: page.matched ? words.t("series-fix-match") : words.t("series-find-match"), icon: "link", action: function() { matchPanel.openFor(page.props.id, page.title, card.match_info) } })
        return items
    }
    // Logo or title (#1463): the show's own choice, else the setting in Appearance
    readonly property bool logoChosen: detail && detail.logo_choice !== null && detail.logo_choice !== undefined
        ? detail.logo_choice === true : Door.preferences.series_logos !== false
    readonly property bool hasLogo: !!(detail && detail.logo)
    // A choice that matches the setting is forgotten, so the show follows the setting again
    function toggleLogo() {
        var want = !page.logoChosen
        var id = props.id
        var follows = (Door.preferences.series_logos !== false) === want
        var r = Door.call("SetSeriesLogo", { series: id, logo: follows ? null : want })
        if (r.error) frame.fail(r.error, function() { page.toggleLogo() })
    }
    // The head's More: the notes on your list entry, hide, logo or title, and the fixes
    function moreItems() {
        var items = []
        if (frame.canSetListStatus(card) && card.list_status)
            items.push({ text: page.detail && page.detail.notes ? words.t("series-your-notes") : words.t("series-add-notes"), icon: "pencil",
                         action: function() { notesSheet.openFor(page.props.id, page.title, page.detail ? page.detail.notes : "", page.trackerSites) } })
        items.push({ text: card.hidden ? words.t("series-unhide") : words.t("series-hide"), icon: card.hidden ? "eye" : "eye-off", action: page.toggleHidden })
        if (page.hasLogo)
            items.push({ text: page.logoChosen ? words.t("series-show-title-text") : words.t("series-show-logo"), icon: page.logoChosen ? "type" : "image",
                         action: page.toggleLogo })
        var fixes = page.fixItems()
        fixes[0].gapBefore = true
        return items.concat(fixes)
    }
    function toggleHidden() {
        var hide = !card.hidden
        // The id is kept here: Undo can come after the page is gone
        var id = props.id
        var r = Door.call("SetHidden", { series: id, hidden: hide })
        var said = hide ? words.t("series-hidden-toast", { title: page.title }) : words.t("series-unhidden-toast", { title: page.title })
        if (r.error) { frame.fail(r.error, page.retry(function() { return Door.call("SetHidden", { series: id, hidden: hide }) }, said)); return }
        frame.toast(said, 6, words.t("series-undo"), function() { Door.call("SetHidden", { series: id, hidden: !hide }) })
    }
    function contextItems() {
        return [
            { text: words.t("series-rescan-show"), icon: "refresh-cw", action: page.rescan },
            { text: words.t("series-open-in-show-info"), icon: "database", action: function() { frame.go("metadata", { q: page.title }) } }
        ]
    }
    // Deleting (#158, #168), the phone's way: Delete in the first section's heading, then a bar
    // that counts the picks and says where they go, and any row with a file picks on a click:
    // episodes, extras and the stray files alike. The picked files, by id.
    property bool deleting: false
    property var deletePicked: []
    property string deleteError: ""
    // Every file on the page, and which of them are episodes
    readonly property var episodeFiles: detail ? detail.episodes.map(function(e) { return e.file }) : []
    readonly property var pageFiles: detail ? episodeFiles
        .concat(detail.extras.map(function(x) { return x.file }), detail.unmatched_files.map(function(e) { return e.file })) : []
    readonly property int filesHere: pageFiles.length
    // The section whose heading carries Delete and whose head the bar sits under
    readonly property string deleteAt: filesHere === 0 ? ""
        : episodeRows.length > 0 ? "episodes" : detail && detail.extras.length > 0 ? "extras" : "stray"
    readonly property string pickNoun: deletePicked.every(function(f) { return page.episodeFiles.indexOf(f) >= 0 })
        ? (isMovie ? "film" : "episode") : "file"
    // The words' arguments for n picks: the count and what they are
    function pickArgs(n) { return { count: n, kind: pickNoun } }
    function startDelete() { page.deletePicked = []; page.deleteError = ""; page.deleting = true }
    function togglePick(file) {
        var i = deletePicked.indexOf(file), next = deletePicked.slice()
        if (i >= 0) next.splice(i, 1); else next.push(file)
        deletePicked = next
    }
    // A pick whose file went away (a scan, a delete elsewhere) drops out
    onPageFilesChanged: if (deletePicked.some(function(f) { return page.pageFiles.indexOf(f) < 0 }))
        deletePicked = deletePicked.filter(function(f) { return page.pageFiles.indexOf(f) >= 0 })
    // Off the Qt thread: trashing big files can take a while. The picks stay until it worked.
    property real deleteToken: -1
    // What the toast names once the trash answers: the picks as sent, since a reload while the
    // call runs can drop picks whose files are already gone
    property var deleteSent: ({ count: 0, kind: "file" })
    function deletePickedFiles() {
        if (deleteToken >= 0 || deletePicked.length === 0) return
        page.deleteError = ""
        page.deleteSent = page.pickArgs(deletePicked.length)
        deleteToken = Door.callAsync("DeleteEpisodes", { series: page.props.id, files: deletePicked.slice() })
    }
    Connections {
        target: Door
        function onCallDone(token, reply) {
            if (token !== page.deleteToken) return
            page.deleteToken = -1
            if (reply.error) { page.deleteError = frame.plainText(reply.error); return }
            page.deleting = false
            page.deletePicked = []
            frame.toast(words.t("series-delete-done", page.deleteSent))
        }
    }
    // Get episodes (#169): the Downloads page's show view for this series
    function getEpisodes() { frame.go("downloads", { series: page.props.id }) }
    // The quick fix (#170): every file on the page as the sheet lists them, by name
    function fixRows() {
        if (!detail) return []
        function season(e) { return e.season === undefined ? null : e.season }
        var rows = detail.episodes.concat(detail.unmatched_files).map(function(e) {
            return { file: e.file, name: Fmt.baseName(e.path || ""), reading: { Episode: { number: e.number, season: season(e) } }, fixed: !!e.fixed }
        }).concat(detail.extras.map(function(x) {
            return { file: x.file, name: Fmt.baseName(x.path || ""), reading: { Extra: { kind: x.kind, index: x.index === undefined ? null : x.index } }, fixed: !!x.fixed }
        }))
        // Natural order: OVA 2 before OVA 10
        function chunks(s) { return String(s).toLowerCase().match(/\d+|\D+/g) || [] }
        return rows.sort(function(a, b) {
            var x = chunks(a.name), y = chunks(b.name)
            for (var i = 0; i < Math.min(x.length, y.length); i++) {
                if (x[i] === y[i]) continue
                var nx = /^\d/.test(x[i]), ny = /^\d/.test(y[i])
                if (nx && ny) return Number(x[i]) - Number(y[i]) || x[i].length - y[i].length
                return x[i] < y[i] ? -1 : 1
            }
            return x.length - y.length
        })
    }
    // From the page's Quick fix the sheet comes filled in; from Fix files the suggestion waits
    // behind Fill in, so a fix of another file never carries it along
    function openFix(suggested, fill) { fixSheet.openFor(page.props.id, page.title, page.fixRows(), suggested || null, !!fill) }
    function rescan() {
        var id = page.props.id
        var run = function() { return Door.call("RescanSeries", { series: id }) }
        var r = run()
        r.error ? frame.fail(r.error, page.retry(run, words.t("series-rescan-started"))) : frame.toast(words.t("series-rescan-started"))
    }
    function framesOf(d) {
        var out = {}
        for (var i = 0; i < d.episodes.length; i++) if (d.episodes[i].frame) out[d.episodes[i].file] = d.episodes[i].frame
        return out
    }
    function withoutFrames(d) { return JSON.stringify(d, function(k, v) { return k === "frame" ? undefined : v }) }
    function load() {
        // The page's own read: it also frames the episodes with no still (#1653)
        var r = Door.call("GetSeriesPage", { series: props.id })
        if (r.error) { frame.fail(r.error, page.load); return }
        var next = r.reply.detail
        var fresh = framesOf(next)
        if (JSON.stringify(fresh) !== JSON.stringify(frames)) frames = fresh
        if (detail && withoutFrames(detail) === withoutFrames(next)) return
        detail = next
        optimisticProgress = -1
        optimisticFile = -1
        loadGraph()
    }
    function loadGraph() {
        if (!detail || !detail.has_graph) { graph = null; return }
        var g = Door.call("GetFranchiseGraph", { series: props.id })
        graph = g.error ? null : g.reply.layout
    }
    Component.onCompleted: { load(); Door.call("RefreshAiring", { series: props.id }) }
    Timer { interval: 1000; running: !!card.next_airing && card.next_airing.at * 1000 > page.nowMs; repeat: true; onTriggered: page.nowMs = Date.now() }
    Timer { id: reloadDebounce; interval: 200; onTriggered: page.load() }
    Timer { id: graphDebounce; interval: 400; onTriggered: page.loadGraph() }
    Connections {
        target: Door
        function onSeriesChanged(cards) { for (var i = 0; i < cards.length; i++) if (cards[i].id === page.props.id) { reloadDebounce.restart(); return } }
        function onAiringRefreshed(series, updated) { if (series === page.props.id && updated) reloadDebounce.restart() }
        // A write a tracker refused says so; the cubes go back to what the tracker holds
        function onProgressSet(series, progress, outcomes) {
            if (series !== page.props.id) return
            reloadDebounce.restart()
            page.sayOutcomes(outcomes)
        }
        function onScored(series, score, outcomes) {
            if (series !== page.props.id) return
            reloadDebounce.restart()
            if (outcomes.every(function(o) { return o.ok })) frame.toast(score < 0 ? words.t("series-rated-cleared") : words.t("series-rated", { score: words.score(score) }))
            else frame.toast(words.t("series-score-not-saved"), 8, words.t("action-try-again"), page.retry(function() { return Door.call("SetScore", { series, score: score < 0 ? null : score }) }, ""))
        }
        function onMarked(series, episode, outcomes) {
            if (series !== page.props.id) return
            reloadDebounce.restart()
            page.sayOutcomes(outcomes)
        }
        function onMatchApplied(series) { if (series === page.props.id) reloadDebounce.restart() }
        // The crawl fills the franchise in behind the first read; its root is an AniList id
        function onGraphChanged(root) { if (page.graph === null || page.graph.root === root) graphDebounce.restart() }
        function onCrawlFinished(fetched, deferred) {
            if (page.detail && page.detail.has_graph) graphDebounce.restart()
            // A series whose franchise was still unread may have one now
            else if (page.detail && !page.detail.relations_known && page.anilistUrl !== "") reloadDebounce.restart()
        }
        // The core resolves card.title (and every other localised field) at query time,
        // so a title-language flip from the rail's JP/EN switch needs a fresh GetSeries;
        // Door reports every preference write here regardless of what changed, exactly
        // like LibraryPage.qml's own onPreferencesChanged, so there is nothing to diff.
        function onPreferencesChanged() { reloadDebounce.restart() }
    }
    // Never a file a torrent is still writing; the core refuses it too, behind every Play
    function openFile(file) {
        for (var i = 0; i < episodes.length; i++) if (episodes[i].file === file && isDownloading(episodes[i])) {
            var id = page.props.id, fr = frame
            fr.toast(words.t("series-still-downloading-plays", { episode: words.episodeName("", episodes[i].number) }), 6,
                     words.t("series-open-downloads"), function() { fr.go("downloads", { series: id }) })
            return
        }
        frame.go("player", { file: file }, page.title)
    }
    function isDownloading(ep) { return ep.downloading !== undefined && ep.downloading !== null }
    function status(s) { return words.releaseStatus(s) || s }
    // The radio stays the airing mark's own; every other status gets a glyph of its own
    function statusIcon(s) {
        return ({ FINISHED: "circle-check", NOT_YET_RELEASED: "calendar-clock", CANCELLED: "ban", HIATUS: "pause" })[
            String(s || "").replace(/([a-z])([A-Z])/g, "$1_$2").toUpperCase()] || "info"
    }
    // The facts behind the Details pill, as menu rows: what the show is, not what to do now
    function factRows() {
        var rows = []
        if (card.status && !page.isAiring) rows.push({ text: page.status(card.status), icon: page.statusIcon(card.status) })
        if (page.seasonText !== "") rows.push({ text: page.seasonText, icon: "calendar" })
        if (page.detail) rows.push({ text: page.formatLabel(card.format), icon: page.isMovie ? "film" : "tv" })
        if (!page.isMovie && card.total_episodes)
            rows.push({ text: words.t(card.total_is_estimate ? "series-facts-episodes-estimate" : "count-episodes", { count: card.total_episodes }), icon: "list-video" })
        if (page.detail && page.detail.episode_minutes)
            rows.push({ text: card.film ? words.runtime(page.detail.episode_minutes) : words.t("series-facts-each", { runtime: words.runtime(page.detail.episode_minutes) }), icon: "clock" })
        if (page.detail && !page.isMovie) rows.push({ text: words.t("series-facts-on-disk", { count: page.detail.progress.on_disk }), icon: "folder" })
        if (page.detail && page.detail.rewatch_count > 0) rows.push({ text: words.t("series-page-rewatched", { count: page.detail.rewatch_count }), icon: "rotate-ccw" })
        return rows
    }
    function listStatus(s) {
        var id = ({ Watching: "status-watching", Planning: "status-planning", Completed: "status-completed", Paused: "status-on-hold", Dropped: "status-dropped", Repeating: "status-rewatching" })[s]
        return id ? words.t(id) : s
    }
    function formatLabel(f) {
        if (isMovie) return words.t("anilist-format-film")
        if (!f) return words.t("series-format-series")
        return words.formatLabel(f) || f.replace(/_/g, " ")
    }
    // An episode's name: Fmt.episodeName, the one rule the player and the feed share (its
    // own title, else "Episode 13"; the file name is never a title). A lone film is the film.
    function episodeName(ep) {
        if (!ep.title && isMovie && detail && detail.episodes.length === 1) return page.title
        return words.episodeName(ep.title || "", ep.number)
    }

    // Track to here / untrack to here, optimistic; the core confirms through progressSet.
    // The progress sent to the core is always the floor of ep.number (progress counts
    // whole episodes), but a half-numbered episode (a split cour, a Part 2) then sits on
    // the wrong side of that integral cutoff for its own row: marking 12.5 floors to a
    // target of 12, and 12.5 <= 12 is false, so the row just clicked would not flip.
    // optimisticFile pins the clicked row to the intended state regardless of the number
    // comparison; every other row still reads the integral target normally.
    // "AniList did not take it: ..." for each tracker that refused a write, "" when all did
    function failedOutcomes(outcomes) {
        var names = { Anilist: "AniList", Mal: "MyAnimeList" }
        var list = []
        for (var i = 0; i < outcomes.length; i++) {
            var o = outcomes[i]
            if (o.ok) continue
            // A refusal says why, in the shared refusal words; a list that did not answer keeps
            // its own message under Details
            var tracker = names[o.tracker] || o.tracker
            list.push(o.reason ? words.t("series-tracker-refused-why", { tracker: tracker, why: page.refusalWord(o.reason) }) : words.t("series-tracker-refused", { tracker: tracker }))
        }
        return list.join("; ")
    }
    // The toast for a write a list turned down: a list that did not answer (not a refusal)
    // offers Open settings on Accounts, and its own message sits under Details
    function sayOutcomes(outcomes) {
        var bad = page.failedOutcomes(outcomes)
        if (bad === "") return
        var raw = outcomes.filter(function(o) { return !o.ok && !o.reason && o.message }).map(function(o) { return o.message }).join("\n")
        var fr = frame
        if (outcomes.every(function(o) { return o.ok || !!o.reason })) fr.toast(bad, 8)
        else fr.toast(words.t("series-tracker-check-accounts", { list: bad }), 8, words.t("action-open-settings"), function() { fr.go("settings", { tab: "accounts" }) }, raw)
    }
    // Each ID spelled out in a words.t call, so the strings check sees every one
    function refusalWord(r) {
        switch (r) {
        case "Hidden": return words.t("refusal-hidden")
        case "NoMatch": return words.t("refusal-no-match")
        case "NotNewer": return words.t("refusal-not-newer")
        case "Extra": return words.t("refusal-extra")
        case "Unmatched": return words.t("refusal-unmatched")
        case "OnDisk": return words.t("refusal-on-disk")
        default: return String(r)
        }
    }
    // A score kept on this device has no job to report back, so it says so here (#213)
    function saveScore(v) {
        var id = page.props.id
        var run = function() { return Door.call("SetScore", { series: id, score: v < 0 ? null : v }) }
        var done = v < 0 ? words.t("series-score-cleared") : words.t("series-score-saved")
        var said = function(r) { return !r.reply || r.reply.job === undefined ? done : "" }
        var r = run()
        if (r.error) frame.fail(r.error, page.retry(run, said))
        else { var line = said(r); if (line) frame.toast(line) }
    }
    function marker(ep) {
        var watched = !!ep.watched
        var target = watched ? Math.max(0, Math.floor(ep.number) - 1) : Math.floor(ep.number)
        var before = card.watched !== null && card.watched !== undefined ? card.watched : -1
        optimisticProgress = target
        // An absent episode has no file; its integral number reads the target on its own
        optimisticFile = ep.file !== undefined ? ep.file : -1
        optimisticWatched = !watched
        // The season goes along for a show with no tracker, whose marks are kept per season
        var id = props.id, season = ep.season || 1
        var r = Door.call("SetProgress", { series: id, progress: Math.max(0, target), season: season > 0 ? season : null })
        if (r.error) { optimisticProgress = -1; optimisticFile = -1; frame.fail(r.error, page.retry(function() { return Door.call("SetProgress", { series: id, progress: Math.max(0, target), season: season > 0 ? season : null }) }, "")); return }
        // A mark that moves more than one episode says so, with the way back
        if (before >= 0 && Math.abs(target - before) > 1)
            frame.toast(target > before ? words.t("series-watched-up-to", { episode: words.episodeName("", target) }) : words.t("series-unwatched-from", { episode: words.episodeName("", target + 1) }), 8, words.t("series-undo"),
                        function() { Door.call("SetProgress", { series: id, progress: Math.max(0, before), season: season > 0 ? season : null }); optimisticProgress = -1; optimisticFile = -1 })
    }
    function watchedWithOptimism(ep) {
        if (optimisticProgress < 0) return !!ep.watched
        if (ep.file !== undefined && ep.file === optimisticFile) return optimisticWatched
        return ep.number <= optimisticProgress
    }

    // ---- What Continue plays: the next episode, else (a film, or caught up) the first
    readonly property var episodes: detail ? detail.episodes : []
    // The rows: the episodes on disk, the aired ones that have no file between them and the
    // ones still to come after, in season then number order
    readonly property var episodeRows: {
        if (!detail) return []
        var absent = (detail.absent || []).map(function(a) {
            return { number: a.number, season: a.season, code: a.code, title: a.title, air_date: a.air_date, cube: a.cube, absent: true, watched: false, next_up: false,
                     still: a.still || null, synopsis: a.synopsis || "" }
        })
        var ahead = (detail.upcoming || []).map(function(u) {
            return { number: u.number, season: u.season, code: u.code, title: u.title, air_date: u.at, predicted: u.predicted, cube: "f", upcoming: true, watched: false, next_up: false,
                     still: u.still || null, synopsis: u.synopsis || "" }
        })
        return grouped(episodes).concat(absent, ahead).sort(function(a, b) {
            return ((a.season || 1) - (b.season || 1)) || (a.number - b.number)
        })
    }
    // Two files of one episode (two releases of it) are one row: the row plays the one the
    // core put next up, else the one with a resume point, else the first. Which files are one
    // episode is the core's call, each carrying the same `versions`, so the row can offer the
    // others (#324, #336). While picking files to delete, every file stands on its own row so
    // each can be picked.
    function versionKey(e) {
        var v = e.versions || []
        return v.length > 1 ? "v" + v[0].file : "f" + e.file
    }
    // How many files are second copies of an episode
    readonly property int extraVersions: {
        var keys = {}, n = 0
        for (var i = 0; i < episodes.length; i++) {
            var k = versionKey(episodes[i])
            if (keys[k]) n++
            keys[k] = true
        }
        return n
    }
    function grouped(list) {
        if (page.deleting) return list
        var by = {}, order = []
        for (var i = 0; i < list.length; i++) {
            var k = versionKey(list[i])
            if (!by[k]) { by[k] = []; order.push(k) }
            by[k].push(list[i])
        }
        return order.map(function(k) {
            var all = by[k]
            if (all.length === 1) return all[0]
            // A copy a torrent is still writing never leads while a whole one is there
            var whole = all.filter(function(e) { return !page.isDownloading(e) })
            var lead = all.find(function(e) { return e.next_up }) || whole.find(function(e) { return !!e.resume }) || whole[0] || all[0]
            var row = Object.assign({}, lead)
            row.watched = all.some(function(e) { return e.watched })
            return row
        })
    }
    readonly property var nextEpisode: {
        if (!detail || !detail.next_up) return null
        for (var i = 0; i < episodes.length; i++) if (episodes[i].file === detail.next_up) return isDownloading(episodes[i]) ? null : episodes[i]
        return null
    }
    // The episodes a torrent is still writing: not playable, and never what Continue lands on
    readonly property var downloadingNow: card && card.downloading ? card.downloading : []
    readonly property var firstWhole: {
        for (var i = 0; i < episodes.length; i++) if (!isDownloading(episodes[i])) return episodes[i]
        return null
    }
    readonly property var playEpisode: nextEpisode ? nextEpisode : firstWhole
    // Caught up on what is whole while the next one downloads: Continue says so instead of
    // offering a rewatch
    readonly property bool waitingOnDownload: !nextEpisode && downloadingNow.length > 0 && anyWatched && !isMovie
    readonly property bool tracked: !!detail && detail.progress.watched !== null && detail.progress.watched !== undefined
    readonly property int watchedCount: tracked ? detail.progress.watched : 0
    // Watched by the tracker or here: an untracked series still has its own completed episodes.
    // Read through the rows' optimism so the button flips with them on a marker click.
    readonly property bool anyWatched: watchedCount > 0 || episodes.some(watchedWithOptimism)
    // Every whole episode on disk watched. No next episode alone is not enough: the core walks
    // on from the latest completion, so watching only the finale leaves nothing after it.
    readonly property bool caughtUp: !!detail && !nextEpisode && firstWhole !== null
        && episodes.every(function(e) { return isDownloading(e) || watchedWithOptimism(e) })
    // Finished, with the next season in the library as a series of its own (#1697): Continue
    // goes on there. A next season with nothing next up has been watched too.
    readonly property var nextSeason: {
        if (!caughtUp || waitingOnDownload || !detail.next_season) return null
        var r = Door.call("GetSeries", { series: detail.next_season })
        return !r.error && r.reply.detail.next_up ? { file: r.reply.detail.next_up, title: r.reply.detail.card.title } : null
    }
    readonly property string playVerb: nextEpisode && anyWatched ? "resume" : caughtUp ? "again" : "play"
    // "Continue episode 8", "Play episode 1", "Watch again from episode 1", "Play" for a lone film
    readonly property string playText: {
        if (waitingOnDownload) {
            var downloading = words.episodeNumber(downloadingNow[0].number)
            return downloading === null ? words.t("series-play-downloading-unnumbered")
                                        : words.t("series-play-downloading", { number: downloading })
        }
        if (nextSeason) return words.t("series-play-next-season")
        var number = playEpisode ? words.episodeNumber(playEpisode.number) : null
        if (number === null || (isMovie && episodes.length === 1))
            return words.t(({ resume: "series-play-continue", again: "series-play-again", play: "action-play" })[playVerb])
        return words.t(({ resume: "series-play-continue-episode", again: "series-play-again-from", play: "series-play-episode" })[playVerb], { number: number })
    }
    readonly property string progressText: {
        if (!detail) return ""
        if (!tracked) return isMovie ? words.t("series-page-not-tracked") : words.t("series-not-tracked-on-disk", { count: detail.progress.on_disk })
        var p = detail.progress
        if (!p.total) return words.t("series-watched", { count: watchedCount })
        return words.t(p.estimate ? "series-watched-of-estimate" : "series-watched-of", { watched: watchedCount, total: p.total })
    }
    readonly property real progressFraction: tracked && detail.progress.total ? Math.min(1, watchedCount / detail.progress.total) : 0
    readonly property bool airsAhead: Door.preferences.track_show_airing_time !== false && !!card.next_airing && card.next_airing.at * 1000 > nowMs
    // The core's pick (#1475): the wider of the show's background and its banner
    readonly property bool hasBackdrop: !!(detail && detail.backdrop)
    // Without one the poster, blurred, fills the head the same way
    readonly property bool hasHeadArt: hasBackdrop || !!card.poster
    // Fall 2026: AniList's season word and the year, or the year alone
    readonly property string seasonText: {
        if (!detail || !detail.year) return ""
        var w = { WINTER: "Winter", SPRING: "Spring", SUMMER: "Summer", FALL: "Fall" }[detail.season || ""]   // i18n: none
        return w ? words.t("airing-season", { season: w, year: detail.year }) : String(detail.year)
    }
    // The show's page on each tracker it is linked to
    readonly property string anilistUrl: card.match_info && card.match_info.anilist_id ? "https://anilist.co/anime/" + card.match_info.anilist_id : ""   // i18n: none
    readonly property string malUrl: card.match_info && card.match_info.mal_id ? "https://myanimelist.net/anime/" + card.match_info.mal_id : ""   // i18n: none
    readonly property bool hasScore: card.my_score !== null && card.my_score !== undefined
    // The rest of the facts folded out beside the Details pill
    property bool factsOpen: false
    readonly property var factList: factRows()
    // True for a moment after Details is clicked, so only the fold animates
    property bool factsFolding: false
    readonly property bool isAiring: String(card.status || "").replace(/([a-z])([A-Z])/g, "$1_$2").toUpperCase() === "RELEASING"
    // A film with one file on disk reads as the film itself (no numbers, no episode list).
    // One a torrent is still writing keeps its episode row, which shows the download.
    readonly property var filmRow: {
        if (!isMovie || deleting) return null
        var rows = episodeRows.filter(function(r) { return !r.upcoming && !r.absent })
        return rows.length === 1 && episodeRows.length === 1 && !isDownloading(rows[0]) ? rows[0] : null
    }
    // The film's releases on disk when there is more than one, as EpisodeRow offers them
    readonly property var filmVersions: filmRow && filmRow.versions && filmRow.versions.length > 1 ? filmRow.versions : []
    // The scores' mark follows where the score came from, not which links the record has
    readonly property bool scoreFromAnilist: !!card.match_info && card.match_info.provider === "Anilist"
    readonly property bool hasAverage: card.community_score !== null && card.community_score !== undefined
    readonly property bool hasImdb: card.imdb_score !== null && card.imdb_score !== undefined
    readonly property bool hasMal: card.mal_score !== null && card.mal_score !== undefined
    function listIcon(s) { return { Watching: "play", Repeating: "rotate-ccw", Completed: "circle-check", Paused: "pause", Dropped: "ban", Planning: "bookmark" }[s] || "bookmark" }

    readonly property string episodesFact: {
        if (!detail) return ""
        if (nextEpisode) return words.t("series-next", { episode: words.episodeName("", nextEpisode.number) })
        if (downloadingNow.length > 0) return isMovie ? words.t("series-downloading-film") : words.t("series-episodes-downloading", { count: downloadingNow.length })
        if (caughtUp) return words.t("series-all-watched")
        return ""
    }
    // The core hands the synopsis over as plain text in paragraphs, whatever the provider.
    readonly property string synopsisText: detail ? detail.synopsis : ""
    readonly property var tagList: detail ? detail.tags.filter(function(t) { return page.spoilers || (!t.spoiler && !t.adult) }).sort(function(a, b) { return b.rank - a.rank }) : []
    readonly property bool anySpoiler: detail ? detail.tags.some(function(t) { return t.spoiler || t.adult }) : false
    // The franchise (#1454, #784): the main line's seasons in watch order, then every other
    // entry, grouped by the season it hangs off and in release order within it
    readonly property var seasonNodes: graph ? graph.nodes.filter(function(n) { return !!n.main_line })
        .sort(function(a, b) { return a.chain_position - b.chain_position }) : []
    // A season's place on the line, by its AniList id
    readonly property var seasonAt: {
        var at = {}
        seasonNodes.forEach(function(n, i) { at[n.anilist_id] = i })
        return at
    }
    readonly property var relationNodes: graph ? graph.nodes.filter(function(n) { return !n.current && !n.main_line }).sort(function(a, b) {
        var sa = page.seasonAt[a.anchor], sb = page.seasonAt[b.anchor]
        sa = sa === undefined ? 1e9 : sa; sb = sb === undefined ? 1e9 : sb
        return sa - sb || (a.year || 1e9) - (b.year || 1e9) || a.y - b.y || a.x - b.x
    }) : []
    // Owned opens its page; the rest open AniList
    function openNode(n) {
        if (n.current) return
        if (n.owned !== null && n.owned !== undefined) frame.go("series", { id: n.owned }, n.title)
        else frame.openLink(n.site_url || "https://anilist.co/anime/" + n.anilist_id)
    }
    // A node's place in the library, in words: in it, not out yet, or on AniList
    function nodeState(n) {
        return n.owned !== null && n.owned !== undefined ? words.t("series-relation-owned")
             : !n.released ? words.t("series-relation-unreleased") : words.t("series-relation-on-anilist")
    }
    // The format and the year, the plain series format left out
    function nodeFacts(n) {
        return [n.format ? page.nodeFormat(n.format) : "", n.year ? String(n.year) : ""].filter(function(s) { return s !== "" }).join(", ")
    }
    function nodeFormat(f) { return words.formatLabel(f) || f.replace(/_/g, " ") }

    // ---- The band's colour: the poster's tone over a dark base, so white ink holds in
    // both modes; the ink accent is the tone lifted toward white (HomePage's hero). Both
    // are contrast-checked (Tokens.bandBase, bandAccent), so a bright teal poster still
    // reads.
    PosterTone { id: toneOf; source: card.poster ? Fmt.fileUrl(card.poster) : "" }
    readonly property color bandTone: toneOf.tone
    // No poster, no tone: the base stays close to the dark ground
    readonly property color bandBase: theme.bandBase(bandTone, card.poster ? 0.5 : 0.25)
    readonly property color inkAccent: theme.bandAccent(bandTone, bandBase)
    readonly property color ink: "#f4f6f8"
    readonly property color inkDim: Qt.rgba(1, 1, 1, 0.68)
    // The downloading purple, lifted toward white like the accent so it holds on the band
    readonly property color downloadInk: theme.tone(theme.cubeState("t").fill, Qt.rgba(1, 1, 1, 1), 0.3)

    // The film's own block: a 16:9 frame that plays it, the resume point along its
    // foot and its length on the corner, then its description and watched, versions,
    // folder, about and delete
    component FilmPanel: Item {
        id: filmPanel
        objectName: "series-film"
        readonly property var ep: page.filmRow || ({})
        readonly property bool watched: page.filmRow ? page.watchedWithOptimism(page.filmRow) : false
        readonly property var resume: ep.resume || null
        readonly property real fraction: resume && resume.duration > 0 ? Math.min(1, resume.position / resume.duration) : 0
        readonly property bool started: fraction > 0 && fraction < 0.97 && !watched
        readonly property string art: ep.still || (ep.file !== undefined ? page.frames[ep.file] : "") || ep.frame || (page.detail && page.detail.backdrop ? page.detail.backdrop : "")
        readonly property bool wide: width >= theme.space(150)
        readonly property real frameW: wide ? Math.round(Math.min(width * 0.5, theme.space(110))) : width
        height: wide ? Math.max(filmFrame.height, filmWords.implicitHeight) : filmFrame.height + theme.space(5) + filmWords.implicitHeight

        Corner {
            id: filmFrame
            width: filmPanel.frameW
            height: Math.round(width * 9 / 16)
            radius: theme.radiusTile
            smoothing: theme.cornerSmoothing
            color: theme.tileSunken
            fillItem: filmArt.status === Image.Ready ? filmArt : null
            Image {
                id: filmArt
                visible: false
                width: parent.width; height: parent.height
                source: filmPanel.art ? Fmt.fileUrl(filmPanel.art) : ""
                sourceSize: Qt.size(Math.ceil(width * theme.devicePixelRatio), Math.ceil(height * theme.devicePixelRatio))
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                cache: true
            }
            // Corner draws a plain circular corner of `reach`, so the dim takes the same one
            Rectangle {
                anchors.fill: parent
                radius: parent.reach
                color: Qt.rgba(0, 0, 0, filmMouse.containsMouse ? 0.35 : 0.2)
                Behavior on color { enabled: !theme.reducedMotion; ColorAnimation { duration: 120 } }
            }
            Rectangle {
                anchors.centerIn: parent
                width: theme.space(16); height: width; radius: width / 2
                color: Qt.rgba(1, 1, 1, filmMouse.containsMouse ? 0.95 : 0.85)
                scale: filmMouse.pressed ? 0.94 : filmMouse.containsMouse ? 1.06 : 1
                Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: 120 } }
                Icon { anchors.centerIn: parent; anchors.horizontalCenterOffset: theme.space(0.5); glyph: "play"; size: theme.space(7); color: "black" }
            }
            // How long it runs, on the frame's corner like a video's length: the file's own
            // length once played, else the provider's, as EpisodeRow reads it
            Rectangle {
                readonly property int mins: filmPanel.resume && filmPanel.resume.duration > 0 ? Math.round(filmPanel.resume.duration / 60)
                                            : (page.detail && page.detail.episode_minutes ? page.detail.episode_minutes : 0)
                visible: mins > 0
                anchors.right: parent.right; anchors.bottom: parent.bottom
                anchors.margins: theme.space(3)
                width: filmLength.implicitWidth + theme.space(4)
                height: filmLength.implicitHeight + theme.space(1.5)
                radius: theme.radiusSm
                color: Qt.rgba(0, 0, 0, 0.7)
                Label { id: filmLength; anchors.centerIn: parent; text: words.runtime(parent.mins); role: "ledger"; color: "white" }
            }
            // The resume point along the foot, inset past the rounded corners so it stays
            // inside the frame
            Rectangle {
                visible: filmPanel.started
                anchors.bottom: parent.bottom
                x: parent.reach
                width: parent.width - parent.reach * 2; height: theme.space(1)
                radius: height / 2
                color: Qt.rgba(1, 1, 1, 0.25)
                Rectangle { width: Math.max(parent.height, parent.width * filmPanel.fraction); height: parent.height; radius: height / 2; color: theme.accent }
            }
            MouseArea {
                id: filmMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: if (page.filmRow) page.openFile(page.filmRow.file)
                Accessible.role: Accessible.Button
                Accessible.name: page.title
                Accessible.onPressAction: if (page.filmRow) page.openFile(page.filmRow.file)
            }
        }

        Column {
            id: filmWords
            x: filmPanel.wide ? filmFrame.width + theme.space(6) : 0
            y: filmPanel.wide ? 0 : filmFrame.height + theme.space(5)
            width: filmPanel.width - x
            spacing: theme.space(3)
            Label {
                width: parent.width
                text: filmPanel.started ? words.t("episode-row-resume", { time: Fmt.clock(filmPanel.resume.position) })
                      : filmPanel.watched ? words.t("series-film-watched") : words.t("series-film-not-started")
                role: "display"; font.pointSize: theme.typeHeading
                font.variableAxes: ({ "wdth": 70, "wght": 420 })
                wrapMode: Text.Wrap
            }
            // The film's own description, when the provider gave it one apart from the show's
            Label {
                readonly property string about: String(filmPanel.ep.synopsis || "").trim()
                visible: about !== "" && about !== String(page.synopsisText || "").trim()
                width: parent.width
                text: about
                textFormat: Text.PlainText
                role: "ui"; color: theme.textDim
                wrapMode: Text.Wrap
                maximumLineCount: 6
                elide: Text.ElideRight
            }
            Flow {
                width: parent.width
                spacing: theme.space(2)
                Button {
                    objectName: "series-film-watched"
                    small: true
                    icon: filmPanel.watched ? "check-check" : "check"
                    text: filmPanel.watched ? words.t("series-film-mark-unwatched") : words.t("series-film-mark-watched")
                    // The click follows what the button says, and the film's own number and
                    // season, the way its episode row marked it; a lone film without a number
                    // is the first
                    onClicked: if (page.filmRow) page.marker(Object.assign({}, page.filmRow, {
                        watched: filmPanel.watched,
                        number: page.filmRow.number !== null && page.filmRow.number !== undefined ? page.filmRow.number : 1
                    }))
                }
                // More than one release of the film on disk: a menu that plays any of them
                Button {
                    id: filmVersionsButton
                    objectName: "series-film-versions"
                    visible: page.filmVersions.length > 1
                    small: true
                    icon: "layers"
                    text: words.t("episode-row-versions", { count: page.filmVersions.length })
                    onClicked: {
                        var p = filmVersionsButton.mapToItem(frame, 0, filmVersionsButton.height + theme.space(1))
                        frame.openMenu(p.x, p.y, page.filmVersions.map(function(v) {
                            return { text: v.label, icon: v.file === filmPanel.ep.file ? "play" : "", action: function() { page.openFile(v.file) } }
                        }))
                    }
                    Tooltip { text: words.t("episode-row-versions-tip", { count: page.filmVersions.length }) }
                }
                Button {
                    visible: !!filmPanel.ep.path
                    small: true
                    icon: "folder-open"
                    msg: "frame-open-folder"
                    onClicked: frame.openLink(Fmt.fileUrl(String(filmPanel.ep.path).replace(/[\\/][^\\/]*$/, "")))
                }
                Button {
                    visible: !!filmPanel.ep.path
                    small: true
                    icon: "info"
                    msg: "frame-about-film"
                    onClicked: {
                        var items = frame.aboutEpisodeItems({ episode: filmPanel.ep, title: page.title })
                        if (items.length) items[0].action()
                    }
                }
                // Delete opens the episodes section's picker: picking hides this panel and
                // brings the film's row back to pick from
                DeleteButton { where: "episodes" }
            }
        }
    }
    // ---- A section heading: the name in the display cut, its count and one fact beside
    // it, and an action at the right
    component Heading: Item {
        property string text: ""
        property string fact: ""
        property int count: -1
        property alias action: actionSlot.data
        width: parent ? parent.width : 0
        height: theme.space(10)
        Row {
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            anchors.bottomMargin: theme.space(1)
            spacing: theme.space(3)
            Label { id: headingText; text: parent.parent.text; role: "display"; font.pointSize: theme.typeHeading; font.variableAxes: ({ "wdth": 70, "wght": 420 }) }
            Label { visible: parent.parent.count >= 0; anchors.baseline: headingText.baseline; text: String(parent.parent.count); role: "ledger"; color: theme.textFaint }
            Label { anchors.baseline: headingText.baseline; text: parent.parent.fact; role: "ui"; color: theme.textDim }
        }
        Item { id: actionSlot; anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(1); width: childrenRect.width; height: childrenRect.height }
    }
    // A fact on the head: a glass pill over the art, one height for all of them; `quiet`
    // drops the fill for the genres
    component Pill: Corner {
        id: pill
        property string icon: ""
        property string text: ""
        property bool quiet: false
        property color ink: page.ink
        // A brand mark in front of the words: an SVG logo, or IMDb's yellow badge
        property url logo: ""
        property bool imdbBadge: false
        // A pill that opens something: a pointer and a hover on it
        property bool clickable: false
        signal clicked()
        implicitWidth: pillContent.implicitWidth + theme.space(3) * 2
        implicitHeight: theme.space(7)
        radius: height / 2
        smoothing: theme.cornerSmoothing
        color: quiet ? "transparent" : Qt.rgba(0, 0, 0, 0.32)
        // A clickable pill takes the keyboard like a button: Tab reaches it, Return or
        // Space presses it, and the focus ring shows where it is
        borderColor: activeFocus ? theme.focusRing : Qt.rgba(1, 1, 1, quiet ? 0.22 : 0.14)
        borderWidth: activeFocus ? 2 : 1
        activeFocusOnTab: clickable
        Keys.onReturnPressed: if (clickable) pill.clicked()
        Keys.onEnterPressed: if (clickable) pill.clicked()
        Keys.onSpacePressed: if (clickable) pill.clicked()
        Accessible.role: Accessible.StaticText
        Accessible.name: text
        Row {
            id: pillContent
            anchors.centerIn: parent
            spacing: theme.space(1.5)
            Icon { visible: pill.icon !== ""; anchors.verticalCenter: parent.verticalCenter; glyph: pill.icon; color: pill.ink; size: theme.space(3.5) }
            Image {
                visible: pill.logo != ""
                anchors.verticalCenter: parent.verticalCenter
                source: pill.logo
                width: theme.space(4); height: theme.space(4)
                sourceSize: Qt.size(64, 64)
                fillMode: Image.PreserveAspectFit
                smooth: true
            }
            Rectangle {
                visible: pill.imdbBadge
                anchors.verticalCenter: parent.verticalCenter
                height: theme.space(4)
                width: imdbWord.implicitWidth + theme.space(1.5) * 2
                radius: theme.space(0.75)
                color: "#F5C518"
                Text {
                    id: imdbWord
                    anchors.centerIn: parent
                    text: "IMDb"   // i18n: none, the brand's own mark
                    color: "#000000"
                    font.pixelSize: Math.round(parent.height * 0.66)
                    font.weight: Font.Black
                    font.letterSpacing: -0.3
                }
            }
            Label { visible: pill.text !== ""; anchors.verticalCenter: parent.verticalCenter; text: pill.text; role: "ui"; font.pointSize: theme.typeSmall; color: pill.ink }
        }
        MouseArea {
            id: pillMouse
            visible: pill.clickable
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            Accessible.role: Accessible.Button
            Accessible.name: pill.Accessible.name
            Accessible.onPressAction: pill.clicked()
            onClicked: pill.clicked()
        }
        states: State {
            when: pill.clickable && pillMouse.containsMouse
            PropertyChanges { pill.color: Qt.rgba(1, 1, 1, 0.12) }
        }
    }
    component Caption: Label {
        role: "ui"
        font.pointSize: theme.typeSmall
        color: theme.textDim
    }
    // Delete, at the right of the first section with a file, while nothing is being picked
    component DeleteButton: Button {
        property string where: ""
        objectName: "delete-files-" + where
        visible: page.deleteAt === where && !page.deleting
        small: true; flat: true
        icon: "trash-2"
        msg: "action-delete"
        onClicked: page.startDelete()
    }
    // The phone's delete bar: how many are picked, what deleting does, and the two ways out
    component DeleteBar: Corner {
        id: bar
        property string where: ""
        objectName: "delete-bar-" + where
        visible: page.deleting && page.deleteAt === where
        width: parent ? parent.width : 0
        height: visible ? barCol.implicitHeight + theme.space(4) * 2 : 0
        radius: theme.radiusTile
        smoothing: theme.cornerSmoothing
        color: theme.tile
        borderColor: theme.line
        borderWidth: 1
        Column {
            id: barCol
            x: theme.space(5)
            y: theme.space(4)
            width: parent.width - theme.space(10)
            spacing: theme.space(2)
            Label {
                width: parent.width
                text: page.deletePicked.length === 0 ? words.t("series-delete-click") : words.t("series-delete-picked", page.pickArgs(page.deletePicked.length))
                role: "title"; font.pointSize: theme.typeNormal
            }
            Label {
                width: parent.width
                msg: "series-delete-where"
                role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim; wrapMode: Text.Wrap
            }
            Label {
                width: parent.width
                visible: page.deleteError !== ""
                text: page.deleteError
                role: "ui"; font.pointSize: theme.typeSmall; color: theme.red; wrapMode: Text.Wrap
            }
            Item { width: 1; height: theme.space(1) }
            Row {
                spacing: theme.space(2)
                Button {
                    objectName: "delete-confirm"
                    danger: true; small: true
                    icon: "trash-2"
                    busy: page.deleteToken >= 0
                    enabled: page.deletePicked.length > 0 && page.deleteToken < 0
                    text: page.deletePicked.length === 0 ? words.t("series-delete-move") : words.t("series-delete-move-picked", page.pickArgs(page.deletePicked.length))
                    onClicked: page.deletePickedFiles()
                }
                // Every file on the page but the ones a torrent is still writing; again to drop them all
                Button {
                    objectName: "delete-all"
                    small: true; flat: true
                    readonly property var all: page.pageFiles.filter(function(f) {
                        return !page.episodes.some(function(e) { return e.file === f && page.isDownloading(e) })
                    })
                    readonly property bool allPicked: all.length > 0 && all.every(function(f) { return page.deletePicked.indexOf(f) >= 0 })
                    text: allPicked ? words.t("series-pick-none") : words.t("series-pick-all")
                    icon: allPicked ? "x" : "check-check"
                    enabled: page.deleteToken < 0
                    onClicked: page.deletePicked = allPicked ? [] : all
                }
                Button { objectName: "delete-cancel"; small: true; flat: true; msg: "action-cancel"; onClicked: { page.deleting = false; page.deleteError = "" } }
            }
        }
    }

    PageScroll {
        id: scroll
        anchors.fill: parent

        // ---- Back, above the band
        Button {
            objectName: "series-back"
            small: true
            flat: true
            icon: "chevron-left"
            text: frame.nav.backLabel
            onClicked: frame.nav.back()
        }

        // ---- The head (#1452): the backdrop (#1475) fills the window's width behind the poster
        // and the words, washed toward the band's dark tone under them and fading into the page
        // at the bottom; without one the poster, decoded tiny and drawn large, fills the same
        // space, and without a poster its tone. Over it, one left edge for everything: the
        // poster, then the other titles, the logo (or the title), the facts, the genres, the
        // studio, the progress and one row of actions, all one height.
        Item {
            id: band
            objectName: "series-head"
            // Under Back in the column, so the art can run up behind it
            z: -1
            width: parent.width
            readonly property real posterH: theme.space(72)
            // Room above the poster for the art to show, and below the actions for the fade
            readonly property real topPad: page.hasHeadArt ? theme.space(52) : theme.space(10)
            readonly property real tail: theme.space(10)
            readonly property real contentH: Math.max(posterH, bandWords.implicitHeight)
            height: topPad + contentH + tail

            Item {
                id: hero
                x: -scroll.gutter
                // Up to the top of the page, under Back and the column's own top margin
                y: -(band.y + theme.space(7))
                width: scroll.width
                height: band.height - y
                clip: true
                Rectangle { anchors.fill: parent; color: page.bandBase }
                readonly property bool hasArt: art.visible || soft.visible
                Image {
                    id: art
                    visible: page.hasBackdrop && status === Image.Ready
                    anchors.fill: parent
                    source: page.hasBackdrop ? Fmt.fileUrl(page.detail.backdrop) : ""
                    // Decoded at the width it is drawn, not the picture's own (a 4K
                    // background would otherwise be a 33 MB texture)
                    sourceSize.width: Math.ceil(hero.width * Screen.devicePixelRatio)
                    fillMode: Image.PreserveAspectCrop
                    // A banner strip keeps its top; a 16:9 background crops about its middle
                    verticalAlignment: page.detail && page.detail.backdrop === page.detail.banner ? Image.AlignTop : Image.AlignVCenter
                    asynchronous: true
                }
                // No backdrop: the poster, decoded tiny and drawn large, so it reads as its
                // colours and nothing sharp (HomePage's hero)
                Image {
                    id: soft
                    visible: !page.hasBackdrop && !!page.card.poster && status === Image.Ready
                    anchors.fill: parent
                    source: !page.hasBackdrop && page.card.poster ? Fmt.fileUrl(page.card.poster) : ""
                    sourceSize: Qt.size(12, 18)
                    fillMode: Image.PreserveAspectCrop
                    smooth: true
                    opacity: 0.8
                    asynchronous: true
                }
                // A quiet scrim over the whole art, so it reads as a backdrop
                Rectangle {
                    visible: hero.hasArt
                    anchors.fill: parent
                    color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.35)
                }
                // Darker at the left, where the words sit
                Rectangle {
                    visible: hero.hasArt
                    anchors.fill: parent
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.7) }
                        GradientStop { position: 0.5; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.3) }
                        GradientStop { position: 0.85; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0) }
                    }
                }
                // A long, even fade into the page: it starts above the poster and is the
                // page's own colour by the time the actions sit on it, so the card's lower
                // half rests on the dark
                Rectangle {
                    id: fade
                    anchors.fill: parent
                    readonly property real start: Math.max(0.05, (band.topPad - theme.space(24) - hero.y) / hero.height)
                    readonly property real solid: Math.min(0.98, (band.topPad + band.contentH * 0.8 - hero.y) / hero.height)
                    gradient: Gradient {
                        GradientStop { position: 0; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0) }
                        GradientStop { position: fade.start; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0) }
                        GradientStop { position: fade.start + (fade.solid - fade.start) * 0.5; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.6) }
                        GradientStop { position: fade.solid; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, hero.hasArt ? 0.97 : 1) }
                        GradientStop { position: 1; color: theme.bg }
                    }
                }
            }

            // The poster
            Corner {
                id: posterBox
                x: 0
                y: band.topPad + Math.max(0, band.contentH - band.posterH)
                height: band.posterH
                width: Math.round(height * 2 / 3)
                radius: theme.radiusTile
                color: Qt.rgba(0, 0, 0, 0.3)
                fillItem: card.poster ? (poster.status === Image.Ready ? poster : null) : null
                Image {
                    id: poster; visible: false
                    anchors.fill: parent
                    source: card.poster ? Fmt.fileUrl(card.poster) : ""
                    sourceSize: Qt.size(theme.posterDecodeSize.width * 2, theme.posterDecodeSize.height * 2)
                    fillMode: Image.PreserveAspectCrop; asynchronous: true
                }
                Label { visible: !card.poster; anchors.centerIn: parent; msg: "series-no-poster"; color: page.inkDim; role: "ui"; font.pointSize: theme.typeSmall }
            }

            // The words end on the poster's bottom edge, so the actions line up with it
            Column {
                id: bandWords
                x: posterBox.width + theme.space(8)
                y: band.topPad + band.contentH - implicitHeight
                width: band.width - x
                spacing: theme.space(3)

                // The show's logo when the record has one, sized by area rather than into one
                // fixed box: every logo covers about the same space, so a long slim one runs wide
                // and a tall one stands tall, each capped by the column and a tallest height, and
                // sat on its bottom left (#1470); the title in the display cut otherwise
                Item {
                    id: titleBlock
                    width: parent.width
                    readonly property bool logoShown: logo.status === Image.Ready && logo.implicitWidth > 0
                    readonly property real logoRatio: logoShown ? logo.implicitWidth / Math.max(1, logo.implicitHeight) : 1
                    readonly property real logoArea: theme.space(56) * theme.space(56)
                    readonly property real logoMaxH: theme.space(48)
                    readonly property real logoW: {
                        var w = Math.sqrt(logoArea * logoRatio)
                        w = Math.min(w, width, logoMaxH * logoRatio)
                        return Math.round(w)
                    }
                    height: logoShown ? Math.round(logoW / logoRatio) : titleLabel.height
                    Image {
                        id: logo
                        objectName: "series-logo"
                        visible: titleBlock.logoShown
                        width: titleBlock.logoW
                        height: parent.height
                        source: page.logoChosen && page.hasLogo ? Fmt.fileUrl(page.detail.logo) : ""
                        fillMode: Image.PreserveAspectFit
                        horizontalAlignment: Image.AlignLeft
                        verticalAlignment: Image.AlignBottom
                        asynchronous: true
                        smooth: true
                        mipmap: true
                        Accessible.role: Accessible.Heading
                        Accessible.name: page.title
                    }
                    Label {
                        id: titleLabel
                        visible: !titleBlock.logoShown
                        width: parent.width
                        text: page.title
                        role: "display"
                        color: page.ink
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        lineHeight: 0.92
                    }
                }

                // The facts as pills: the AniList average, IMDb and MyAnimeList, each with its own mark, an
                // airing mark, the next episode's countdown and the downloads in their own ink, then
                // a Details pill that folds out the rest (status, season, format, the episode count
                // and length, what is on disk) beside it
                Flow {
                    objectName: "series-facts"
                    width: parent.width
                    spacing: theme.space(2)
                    Pill { objectName: "fact-average"; visible: page.hasAverage
                        logo: page.scoreFromAnilist ? Qt.resolvedUrl("../../assets/icons/anilist-brand.svg") : ""
                        icon: page.scoreFromAnilist ? "" : "star"
                        text: page.hasAverage ? words.score(card.community_score) : ""; ink: page.inkAccent
                        Accessible.name: page.hasAverage ? words.t("series-page-average-score", { score: words.score(card.community_score) }) : ""
                        Tooltip { text: page.hasAverage ? words.t("series-page-average-score", { score: words.score(card.community_score) }) : "" } }
                    Pill {
                        objectName: "fact-imdb"
                        visible: page.hasImdb
                        imdbBadge: true
                        text: page.hasImdb ? words.score(card.imdb_score) : ""
                        Accessible.name: page.hasImdb ? words.t("series-page-imdb", { score: words.score(card.imdb_score) }) : ""
                        Tooltip { text: page.hasImdb && card.imdb_votes ? words.t("series-page-imdb-votes", { votes: Number(card.imdb_votes).toLocaleString(Qt.locale(), "f", 0) }) : "" }
                    }
                    // MyAnimeList's community score, for a show with a MAL id (#1654)
                    Pill {
                        objectName: "fact-mal"
                        visible: page.hasMal
                        logo: Qt.resolvedUrl("../../assets/icons/myanimelist-brand.svg")
                        text: page.hasMal ? words.score(card.mal_score) : ""
                        Accessible.name: page.hasMal ? words.t("series-page-mal", { score: words.score(card.mal_score) }) : ""
                        Tooltip { text: page.hasMal ? words.t("series-page-mal", { score: words.score(card.mal_score) }) : "" }
                    }
                    Pill {
                        objectName: "fact-airing-now"
                        visible: page.isAiring
                        icon: "radio"
                        ink: page.inkAccent
                        Accessible.name: page.status(card.status)
                        Tooltip { text: page.isAiring ? page.status(card.status) : "" }
                    }
                    Pill {
                        id: airing
                        objectName: "fact-airing"
                        visible: page.airsAhead
                        icon: "calendar-clock"
                        ink: page.inkAccent
                        text: {
                            var next = card.next_airing
                            if (!next) return ""
                            var span = words.episodeSpan(next.episode, next.through || 0)
                            if (next.season && next.season !== 1) span = words.t("series-next-season-span", { season: next.season, span: span })
                            if (next.predicted)
                                return words.t("series-next-predicted", { span: span, date: Qt.formatDate(new Date(next.at * 1000), words.t("series-next-date-format")), wait: words.countdown(next.at - page.nowMs / 1000) })
                            return words.t("series-next-airs", { span: span, count: next.through ? 2 : 1, wait: words.countdownSeconds(next.at - page.nowMs / 1000) })
                        }
                    }
                    Pill {
                        id: downloadingFact
                        objectName: "fact-downloading"
                        visible: page.downloadingNow.length > 0
                        icon: "download"
                        ink: page.downloadInk
                        text: page.isMovie ? words.t("series-downloading-film") : words.t("series-downloading-episodes", { count: page.downloadingNow.length })
                    }
                    Pill {
                        id: factsMore
                        objectName: "fact-details"
                        visible: page.factList.length > 0
                        icon: page.factsOpen ? "chevron-left" : "ellipsis"
                        clickable: true
                        Accessible.name: words.t(page.factsOpen ? "series-facts-hide-details" : "series-facts-details")
                        Tooltip { msg: page.factsOpen ? "series-facts-hide-details" : "series-facts-details" }
                        onClicked: { page.factsFolding = true; foldSettle.restart(); page.factsOpen = !page.factsOpen }
                        // The fold's own fade runs only around a click on Details, never when
                        // the pills first show or a reload touches them
                        Timer { id: foldSettle; interval: 250; onTriggered: page.factsFolding = false }
                    }
                    // The rest of the facts, folded out to the right of the button. The model
                    // is a count, which a reload leaves alone while the rows stay as many, so
                    // the pills update their words in place instead of being made again.
                    Repeater {
                        model: page.factsOpen ? page.factList.length : 0
                        Pill {
                            required property int index
                            readonly property var row: page.factList[index] || ({})
                            quiet: true; icon: row.icon || ""; text: row.text || ""
                        }
                    }
                    add: Transition {
                        enabled: !theme.reducedMotion && page.factsFolding
                        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 180; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "scale"; from: 0.85; to: 1; duration: 180; easing.type: Easing.OutCubic }
                    }
                    move: Transition {
                        enabled: !theme.reducedMotion
                        NumberAnimation { properties: "x,y"; duration: 180; easing.type: Easing.OutCubic }
                    }
                }
                // The genres, quieter than the facts
                Flow {
                    objectName: "series-genres"
                    visible: !!page.detail && page.detail.genres.length > 0
                    width: parent.width
                    spacing: theme.space(2)
                    Repeater {
                        model: page.detail ? page.detail.genres : []
                        Pill { required property string modelData; text: modelData; quiet: true }
                    }
                }
                Row {
                    visible: !!(page.detail && page.detail.studio)
                    spacing: theme.space(1.5)
                    Label { msg: "series-studio"; role: "ui"; color: page.inkDim }
                    Label { text: page.detail && page.detail.studio ? page.detail.studio : ""; role: "ui"; font.weight: 600; color: page.ink }
                }
                // What the user told the season, on one line (#432): the episode count set by hand
                // (#239, a TVmaze show's is its current season's, #283) and a break in the
                // schedule (#418), with Change opening Episodes and dates where both are set
                Row {
                    id: countRow
                    objectName: "episode-count"
                    readonly property var set: card.episodes_set === undefined ? null : card.episodes_set
                    readonly property bool gaveWay: set !== null && card.episodes_set_applied !== true
                    // A TVmaze count is one season's, so the row names it
                    readonly property string countText: set === null || gaveWay ? ""
                        : card.count_season ? words.t("series-count-season-ends", { season: card.count_season, number: set })
                        : words.t("series-count-ends", { number: set })
                    visible: set !== null || page.heldLine !== ""
                    spacing: theme.space(2)
                    Label {
                        objectName: "schedule-held"
                        anchors.verticalCenter: parent.verticalCenter
                        text: countRow.gaveWay && !page.heldLine
                              ? words.t("series-count-gave-way", { count: countRow.set })
                              : words.t("series-count-set-by-you", { line: [countRow.countText, page.heldLine].filter(Boolean).join(" · ") })
                        role: "ledger"
                        color: page.inkDim
                    }
                    Button {
                        objectName: "episode-count-set"
                        small: true; flat: true
                        tint: page.inkAccent
                        icon: "calendar-clock"
                        msg: "series-change"
                        onClicked: page.openSchedule()
                    }
                }
                // The progress: the cubes and the count, never wider than the head (#783); the
                // cubes give up room to the words first, then the words elide
                Item {
                    id: progressBox
                    objectName: "series-progress-box"
                    visible: !!page.detail && !!(page.card.cubes || page.progressText)
                    width: parent.width
                    height: Math.max(cubes.height, progressLabel.height)
                    readonly property bool hasCubes: cubes.codes.length > 0
                    readonly property real gap: theme.space(3)
                    readonly property real cubesW: hasCubes ? Math.max(0, Math.min(cubes.implicitWidth, theme.space(70), width - gap - progressLabel.implicitWidth)) : 0
                    EpisodeCubes {
                        id: cubes
                        visible: progressBox.hasCubes && progressBox.cubesW > theme.space(8)
                        anchors.verticalCenter: parent.verticalCenter
                        width: progressBox.cubesW
                        height: implicitHeight
                        codes: page.card && page.card.cubes ? page.card.cubes : ""
                        cubeSize: theme.space(2.25)
                        maxRows: 2
                    }
                    Label {
                        id: progressLabel
                        objectName: "series-progress"
                        anchors.verticalCenter: parent.verticalCenter
                        x: cubes.visible ? progressBox.cubesW + progressBox.gap : 0
                        width: Math.max(0, Math.min(implicitWidth, progressBox.width - x))
                        text: page.progressText
                        role: "ledger"
                        color: page.inkDim
                        elide: Text.ElideRight
                    }
                }
                // One row of actions, every one the same height: play, the list, get
                // episodes, your score, then the trackers' own pages and the rest in a menu
                Flow {
                    id: actions
                    objectName: "series-actions"
                    width: parent.width
                    spacing: theme.space(2.5)
                    Button {
                        objectName: "series-continue"
                        primary: true
                        tint: page.inkAccent
                        icon: page.caughtUp && !page.nextSeason && !page.waitingOnDownload ? "rotate-ccw" : "play"
                        text: page.playText
                        enabled: page.playEpisode !== null && !page.waitingOnDownload
                        onClicked: {
                            if (page.nextSeason) frame.go("player", { file: page.nextSeason.file }, page.nextSeason.title)
                            else if (page.playEpisode) page.openFile(page.playEpisode.file)
                        }
                    }
                    // The list status, and with a tracker connected the menu that changes it
                    Button {
                        id: statusButton
                        objectName: "series-status"
                        readonly property bool settable: frame.canSetListStatus(card)
                        visible: settable
                        ghost: true
                        icon: card.list_status ? page.listIcon(card.list_status) : "bookmark"
                        text: card.list_status ? page.listStatus(card.list_status) : words.t("series-add-to-list")
                        onClicked: { var p = mapToItem(frame, 0, height + theme.space(1)); frame.openMenu(p.x, p.y, frame.listStatusItems(page.props.id, card.list_status)) }
                        Tooltip { text: statusButton.settable ? frame.listHome(card) : "" }
                    }
                    // With no tracker to change it, the status only reads, at the buttons' height
                    Pill {
                        objectName: "fact-list"
                        visible: !statusButton.settable && !!card.list_status
                        height: statusButton.implicitHeight
                        icon: page.listIcon(card.list_status)
                        text: card.list_status ? page.listStatus(card.list_status) : ""
                    }
                    // The phone's Get episodes: primary when there is nothing to play
                    Button {
                        objectName: "series-get"
                        visible: !!page.detail && !page.isMovie
                        primary: page.playEpisode === null
                        ghost: page.playEpisode !== null
                        tint: page.inkAccent
                        icon: "download"
                        msg: "series-get-episodes"
                        onClicked: page.getEpisodes()
                    }
                    Button {
                        id: rateButton
                        objectName: "fact-mine"
                        // With no tracker behind the series the score stays on this device (#213)
                        visible: !card.hidden
                        ghost: true
                        icon: "star"
                        text: page.hasScore ? words.t("series-your-score", { score: words.score(card.my_score) }) : words.t("series-rate")
                        onClicked: scorePicker.openAt(rateButton, page.hasScore ? card.my_score : -1)
                    }
                    Button {
                        objectName: "series-anilist"
                        visible: page.anilistUrl !== ""
                        width: height
                        ghost: true
                        icon: "anilist"
                        accessibleName: words.t("series-open-anilist")
                        onClicked: frame.openLink(page.anilistUrl)
                        Tooltip { msg: "series-open-anilist" }
                    }
                    Button {
                        objectName: "series-mal"
                        visible: page.malUrl !== ""
                        width: height
                        ghost: true
                        icon: "myanimelist"
                        accessibleName: words.t("series-open-mal")
                        onClicked: frame.openLink(page.malUrl)
                        Tooltip { msg: "series-open-mal" }
                    }
                    // The record's own site when it is neither tracker (TVmaze)
                    Button {
                        objectName: "series-site"
                        visible: !!(page.detail && page.detail.site_url) && page.anilistUrl === "" && page.malUrl === ""
                        ghost: true
                        text: page.siteName
                        icon: "external-link"
                        onClicked: frame.openLink(page.detail.site_url)
                    }
                    Button {
                        id: moreButton
                        objectName: "series-more"
                        width: height
                        ghost: true
                        icon: "ellipsis"
                        accessibleName: words.t("series-more")
                        onClicked: { var p = mapToItem(frame, 0, height + theme.space(1)); frame.openMenu(p.x, p.y, page.moreItems()) }
                        Tooltip { msg: "series-more" }
                    }
                }
            }
        }

        Item { width: 1; height: theme.space(2) }

        // ---- The body: the episodes at the left, the rest at the right; one column on a
        // narrow window
        Item {
            id: body
            width: parent.width
            readonly property bool twoCol: width >= theme.space(275)
            readonly property real gap: theme.space(12)
            readonly property real sectionGap: theme.space(8)
            height: twoCol ? Math.max(leftCol.height, rightCol.height)
                           : leftCol.height + (rightCol.height > 0 ? sectionGap + rightCol.height : 0)

            Column {
                id: leftCol
                x: 0; y: 0
                width: body.twoCol ? Math.floor((body.width - body.gap) * 0.6) : body.width
                spacing: body.sectionGap

                // The tabs (#1454): the episodes and the franchise
                Seg {
                    id: tabs
                    objectName: "series-tabs"
                    visible: !!page.detail
                    options: [{ text: page.isMovie ? words.t("series-film") : words.t("series-episodes"), name: "episodes" },
                              { text: words.t("series-tab-seasons"), name: "seasons", count: page.graph && page.graph.nodes.length > 1 ? page.graph.nodes.length - 1 : undefined }]
                    index: page.tab
                    accessibleName: page.title
                    onPicked: function(i) { page.tab = i }
                }

                Column {
                    objectName: "series-tab-episodes"
                    visible: page.tab === 0
                    width: parent.width
                    spacing: body.sectionGap

                    // A misreading the core can see, with its fix one click away (#170)
                    Corner {
                        objectName: "series-suggested-fix"
                        visible: !!page.detail && !!page.detail.suggested_fix && !page.deleting
                        width: parent.width
                        height: visible ? suggestedRow.implicitHeight + theme.space(3) * 2 : 0
                        radius: theme.radiusTile
                        smoothing: theme.cornerSmoothing
                        color: theme.accentSoft
                        Row {
                            id: suggestedRow
                            x: theme.space(4)
                            width: parent.width - theme.space(8)
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(3)
                            Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "sparkles"; size: theme.space(4.5); color: theme.accent }
                            Label {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - theme.space(7.5) - suggestedFix.width - parent.spacing * 2
                                text: page.detail && page.detail.suggested_fix ? page.detail.suggested_fix.text : ""
                                role: "ui"; color: theme.text; wrapMode: Text.Wrap
                            }
                            Button {
                                id: suggestedFix
                                objectName: "series-suggested-fix-open"
                                anchors.verticalCenter: parent.verticalCenter
                                small: true; primary: true
                                msg: "series-quick-fix"; icon: "wrench"
                                onClicked: page.openFix(page.detail.suggested_fix, true)
                            }
                        }
                    }

                    // A lone film: its frame, where it stands and what can be done with it
                    FilmPanel {
                        visible: !!page.filmRow
                        width: parent.width
                    }

                    // The episodes
                    Column {
                        objectName: "series-episodes"
                        visible: page.episodeRows.length > 0 && !page.filmRow
                        width: parent.width
                        spacing: theme.space(4)
                        Heading {
                            text: page.isMovie ? words.t("series-film") : words.t("series-episodes")
                            // Episodes, not files: the same while picking, when each file has a row
                            count: page.episodeRows.filter(function(r) { return !r.upcoming }).length - (page.deleting ? page.extraVersions : 0)
                            fact: page.episodesFact
                            action: Row {
                                spacing: theme.space(2)
                                // Every still on or off at once; the rows close up without them
                                Button {
                                    objectName: "series-stills"
                                    visible: page.anyStill && !page.deleting
                                    small: true; flat: true
                                    icon: page.stillsShown ? "eye-off" : "image"
                                    text: page.stillsShown ? words.t("series-stills-hide") : words.t("series-stills-show")
                                    onClicked: kept.stills = !kept.stills
                                }
                                DeleteButton { where: "episodes" }
                            }
                        }
                        DeleteBar { where: "episodes" }
                        Column {
                            width: parent.width
                            spacing: theme.space(4)
                            Repeater {
                                model: page.episodeRows
                                EpisodeRow {
                                    required property var modelData
                                    required property int index
                                    objectName: "episode-row-" + index
                                    episode: modelData
                                    hasTracker: page.hasTracker
                                    title: page.episodeName(modelData)
                                    watched: page.watchedWithOptimism(modelData)
                                    versions: page.deleting ? [] : (modelData.versions || [])
                                    onPlay: page.openFile(modelData.file)
                                    onPlayVersion: function(file) { page.openFile(file) }
                                    onMarker: page.marker(modelData)
                                    picking: page.deleting
                                    picked: page.deletePicked.indexOf(modelData.file) >= 0
                                    onPick: page.togglePick(modelData.file)
                                    gettable: !page.isMovie
                                    onDownload: page.getEpisodes()
                                    stillsShown: page.stillsShown
                                    framePath: page.frames[modelData.file] || ""
                                    minutes: page.detail && page.detail.episode_minutes ? page.detail.episode_minutes : 0
                                }
                            }
                        }
                    }

                    // Openings, endings and the rest, grouped
                    Column {
                        visible: !!page.detail && page.detail.extras.length > 0
                        width: parent.width
                        spacing: theme.space(4)
                        Heading { text: words.t("series-extras"); count: page.detail ? page.grouped(page.detail.extras).length : 0; action: DeleteButton { where: "extras" } }
                        DeleteBar { where: "extras" }
                        Repeater {
                            // The extra's kind from the core, and the message that names it
                            model: [["Op", "series-extras-openings"], ["Ed", "series-extras-endings"], ["Pv", "series-extras-previews"], ["Sp", "series-extras-specials"], ["Other", "series-extras-other"]] // i18n: none
                            Column {
                                required property var modelData
                                // Two releases of one extra are one row, as for an episode (#468)
                                readonly property var group: page.detail ? page.grouped(page.detail.extras.filter(function(x) { return x.kind === modelData[0] })) : []
                                visible: group.length > 0
                                width: parent.width
                                spacing: theme.space(2)
                                Caption { text: words.t("series-extras-group", { kind: words.t(modelData[1]), count: group.length }) }
                                Column {
                                    width: parent.width
                                    spacing: theme.space(4)
                                    Repeater {
                                        model: group
                                        EpisodeRow {
                                            required property var modelData
                                            // The file's own facts ride along for the right-click menu and About (#1562)
                                            episode: ({ code: modelData.code, title: modelData.label, resume: modelData.resume, watched: false, next_up: false,
                                                        file: modelData.file, path: modelData.path, size: modelData.size, torrent: modelData.torrent, kind: modelData.kind, index: modelData.index })
                                            title: modelData.label
                                            versions: page.deleting ? [] : (modelData.versions || [])
                                            onPlay: page.openFile(modelData.file)
                                            onPlayVersion: function(file) { page.openFile(file) }
                                            picking: page.deleting
                                            picked: page.deletePicked.indexOf(modelData.file) >= 0
                                            onPick: page.togglePick(modelData.file)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Files numbered past the matched count: named by their file, since that is
                    // what needs reviewing
                    Column {
                        visible: !!page.detail && page.detail.unmatched_files.length > 0
                        width: parent.width
                        spacing: theme.space(4)
                        Heading { text: words.t("series-extra-files"); count: page.detail ? page.detail.unmatched_files.length : 0; action: DeleteButton { where: "stray" } }
                        DeleteBar { where: "stray" }
                        Row {
                            width: parent.width
                            spacing: theme.space(2)
                            Icon { glyph: "triangle-alert"; size: theme.space(4); color: theme.yellow }
                            Label {
                                width: parent.width - theme.space(6)
                                wrapMode: Text.Wrap; role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim
                                text: page.detail ? words.t("series-extra-files-warning", { count: page.detail.unmatched_files.length, total: card.total_episodes || 0 }) : ""
                            }
                        }
                        Column {
                            width: parent.width
                            spacing: theme.space(4)
                            Repeater { model: page.detail ? page.detail.unmatched_files : []
                                EpisodeRow {
                                    required property var modelData
                                    episode: modelData; extra: true
                                    title: words.episodeName(modelData.title || "", modelData.number)
                                    detailText: Fmt.baseName(modelData.path)
                                    onPlay: page.openFile(modelData.file)
                                    picking: page.deleting
                                    picked: page.deletePicked.indexOf(modelData.file) >= 0
                                    onPick: page.togglePick(modelData.file)
                                } }
                        }
                    }
                }

                SeasonsTab {
                    visible: page.tab === 1
                    width: parent.width
                }
            }

            Column {
                id: rightCol
                x: body.twoCol ? leftCol.width + body.gap : 0
                y: body.twoCol ? 0 : leftCol.height + body.sectionGap
                width: body.twoCol ? body.width - x : body.width
                spacing: body.sectionGap

                // The synopsis, at a readable measure
                Column {
                    visible: page.synopsisText !== ""
                    width: parent.width
                    spacing: theme.space(3)
                    Heading { text: words.t("series-synopsis") }
                    // Selectable, so a line of it can be copied; folded to eight lines until More
                    TextEdit {
                        id: synopsis
                        width: Math.min(parent.width, theme.space(140))
                        readonly property real lineStep: synopsisMetrics.height * 1.2
                        readonly property real folded: lineStep * 8
                        readonly property bool truncated: implicitHeight > folded + 1
                        height: page.synopsisOpen ? implicitHeight : Math.min(implicitHeight, folded)
                        clip: true
                        readOnly: true
                        selectByMouse: true
                        textFormat: TextEdit.RichText
                        text: "<div style=\"line-height:120%\">" + page.synopsisText.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/\n/g, "<br>") + "</div>" // i18n: none
                        color: theme.textDim
                        selectionColor: theme.accentSoft
                        selectedTextColor: theme.text
                        wrapMode: TextEdit.Wrap
                        font.family: theme.roleFamily("ui"); font.pointSize: theme.roleSize("ui"); font.weight: theme.roleWeight("ui")
                        font.variableAxes: theme.roleAxes("ui")
                        FontMetrics { id: synopsisMetrics; font: synopsis.font }
                    }
                    Button { visible: synopsis.truncated || page.synopsisOpen; small: true; flat: true; text: page.synopsisOpen ? words.t("series-less") : words.t("series-more"); icon: page.synopsisOpen ? "chevron-up" : "chevron-down"; onClicked: page.synopsisOpen = !page.synopsisOpen }
                }

                // The show's other titles, one to a line, selectable so one can be copied
                Column {
                    objectName: "series-other-titles"
                    visible: page.otherTitles.length > 0
                    width: parent.width
                    spacing: theme.space(3)
                    Heading { text: words.t("series-other-titles") }
                    Column {
                        width: Math.min(parent.width, theme.space(140))
                        spacing: theme.space(1.5)
                        Repeater {
                            model: page.otherTitles
                            TextEdit {
                                required property string modelData
                                width: parent.width
                                text: modelData
                                readOnly: true
                                selectByMouse: true
                                color: theme.textDim
                                selectionColor: theme.accentSoft
                                selectedTextColor: theme.text
                                wrapMode: TextEdit.Wrap
                                font.family: theme.roleFamily("ui"); font.pointSize: theme.roleSize("ui"); font.weight: theme.roleWeight("ui")
                                font.variableAxes: theme.roleAxes("ui")
                            }
                        }
                    }
                }

                // Unmatched: the match, where the synopsis would be
                Column {
                    objectName: "series-match"
                    visible: !!page.detail && !page.matched
                    width: parent.width
                    spacing: theme.space(3)
                    Heading { text: words.t("series-match") }
                    Label {
                        width: Math.min(parent.width, theme.space(140))
                        msg: "series-not-matched"
                        role: "ui"; color: theme.textDim
                        wrapMode: Text.Wrap
                    }
                    Row {
                        spacing: theme.space(2)
                        Button { objectName: "series-find-match"; msg: "series-find-match"; icon: "search"; primary: true; onClicked: matchPanel.openFor(page.props.id, page.title, card.match_info) }
                        Button { msg: "series-open-in-show-info"; icon: "database"; flat: true; onClicked: frame.go("metadata", { q: page.title }) }
                    }
                    // What a name that matches looks like (#207): the show's title as AniList
                    // writes it, then the season, then the episode
                    Tile {
                        objectName: "series-naming-help"
                        width: Math.min(parent.width, theme.space(140))
                        height: namingCol.implicitHeight + padding * 2
                        padding: theme.space(4)
                        Column {
                            id: namingCol
                            width: parent.width
                            spacing: theme.space(2)
                            Label { msg: "series-naming-title"; role: "title"; font.pointSize: theme.typeNormal }
                            Label { width: parent.width; wrapMode: Text.Wrap; role: "ui"; color: theme.textDim
                                msg: "series-naming-body" }
                            Repeater {
                                // Folder and file names the way the scanner reads them, in every language
                                model: [["Spy x Family Season 2", "Spy x Family S02E01.mkv"], // i18n: none
                                        ["Spy x Family Season 2", "[Group] Spy x Family Season 2 - 01 [1080p].mkv"], // i18n: none
                                        ["Your Name (2016)", "Your Name (2016).mkv"]] // i18n: none
                                Row {
                                    required property var modelData
                                    spacing: theme.space(2)
                                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "folder"; size: theme.space(4); color: theme.textFaint }
                                    Label { anchors.verticalCenter: parent.verticalCenter; text: modelData[0] + "/"; role: "ledger"; color: theme.text }
                                    Label { anchors.verticalCenter: parent.verticalCenter; text: modelData[1]; role: "ledger"; color: theme.textDim }
                                }
                            }
                            Button { msg: "series-fix-how-files-read"; icon: "wrench"; flat: true; small: true; onClicked: page.openFix(null, false) }
                        }
                    }
                }

                // The characters, a row of round portraits
                Column {
                    visible: !!page.detail && page.detail.characters.length > 0
                    width: parent.width
                    spacing: theme.space(3)
                    Heading { text: words.t("series-characters"); count: page.detail ? page.detail.characters.length : 0 }
                    Flow { width: parent.width; spacing: theme.space(3); Repeater { model: page.detail ? page.detail.characters : []; PersonCard { required property var modelData; person: modelData } } }
                }

                // Tags by rank; spoiler and adult tags behind the toggle
                Column {
                    visible: !!page.detail && page.detail.tags.length > 0
                    width: parent.width
                    spacing: theme.space(3)
                    Heading {
                        text: words.t("series-tags")
                        count: page.tagList.length
                        action: Row {
                            spacing: theme.space(2)
                            Button { visible: page.anySpoiler; small: true; flat: true; text: page.spoilers ? words.t("series-hide-spoilers") : words.t("series-spoilers"); icon: page.spoilers ? "eye-off" : "eye"; onClicked: page.spoilers = !page.spoilers }
                            Button { visible: tagFlow.implicitHeight > tagClip.height || page.tagsOpen; small: true; flat: true; text: page.tagsOpen ? words.t("series-less") : words.t("series-all-tags"); onClicked: page.tagsOpen = !page.tagsOpen }
                        }
                    }
                    // A hidden reference chip: chip height depends on font metrics, so the
                    // collapsed clip lands on a whole number of rows by measuring one
                    Chip { id: rowRuler; visible: false; text: "0"; mono: false }
                    Item {
                        id: tagClip
                        width: parent.width
                        readonly property real collapsed: 3 * rowRuler.height + 2 * tagFlow.spacing
                        height: page.tagsOpen ? tagFlow.implicitHeight : Math.min(tagFlow.implicitHeight, collapsed)
                        clip: true
                        Flow {
                            id: tagFlow
                            width: parent.width; spacing: theme.space(2)
                            Repeater {
                                model: page.tagList
                                Chip { required property var modelData; text: words.t("series-tag", { name: modelData.name, rank: modelData.rank }); mono: false; color: theme.tile; borderColor: "transparent"; textColor: modelData.spoiler || modelData.adult ? theme.text : theme.textDim }
                            }
                        }
                    }
                }

                // Recommendations last: AniList's top eight, as one even row of eight when the
                // column fits them at a readable width, else 4x2; the cards share the width
                Column {
                    id: recCol
                    objectName: "series-recommendations"
                    visible: !!page.detail && page.detail.recommendations.length > 0
                    width: parent.width
                    spacing: theme.space(3)
                    readonly property real gap: theme.space(3)
                    // AniList keeps up to eight. One row when every card stays readable,
                    // else two even rows; a column too narrow for two rows wraps at the
                    // smallest readable card instead of shrinking past it
                    readonly property int count: page.detail ? page.detail.recommendations.length : 0
                    readonly property int fit: Math.max(1, Math.floor((width + gap) / (theme.space(22) + gap)))
                    readonly property int cols: count < 1 ? 1
                        : (width - (count - 1) * gap) / count >= theme.space(28) ? count
                        : Math.min(Math.ceil(count / 2), fit)
                    // Never wider than a poster in a full row of eight on a wide window, so three
                    // stay poster-sized at the left instead of filling the column
                    readonly property real cardW: Math.max(0, Math.min(theme.space(44), Math.floor((width - (cols - 1) * gap) / cols)))
                    Heading { text: words.t("series-recommendations"); count: page.detail ? page.detail.recommendations.length : 0 }
                    Grid { columns: recCol.cols; spacing: recCol.gap
                        Repeater { model: page.detail ? page.detail.recommendations : []
                            RecommendationCard { required property var modelData; rec: modelData; width: recCol.cardW
                                onOpened: modelData.owned ? frame.go("series", { id: modelData.owned }, modelData.title) : frame.openLink("https://anilist.co/anime/" + modelData.anilist_id) } } }
                }
            }
        }
    }

    // ---- Seasons & relations (#1454): the main line as one row of season cards on their
    // banners in watch order, each joined to the one before; under it every other entry on
    // its poster, with what it is and the season it hangs off
    component SeasonsTab: Column {
        id: st
        objectName: "series-tab-seasons"
        spacing: theme.space(8)
        // The gap between two seasons carries the line that joins them
        readonly property real gap: theme.space(8)
        readonly property int fit: Math.max(1, Math.floor((width + gap) / (theme.space(62) + gap)))
        readonly property int cols: Math.max(1, Math.min(page.seasonNodes.length, fit))
        readonly property real seasonW: Math.min(theme.space(110), Math.floor((width - (cols - 1) * gap) / cols))
        readonly property bool empty: page.seasonNodes.length === 0 && page.relationNodes.length === 0

        Column {
            visible: page.seasonNodes.length > 0
            width: parent.width
            spacing: theme.space(4)
            Heading { text: words.t("series-seasons"); count: page.seasonNodes.length }
            Grid {
                objectName: "series-seasons"
                columns: st.cols
                columnSpacing: st.gap
                rowSpacing: theme.space(5)
                Repeater {
                    model: page.seasonNodes
                    SeasonCard {
                        required property var modelData
                        required property int index
                        node: modelData
                        number: index + 1
                        width: st.seasonW
                        joined: index % st.cols !== 0
                        gap: st.gap
                    }
                }
            }
        }

        Column {
            visible: page.relationNodes.length > 0
            width: parent.width
            spacing: theme.space(4)
            Heading { text: words.t("series-relations"); count: page.relationNodes.length }
            Grid {
                id: relationGrid
                objectName: "series-relations"
                readonly property real gap: theme.space(4)
                columns: Math.max(1, Math.floor((st.width + gap) / (theme.space(84) + gap)))
                columnSpacing: gap
                rowSpacing: gap
                readonly property real cardW: Math.floor((st.width - (columns - 1) * gap) / columns)
                Repeater {
                    model: page.relationNodes
                    RelationCard { required property var modelData; node: modelData; width: relationGrid.cardW }
                }
            }
        }

        // Still being read: a graph the crawl is filling in, or an AniList match whose
        // relations nobody has fetched yet
        Caption {
            visible: (!!page.graph && !page.graph.complete)
                || (!!page.detail && !page.detail.has_graph && !page.detail.relations_known && page.anilistUrl !== "")
            msg: "series-related-filling"
        }

        // Only a franchise known to be empty says so; while the graph loads, nothing
        Item {
            visible: st.empty && !!page.detail && !page.detail.has_graph && !!page.detail.relations_known
            width: parent.width
            height: theme.space(80)
            EmptyState { icon: "git-branch"; title: words.t("series-seasons-none") }
        }
    }

    // A season's number in watch order, in a round badge; the accent on the one this page is
    component SeasonBadge: Rectangle {
        property int number: 1
        property bool here: false
        property bool small: false
        width: Math.max(height, badgeLabel.implicitWidth + theme.space(small ? 2 : 3))
        height: theme.space(small ? 5 : 7)
        radius: height / 2
        antialiasing: true
        color: here ? theme.accent : Qt.rgba(8 / 255, 9 / 255, 11 / 255, 0.62)
        border.color: Qt.rgba(1, 1, 1, here ? 0 : 0.18)
        border.width: 1
        Label {
            id: badgeLabel
            anchors.centerIn: parent
            text: String(parent.number)
            role: "ledger"
            font.pointSize: parent.small ? theme.typeSmall : theme.typeNormal
            font.weight: 600
            color: parent.here ? theme.accentText : theme.onPoster
        }
    }

    // One season of the main line, on its banner (the poster's tone without one): its number,
    // the title, the format, the year and the score, and where it stands with the library.
    // The one this page is wears the accent edge; a line joins each to the season before.
    component SeasonCard: Item {
        id: sc
        property var node: ({})
        property int number: 1
        property bool joined: false
        property real gap: 0
        readonly property bool here: !!node.current
        readonly property bool owned: node.owned !== null && node.owned !== undefined
        readonly property bool hasScore: node.score !== null && node.score !== undefined
        objectName: "season-" + node.anilist_id
        height: Math.round(width * 0.5)
        activeFocusOnTab: !here
        Keys.onReturnPressed: page.openNode(node)
        Keys.onSpacePressed: page.openNode(node)
        scale: theme.reducedMotion || here ? 1 : (scMouse.pressed ? 0.98 : 1)

        PosterTone { id: scTone; source: sc.node.poster ? Fmt.fileUrl(sc.node.poster) : "" }

        // The line from the season before, ending in an arrow at this one
        Item {
            visible: sc.joined
            x: -sc.gap
            width: sc.gap
            height: theme.space(4)
            y: Math.round((sc.height - height) / 2)
            Rectangle {
                x: theme.space(1.5)
                width: parent.width - theme.space(3.5)
                height: 2
                radius: 1
                anchors.verticalCenter: parent.verticalCenter
                color: theme.textFaint
            }
            Icon {
                anchors.right: parent.right
                anchors.rightMargin: theme.space(0.5)
                anchors.verticalCenter: parent.verticalCenter
                glyph: "chevron-right"
                size: parent.height
                color: theme.textFaint
            }
        }

        Corner {
            anchors.fill: parent
            radius: theme.radiusTile
            smoothing: theme.cornerSmoothing
            color: theme.bandBase(scTone.tone, sc.node.poster ? 0.5 : 0.25)
            fillItem: banner.status === Image.Ready ? banner : null
            Image {
                id: banner
                visible: false
                width: parent.width; height: parent.height
                source: sc.node.banner ? Fmt.fileUrl(sc.node.banner) : ""
                sourceSize.width: Math.ceil(width * theme.devicePixelRatio * 1.5)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }
        // The words sit on a scrim rising from the foot
        Rectangle {
            anchors.fill: parent
            radius: theme.radiusTile
            antialiasing: true
            gradient: Gradient {
                GradientStop { position: 0; color: Qt.rgba(theme.posterScrim.r, theme.posterScrim.g, theme.posterScrim.b, 0.15) }
                GradientStop { position: 0.4; color: Qt.rgba(theme.posterScrim.r, theme.posterScrim.g, theme.posterScrim.b, scMouse.containsMouse ? 0.55 : 0.4) }
                GradientStop { position: 1; color: theme.posterScrim }
            }
        }

        SeasonBadge { x: theme.space(2.5); y: theme.space(2.5); number: sc.number; here: sc.here }
        Rectangle {
            visible: sc.here
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: theme.space(2.5)
            width: hereLabel.implicitWidth + theme.space(4)
            height: theme.space(7)
            radius: theme.radiusSm
            antialiasing: true
            color: Qt.rgba(8 / 255, 9 / 255, 11 / 255, 0.62)
            border.color: Qt.rgba(1, 1, 1, 0.14)
            border.width: 1
            Label { id: hereLabel; anchors.centerIn: parent; msg: "series-seasons-here"; role: "ledger"; color: theme.accentOnPoster }
        }

        Column {
            x: theme.space(3.5)
            width: parent.width - theme.space(7)
            anchors.bottom: parent.bottom
            anchors.bottomMargin: theme.space(3)
            spacing: theme.space(1)
            Label {
                width: parent.width
                text: sc.node.title || ""
                role: "title"
                font.pointSize: theme.typeNormal
                color: sc.node.pending ? theme.onPosterDim : theme.onPoster
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
                lineHeight: 0.95
            }
            Row {
                width: parent.width
                spacing: theme.space(3)
                Label { id: scFacts; text: page.nodeFacts(sc.node); role: "ledger"; color: theme.onPosterDim; visible: text !== "" }
                Row {
                    visible: sc.hasScore
                    spacing: theme.space(1)
                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "star"; size: theme.space(3.5); color: theme.accentOnPoster }
                    Label { text: sc.hasScore ? words.score(sc.node.score) : ""; role: "ledger"; color: theme.onPoster }
                }
            }
            Row {
                spacing: theme.space(1.5)
                StatusDot { anchors.verticalCenter: parent.verticalCenter; status: sc.node.list_status || "" }
                Label { text: page.nodeState(sc.node); role: "ledger"; color: sc.owned ? theme.accentOnPoster : theme.onPosterDim }
            }
        }

        Rectangle {
            anchors.fill: parent
            visible: sc.here || scMouse.containsMouse || sc.activeFocus
            radius: theme.radiusTile
            antialiasing: true
            color: "transparent"
            border.color: sc.activeFocus ? theme.focusRing : theme.accent
            border.width: sc.here || sc.activeFocus ? 2 : 1
        }
        MouseArea {
            id: scMouse
            anchors.fill: parent
            enabled: !sc.here
            hoverEnabled: true
            cursorShape: enabled ? Qt.PointingHandCursor : undefined
            onClicked: page.openNode(sc.node)
            Accessible.role: Accessible.Button
            Accessible.name: theme.nameNear(parent)
            Accessible.onPressAction: page.openNode(sc.node)
        }
    }

    // One entry off the main line, on its poster: what it is to this show, the title, the
    // format, the year and the score, where it stands with the library, and the season it
    // hangs off by that season's badge
    component RelationCard: Corner {
        id: rc
        property var node: ({})
        readonly property bool owned: node.owned !== null && node.owned !== undefined
        readonly property bool hasScore: node.score !== null && node.score !== undefined
        readonly property int seasonIndex: node.anchor !== null && node.anchor !== undefined && page.seasonAt[node.anchor] !== undefined ? page.seasonAt[node.anchor] : -1
        readonly property var season: seasonIndex >= 0 ? page.seasonNodes[seasonIndex] : null
        objectName: "relation-" + node.anilist_id
        height: theme.space(36)
        radius: theme.radiusTile
        smoothing: theme.cornerSmoothing
        color: rcMouse.containsMouse ? theme.raised : theme.tile
        activeFocusOnTab: true
        Keys.onReturnPressed: page.openNode(node)
        Keys.onSpacePressed: page.openNode(node)

        Corner {
            id: rcThumb
            width: Math.round(height * 2 / 3)
            height: parent.height
            radius: parent.radius
            smoothing: theme.cornerSmoothing
            color: theme.tileSunken
            fillItem: rcArt.status === Image.Ready ? rcArt : null
            Image {
                id: rcArt
                visible: false
                width: parent.width; height: parent.height
                source: rc.node.poster ? Fmt.fileUrl(rc.node.poster) : ""
                sourceSize: Qt.size(Math.ceil(parent.width * theme.devicePixelRatio), Math.ceil(parent.height * theme.devicePixelRatio))
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
        }
        Column {
            x: rcThumb.width + theme.space(4)
            width: parent.width - x - theme.space(4)
            anchors.verticalCenter: parent.verticalCenter
            spacing: theme.space(1)
            Label { width: parent.width; text: rc.node.relation || ""; role: "ledger"; color: theme.accent; elide: Text.ElideRight; visible: text !== "" }
            Label {
                width: parent.width
                text: rc.node.title || ""
                role: "title"
                font.pointSize: theme.typeNormal
                color: rc.node.pending ? theme.textDim : theme.text
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }
            Row {
                spacing: theme.space(3)
                Label { text: page.nodeFacts(rc.node); role: "ledger"; color: theme.textDim; visible: text !== "" }
                Row {
                    visible: rc.hasScore
                    spacing: theme.space(1)
                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "star"; size: theme.space(3.5); color: theme.accent }
                    Label { text: rc.hasScore ? words.score(rc.node.score) : ""; role: "ledger"; color: theme.text }
                }
            }
            Row {
                spacing: theme.space(1.5)
                StatusDot { anchors.verticalCenter: parent.verticalCenter; status: rc.node.list_status || "" }
                Label { text: page.nodeState(rc.node); role: "ledger"; color: rc.owned ? theme.accent : theme.textDim }
            }
            // The season it hangs off, by its badge and its title. The card's MouseArea takes
            // the hover, so the tip here follows its pointer by hand
            Item {
                id: rcSeasonRow
                objectName: "relation-season-" + rc.node.anilist_id
                visible: !!rc.season
                width: parent.width
                height: rcBadge.height
                readonly property bool pointed: {
                    if (!visible || !rcMouse.containsMouse) return false
                    var p = mapFromItem(rcMouse, rcMouse.mouseX, rcMouse.mouseY)
                    return p.x >= 0 && p.y >= 0 && p.x <= width && p.y <= height
                }
                onPointedChanged: pointed ? rcTip.show() : rcTip.release()
                SeasonBadge { id: rcBadge; small: true; number: rc.seasonIndex + 1; here: !!rc.season && !!rc.season.current }
                Label {
                    x: rcBadge.width + theme.space(1.5)
                    width: parent.width - x
                    anchors.verticalCenter: parent.verticalCenter
                    text: rc.season ? rc.season.title : ""
                    role: "ledger"
                    color: theme.textFaint
                    elide: Text.ElideRight
                }
                Tooltip { id: rcTip; manual: true; held: rcSeasonRow.pointed; text: rc.season ? words.t("series-relations-joins", { title: rc.season.title }) : "" }
            }
        }
        Rectangle {
            anchors.fill: parent
            visible: rc.activeFocus
            radius: theme.radiusTile
            antialiasing: true
            color: "transparent"
            border.color: theme.focusRing
            border.width: 2
        }
        MouseArea {
            id: rcMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: page.openNode(rc.node)
            Accessible.role: Accessible.Button
            Accessible.name: theme.nameNear(parent)
            Accessible.onPressAction: page.openNode(rc.node)
        }
    }
    ScorePicker { id: scorePicker; parent: frame.overlay
        // A score kept on this device has no job to report back, so it says so here (#213)
        onSaved: function(v) { page.saveScore(v) }
        onCleared: page.saveScore(-1) }

    // The quick fix (#170), over the overlay like the match
    FixSheet {
        id: fixSheet
        parent: frame.overlay
        anchors.centerIn: parent
    }
    Blocker {
        parent: frame.overlay
        anchors.fill: parent
        z: -1
        visible: fixSheet.visible
        dismissOnPress: true
        onDismissed: fixSheet.close()
    }

    // The list entry's notes (#211)
    NotesSheet {
        id: notesSheet
        parent: frame.overlay
        anchors.centerIn: parent
    }
    Blocker {
        parent: frame.overlay
        anchors.fill: parent
        z: -1
        visible: notesSheet.visible
        dismissOnPress: true
        onDismissed: notesSheet.close()
    }

    // The schedule notes, from Fixes or the held line (#418)
    ScheduleSheet {
        id: scheduleSheet
        parent: frame.overlay
        anchors.centerIn: parent
    }
    Blocker {
        parent: frame.overlay
        anchors.fill: parent
        z: -1
        visible: scheduleSheet.visible
        dismissOnPress: true
        onDismissed: scheduleSheet.close()
    }

    // The match, from Find a match or Fixes: the same popover Metadata opens, over the overlay
    MatchPanel {
        id: matchPanel
        parent: frame.overlay
        anchors.centerIn: parent
    }
    Blocker {
        parent: frame.overlay
        anchors.fill: parent
        z: -1
        visible: matchPanel.visible
        dismissOnPress: true
        onDismissed: matchPanel.close()
    }
}
