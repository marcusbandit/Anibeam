// Home: the page the app opens on, ordered by what the app is for. First the hero: the
// series to go on with, one at a time and the same for every show (#1468): the backdrop across
// the window, the poster in front, the logo or the title, the episode, two lines of the
// show's synopsis and the two actions. It steps on by itself after a stretch with no input,
// or by hand with its arrows. Under it Continue, one row of episode cards that steps along
// with the hero, the hero's series at its left and lit; with more series than fit, the row
// runs on in a loop and its right edge falls into shadow.
// Below Continue sits Coming up (#1660): pinned Recently aired episodes from the last 48 hours
// beside a 7-day schedule of active days with a Next up spotlight card, a clickable 7-day
// rhythm strip, horizontal rail scrolling on packed weeks, and a compact No date yet strip.
// Under Coming up sit short, single-row shelves for picking what to watch next: Recently added
// (series first seen in the library in the last 14 days), Recommended for you, Start something
// new, and On hold. Every card in Continue plays its episode on click; every card in Coming up
// and the shelves below opens the series or show page. Every section hides when empty.
//
// With no library yet Home holds the same empty state as Library and nothing else (#1006):
// rows of the season's shows had nothing to do with the person who opened it.
import QtQuick
import QtQuick.Shapes
import QtQuick.Window
import com.marcusrosado.Anibeam

Item {
    id: page
    objectName: "home-page"
    property var props: ({})
    property string title: words.t("home-title")
    property alias scrollY: scroll.contentY
    function escapePressed() { return false }
    // The arrows with nothing focused go to the scroll's grid keys (Down lands on the hero's
    // button or the first card)
    Keys.onPressed: function(event) { hero.lastInput = Date.now(); page.keyboardDriven = true; scroll.keyPressed(event) }
    // Whether the keyboard or the pointer moved last: focus holds the hero only when it came
    // from the keys, so a card clicked once does not hold the hero for good. Moving the
    // pointer only flips this; it never restarts the hero's eight seconds.
    property bool keyboardDriven: false
    HoverHandler { onPointChanged: if (page.keyboardDriven) page.keyboardDriven = false }

    property real nowMs: Date.now()
    property var shelf: []        // the library, last viewed first
    property var rewatches: []    // Completed series being played again, which the shelf files away
    property var airingRows: []   // releasing, on disk, not done with
    property bool libraryEmpty: false
    // A read that failed shows Try again on the page, not a blank Home
    property bool loadFailed: false
    function ago(at) {
        var secs = Math.max(0, nowMs / 1000 - at)
        if (secs < 3600) return words.t("home-ago-minutes", { count: Math.max(1, Math.floor(secs / 60)) })
        if (secs < 172800) return words.t("home-ago-hours", { count: Math.floor(secs / 3600) })
        return words.t("home-ago-days", { count: Math.floor(secs / 86400) })
    }
    Timer { interval: 30000; running: true; repeat: true; onTriggered: page.nowMs = Date.now() }

    readonly property real gap: theme.space(4)

    function viewedAt(c) { return c.last_viewed_at ? c.last_viewed_at : 0 }
    function watchedOf(c) { return c.watched !== null && c.watched !== undefined ? c.watched : 0 }
    function droppedOf(c) { return c.list_status === "Dropped" }
    function pausedOf(c) { return c.list_status === "Paused" }

    // Continue: the series to go on with. An episode stopped short of its end comes first,
    // else the series' next episode on disk; a series with neither is caught up and is
    // passed over for the next one.
    // A series counts as started when it was played here or when the tracker says it is
    // being watched with episodes seen, since plenty get watched somewhere else. They are
    // ordered by the later of the last play here and, while an episode is out and unseen,
    // the day that episode arrived: a new episode of a show being followed is the obvious
    // next watch. The hero cycles through all of them and Continue holds them all. At
    // most sixteen series show, out of at most thirty-two read, so one with nothing to go on
    // with takes no place. A dropped one is never among them, and one on hold is left out
    // too: it is on hold for a reason (#1464). A completed one is filed away, except while
    // the core calls it a rewatch: an episode finished before, played again within the
    // week (#1677, `cards::rewatch_since`).
    function rewatchingOf(c) { return c.rewatching === true }
    // The season before this one was finished here, so this is its next episode (#1697)
    function leadInAt(c) { return c.previous_season_finished_at || 0 }
    function startedOf(c) {
        if (c.list_status === "Completed") return page.rewatchingOf(c)
        if (page.droppedOf(c) || page.pausedOf(c)) return false
        if (page.viewedAt(c) > 0 || page.leadInAt(c) > 0) return true
        return page.watchedOf(c) > 0 && (c.list_status === "Watching" || c.list_status === "Repeating")
    }
    function continueAt(c) {
        var fresh = c.watched_state === "Behind" && c.latest_activity_at ? c.latest_activity_at : 0
        return Math.max(page.viewedAt(c), page.leadInAt(c), fresh)
    }
    function pickContinue() {
        var out = []
        var seen = {}
        shelf.forEach(function(c) { seen[c.id] = true })
        var pool = shelf.concat(rewatches.filter(function(c) { return !seen[c.id] }))
        var started = pool.filter(page.startedOf).sort(function(a, b) { return page.continueAt(b) - page.continueAt(a) })
        for (var i = 0; i < started.length && out.length < 16 && i < 32; i++) {
            var c = started[i]
            var r = Door.call("GetSeries", { series: c.id })
            if (r.error) continue
            var d = r.reply.detail
            var eps = d.episodes || []
            // A rewatch saw every episode once already, so one stopped short counts anyway
            var again = page.rewatchingOf(c)
            var partial = null, next = null
            for (var k = 0; k < eps.length; k++) {
                var e = eps[k]
                // Stopped before the outro (85 percent when no outro is known): a stop in
                // the credits is a finished episode, a stop before them is not
                // An episode a torrent is still writing is never what to go on with
                if (e.downloading !== undefined && e.downloading !== null) continue
                if ((!e.watched || again) && e.stopped_short && e.resume && e.resume.duration > 0)
                    partial = e
                if (d.next_up && e.file === d.next_up) next = e
            }
            var ep = partial || next
            if (ep) out.push({ card: c, detail: d, episode: ep, partial: partial !== null })
        }
        return out
    }
    property var continueList: []   // [{ card, detail, episode, partial }]
    // The hero's turn: every series in Continue, one at a time, in Continue's order, so the
    // hero's place is the Continue card at the row's left. Its slides hang off a model of
    // series ids kept in place across reloads (syncHero), so a read that leaves a series in the
    // hero keeps its slide, a crossfade under way and the focus inside it; each slide reads its
    // entry from heroEntries by id, which a reload replaces.
    readonly property var heroList: continueList
    readonly property var heroEntries: {
        var m = {}
        for (var i = 0; i < heroList.length; i++) m[heroList[i].card.id] = heroList[i]
        return m
    }
    ListModel { id: heroIds }
    function syncHero() {
        var want = heroList.map(function(e) { return e.card.id })
        for (var i = heroIds.count - 1; i >= 0; i--)
            if (want.indexOf(heroIds.get(i).sid) < 0) heroIds.remove(i)
        for (var k = 0; k < want.length; k++) {
            var at = -1
            for (var j = k; j < heroIds.count; j++) if (heroIds.get(j).sid === want[k]) { at = j; break }
            if (at < 0) heroIds.insert(k, { sid: want[k] })
            else if (at !== k) heroIds.move(at, k, 1)
        }
        hero.afterSync()
    }
    onHeroListChanged: syncHero()
    readonly property var continueIds: {
        var m = {}
        for (var i = 0; i < continueList.length; i++) m[continueList[i].card.id] = true
        return m
    }

    function reload() {
        var r = Door.call("ListLibrary", { tab: "All", query: "", sort: "LastViewed", direction: "Desc", reveal_hidden: false })
        loadFailed = !!r.error && shelf.length === 0
        // A failed read is not an empty library, whatever the last read said
        if (r.error) { if (loadFailed) libraryEmpty = false; frame.fail(r.error, page.reload); return }
        shelf = r.reply.series
        rewatches = r.reply.rewatching || []
        airingRows = r.reply.airing || []
        var n = r.reply.counts || {}
        // Hidden series are still a library, as Library counts them
        libraryEmpty = (n.all || 0) === 0 && (n.watched || 0) === 0 && (n.hidden || 0) === 0
        continueList = pickContinue()
        nowMs = Date.now()
        syncComingUp()
    }
    // ---- Recommended for you (#779): the recommender's ranking held to one scope, best first.
    // The scope is a Home preference; the core refits after every tracker refresh and says so
    // with RecommendedRefreshed.
    readonly property var recScopes: ["All", "InLibrary", "OnList"]
    readonly property string recScope: Door.preferences.home_recommended || "All"
    property var recommended: null
    readonly property var recList: recommended ? recommended.shows : []
    // Read off the Qt thread: the read parses the whole ranking
    property int recToken: -1
    function loadRecommended() {
        var t = page.recToken = frame.callAsync("ListRecommended", { scope: page.recScope }, function(reply) {
            if (t !== page.recToken) return
            page.recToken = -1
            if (!reply.error) page.recommended = reply.reply.recommended
        }, page)
    }
    Timer { id: recDebounce; interval: 500; onTriggered: page.loadRecommended() }
    function setRecScope(scope) {
        frame.setPrefs({ home_recommended: scope })
    }
    onRecScopeChanged: loadRecommended()
    // A show the library has opens its series; any other opens its own page
    function openShow(s) {
        if (s.owned) frame.go("series", { id: s.owned }, s.title)
        else frame.go("show", { anilist: s.anilist_id }, s.title)
    }
    Timer { id: debounce; interval: 500; onTriggered: page.reload() }
    Connections {
        target: Door
        function onSeriesChanged() { if (!debounce.running) debounce.start(); recDebounce.restart() }
        function onSeriesRemoved() { if (!debounce.running) debounce.start(); recDebounce.restart() }
        function onPreferencesChanged(p) { if (!debounce.running) debounce.start() }
        function onEvent(envelope) { if (envelope.kind === "RecommendedRefreshed") page.loadRecommended() }
        function onTrackersChanged() { recDebounce.restart() }
    }
    Component.onCompleted: {
        // The other computers' libraries are read again on the way in (#1778)
        Door.call("LookAtHosts", {})
        reload()
        loadRecommended()
        // AniList only when the last fit is stale; the fit ends in RecommendedRefreshed
        Door.call("RefreshRecommended", { force: false })
    }

    function playFile(file, title) { if (file) frame.go("player", { file: file }, title) }
    function openSeries(c) { frame.go("series", { id: c.id }, c.title) }

    // ---- The lists. A series in Continue shows in the hero and Continue, nowhere else.
    // Coming up (#1660): recently aired episodes (last 48h, real release time, unwatched),
    // the next 7 days (active days only, with the very next episode highlighted as a
    // spotlight card), and airing series with no scheduled date in this window.
    readonly property string dayKey: Qt.formatDate(new Date(nowMs), "yyyy-MM-dd")
    onDayKeyChanged: if (shelf.length) reload()

    function dropWatched(c, drop) {
        if (c.watched !== null && c.watched !== undefined) return c.watched >= (drop.through || drop.episode)
        return c.watched_state === "CaughtUp"
    }
    // Where an episode stands: "future" until its time, "here" once on disk or watched,
    // "downloading" while a torrent writes it, "overdue" for a predicted drop past its time,
    // and "late" for a real release not yet on disk.
    function dropState(c, drop) {
        if (!drop) return "none"
        if (drop.at * 1000 > nowMs) return "future"
        if (drop.here) return "here"
        var last = drop.through || drop.episode
        if ((c.downloading || []).some(function(d) { return d.number >= drop.episode && d.number <= last })) return "downloading"
        return drop.predicted ? "overdue" : "late"
    }
    function dropEpisodeText(drop) {
        if (!drop) return ""
        var span = words.episodeSpan(drop.episode, drop.through || 0)
        return drop.season && drop.season !== 1 ? words.t("home-tile-season-span", { season: drop.season, span: span }) : span
    }
    // Compact two-part countdown for the Next up spotlight: "8h 47m", "3d 9h", or "24m"
    function countdownCompact(secs) {
        var t = Math.max(0, Math.floor(secs))
        var d = Math.floor(t / 86400), h = Math.floor(t % 86400 / 3600), m = Math.floor(t % 3600 / 60)
        if (d > 0) return [{ n: d, unit: words.t("home-unit-days-short") }, { n: h, unit: words.t("home-unit-hours") }]
        if (h > 0) return [{ n: h, unit: words.t("home-unit-hours") }, { n: m, unit: words.t("home-unit-minutes") }]
        return [{ n: Math.max(1, m), unit: words.t("home-unit-minutes") }]
    }
    function buildComingUp() {
        var nowSec = nowMs / 1000
        var recentFrom = nowSec - 48 * 3600
        var base = new Date(dayKey + "T00:00:00")
        var days = []
        for (var o = 0; o < 7; o++) {
            var dt = new Date(base.getFullYear(), base.getMonth(), base.getDate() + o)
            days.push({
                offset: o,
                today: o === 0,
                name: o === 0 ? words.t("home-today") : Qt.formatDate(dt, words.t("home-weekday-format")),
                shortName: Qt.formatDate(dt, words.t("home-weekday-short-format")),
                date: o === 0 ? Qt.formatDate(dt, words.t("home-day-date-format")) : Qt.formatDate(dt, words.t("home-date-format")),
                from: dt.getTime() / 1000,
                items: [],
                next: null,
                rest: []
            })
        }
        var weekEnd = new Date(base.getFullYear(), base.getMonth(), base.getDate() + 7).getTime() / 1000
        function dayIndexOf(at) {
            if (at < days[0].from || at >= weekEnd) return -1
            for (var k = days.length - 1; k >= 0; k--) if (at >= days[k].from) return k
            return -1
        }
        var recentBySeries = {}
        var later = []
        for (var r = 0; r < airingRows.length; r++) {
            var c = airingRows[r]
            var drops = (c.week_airings || []).slice()
            var n = c.next_airing
            if (n && !drops.some(function(a) { return a.episode === n.episode && (a.season || 1) === (n.season || 1) }))
                drops.push({ episode: n.episode, through: n.through, season: n.season, at: n.at, predicted: n.predicted, here: false })
            // No date yet is only for airing series with neither next_airing nor week_airings
            if (drops.length === 0) {
                later.push(c)
                continue
            }
            for (var j = 0; j < drops.length; j++) {
                var dr = drops[j]
                var st = page.dropState(c, dr)
                if (st === "here" || st === "downloading" || st === "late") {
                    if (dr.at >= recentFrom && !page.dropWatched(c, dr)) {
                        var prev = recentBySeries[c.id]
                        if (!prev || dr.at > prev.drop.at) recentBySeries[c.id] = { card: c, drop: dr, state: st }
                    }
                } else if (st === "overdue") {
                    // A predicted episode past its time and not out yet sits on Today
                    if (!page.dropWatched(c, dr)) {
                        days[0].items.push({ card: c, drop: dr, next: false, state: st, overdue: true })
                    }
                } else if (st === "future") {
                    var k = dayIndexOf(dr.at)
                    if (k >= 0) {
                        days[k].items.push({ card: c, drop: dr, next: false, state: st, overdue: false })
                    }
                }
            }
        }
        var recent = Object.keys(recentBySeries).map(function(id) { return recentBySeries[id] })
            .sort(function(a, b) { return b.drop.at - a.drop.at })
        var totalUpcoming = 0
        var earliest = null
        for (var q = 0; q < days.length; q++) {
            days[q].items.sort(function(a, b) {
                var ao = a.overdue ? 1 : 0, bo = b.overdue ? 1 : 0
                return ao - bo || a.drop.at - b.drop.at
            })
            totalUpcoming += days[q].items.length
            if (!earliest) {
                for (var idx = 0; idx < days[q].items.length; idx++) {
                    if (!days[q].items[idx].overdue) {
                        earliest = { day: q, index: idx, entry: days[q].items[idx] }
                        break
                    }
                }
            }
        }
        if (earliest) {
            var day = days[earliest.day]
            day.next = { card: earliest.entry.card, drop: earliest.entry.drop, state: earliest.entry.state, overdue: false, next: true }
            day.rest = day.items.slice(0, earliest.index).concat(day.items.slice(earliest.index + 1))
        }
        for (var u = 0; u < days.length; u++) {
            if (!days[u].next) days[u].rest = days[u].items
        }
        var rhythm = days.map(function(d) {
            return { offset: d.offset, shortName: d.shortName, today: d.today, hasEpisodes: d.items.length > 0 }
        })
        var activeDays = days.filter(function(d) { return d.items.length > 0 })
        return { recent: recent, rhythm: rhythm, days: activeDays, later: later, totalUpcoming: totalUpcoming }
    }
    // Rebuilt only when the day turns, language changes, or any card field or episode state
    // changes, so the 30s clock ticks update countdowns and relative times in place (#355).
    readonly property string comingUpKey: {
        var c = buildComingUp()
        function pack(list) { return list.map(function(x) { return [x.card, x.drop, x.state] }) }
        return JSON.stringify([
            dayKey,
            words.lang,
            words.generation,
            pack(c.recent),
            c.days.map(function(d) { return [d.offset, d.next ? pack([d.next]) : null, pack(d.rest)] }),
            c.later
        ])
    }
    property var comingUp: ({ recent: [], rhythm: [], days: [], later: [], totalUpcoming: 0 })
    function syncComingUp() { comingUp = buildComingUp() }
    onComingUpKeyChanged: syncComingUp()

    // Series first seen in the library over the last 14 days, newest first. A new episode
    // for an existing series never moves added_at, so airing shows do not jump back here;
    // a series already in Continue stays there rather than repeating below it.
    readonly property var addedList: {
        var since = nowMs / 1000 - 14 * 86400
        return shelf.filter(function(c) {
            return c.added_at && c.added_at >= since
                && (c.episodes_on_disk || 0) > 0
                && !page.continueIds[c.id] && !page.droppedOf(c) && !page.pausedOf(c)
        }).sort(function(a, b) {
            return (b.added_at - a.added_at) || ((b.downloaded_at || 0) - (a.downloaded_at || 0))
        })
    }
    // Only exclude what the Recently added shelf actually shows in its first row so a new
    // library or large batch import does not empty Start something new.
    readonly property var addedIds: {
        var m = {}, shown = addedShelf.shown || []
        for (var i = 0; i < shown.length; i++) m[shown[i].id] = true
        return m
    }
    // Never started, best rated first; series already in Recently added stay there
    readonly property var freshList: {
        var list = shelf.filter(function(c) {
            return !page.continueIds[c.id] && !page.addedIds[c.id] && !page.droppedOf(c) && !page.pausedOf(c)
                && page.viewedAt(c) === 0 && page.watchedOf(c) === 0 && (c.episodes_on_disk || 0) > 0
        })
        return list.sort(function(a, b) { return (b.community_score || 0) - (a.community_score || 0) })
    }
    // On hold, on the tracker or on this device: the ones with an episode on disk to play
    // first, then the one touched here or given a new episode most lately
    function lastTouchOf(c) { return Math.max(page.viewedAt(c), c.latest_activity_at || 0) }
    readonly property var holdList: {
        return shelf.filter(page.pausedOf).sort(function(a, b) {
            var pa = page.toWatchOf(a) > 0 ? 1 : 0, pb = page.toWatchOf(b) > 0 ? 1 : 0
            return pb - pa || page.lastTouchOf(b) - page.lastTouchOf(a)
        })
    }

    // ---- A section heading. Whole or not at all: a heading too narrow for its fact (On
    // hold's split row) drops it rather than running it into the action or the next heading
    component Heading: SectionHead { wholeFact: true }

    // The newest episode number on disk, off the card's code (S02E03, EP 3)
    function newestOnDisk(c) {
        var m = /(\d+(?:\.\d+)?)$/.exec(c.code || "")
        return m ? Number(m[1]) : 0
    }
    // The episodes on disk past the tracker's progress; -1 with no tracker entry
    function toWatchOf(c) {
        if (c.watched === null || c.watched === undefined) return -1
        var n = c.episodes_on_disk || 0, top = newestOnDisk(c)
        return Math.min(n, Math.max(0, top - c.watched))
    }

    // ---- Coming up cards (#1660): every card opens its series page on click.
    // SpotlightCard: the very next episode to air, with its poster fading in on the right,
    // "Next up · HH:mm", a large two-part countdown, title, and episode line.
    component SpotlightCard: Corner {
        id: spot
        objectName: "home-coming-next"
        property var entry: null
        readonly property bool gridStop: true
        readonly property var card: entry ? entry.card : ({})
        readonly property var drop: entry ? entry.drop : null
        readonly property var parts: drop ? page.countdownCompact(drop.at - page.nowMs / 1000) : []
        readonly property color base: theme.bandBase(spotTone.tone, 0.5)
        readonly property color inkAccent: theme.bandAccent(spotTone.tone, base)
        readonly property color ink: "#f4f6f8"
        readonly property color inkDim: Qt.rgba(1, 1, 1, 0.7)
        readonly property real pad: theme.space(4)
        readonly property real artW: Math.round(width * 0.48)
        readonly property real wordsW: width - pad * 2 - artW * 0.3
        readonly property bool hasArt: spotPoster.ready
        height: Math.max(theme.space(45), spotBody.implicitHeight + pad * 2)
        radius: theme.radiusTile
        smoothing: theme.cornerSmoothing
        color: base
        activeFocusOnTab: true
        Keys.onReturnPressed: page.openSeries(card)
        Keys.onEnterPressed: page.openSeries(card)
        Keys.onSpacePressed: page.openSeries(card)
        scale: theme.reducedMotion ? 1 : (sm.pressed ? 0.99 : 1)
        PosterTone { id: spotTone; source: spot.card.poster ? Fmt.fileUrl(spot.card.poster) : "" }
        PosterImage {
            id: spotPoster
            visible: spot.hasArt
            anchors.right: parent.right
            width: spot.artW; height: parent.height
            radius: spot.radius
            smoothing: spot.smoothing
            source: spot.card.poster ? Fmt.fileUrl(spot.card.poster) : ""
        }
        Rectangle {
            visible: spot.hasArt
            anchors.right: parent.right
            width: spot.artW + theme.space(14); height: parent.height
            radius: spot.radius
            antialiasing: true
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: spot.base }
                GradientStop { position: 0.3; color: spot.base }
                GradientStop { position: 0.58; color: Qt.rgba(spot.base.r, spot.base.g, spot.base.b, 0.72) }
                GradientStop { position: 0.85; color: Qt.rgba(spot.base.r, spot.base.g, spot.base.b, 0.16) }
                GradientStop { position: 1.0; color: Qt.rgba(spot.base.r, spot.base.g, spot.base.b, 0.0) }
            }
        }
        Corner {
            z: 2
            anchors.fill: parent
            radius: spot.radius
            smoothing: spot.smoothing
            color: "transparent"
            // Focus draws the hover edge and the one ring outside it
            borderColor: spot.activeFocus || sm.containsMouse ? spot.inkAccent : Qt.rgba(spot.inkAccent.r, spot.inkAccent.g, spot.inkAccent.b, 0.55)
            borderWidth: 1
            FocusRing { shown: spot.activeFocus }
        }
        Column {
            id: spotBody
            x: spot.pad
            y: spot.pad
            width: spot.wordsW
            spacing: theme.space(2)
            Label {
                width: parent.width
                text: {
                    if (!spot.drop) return ""
                    var base = words.t("home-next-up-at", { time: Qt.formatTime(new Date(spot.drop.at * 1000), words.t("home-time-format")) })
                    return spot.drop.predicted ? base + " · " + words.t("home-tile-estimated") : base
                }
                role: "ui"
                font.pointSize: theme.typeSmall
                font.weight: 600
                color: spot.inkAccent
                elide: Text.ElideRight
            }
            Row {
                spacing: theme.space(2)
                Repeater {
                    model: spot.parts
                    Row {
                        required property var modelData
                        spacing: theme.space(0.5)
                        Label {
                            id: fig
                            text: modelData.n
                            role: "display"
                            font.pointSize: theme.typeDisplay * 0.85
                            font.variableAxes: ({ "wdth": 70, "wght": 580 })
                            color: spot.ink
                            font.features: { "tnum": 1 }
                        }
                        Label {
                            anchors.baseline: fig.baseline
                            text: modelData.unit
                            role: "title"
                            font.pointSize: theme.typeNormal
                            color: spot.inkDim
                        }
                    }
                }
            }
            Column {
                width: parent.width
                spacing: theme.space(0.75)
                Label {
                    width: parent.width
                    text: spot.card.title || ""
                    role: "ui"
                    font.pointSize: theme.typeNormal
                    font.weight: 600
                    color: spot.ink
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }
                Label {
                    width: parent.width
                    text: page.dropEpisodeText(spot.drop)
                    role: "ui"
                    font.pointSize: theme.typeSmall
                    color: spot.inkDim
                    elide: Text.ElideRight
                }
            }
        }
        // The card is the Tab stop and draws the ring; this is its pointer
        PressArea {
            id: sm
            anchors.fill: parent
            takesFocus: false
            ring: false
            Accessible.name: spot.card.title || ""
            onActivated: { spot.forceActiveFocus(); page.openSeries(spot.card) }
            onContainsMouseChanged: frame.hoverCard(spot, spot.card, containsMouse)
        }
        Component.onDestruction: frame.hoverCard(spot, null, false)
    }

    // ComingCard: one episode row in Recently aired or a day column of Coming up.
    component ComingCard: Corner {
        id: ctile
        property var entry: ({})
        property bool aired: false
        readonly property bool gridStop: true
        readonly property var card: entry.card || ({})
        readonly property var drop: entry.drop || null
        readonly property string dropSt: entry.state || ""
        readonly property bool overdue: entry.overdue === true
        readonly property bool guessed: !aired && !overdue && !!drop && !!drop.predicted
        readonly property int toWatch: aired ? page.toWatchOf(card) : 0
        objectName: (aired ? "recent-" : "coming-") + (card.id || 0) + (drop ? "-" + drop.episode : "")
        height: Math.max(theme.space(22), cText.implicitHeight + theme.space(5))
        radius: theme.radiusMd
        smoothing: theme.cornerSmoothing
        color: cm.containsMouse ? theme.raised : theme.tile
        // Focus draws the hover edge and the one ring outside it
        borderColor: ctile.activeFocus || cm.containsMouse ? theme.lineStrong : theme.line
        borderWidth: 1
        FocusRing {}
        activeFocusOnTab: true
        Keys.onReturnPressed: page.openSeries(card)
        Keys.onEnterPressed: page.openSeries(card)
        Keys.onSpacePressed: page.openSeries(card)
        PosterImage {
            id: cThumb
            x: theme.space(2.5)
            anchors.verticalCenter: parent.verticalCenter
            height: theme.space(17); width: Math.round(height * 2 / 3)
            radius: theme.radiusSm
            source: ctile.card.poster ? Fmt.fileUrl(ctile.card.poster) : ""
            sourceSize: Qt.size(Math.ceil(cThumb.width * 2), Math.ceil(cThumb.height * 2))
        }
        Column {
            id: cText
            anchors.left: cThumb.right; anchors.leftMargin: theme.space(3)
            anchors.right: parent.right; anchors.rightMargin: theme.space(3)
            anchors.verticalCenter: parent.verticalCenter
            spacing: theme.space(0.75)
            Label {
                width: parent.width
                text: {
                    if (!ctile.drop) return ""
                    if (ctile.aired) {
                        return words.t("home-recently-aired-when", {
                            ago: page.ago(ctile.drop.at),
                            when: Qt.formatDateTime(new Date(ctile.drop.at * 1000), words.t("home-day-time-format"))
                        })
                    }
                    if (ctile.overdue) {
                        return Qt.formatDateTime(new Date(ctile.drop.at * 1000), words.t("home-day-time-format"))
                            + " · " + words.t("home-tile-not-out")
                    }
                    var t = Qt.formatTime(new Date(ctile.drop.at * 1000), words.t("home-time-format"))
                    return ctile.guessed ? t + " · " + words.t("home-tile-estimated") : t
                }
                role: "ledger"
                font.pointSize: theme.typeSmall
                color: ctile.aired ? theme.textDim : ctile.overdue ? theme.red : ctile.guessed ? theme.yellow : theme.text
                elide: Text.ElideRight
            }
            Label {
                width: parent.width
                text: ctile.card.title || ""
                role: "ui"
                font.weight: 600
                color: cm.containsMouse ? theme.accent : theme.text
                elide: Text.ElideRight
            }
            Label {
                width: parent.width
                text: {
                    var ep = page.dropEpisodeText(ctile.drop)
                    if (!ep) return ""
                    if (ctile.aired && ctile.dropSt === "downloading") return ep + " · " + words.t("home-tile-downloading")
                    if (ctile.aired && ctile.dropSt === "late") return ep + " · " + words.t("home-out-not-downloaded")
                    return ctile.aired && ctile.toWatch > 0
                        ? words.t("home-recently-aired-meta", { episode: ep, count: ctile.toWatch })
                        : ep
                }
                role: "ui"
                font.pointSize: theme.typeSmall
                color: ctile.aired && ctile.dropSt === "downloading" ? theme.accent
                     : ctile.aired && ctile.dropSt === "late" ? theme.red
                     : theme.textDim
                elide: Text.ElideRight
            }
        }
        PressArea {
            id: cm
            anchors.fill: parent
            takesFocus: false
            ring: false
            Accessible.name: ctile.card.title || ""
            onActivated: { ctile.forceActiveFocus(); page.openSeries(ctile.card) }
            onContainsMouseChanged: frame.hoverCard(ctile, ctile.card, containsMouse)
        }
        Component.onDestruction: frame.hoverCard(ctile, null, false)
    }

    // NoDateCard: compact card in the bottom No date yet strip.
    component NoDateCard: Corner {
        id: ndCard
        property var card: ({})
        readonly property bool gridStop: true
        objectName: "nodate-" + (card.id || 0)
        height: Math.max(theme.space(18), ndText.implicitHeight + theme.space(4))
        radius: theme.radiusMd
        smoothing: theme.cornerSmoothing
        color: ndm.containsMouse ? theme.raised : theme.tile
        // Focus draws the hover edge and the one ring outside it
        borderColor: ndCard.activeFocus || ndm.containsMouse ? theme.lineStrong : theme.line
        borderWidth: 1
        FocusRing {}
        activeFocusOnTab: true
        Keys.onReturnPressed: page.openSeries(card)
        Keys.onEnterPressed: page.openSeries(card)
        Keys.onSpacePressed: page.openSeries(card)
        PosterImage {
            id: ndThumb
            x: theme.space(2.5)
            anchors.verticalCenter: parent.verticalCenter
            height: theme.space(13); width: Math.round(height * 2 / 3)
            radius: theme.radiusSm
            source: ndCard.card.poster ? Fmt.fileUrl(ndCard.card.poster) : ""
            sourceSize: Qt.size(Math.ceil(ndThumb.width * 2), Math.ceil(ndThumb.height * 2))
        }
        Label {
            id: ndText
            anchors.left: ndThumb.right; anchors.leftMargin: theme.space(3)
            anchors.right: parent.right; anchors.rightMargin: theme.space(3)
            anchors.verticalCenter: parent.verticalCenter
            text: ndCard.card.title || ""
            role: "ui"
            font.weight: 600
            color: ndm.containsMouse ? theme.accent : theme.text
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }
        PressArea {
            id: ndm
            anchors.fill: parent
            takesFocus: false
            ring: false
            Accessible.name: ndCard.card.title || ""
            onActivated: { ndCard.forceActiveFocus(); page.openSeries(ndCard.card) }
            onContainsMouseChanged: frame.hoverCard(ndCard, ndCard.card, containsMouse)
        }
        Component.onDestruction: frame.hoverCard(ndCard, null, false)
    }

    // ---- On hold's card (#1696): the poster small, and beside it how far the show got
    component HoldCard: Corner {
        id: hold
        property var card: ({})
        readonly property bool gridStop: true
        readonly property bool mine: card.my_score !== null && card.my_score !== undefined
        readonly property var score: mine ? card.my_score : card.community_score
        readonly property string reached: card.watched === null || card.watched === undefined
            ? words.t(card.kind === "Movie" ? "card-files" : "count-episodes", { count: card.distinct_episodes || card.episodes_on_disk || 0 })
            : card.total_episodes
                ? words.t(card.total_is_estimate ? "card-watched-of-estimate" : "card-watched-of", { watched: card.watched, total: card.total_episodes })
                : words.t("card-watched", { watched: card.watched })
        objectName: "hold-" + (card.id || 0)
        onActiveFocusChanged: if (!hm.containsMouse) frame.hoverCard(hold, hold.card, activeFocus)
        height: holdArt.height + theme.space(5)
        radius: theme.radiusMd
        smoothing: theme.cornerSmoothing
        color: hm.containsMouse ? theme.raised : theme.tile
        // Focus draws the hover edge and the one ring outside it
        borderColor: activeFocus || hm.containsMouse ? theme.lineStrong : theme.line
        borderWidth: 1
        FocusRing {}
        activeFocusOnTab: true
        Keys.onReturnPressed: page.openSeries(card)
        Keys.onEnterPressed: page.openSeries(card)
        Keys.onSpacePressed: page.openSeries(card)
        PosterImage {
            id: holdArt
            x: theme.space(2.5); y: theme.space(2.5)
            width: theme.space(21); height: Math.round(width * 4 / 3)
            radius: theme.radiusSm
            source: hold.card.poster ? Fmt.fileUrl(hold.card.poster) : ""
        }
        Column {
            anchors.left: holdArt.right; anchors.leftMargin: theme.space(3.5)
            anchors.right: parent.right; anchors.rightMargin: theme.space(3.5)
            anchors.verticalCenter: parent.verticalCenter
            spacing: theme.space(1.5)
            Label {
                width: parent.width
                text: hold.card.title || ""
                role: "title"
                font.pointSize: theme.typeNormal
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }
            Row {
                spacing: theme.space(1.25)
                Label { id: holdReached; text: hold.reached; role: "ledger"; color: theme.textDim }
                Label { visible: holdStar.visible; text: "\u00b7"; role: "ledger"; color: theme.textDim }
                Label { id: holdStar; anchors.baseline: holdReached.baseline; visible: hold.score !== null && hold.score !== undefined; text: "\u2605"; role: "ledger"; color: theme.yellow }
                Label { visible: holdStar.visible; text: holdStar.visible ? words.score(hold.score) : ""; role: "ledger"; color: hold.mine ? theme.accent : theme.textDim }
            }
            // How far it got, the width of the card; nothing when none or all of it was seen
            // and no episode is missing
            Row {
                id: holdBar
                readonly property string codes: hold.card.cubes || ""
                readonly property int fold: Math.max(1, Math.ceil(codes.length * 3 / Math.max(1, width)))
                readonly property int cells: Math.ceil(codes.length / fold)
                width: parent.width
                spacing: cells > 40 ? 1 : 2
                visible: /[wlmet]/.test(codes) && /[^wl]/.test(codes)
                // A folded cell keeps its most urgent episode, so a missing one still shows
                function cell(i) {
                    var run = codes.substr(i * fold, fold)
                    return "emtpgadlwf".split("").find(function (c) { return run.indexOf(c) >= 0 }) || "g"
                }
                Repeater {
                    model: holdBar.visible ? holdBar.cells : 0
                    Rectangle {
                        required property int index
                        readonly property var look: theme.cubeState(holdBar.cell(index))
                        width: (holdBar.width + holdBar.spacing) / holdBar.cells - holdBar.spacing
                        height: theme.space(1.75)
                        radius: Math.max(1, Math.min(width, height) * 0.3)
                        color: look.fill
                        border.width: look.edge === "transparent" ? 0 : 1
                        border.color: look.edge
                    }
                }
            }
        }
        PressArea {
            id: hm
            anchors.fill: parent
            takesFocus: false
            ring: false
            Accessible.name: hold.card.title || ""
            onActivated: { hold.forceActiveFocus(); page.openSeries(hold.card) }
            onContainsMouseChanged: frame.hoverCard(hold, hold.card, containsMouse)
        }
        Component.onDestruction: frame.hoverCard(hold, null, false)
    }

    // ---- A shelf: a heading over a grid of cards
    component Shelf: Column {
        id: shelfBox
        property string heading: ""
        property string fact: ""
        property var list: []
        property real minWidth: theme.posterWidth
        property int maxRows: 0
        property string moreText: words.t("action-see-all")
        signal more()
        readonly property int cols: theme.gridCols(width, minWidth, page.gap)
        readonly property real cardWidth: Math.floor(theme.cellWidth(width, cols, page.gap))
        readonly property var shown: maxRows > 0 ? list.slice(0, cols * maxRows) : list
        visible: list.length > 0
        spacing: theme.space(3)
        Heading {
            text: shelfBox.heading
            fact: shelfBox.fact
            action: Button {
                visible: shelfBox.list.length > shelfBox.shown.length
                text: shelfBox.moreText
                small: true
                flat: true
                onClicked: shelfBox.more()
            }
        }
        Flow {
            width: shelfBox.width
            spacing: page.gap
            Repeater {
                model: shelfBox.shown
                Card {
                    required property var modelData
                    objectName: "card-" + modelData.id   // a --drive target
                    item: modelData
                    posterWidth: shelfBox.cardWidth
                    nowMs: page.nowMs
                    onOpened: page.openSeries(modelData)
                    onPlayed: frame.playNext(modelData.id, modelData.title)
                }
            }
        }
    }

    // ---- Continue (#1033): one card a series, the episode to go on with. A picture from that
    // episode at 16:9 (a plain face where the record has none), how far into it you stopped
    // as a thin bar along its foot, then the show and the episode. A click, Return or Space
    // plays it from where it stopped; the series is in the context menu, from a right click
    // or Shift+F10 / the Menu key on a focused card.
    function episodeLabel(ep) {
        if (!ep) return ""
        var n = words.episodeNumber(ep.number)
        var code = n === null ? "" : ep.season && ep.season > 1 ? words.t("home-card-episode-season", { season: ep.season, number: n })
                                                                 : words.t("home-card-episode", { number: n })
        var t = ep.title ? ep.title.trim() : ""
        return code && t ? words.t("home-card-episode-titled", { episode: code, title: t }) : code || t || words.episodeName("", ep.number)
    }
    function resumeFrac(e) {
        return e && e.partial && e.episode.resume && e.episode.resume.duration > 0 ? Math.min(1, e.episode.resume.position / e.episode.resume.duration) : 0
    }
    function minutesLeft(e) {
        return e && e.partial ? Math.max(1, Math.round((e.episode.resume.duration - e.episode.resume.position) / 60)) : 0
    }
    function playEntry(e) { if (e && e.episode) page.playFile(e.episode.file, e.card.title) }
    component EpisodeCard: Item {
        id: ecard
        property var entry: null
        // The hero's series: lit in the accent while it is up there
        property bool lead: false
        // Wholly inside the row, so the keys stop on it; a card gliding in or out, or one
        // under the right edge's shadow, is passed over
        property bool reachable: true
        readonly property bool gridStop: reachable
        objectName: "continue-" + (card.id || 0)
        readonly property var card: entry ? entry.card : ({})
        readonly property var ep: entry ? entry.episode : null
        // A picture from the episode and nothing else: its still, else a frame from its file.
        // Neither is a plain face, never the show's banner or poster.
        readonly property string art: ep ? (ep.still || ep.frame || "") : ""
        readonly property real frac: page.resumeFrac(entry)
        // 0 at rest, 1 hovered: how far the shade has spread up the picture
        property real spread: em.containsMouse ? 1 : 0
        Behavior on spread { enabled: !theme.reducedMotion; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        height: thumb.height + theme.space(2.5) + text.height
        activeFocusOnTab: reachable
        Keys.onReturnPressed: page.playEntry(entry)
        Keys.onEnterPressed: page.playEntry(entry)
        Keys.onSpacePressed: page.playEntry(entry)
        Accessible.role: Accessible.Button
        Accessible.name: (card.title || "") + ", " + page.episodeLabel(ep)
        Accessible.onPressAction: page.playEntry(entry)
        scale: theme.reducedMotion ? 1 : (em.pressed ? 0.985 : 1)
        Behavior on scale { NumberAnimation { duration: theme.motionFast } }
        Item {
            id: shaded
            visible: false
            width: thumb.width; height: thumb.height
            Image {
                anchors.fill: parent
                // Only once the card's own (asynchronous) load has cached the picture, so this one
                // reads the texture and never decodes on the GUI thread
                source: thumb.ready ? thumb.source : ""
                sourceSize: thumb.sourceSize
                fillMode: Image.PreserveAspectCrop
                smooth: true
                cache: true
            }
            // One gradient the whole way. Hovered, its clear end climbs to the top of the frame and
            // the foot's stops rise to meet it, so the shade spreads over the card rather than a
            // second layer sitting on the first.
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    orientation: Gradient.Vertical
                    GradientStop { position: 0; color: Qt.rgba(0, 0, 0, 0.22 * ecard.spread) }
                    GradientStop { position: 0.66 * (1 - ecard.spread); color: Qt.rgba(0, 0, 0, 0.22 * ecard.spread) }
                    GradientStop { position: 0.83 - 0.3 * ecard.spread; color: Qt.rgba(0, 0, 0, ecard.frac > 0 ? 0.5 : 0.2) }
                    GradientStop { position: 1; color: Qt.rgba(0, 0, 0, ecard.frac > 0 ? 0.92 : 0.4) }
                }
            }
        }
        PosterImage {
            id: thumb
            width: parent.width
            height: Math.round(width * 9 / 16)
            smoothing: theme.cornerSmoothing
            source: ecard.art ? Fmt.fileUrl(ecard.art) : ""
            sourceSize: Qt.size(Math.ceil(thumb.width * 2), Math.ceil(thumb.height * 2))
            // The still and its shade are one picture, clipped to the rounded frame once: a shade
            // drawn as a second rounded layer leaves a bright fringe where both edges are
            // antialiased. Black at the foot, clear a third of the way up, a little deeper
            // while hovered.
            fillItem: thumb.ready ? shaded : null
            Rectangle {
                anchors.centerIn: parent
                width: theme.space(12); height: width; radius: width / 2
                color: Qt.rgba(0, 0, 0, 0.5)
                border.color: Qt.rgba(1, 1, 1, 0.35); border.width: 1
                // Not on a card under the right edge's shadow, where the row's arrow comes up
                opacity: (em.containsMouse && ecard.reachable) || ecard.activeFocus ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: theme.motionNormal } }
                Icon { anchors.centerIn: parent; anchors.horizontalCenterOffset: theme.space(0.25); glyph: "play"; size: theme.space(5); color: "#ffffff" }
            }
            Label {
                visible: ecard.frac > 0
                anchors.right: parent.right; anchors.rightMargin: theme.space(3)
                anchors.bottom: bar.top; anchors.bottomMargin: theme.space(2)
                text: words.t("home-hero-min-left", { count: page.minutesLeft(ecard.entry) })
                role: "ledger"
                color: "#f4f6f8"
            }
            // How far into the episode, along the frame's foot
            Rectangle {
                id: bar
                visible: ecard.frac > 0
                anchors.left: parent.left; anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.margins: theme.space(3)
                height: theme.space(1)
                radius: height / 2
                color: Qt.rgba(1, 1, 1, 0.25)
                Rectangle {
                    width: Math.max(height, parent.width * ecard.frac); height: parent.height
                    radius: height / 2
                    color: theme.accent
                }
            }
        }
        // The frame's edge above the art: the focus ring, the accent ring of the hero's
        // series, the hover line
        Corner {
            anchors.fill: thumb
            radius: thumb.radius
            smoothing: thumb.smoothing
            borderColor: ecard.lead ? theme.accent : em.containsMouse || ecard.activeFocus ? theme.lineStrong : "transparent"
            borderWidth: ecard.lead ? 2 : 1
            Behavior on borderColor { ColorAnimation { duration: theme.motionNormal } }
            FocusRing { shown: ecard.activeFocus }
        }
        Column {
            id: text
            anchors.top: thumb.bottom; anchors.topMargin: theme.space(2.5)
            width: parent.width
            spacing: theme.space(0.5)
            Label {
                width: parent.width
                text: ecard.card.title || ""
                role: "ui"
                font.weight: 600
                color: em.containsMouse || ecard.lead ? theme.accent : theme.text
                elide: Text.ElideRight
            }
            Label {
                width: parent.width
                text: page.episodeLabel(ecard.ep)
                role: "ui"
                font.pointSize: theme.typeSmall
                color: theme.textDim
                elide: Text.ElideRight
            }
        }
        MouseArea {
            id: em
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: { ecard.forceActiveFocus(); page.playEntry(ecard.entry) }
            onContainsMouseChanged: frame.hoverCard(ecard, ecard.card, containsMouse || ecard.activeFocus)
        }
        // The context menu reads the card under the pointer, or the focused one from the keys
        onActiveFocusChanged: if (!em.containsMouse) frame.hoverCard(ecard, ecard.card, activeFocus)
        Component.onDestruction: frame.hoverCard(ecard, null, false)
    }
    // Continue as one row (#1468): as many cards as the width holds, the hero's series at the
    // left and lit. Each step of the hero glides the row one card along; with more series
    // than fit, the row has no ends: the card that leaves at the left comes round again at
    // the right, and a heavy shadow over the right edge says more follow. With all of them in
    // view the row stands still and only the light moves. Nothing in it takes the wheel, so a
    // scroll over it moves the page.
    component ContinueRow: Column {
        id: row
        property var entries: []
        // The hero's place in Continue
        property int lead: 0
        // A card under the pointer or the keyboard's focus holds the hero, as the hero itself does
        readonly property bool held: rowHover.hovered || focusInside
        readonly property bool focusInside: {
            if (!page.keyboardDriven) return false
            for (var f = row.Window.activeFocusItem; f; f = f.parent) if (f === row) return true
            return false
        }
        readonly property real minWidth: theme.space(76)
        readonly property int count: entries.length
        readonly property int cols: theme.gridCols(width, minWidth, page.gap)
        readonly property real cardWidth: Math.floor(theme.cellWidth(width, cols, page.gap))
        readonly property real pitch: cardWidth + page.gap
        readonly property bool loops: count > cols
        // The cards' height, which the track takes, since they sit in it by hand
        property real cardH: 0
        // Where the row stands, counted in cards and never wrapped: `target` is where it is
        // headed and `pos` follows it, between two whole numbers while it glides
        property int target: 0
        property real pos: 0
        function snap() {
            glide.stop()
            target = lead
            pos = lead
        }
        // The card standing at `place` once the row is still, by its index
        function cardAt(place) {
            var n = count
            return n ? cards.itemAt(((target + place) % n + n) % n) : null
        }
        // The focused card's place, or -1 with the focus elsewhere
        function focusedPlace() {
            for (var i = 0; i < cards.count; i++) {
                var c = cards.itemAt(i)
                if (c && c.activeFocus) return Math.round(c.place)
            }
            return -1
        }
        // A step of the hero's glides the row by one. A focused card that would glide out of
        // reach hands the focus to the card that takes its place.
        function follow() {
            if (reloading) return
            if (!loops || count === 0) { snap(); return }
            var at = ((target % count) + count) % count
            var d = ((lead - at) % count + count) % count
            if (d > count / 2) d -= count
            if (d === 0) return
            var had = focusedPlace()
            if (Math.abs(d) !== 1 || theme.reducedMotion) snap()
            else {
                target += d
                glide.from = pos
                glide.to = target
                glide.restart()
            }
            if (had >= 0) {
                var to = cardAt(had)
                if (to) to.forceActiveFocus()
            }
        }
        // A reload rebuilds every card in the new order, so the row snaps to the hero's place
        // once the reload has settled, and a lead change that came with it never glides
        property bool reloading: false
        function settle() { reloading = false; snap() }
        onEntriesChanged: { reloading = true; Qt.callLater(row.settle) }
        onLeadChanged: follow()
        onLoopsChanged: snap()
        // Left and Right walk the cards in the order they stand on screen, which is not their
        // order in the model once the row has come round
        function stepFocus(from, by) {
            if (!loops) return false
            var to = cardAt(Math.round(from.place) + by)
            if (to && to.reachable) to.forceActiveFocus()
            return true
        }
        // Tab and Shift+Tab the same way, leaving the row from its ends for whatever the focus
        // chain holds past the row's first or last card in the model
        function tabFocus(from, by) {
            if (!loops) return false
            var to = cardAt(Math.round(from.place) + by)
            if (to && to.reachable) { to.forceActiveFocus(); return true }
            // Forward from the last reachable card in the model, back from the first
            var edge = null
            for (var i = 0; i < cards.count; i++) {
                var c = cards.itemAt(by > 0 ? i : cards.count - 1 - i)
                if (c && c.reachable) edge = c
            }
            var out = edge ? edge.nextItemInFocusChain(by > 0) : null
            if (out) out.forceActiveFocus(by > 0 ? Qt.TabFocusReason : Qt.BacktabFocusReason)
            return true
        }
        NumberAnimation {
            id: glide
            target: row; property: "pos"
            duration: 380
            easing.type: Easing.InOutCubic
        }
        // Steps the row and the hero together, as the hero's own arrows do
        signal step(int by)
        visible: entries.length > 0
        spacing: theme.space(3)
        HoverHandler { id: rowHover }
        Heading {
            text: words.t("home-continue")
            fact: words.t("home-continue-fact", { count: row.entries.length })
        }
        // The track runs out to the window's edges, so a card glides in from the edge and out
        // past it rather than vanishing at the column's side
        Item {
            id: track
            objectName: "home-continue-track"
            width: row.width
            height: row.count ? row.cardH : 0
            Item {
                id: lane
                x: -scroll.gutter
                y: -theme.space(1)
                width: scroll.width
                height: parent.height + theme.space(2)
                clip: true
                // With more cards than fit the row is a ring, drawn twice round: every card has an
                // echo one lap to the left, so the card before the first is there on the left and
                // the row never shows a gap, whatever number of cards share the width. The echoes
                // only draw while they are in view and take no focus.
                Repeater {
                    id: cards
                    model: row.loops ? row.count * 2 : row.count
                    EpisodeCard {
                        id: slot
                        required property int index
                        readonly property int at: row.count ? index % row.count : 0
                        readonly property bool echo: index >= row.count
                        entry: echo && !visible ? null : row.entries[at]
                        width: row.cardWidth
                        Accessible.ignored: echo
                        lead: at === ((row.lead % Math.max(1, row.count)) + Math.max(1, row.count)) % Math.max(1, row.count)
                        // Its place counted in cards from the row's left
                        readonly property real place: {
                            if (!row.loops) return index
                            var n = row.count, d = ((at - row.target) % n + n) % n
                            return d - (row.pos - row.target) - (echo ? n : 0)
                        }
                        x: scroll.gutter + place * row.pitch
                        y: theme.space(1)
                        visible: x + width > 0 && x < lane.width
                        // Inside the row, never an echo
                        reachable: !echo && place > -0.01 && place < row.cols - 0.99
                        Keys.onLeftPressed: function(event) { event.accepted = row.stepFocus(slot, -1) }
                        Keys.onRightPressed: function(event) { event.accepted = row.stepFocus(slot, 1) }
                        Keys.onTabPressed: function(event) { event.accepted = row.tabFocus(slot, 1) }
                        Keys.onBacktabPressed: function(event) { event.accepted = row.tabFocus(slot, -1) }
                        onHeightChanged: if (index === 0) row.cardH = height
                        Component.onCompleted: if (index === 0) row.cardH = height
                    }
                }
                // The row's two edge buttons, while it loops (more cards lie on both sides, the row
                // being a ring). The hitbox comes first and is invisible: the row's full height,
                // from the row's edge in to just past the button, and no further, so the cards
                // beside it stay cards. The user is clicking the button, which only has a bigger
                // target: the pointer anywhere in the hitbox hovers and presses the button. A
                // click steps the row and the hero together. Behind it a light shade, which takes
                // no clicks, marks the edge; the poster under it stays easy to see.
                Repeater {
                    model: ["left", "right"]
                    Item {
                        id: edge
                        required property string modelData
                        readonly property bool leftSide: modelData === "left"
                        visible: row.loops
                        z: 4
                        anchors.left: leftSide ? parent.left : undefined
                        anchors.right: leftSide ? undefined : parent.right
                        width: scroll.gutter + Math.round(row.cardWidth * 0.3)
                        height: parent.height
                        Rectangle {
                            anchors.fill: parent
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, edge.leftSide ? 0.8 : 0) }
                                GradientStop { position: 0.45; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.3) }
                                GradientStop { position: 1; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, edge.leftSide ? 0 : 0.8) }
                            }
                        }
                        Item {
                            id: hit
                            objectName: "home-continue-" + edge.modelData
                            readonly property real size: theme.space(10)
                            readonly property real inset: scroll.gutter + theme.space(3)
                            readonly property real padIn: theme.space(2)
                            anchors.left: edge.leftSide ? parent.left : undefined
                            anchors.right: edge.leftSide ? undefined : parent.right
                            anchors.top: parent.top
                            anchors.bottom: parent.bottom
                            width: inset + size + padIn
                            // The button reacts to the pointer anywhere in the hitbox, as if it
                            // were the one hovered or pressed. It stands at rest whenever the row
                            // loops, so the way on is always in sight (#1798); hover lights it.
                            readonly property bool lit: zoneArea.containsMouse
                            readonly property bool down: zoneArea.pressed
                            readonly property bool engaged: lit
                            Rectangle {
                                id: btn
                                x: edge.leftSide ? hit.inset : hit.width - hit.inset - width
                                y: Math.round(row.cardWidth * 9 / 32 + theme.space(1) - height / 2)
                                width: hit.size; height: width; radius: width / 2
                                color: Qt.rgba(0, 0, 0, hit.engaged ? 0.7 : 0.4)
                                border.color: Qt.rgba(1, 1, 1, hit.engaged ? 0.6 : 0.2); border.width: 1
                                // A little bigger while the pointer is on it; a press takes it back in
                                property real grip: theme.reducedMotion ? 1 : hit.down ? 0.92 : hit.engaged ? 1.12 : 1
                                Behavior on grip { NumberAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                scale: grip
                                Behavior on color { ColorAnimation { duration: 120 } }
                                Icon {
                                    anchors.centerIn: parent
                                    glyph: edge.leftSide ? "chevron-left" : "chevron-right"
                                    size: theme.space(5)
                                    color: hit.engaged ? "#ffffff" : "#d8dce2"
                                }
                            }
                            // No Tab stop: the hero's own arrows step the row from the keys
                            PressArea {
                                id: zoneArea
                                anchors.fill: parent
                                anchors.margins: 0
                                takesFocus: false
                                ring: false
                                Accessible.name: words.t(edge.leftSide ? "home-hero-previous" : "home-hero-next")
                                onActivated: row.step(edge.leftSide ? -1 : 1)
                            }
                        }
                    }
                }
            }
        }
    }

    RecommendedHover {
        id: recHover
        onOpened: function(s) { page.openShow(s) }
    }
    Connections { target: scroll; function onContentYChanged() { recHover.close() } }

    PageScroll {
        id: scroll
        anchors.fill: parent
        visible: !page.libraryEmpty

        // ---- The hero (#1464, #1468): the Continue series one at a time, every one in the same
        // shape. The show's backdrop (#1475) runs to the window's edges under a quiet scrim and
        // fades into the page (with none, its poster blurred in its place); low on it sit the poster,
        // the logo or the title, the episode, two lines of the show's synopsis and the two
        // actions. The poster is a picture and nothing more: playing is the button's job and
        // Continue's. A show with no logo makes its poster the larger centre piece, the title
        // beside it. The arrows step through the series, and Continue steps with them; after a
        // stretch with no input it moves on by itself, slowly, and never while the pointer is
        // on it or on Continue. Each step crossfades.
        Item {
            id: hero
            objectName: "home-hero"
            visible: count > 0
            // Under the rest of the column, so the art can run up behind the page's head
            z: -1
            width: parent.width
            readonly property int count: heroIds.count
            // The series shown and the one fading out under it, by id, so a reload that moves
            // them in the list moves nothing on screen; `index` is the shown one's place, for
            // the steps and for Continue's row
            property int shownId: -1
            property int prevId: -1
            property int index: 0
            property real fade: 1
            // The poster's height, one size for every show; a short window gives the hero
            // less, so Continue still shows under it. A show with a logo fits its words into
            // the same height, the logo's top on the poster's top.
            readonly property real frameH: Math.round(Math.min(theme.space(85), page.height * 0.325))
            // The poster drops out on a narrow window, the words keep the width
            readonly property bool framed: width >= theme.space(200)
            readonly property real topPad: Math.round(Math.max(theme.space(10), Math.min(theme.space(26), page.height * 0.09)))
            readonly property real tail: theme.space(2)
            // How far the backdrop runs on below the hero, behind the head and the top of Continue,
            // which rise into the end of its fade
            readonly property real reach: theme.space(14)
            // The tallest slide sets the height, so a step never moves Continue
            readonly property real contentH: {
                var h = framed ? frameH : 0
                for (var i = 0; i < slides.count; i++) {
                    var s = slides.itemAt(i)
                    if (s) h = Math.max(h, s.blockH)
                }
                return Math.ceil(h)
            }
            height: visible ? topPad + contentH + tail : 0
            function indexOf(id) {
                for (var i = 0; i < heroIds.count; i++) if (heroIds.get(i).sid === id) return i
                return -1
            }
            // After a reload: the series shown stays shown, and a fade under way runs on, unless
            // its series left the list
            function afterSync() {
                if (indexOf(shownId) < 0) {
                    fadeIn.stop()
                    fade = 1
                    prevId = -1
                    shownId = heroIds.count ? heroIds.get(0).sid : -1
                }
                if (prevId >= 0 && indexOf(prevId) < 0) prevId = -1
                index = Math.max(0, indexOf(shownId))
            }
            // A step asked for while a crossfade runs waits for it to end, so the picture never
            // jumps from a half faded slide
            property int pendingId: -1
            function show(i) {
                if (count < 2) return
                i = (i % count + count) % count
                var id = heroIds.get(i).sid
                lastInput = Date.now()
                if (fadeIn.running) { pendingId = id === shownId ? -1 : id; return }
                if (id === shownId) return
                // Focus on the outgoing slide goes to the incoming one's button, since the
                // outgoing slide is disabled and would drop it
                var old = slides.itemAt(index)
                var refocus = false
                for (var f = hero.Window.activeFocusItem; f; f = f.parent) if (f === old) { refocus = true; break }
                prevId = shownId
                shownId = id
                index = i
                if (refocus) slides.itemAt(i).focusResume()
                if (theme.reducedMotion) { fadeIn.stop(); fade = 1; prevId = -1 }
                else fadeIn.restart()
            }
            NumberAnimation {
                id: fadeIn
                target: hero; property: "fade"
                from: 0; to: 1
                duration: 900
                easing.type: Easing.InOutQuad
                onFinished: {
                    hero.prevId = -1
                    var next = hero.indexOf(hero.pendingId)
                    hero.pendingId = -1
                    if (next >= 0) hero.show(next)
                }
            }
            // On by itself every eight seconds. A pointer resting on the steps or on a Continue
            // card holds it, and so does keyboard focus on the hero or Continue, since the
            // next turn would move what the keys are on; a hero scrolled away or a hidden
            // window waits. Any step and a scroll start the eight seconds again; a hold only pauses them.
            readonly property int idleMs: 8000
            property real lastInput: Date.now()
            readonly property bool focusInside: {
                if (!page.keyboardDriven) return false
                for (var f = hero.Window.activeFocusItem; f; f = f.parent) if (f === hero) return true
                return false
            }
            readonly property bool held: stepperHover.hovered || focusInside || continueRow.held
            Connections { target: scroll; function onContentYChanged() { hero.lastInput = Date.now() } }
            // The lit pill in the steps fills over the eight seconds; full, the hero steps on.
            // A few steps a second, not an animation: the pill is a few pixels wide, so each
            // step moves it under a pixel and reads as a smooth fill, while an idle Home draws
            // five frames a second instead of one every vsync.
            property real progress: 0
            property real cycleStart: Date.now()
            readonly property bool windowShown: Window.visibility !== Window.Hidden && Window.visibility !== Window.Minimized
            readonly property bool cycling: count > 1 && page.visible && windowShown && !held && scroll.contentY < hero.height
            function restartCycle() { cycleStart = Date.now(); progress = 0 }
            onLastInputChanged: restartCycle()
            // A hold freezes the lit pill where it is and letting go carries on from there; a step
            // or a scroll is what starts the eight seconds again
            onCyclingChanged: if (cycling) cycleStart = Date.now() - progress * idleMs
            Timer {
                interval: 200
                repeat: true
                running: hero.cycling
                onTriggered: {
                    var p = (Date.now() - hero.cycleStart) / hero.idleMs
                    if (p >= 1) { hero.show(hero.index + 1); hero.restartCycle() }
                    else hero.progress = p
                }
            }

            Repeater {
                id: slides
                model: heroIds
                Item {
                    id: slide
                    required property int sid
                    required property int index
                    readonly property var entry: page.heroEntries[sid] || null
                    readonly property bool current: sid === hero.shownId
                    readonly property bool leaving: sid === hero.prevId
                    // Only what is on screen, or next up either way, holds its art in memory
                    readonly property bool loaded: current || leaving
                        || (hero.count > 1 && (index === (hero.index + 1) % hero.count || index === (hero.index - 1 + hero.count) % hero.count))
                    readonly property var c: entry ? entry.card : ({})
                    readonly property var d: entry ? entry.detail : null
                    readonly property var ep: entry ? entry.episode : null
                    // The layout follows the record alone, so a logo that is slow or fails to
                    // load never moves anything
                    readonly property bool hasLogo: !!(d && d.logo)
                    readonly property real posterH: hero.frameH
                    // With a logo the words take the poster's height whatever the window;
                    // without one, the words' own height
                    readonly property real blockH: Math.max(hero.framed || hasLogo ? posterH : 0, hasLogo ? 0 : lower.implicitHeight)
                    // The core's pick (#1475): the wider of the show's background and its
                    // banner, else nothing and the poster wash below
                    readonly property string backdrop: d && d.backdrop ? d.backdrop : ""
                    readonly property string poster: c.poster || ""
                    function focusResume() { resumeButton.forceActiveFocus() }
                    // The incoming slide fades in over the outgoing one, which stays whole
                    // under it, so the art never dips to the page between the two
                    z: current ? 2 : leaving ? 1 : 0
                    opacity: current || leaving ? 1 : 0
                    enabled: current
                    width: hero.width
                    height: hero.height
                    PosterTone { id: tone; source: slide.loaded && slide.poster ? Fmt.fileUrl(slide.poster) : "" }
                    readonly property color bandBase: theme.bandBase(tone.tone, slide.poster ? 0.5 : 0.25)
                    readonly property color inkAccent: theme.bandAccent(tone.tone, bandBase)
                    readonly property color ink: "#f4f6f8"
                    readonly property color inkDim: Qt.rgba(1, 1, 1, 0.72)

                    Item {
                        id: back
                        x: -scroll.gutter
                        y: -(hero.y + theme.space(7))
                        width: scroll.width
                        height: hero.height - y + hero.reach
                        clip: true
                        opacity: slide.current ? hero.fade : 1
                        // Faded as one picture, or the scrims would fade apart from the art
                        layer.enabled: opacity < 1
                        readonly property bool hasArt: art.visible || soft.visible
                        Rectangle { anchors.fill: parent; color: slide.bandBase }
                        Image {
                            id: art
                            visible: slide.backdrop !== "" && status === Image.Ready
                            anchors.fill: parent
                            source: slide.loaded && slide.backdrop ? Fmt.fileUrl(slide.backdrop) : ""
                            // Decoded at the width it is drawn, not the picture's own
                            sourceSize.width: Math.ceil(back.width * Screen.devicePixelRatio)
                            fillMode: Image.PreserveAspectCrop
                            // A banner strip keeps its top; a 16:9 background crops about its middle
                            verticalAlignment: slide.d && slide.backdrop === slide.d.banner ? Image.AlignTop : Image.AlignVCenter
                            asynchronous: true
                        }
                        // No backdrop: the poster, decoded tiny and drawn large, so it reads as
                        // its colours and nothing sharp
                        Image {
                            id: soft
                            visible: slide.backdrop === "" && slide.poster !== "" && status === Image.Ready
                            anchors.fill: parent
                            source: slide.loaded && slide.backdrop === "" && slide.poster ? Fmt.fileUrl(slide.poster) : ""
                            sourceSize: Qt.size(12, 18)
                            fillMode: Image.PreserveAspectCrop
                            smooth: true
                            opacity: 0.8
                            asynchronous: true
                        }
                        Rectangle { visible: back.hasArt; anchors.fill: parent; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.35) }
                        Rectangle {
                            visible: back.hasArt
                            anchors.fill: parent
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.7) }
                                GradientStop { position: 0.5; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.3) }
                                GradientStop { position: 0.85; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0) }
                            }
                        }
                        Rectangle {
                            id: fade
                            anchors.fill: parent
                            readonly property real start: Math.max(0.05, (hero.topPad - theme.space(24) - back.y) / back.height)
                            readonly property real solid: Math.min(0.98, (hero.topPad + hero.contentH + hero.reach * 0.7 - back.y) / back.height)
                            gradient: Gradient {
                                GradientStop { position: 0; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0) }
                                GradientStop { position: fade.start; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0) }
                                GradientStop { position: fade.start + (fade.solid - fade.start) * 0.5; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.6) }
                                GradientStop { position: fade.solid; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, back.hasArt ? 0.97 : 1) }
                                GradientStop { position: 1; color: theme.bg }
                            }
                        }
                    }

                    Item {
                        anchors.fill: parent
                        // The outgoing words clear quickly, so two never read on top of each other
                        opacity: slide.current ? hero.fade : Math.max(0, 1 - hero.fade * 2)
                        layer.enabled: opacity > 0 && opacity < 1

                        // No poster: the show's name is its logo, else its title. The words end
                        // on the hero's foot line. With a logo they span the frame's height: the
                        // logo fills what the lines under it leave, its top on the frame's top.
                        Item {
                            id: wordsBox
                            x: 0
                            height: slide.hasLogo ? hero.contentH : lower.implicitHeight
                            y: hero.topPad + hero.contentH - height
                            width: hero.width - x

                            // The logo, from its top left corner, sized by area so a long slim
                            // logo and a tall stacked one carry the same weight, never past
                            // the room the words leave
                            Item {
                                id: logoArea
                                visible: slide.hasLogo
                                width: parent.width
                                height: Math.max(0, wordsBox.height - lower.implicitHeight - theme.space(3))
                                readonly property bool logoShown: logo.status === Image.Ready
                                // Latched per source: showing the title changes this item's height, so the
                                // logo's decode size and reloads it; without the latch that reload would
                                // clear `failed`, hide the title and start over
                                property url failedSource: ""
                                readonly property bool failed: failedSource.toString() !== "" && failedSource === logo.source
                                readonly property real ratio: logoShown ? logo.implicitWidth / Math.max(1, logo.implicitHeight) : 1
                                readonly property real logoW: Math.round(Math.min(Math.sqrt(theme.space(64) * theme.space(64) * ratio), width, height * ratio))
                                Image {
                                    id: logo
                                    objectName: slide.current ? "home-hero-logo" : ""
                                    visible: logoArea.logoShown
                                    width: logoArea.logoW
                                    height: Math.round(logoArea.logoW / logoArea.ratio)
                                    source: slide.loaded && slide.hasLogo ? Fmt.fileUrl(slide.d.logo) : ""
                                    // Decoded no taller than the room, so its own shape still reads
                                    sourceSize: Qt.size(0, Math.ceil(logoArea.height * Screen.devicePixelRatio))
                                    fillMode: Image.PreserveAspectFit
                                    horizontalAlignment: Image.AlignLeft
                                    verticalAlignment: Image.AlignTop
                                    asynchronous: true
                                    onStatusChanged: if (status === Image.Error) logoArea.failedSource = source
                                    smooth: true
                                    mipmap: true
                                    // Hover lifts it a touch, so it reads as the link it is
                                    scale: theme.reducedMotion ? 1 : logoMouse.pressed ? 0.98 : logoMouse.containsMouse ? 1.02 : 1
                                    transformOrigin: Item.TopLeft
                                    Behavior on scale { NumberAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                }
                                // A pointer shortcut to Open series, which is the keyboard's way
                                // in, so this is no Tab stop
                                PressArea {
                                    id: logoMouse
                                    visible: logoArea.logoShown
                                    width: logo.paintedWidth
                                    height: logo.paintedHeight
                                    takesFocus: false
                                    ring: false
                                    onActivated: page.openSeries(slide.c)
                                    Accessible.name: words.t("home-hero-open", { title: slide.c.title || "" })
                                }
                            }

                            Column {
                                id: lower
                                anchors.bottom: parent.bottom
                                width: parent.width
                                spacing: theme.space(3)
                                // The title, only where there is no logo (or its picture failed
                                // to load): the logo is the name, shown once
                                Label {
                                    id: titleLabel
                                    objectName: slide.current ? "home-hero-title" : ""
                                    visible: !slide.hasLogo || logoArea.failed
                                    width: parent.width
                                    text: slide.c.title || ""
                                    role: "display"
                                    font.pointSize: theme.typeDisplay * (hero.framed ? 1.2 : 1)
                                    // Hover turns it to the accent, so it reads as the link it is
                                    color: titleMouse.containsMouse ? slide.inkAccent : slide.ink
                                    Behavior on color { ColorAnimation { duration: theme.motionFast } }
                                    wrapMode: Text.Wrap
                                    maximumLineCount: 2
                                    elide: Text.ElideRight
                                    lineHeight: 0.92
                                    // A pointer shortcut to Open series, which is the keyboard's
                                    // way in, so this is no Tab stop
                                    PressArea {
                                        id: titleMouse
                                        width: Math.min(titleLabel.implicitWidth, titleLabel.width)
                                        height: parent.height
                                        takesFocus: false
                                        ring: false
                                        onActivated: page.openSeries(slide.c)
                                        Accessible.name: words.t("home-hero-open", { title: slide.c.title || "" })
                                    }
                                }
                                // The episode, then what the show is about, the same two lines
                                // for every show
                                Column {
                                    width: parent.width
                                    spacing: theme.space(1.5)
                                    Label {
                                        objectName: slide.current ? "home-hero-episode" : ""
                                        width: parent.width
                                        text: page.episodeLabel(slide.ep)
                                        role: "title"
                                        font.pointSize: theme.typeNormal * 1.15
                                        color: slide.ink
                                        elide: Text.ElideRight
                                    }
                                    Label {
                                        objectName: slide.current ? "home-hero-synopsis" : ""
                                        readonly property string body: slide.d && slide.d.synopsis ? slide.d.synopsis.split(/\n\s*\n/)[0].trim() : ""
                                        visible: body !== ""
                                        width: Math.min(parent.width, theme.space(170))
                                        text: body
                                        role: "ui"
                                        color: slide.inkDim
                                        wrapMode: Text.Wrap
                                        maximumLineCount: 2
                                        elide: Text.ElideRight
                                    }
                                }
                                // The actions keep clear of the steps on the same row at the
                                // right; with no room for both they wrap, Open series under
                                // Continue
                                Flow {
                                    width: parent.width - (stepper.visible ? stepper.width + theme.space(6) : 0)
                                    spacing: theme.space(2.5)
                                    Button {
                                        id: resumeButton
                                        objectName: slide.current ? "home-resume" : ""
                                        // The top of the page's vertical key order: Down from here
                                        // lands on the first card, Up from the first row comes back
                                        readonly property bool gridStop: slide.current
                                        primary: true
                                        tint: slide.inkAccent
                                        icon: "play"
                                        // One wording for every show, whether the episode was
                                        // stopped partway or not started yet
                                        readonly property var number: slide.ep ? words.episodeNumber(slide.ep.number) : null
                                        text: !slide.ep ? "" : number === null ? words.t("series-play-continue")
                                              : words.t("series-play-continue-episode", { number: number })
                                        onClicked: page.playEntry(slide.entry)
                                    }
                                    Button {
                                        ghost: true
                                        icon: "layers"
                                        msg: "action-open-series"
                                        onClicked: page.openSeries(slide.c)
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // The steps on the actions' row, at the page's right edge: a turning strip of dots,
            // two either side of the shown series' pill, which fills until the next. A step
            // slides the strip along: the dot leaving fades out behind, a new one fades in ahead.
            Item {
                id: stepper
                objectName: "home-hero-steps"
                visible: hero.count > 1
                z: 3
                anchors.right: parent.right
                y: hero.topPad + hero.contentH - height
                width: strip.width
                height: theme.space(4)
                // The keyboard's way to step the hero: Tab here, Left and Right step
                activeFocusOnTab: visible
                Keys.onLeftPressed: hero.show(hero.index - 1)
                Keys.onRightPressed: hero.show(hero.index + 1)
                Accessible.role: Accessible.Slider
                Accessible.name: { var s = slides.itemAt(hero.index); return s && s.c ? s.c.title || "" : "" }
                Accessible.onIncreaseAction: hero.show(hero.index + 1)
                Accessible.onDecreaseAction: hero.show(hero.index - 1)
                // The one ring, round the strip with room to breathe
                Item {
                    anchors.centerIn: strip
                    width: strip.width + theme.space(4); height: strip.height + theme.space(3)
                    readonly property real radius: height / 2
                    FocusRing { shown: stepper.activeFocus }
                }
                // The shown series counted without wrapping, so a step from the last to the
                // first still slides forward
                property int along: 0
                property int lastIndex: 0
                property int lastId: -1
                Component.onCompleted: { lastIndex = hero.index; lastId = hero.shownId }
                property real pos: along
                Behavior on pos { enabled: !theme.reducedMotion; NumberAnimation { duration: 380; easing.type: Easing.OutCubic } }
                Connections {
                    target: hero
                    function onIndexChanged() {
                        // A reload renumbers the list under the same series: nothing stepped
                        if (hero.shownId === stepper.lastId) { stepper.lastIndex = hero.index; return }
                        var n = Math.max(1, hero.count)
                        var d = ((hero.index - stepper.lastIndex) % n + n) % n
                        if (d > n / 2) d -= n
                        stepper.lastIndex = hero.index
                        stepper.lastId = hero.shownId
                        stepper.along += d
                    }
                }
                // How many dots either side: two, fewer when there are not enough series
                readonly property int reach: hero.count >= 5 ? 2 : Math.floor((hero.count - 1) / 2)
                readonly property real dotW: theme.space(2)
                readonly property real pillW: theme.space(9)
                readonly property real gap: theme.space(3.5)
                HoverHandler { id: stepperHover }

                Item {
                    id: strip
                    anchors.verticalCenter: parent.verticalCenter
                    width: stepper.pillW + stepper.reach * 2 * stepper.gap + stepper.dotW
                    height: stepper.dotW
                    Repeater {
                        id: dots
                        model: 7
                        Item {
                            id: dot
                            required property int index
                            readonly property int at: Math.floor(stepper.pos) + index - 3
                            // How far from the middle, in steps, while the strip slides
                            readonly property real dist: at - stepper.pos
                            readonly property real near: Math.max(0, 1 - Math.abs(dist))
                            readonly property real side: Math.max(-1, Math.min(1, dist))
                            readonly property real edge: stepper.reach + 0.5
                            width: stepper.dotW + (stepper.pillW - stepper.dotW) * near
                            height: stepper.dotW
                            x: strip.width / 2 + dist * stepper.gap + side * (stepper.pillW - stepper.dotW) / 2 - width / 2
                            opacity: Math.max(0, Math.min(1, edge - Math.abs(dist))) * (0.45 + 0.55 * near)
                            visible: opacity > 0
                            Rectangle {
                                anchors.fill: parent
                                radius: height / 2
                                color: Qt.rgba(1, 1, 1, stripArea.hoverAt === dot.at && dot.near < 0.5 ? 0.6 : 0.3)
                            }
                            // The lit pill fills toward the next turn; with reduced motion it
                            // stands full
                            Rectangle {
                                visible: dot.near > 0.5
                                height: parent.height
                                width: theme.reducedMotion ? parent.width : Math.max(height, parent.width * hero.progress)
                                radius: height / 2
                                color: "white"
                            }
                        }
                    }
                }
                // One pointer area over the whole strip, the control height tall: a click goes to
                // the dot nearest the pointer, so the dots' targets meet with no overlap and no
                // gap between them (#1798). The strip is the Tab stop; Left and Right step it.
                PressArea {
                    id: stripArea
                    anchors.centerIn: strip
                    width: strip.width + stepper.gap
                    height: Math.max(strip.height, theme.hitMin)
                    takesFocus: false
                    ring: false
                    Accessible.ignored: true
                    // The step the dot nearest `px` stands for, counted from where the strip is
                    // headed, not where it is while it still slides
                    function atNear(px) {
                        var best = null, bestD = 1e9, sx = px - (width - strip.width) / 2
                        for (var i = 0; i < dots.count; i++) {
                            var d = dots.itemAt(i)
                            if (!d || !d.visible) continue
                            // To the dot's nearest edge, 0 on the dot itself, so the wide lit
                            // pill keeps every click that lands on it
                            var dd = Math.max(0, d.x - sx, sx - (d.x + d.width))
                            if (dd < bestD) { bestD = dd; best = d }
                        }
                        return best ? best.at : stepper.along
                    }
                    readonly property var hoverAt: containsMouse ? atNear(mouseX) : null
                    cursorShape: containsMouse && hoverAt !== stepper.along ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onActivated: { var by = atNear(mouseX) - stepper.along; if (by !== 0) hero.show(hero.index + by) }
                }
            }
        }

        Item { width: 1; height: hero.visible ? theme.space(1) : 0 }

        // ---- Continue: every series with an episode to go on with, the hero's among them (#719),
        // stepping along with the hero (#1468)
        ContinueRow {
            id: continueRow
            objectName: "home-continue"
            width: parent.width
            entries: page.continueList
            lead: hero.index
            onStep: function(by) { hero.show(hero.index + by) }
        }
        Item { width: 1; height: continueRow.visible ? theme.space(4) : 0 }

        // ---- Coming up (#1660): pinned Recently aired (last 48h), a 7-day schedule of active
        // days with a Next up spotlight and clickable rhythm strip, and a compact No date yet
        // strip below a divider.
        Column {
            id: comingUpBox
            objectName: "home-coming-up"
            readonly property var cal: page.comingUp
            readonly property bool hasRecent: cal.recent.length > 0
            readonly property bool hasDays: cal.days.length > 0
            readonly property bool hasLater: cal.later.length > 0
            readonly property real colW: theme.space(80)
            readonly property real colGap: theme.space(5)
            readonly property real dividerGap: theme.space(5)
            visible: hasRecent || hasDays || hasLater
            width: parent.width
            spacing: theme.space(4)

            // Header: "Coming up", count chip, 7-day rhythm strip, and Feed / Airing actions
            Item {
                id: comingHeader
                width: parent.width
                height: theme.space(12)
                Row {
                    id: comingHeaderLeft
                    anchors.left: parent.left
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: theme.space(2)
                    spacing: theme.space(3)
                    Label {
                        id: comingTitle
                        msg: "home-coming-up-title"
                        role: "display"
                        font.pointSize: theme.typeHeading
                        font.variableAxes: ({ "wdth": 70, "wght": 420 })
                    }
                    Corner {
                        visible: comingUpBox.cal.totalUpcoming > 0
                        anchors.verticalCenter: comingTitle.verticalCenter
                        width: countChipLabel.implicitWidth + theme.space(5)
                        height: countChipLabel.implicitHeight + theme.space(2)
                        radius: theme.radiusSm
                        color: theme.tile
                        borderColor: theme.line
                        borderWidth: 1
                        Label {
                            id: countChipLabel
                            anchors.centerIn: parent
                            text: words.t("count-episodes", { count: comingUpBox.cal.totalUpcoming })
                            role: "ui"
                            font.pointSize: theme.typeSmall
                            color: theme.textDim
                        }
                    }
                }
                Row {
                    id: comingHeaderRight
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: theme.space(1.5)
                    spacing: theme.space(4)
                    Row {
                        id: rhythmStrip
                        objectName: "home-coming-rhythm"
                        anchors.verticalCenter: parent.verticalCenter
                        visible: comingUpBox.hasDays
                            && comingHeaderLeft.width + comingActions.width + implicitWidth + theme.space(10) <= comingHeader.width
                        spacing: theme.space(4)
                        Repeater {
                            model: comingUpBox.cal.rhythm
                            Item {
                                id: rhythmDay
                                required property var modelData
                                objectName: "home-coming-day-" + modelData.offset
                                width: Math.max(rhythmLabel.implicitWidth, theme.space(7))
                                height: rhythmCol.implicitHeight
                                Column {
                                    id: rhythmCol
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    spacing: theme.space(1.25)
                                    Label {
                                        id: rhythmLabel
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: rhythmDay.modelData.shortName
                                        role: "ui"
                                        font.pointSize: theme.typeSmall
                                        font.weight: rhythmDay.modelData.today ? 600 : 400
                                        color: rhythmDay.modelData.today ? theme.text
                                             : rhythmDay.modelData.hasEpisodes ? theme.textDim : theme.textFaint
                                    }
                                    Rectangle {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        width: theme.space(1.25); height: width; radius: width / 2
                                        opacity: rhythmDay.modelData.hasEpisodes ? 1 : 0
                                        color: rhythmDay.modelData.today ? theme.accent : theme.textFaint
                                    }
                                }
                            }
                        }
                    }
                    Rectangle {
                        visible: rhythmStrip.visible
                        anchors.verticalCenter: parent.verticalCenter
                        width: 1
                        height: theme.space(4)
                        color: theme.line
                    }
                    Row {
                        id: comingActions
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: theme.space(2)
                        // The feed left the rail (#1012): its way in sits here beside Coming up
                        Button {
                            objectName: "home-coming-feed"
                            flat: true; small: true
                            msg: "home-coming-feed"
                            icon: "rss"
                            onClicked: frame.nav.openRail("feed", frame.leavingScroll())
                        }
                        Button {
                            objectName: "home-coming-airing"
                            flat: true; small: true
                            msg: "home-coming-airing"
                            icon: "chevron-right"
                            onClicked: frame.go("airing")
                        }
                    }
                }
                Rectangle {
                    anchors.left: parent.left; anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    height: 1
                    color: theme.line
                }
            }

            // Main row: the Recently aired column, a divider, and a column per day. Nothing in here
            // scrolls: days past the width wrap under the first ones, and the page grows
            Item {
                id: comingBody
                readonly property bool gridBoard: true
                visible: comingUpBox.hasRecent || comingUpBox.hasDays
                width: parent.width
                // Too narrow for a day beside Recently aired: the days go under it
                readonly property bool stacked: recentCol.visible
                    && width - recentCol.width - comingUpBox.dividerGap * 2 - 1 < theme.space(60)
                height: Math.max(recentCol.visible ? recentCol.implicitHeight : 0,
                                 scheduleArea.visible ? scheduleArea.y + scheduleArea.height : 0)

                Column {
                    id: recentCol
                    objectName: "home-coming-recent"
                    readonly property bool gridLane: true
                    visible: comingUpBox.hasRecent
                    width: Math.min(comingUpBox.colW, comingBody.width)
                    spacing: theme.space(3)
                    Column {
                        width: parent.width
                        spacing: theme.space(2)
                        Item {
                            width: parent.width
                            height: Math.max(recentTitleRow.implicitHeight,
                                             dayCols.count > 0 && dayCols.itemAt(0) ? dayCols.itemAt(0).headerTopH : 0)
                            Row {
                                id: recentTitleRow
                                spacing: theme.space(2)
                                Label {
                                    msg: "home-recently-aired"
                                    role: "title"
                                    font.pointSize: theme.typeNormal
                                    font.weight: 600
                                    color: theme.text
                                }
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: theme.space(1.75); height: width; radius: width / 2
                                    color: theme.green
                                }
                            }
                        }
                        Rectangle { width: parent.width; height: 1; color: theme.line }
                    }
                    Column {
                        width: parent.width
                        spacing: theme.space(2.5)
                        Repeater {
                            model: comingUpBox.cal.recent
                            ComingCard {
                                required property var modelData
                                width: parent.width
                                entry: modelData
                                aired: true
                            }
                        }
                    }
                }

                Rectangle {
                    visible: recentCol.visible && scheduleArea.visible && !comingBody.stacked
                    x: recentCol.width + comingUpBox.dividerGap
                    width: 1
                    height: comingBody.height
                    color: theme.line
                }

                Item {
                    id: scheduleArea
                    visible: comingUpBox.hasDays
                    x: recentCol.visible && !comingBody.stacked ? recentCol.width + comingUpBox.dividerGap * 2 + 1 : 0
                    y: comingBody.stacked ? recentCol.implicitHeight + comingUpBox.colGap : 0
                    width: Math.max(0, comingBody.width - x)
                    height: scheduleRow.implicitHeight

                    Flow {
                        id: scheduleRow
                        width: parent.width
                        spacing: comingUpBox.colGap
                        Repeater {
                            id: dayCols
                            model: comingUpBox.cal.days
                            Column {
                                required property var modelData
                                objectName: "home-coming-col-" + modelData.offset
                                readonly property bool gridLane: true
                                readonly property real headerTopH: dayHeaderTop.implicitHeight
                                width: Math.min(comingUpBox.colW, scheduleRow.width)
                                spacing: theme.space(3)
                                Column {
                                    width: parent.width
                                    spacing: theme.space(2)
                                    Column {
                                        id: dayHeaderTop
                                        width: parent.width
                                        spacing: theme.space(0.5)
                                        Label {
                                            width: parent.width
                                            text: modelData.name
                                            role: "title"
                                            font.pointSize: theme.typeNormal
                                            font.weight: 600
                                            color: theme.text
                                            elide: Text.ElideRight
                                        }
                                        Label {
                                            width: parent.width
                                            text: modelData.date
                                            role: "ui"
                                            font.pointSize: theme.typeSmall
                                            color: theme.textDim
                                            elide: Text.ElideRight
                                        }
                                    }
                                    Rectangle {
                                        width: parent.width
                                        height: modelData.today ? 2 : 1
                                        color: modelData.today ? theme.text : theme.line
                                    }
                                }
                                Column {
                                    width: parent.width
                                    spacing: theme.space(2.5)
                                    SpotlightCard {
                                        visible: !!modelData.next
                                        width: parent.width
                                        entry: modelData.next
                                    }
                                    Repeater {
                                        model: modelData.rest
                                        ComingCard {
                                            required property var modelData
                                            width: parent.width
                                            entry: modelData
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Bottom strip: No date yet
            Column {
                objectName: "home-coming-nodate"
                visible: comingUpBox.hasLater
                width: parent.width
                spacing: theme.space(3)
                Rectangle {
                    visible: comingBody.visible
                    width: parent.width
                    height: 1
                    color: theme.line
                }
                Label {
                    msg: "home-no-date-yet"
                    role: "ui"
                    font.pointSize: theme.typeSmall
                    color: theme.textDim
                }
                Flow {
                    width: parent.width
                    spacing: theme.space(3)
                    Repeater {
                        model: comingUpBox.cal.later
                        NoDateCard {
                            required property var modelData
                            width: Math.min(theme.space(76), parent.width)
                            card: modelData
                        }
                    }
                }
            }
        }
        Item { width: 1; height: comingUpBox.visible ? theme.space(4) : 0 }

        Shelf {
            id: addedShelf
            objectName: "home-added"
            width: parent.width
            heading: words.t("home-added")
            fact: page.addedList.length ? words.t("home-added-fact", { count: page.addedList.length }) : ""
            list: page.addedList
            maxRows: 1
            onMore: frame.go("library")
        }
        Item { width: 1; height: page.addedList.length ? theme.space(4) : 0 }

        Shelf {
            objectName: "home-fresh"
            width: parent.width
            heading: words.t("home-fresh")
            fact: words.t("home-fresh-fact", { count: page.freshList.length })
            list: page.freshList
            maxRows: 1
            onMore: frame.go("library", { arrange: "WatchState", box: "Not started" }) // i18n: none
        }
        Item { width: 1; height: page.freshList.length ? theme.space(4) : 0 }

        // ---- On hold: one row of wide cards
        Column {
            id: holdBox
            objectName: "home-on-hold"
            width: parent.width
            spacing: theme.space(3)
            visible: page.holdList.length > 0
            readonly property int cols: theme.gridCols(width, theme.space(76), page.gap)
            readonly property var shown: page.holdList.slice(0, cols)
            Heading {
                text: words.t("home-on-hold")
                fact: words.t("home-on-hold-fact", { count: page.holdList.length })
                action: Button {
                    visible: page.holdList.length > holdBox.shown.length
                    msg: "action-see-all"
                    small: true
                    flat: true
                    onClicked: frame.go("library", { arrange: "WatchState", box: "On hold" }) // i18n: none
                }
            }
            Flow {
                width: parent.width
                spacing: page.gap
                Repeater {
                    model: holdBox.shown
                    HoldCard {
                        required property var modelData
                        width: Math.floor(theme.cellWidth(holdBox.width, holdBox.cols, page.gap))
                        card: modelData
                    }
                }
            }
        }
        Item { width: 1; height: holdBox.visible ? theme.space(4) : 0 }
        Rectangle {
            visible: recBox.visible && (holdBox.visible || page.freshList.length > 0)
            width: parent.width; height: 1
            color: theme.line
        }

        // ---- Recommended for you (#779): ranked from the user's own list, best first. The
        // switch picks what the row holds: every show still to watch, only what the library
        // has, or only what is on a list. Holding the pointer on a tile opens its hover card.
        Column {
            id: recBox
            objectName: "home-recommended"
            width: parent.width
            spacing: theme.space(3)
            visible: Door.preferences.browse_show_recommended !== false && !!page.recommended && page.recommended.counts.all > 0
            readonly property int cols: theme.gridCols(width, theme.posterWidth, page.gap)
            readonly property real cardWidth: Math.floor(theme.cellWidth(width, cols, page.gap))
            readonly property var shown: page.recList.slice(0, cols)
            readonly property var counts: page.recommended ? page.recommended.counts : ({ all: 0, in_library: 0, on_list: 0 })
            Heading {
                text: words.t("home-recommended")
                action: Row {
                    spacing: theme.space(3)
                    Seg {
                        objectName: "home-rec-scope"
                        anchors.verticalCenter: parent.verticalCenter
                        small: true
                        accessibleName: words.t("home-recommended-scope")
                        options: [{ text: words.t("home-recommended-all"), name: "all", count: recBox.counts.all },
                                  { text: words.t("home-recommended-in-library"), name: "library", count: recBox.counts.in_library },
                                  { text: words.t("home-recommended-on-list"), name: "list", count: recBox.counts.on_list }]
                        index: Math.max(0, page.recScopes.indexOf(page.recScope))
                        onPicked: function(i) { page.setRecScope(page.recScopes[i]) }
                    }
                    Button {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: page.recList.length > recBox.shown.length
                        msg: "action-see-all"
                        small: true
                        flat: true
                        onClicked: frame.go("recommended", {})
                    }
                }
            }
            Flow {
                width: recBox.width
                spacing: page.gap
                visible: recBox.shown.length > 0
                Repeater {
                    model: recBox.shown
                    RecommendedCard {
                        id: recTile
                        required property var modelData
                        objectName: "rec-" + modelData.anilist_id
                        rec: modelData
                        posterWidth: recBox.cardWidth
                        onOpened: { recHover.close(); page.openShow(modelData) }
                        onRested: function(on) { on ? recHover.enter(recTile, modelData) : recHover.leave(recTile) }
                    }
                }
            }
            // The scope has nothing left: say so, with the way back to All
            Row {
                objectName: "home-rec-none"
                visible: recBox.shown.length === 0
                spacing: theme.space(3)
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    msg: "recommended-nothing-left-title"
                    role: "ui"
                    color: theme.textDim
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    msg: "home-recommended-all"
                    small: true
                    flat: true
                    onClicked: page.setRecScope("All")
                }
            }
        }
    }

    // ---- No library yet: the same empty state as Library, and no rows (#1006)
    // Centred in the room above the tracker nudge, so the two never meet; on a window too
    // short for both, the nudge steps aside (#1107)
    LibraryEmpty {
        id: homeEmpty
        objectName: "home-empty"
        visible: page.libraryEmpty
        anchors.horizontalCenter: parent.horizontalCenter
        readonly property real room: nudge.shown ? nudge.y - theme.space(4) : page.height
        y: Math.max(0, (room - height) / 2)
    }
    EmptyState {
        objectName: "home-failed"
        anchors.centerIn: parent
        visible: page.loadFailed && !page.libraryEmpty
        icon: "circle-alert"
        title: words.t("home-failed-title")
        Button { msg: "action-try-again"; icon: "refresh-cw"; primary: true; onClicked: page.reload() }
    }
    // A new install has no library to hold the tracker nudge, so the empty Home carries it
    TrackerNudge {
        id: nudge
        objectName: "home-tracker-nudge"
        readonly property bool shown: page.libraryEmpty && wanted && homeEmpty.height + theme.space(8) <= y
        visible: shown
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        // Over the update island when the two share the page's right side, never under it (#1093)
        readonly property bool underIsland: frame.islandReach > 0 && x + width > page.width - frame.islandReach
        anchors.bottomMargin: underIsland ? Math.max(theme.space(10), frame.islandRise + theme.space(4)) : theme.space(10)
        width: Math.min(parent.width - theme.space(16), theme.space(220))
        height: implicitHeight
    }
}
