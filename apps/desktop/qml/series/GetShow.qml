// The show view on the Downloads page: how a show, or a feed for it, gets added. Opening a
// show never downloads anything. The band says what the show is and what the library has;
// "Available sources" lists the providers (anirss's endpoints), each saying whether it can
// answer now without asking it anything; clicking one fetches what it has for this show.
// Its releases open as a grid: one row per release group and quality, one cube per episode,
// under the library's own row so the gaps line up. Clicking a group picks its releases for
// every episode the library lacks, and Ctrl-clicking one adds them to the picks from other
// groups; clicking a cube picks or drops one, and that includes an
// episode the library already has: picking one asks to replace it, and the plan then carries a
// "Replace current episodes" switch, off by default. The plan at the right says what Get will
// do, and whether new episodes will follow. When the show has torrents moving, a Downloading
// section above all of this says what, from where, how far along, and lets you stop or cancel
// them or have them fetched in order.
//
// The page owns the searches and the actions (DownloadsPage.getShow*); this view draws them
// and reports clicks.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    // { title, query, poster, cubes, total, seriesId, status, format, year, nextAiring, airing }
    property var show: null
    // This show's torrents from the page's poll, to tell downloading from on disk
    property var torrents: []
    property var endpoints: []
    // name -> { state: "idle" | "searching" | "done" | "error", items, facts, error, label, elapsed }
    property var results: ({})
    property string active: ""
    property var sourceOn: function(name) { return true }
    property bool acting: false
    // The torrent client by name, for what Get says while it sends
    property string clientName: words.t("get-show-the-client")
    // Set when a Get went through; it clears the picks and is not drawn
    property string actionLine: ""
    property string actionError: ""
    // The core's own words behind actionError, for Details, and the button that fixes it
    property string actionErrorDetail: ""
    property string actionFixLabel: ""
    property var actionRetry: null
    property real nowMs: Date.now()
    signal back()
    signal fetch(string name)
    signal sourceToggled(string name, bool on)
    signal checkSources()
    signal openList(string name)
    signal getAndFollow(var plan)
    // Stop, start or reorder a torrent of this show; the page runs it (Door.controlTorrents)
    signal control(string hash, string action)
    // What a torrent's buttons wait on ("Stop", "Start", "Cancel", or ""), from the page
    property var busyOf: function(hash) { return "" }
    // The page asks before it cancels, and moves what the torrent wrote to the trash
    signal cancelTorrent(Item anchor, var torrent)
    // The same for every torrent in the Downloading list at once
    signal controlAll(var hashes, string action)
    signal cancelAll(Item anchor, var torrents)

    implicitHeight: body.implicitHeight

    readonly property real planWidth: theme.space(88)
    readonly property real colGap: theme.space(6)
    readonly property bool wide: width > theme.space(220)
    readonly property bool inLibrary: !!show && show.seriesId >= 0
    // Plan to watch (#734): the show has an AniList id, and the tracker has not taken it yet
    readonly property bool canPlan: !!show && show.anilistId > 0
    property bool planned: false

    // ---- The library's row and the episode count the grid runs to
    readonly property var libCodes: show && show.cubes ? String(show.cubes).split("") : []
    readonly property var current: active !== "" && results[active] ? ofShow(results[active]) : null
    // The source to ask first while none has been asked (#1004): the first that is on, which
    // for one that starts on demand means running (`sourceOn`). Its button is the primary one.
    readonly property string suggested: {
        if (active !== "") return ""
        for (var i = 0; i < endpoints.length; i++) if (sourceOn(endpoints[i].name)) return endpoints[i].name
        return ""
    }
    readonly property bool askFirst: suggested !== ""
    readonly property bool searchingNow: !!current && current.state === "searching"
    // ---- Only the releases that name this show. A search matches a release group as well
    // as a title ("Naruto" finds Naruto-Kun.Hu's One Piece), so a release must carry at
    // least half of the show's words outside its leading [group]. Nor may it be another
    // season of the show: "Season 04" is not the first season's. The core's
    // releases::grid::of_show and releases::facts::season_said read both the same way, with
    // the same patterns, and the two are kept alike.
    // One word list per name; a release passes on any of them
    function wordsOf(names) {
        var stop = { the: 1, and: 1, season: 1, part: 1, movie: 1 }
        return names.map(function(q) { return String(q).toLowerCase().split(/[^a-z0-9]+/).filter(function(w) { return w.length >= 3 && !stop[w] }) })
                    .filter(function(ws) { return ws.length > 0 })
    }
    readonly property var showWords: show ? wordsOf(show.queries && show.queries.length ? show.queries : [show.query || show.title || ""]) : []
    // The show's own names, without the synonyms a search hit searches by: what its season
    // is read from, so it reads the same opened from the library or from a search
    readonly property var ownNames: show ? (show.names && show.names.length ? show.names : (show.queries || []).concat([show.title || ""])) : []
    readonly property var ownWords: wordsOf(ownNames)
    // The season one of the show's own names states (2nd Season, Season 4, S2), else null
    readonly property var statedSeason: {
        for (var i = 0; i < ownNames.length; i++) { var s = seasonSaid(ownNames[i]); if (s.season !== null) return s.season }
        return null
    }
    // What a title or a name says of its season outside an SxxEyy marker: { season, words,
    // span }. The first season it states, unless that is the near end of a span (Season 1-4,
    // S01 - S04, Season 1 ~ 3, S1+S2, Season 1 & 2). A spaced dash and a padded number after
    // it is an episode (Season 2 - 03), one unpadded digit past a season written in words a
    // span's far end (Season 1 - 4), past a code the episode (S2 - 7). No number after a
    // season named in words is one (The Final Season 05), and a range after Complete Season
    // is episodes (Complete Season 01-12).
    function seasonSaid(title) {
        var text = String(title || ""), m
        var re = /\b(?:season\s*([0-9]{1,2})|([0-9]{1,2})(?:st|nd|rd|th)\s+season|s([0-9]{1,2}))\b/gi
        while ((m = re.exec(text)) !== null) {
            var before = text.slice(0, m.index)
            if (m[1] !== undefined && /\b(?:final|last)\s+$/i.test(before)) continue
            if (/(?:season\s*|\bs)[0-9]{1,2}\s*(?:[-~+&]|and\s)\s*$/i.test(before)) continue
            var next = /^(\s*)(?:([-~+&])|and\s)(\s*)((?:season|s)\s*)?([0-9]{1,2})(?:[^0-9]|$)/i
            var after = text.slice(m.index + m[0].length)
            if (m[1] !== undefined && /\bcomplete\s+$/i.test(before) && next.test(after)) continue
            var season = parseInt(m[1] !== undefined ? m[1] : (m[2] !== undefined ? m[2] : m[3]), 10)
            var words = m[3] === undefined
            var n = next.exec(after)
            if (n) {
                var spaced = n[1] !== "" || n[3] !== ""
                if (n[4] !== undefined || n[2] !== "-" || !spaced || (words && n[5].length === 1 && parseInt(n[5], 10) > season))
                    return { season: null, words: false, span: true }
            }
            return { season: season, words: words, span: false }
        }
        return { season: null, words: false, span: false }
    }
    // Whether a release title writes its season out (Season 04, 4th Season), as AniList's
    // names number seasons, rather than as a code (S04E01, S2), which follows the TV listings
    function seasonInWords(title) {
        return !/\bS([0-9]{1,2})\s?E([0-9]{1,4}(?:\.[0-9])?)(?:v[0-9])?\b/i.test(String(title || "")) && seasonSaid(title).words
    }
    // Whether a name hints at a season statedSeason cannot read: a number that is not a year,
    // a roman numeral (a lone I, V or X only ending the name: "That Time I Got Reincarnated"),
    // a capital letter or a sequel's marks on its last word (Railgun S, Gintama', Gintama.,
    // Usagi Desu ka??, Saibou!!), one ? or ! with more of the name after it (Kokurasetai?
    // Tensai-tachi), a word such as Part or Final, or a non-Latin season mark. One ? or !
    // ending a name is none: first seasons end in one (Is the Order a Rabbit?, Cells at Work!)
    function seasonHint(name) {
        var text = String(name || "")
        return /[0-9]/.test(text.replace(/\b(?:19|20)[0-9]{2}\b/g, " "))
            || /\b(?:II|III|IV|VI|VII|VIII|IX|XI|XII)\b/.test(text)
            || /\s[A-Z][^A-Za-z0-9]*$/.test(text)
            || /[A-Za-z0-9](?:[!?]{2,}|['’′″°]+)(?:[^A-Za-z0-9]|$)|[A-Za-z0-9][!?]\s+[A-Za-z0-9]|[A-Za-z0-9]\.\s*$/.test(text)
            || /\b(?:season|part|cour|final|zoku|second|third|fourth|fifth|sequel)\b/i.test(text)
            || /[第期季기]|ภาค|ซีซั่น|сезон/i.test(text)
    }
    // Whether one of the show's names carries a subtitle after its first ": " or " - " that
    // may name a later season by its arc (Kimetsu no Yaiba: Yuukaku-hen, Kaguya-sama wa
    // Kokurasetai: Ultra Romantic): one whose words no name without a subtitle carries. One
    // that repeats another name (Demon Slayer: Kimetsu no Yaiba) names nothing; a colon in a
    // word (Re:Zero) or a dash on one (-Starting Life in Another World-) leads none in
    function namesAPart(names) {
        var sub = /^.*?(?::\s+|\s-\s+)(\S.*)$/
        var plain = wordsOf(names.filter(function(n) { return !sub.test(String(n || "")) }))
        return names.some(function(n) {
            var m = sub.exec(String(n || ""))
            if (!m) return false
            var ws = wordsOf([m[1]])
            return ws.length > 0 && !plain.some(function(p) { return ws[0].every(function(w) { return p.indexOf(w) >= 0 }) })
        })
    }
    // A release title's words: lower case, without its leading [group], spaced at either end
    function titleWords(title) { return " " + String(title || "").toLowerCase().replace(/^\s*\[[^\]]*\]/, "").replace(/[^a-z0-9]+/g, " ") + " " }
    // Whether the release `title`, `f` its facts, is another season of the show. Against a
    // season the show's own names state, a release writing another out in words is; a code
    // (S03E01) follows the TV listings, which number some seasons otherwise, and stays. A
    // show whose names state none is taken for its first season only when nothing says
    // otherwise: it is an AniList entry, 52 episodes at most (a longer run's releases cut
    // seasons of their own), none of its names hints at a season or carries a subtitle that
    // may name one (namesAPart), and the release carries every word of one of them. A later
    // season known by its arc's name (Yuukaku-hen, Ultra Romantic) keeps its releases. The
    // season is the facts' (a code), else the one the title writes out
    function anotherSeason(title, f) {
        if (!show) return false
        var season = f && f.season !== null && f.season !== undefined ? f.season : seasonSaid(title).season
        if (season === null) return false
        if (statedSeason !== null) return season !== statedSeason && seasonInWords(title)
        if (season === 1 || !(show.anilistId > 0) || !(show.total > 0 && show.total <= 52)) return false
        if (ownNames.some(function(n) { return seasonHint(n) }) || namesAPart(ownNames)) return false
        var t = titleWords(title)
        return ownWords.some(function(ws) { return ws.every(function(w) { return t.indexOf(" " + w) >= 0 }) })
    }
    // A sequel's roman numeral as a word of its own, upper case (Clevatess II), else null. A
    // lone I, V or X is as often a word and never counts. grid.rs `numeral` is the same
    function numeral(word) {
        var map = { II: 2, III: 3, IV: 4, VI: 6, VII: 7, VIII: 8, IX: 9, XI: 11, XII: 12 }
        return Object.prototype.hasOwnProperty.call(map, word) ? map[word] : null
    }
    function rawWords(name) { return String(name || "").split(/[^A-Za-z0-9]+/).filter(function(w) { return w.length > 0 }) }
    // The season a name's numeral states (Clevatess II: Majuu no Ou to ... is the second) and
    // the words before it, which name the show itself; a name with none gives all its words
    function numeralOf(name) {
        var ws = rawWords(name)
        for (var i = 1; i < ws.length; i++) if (numeral(ws[i]) !== null) return { words: ws.slice(0, i), season: numeral(ws[i]) }
        return { words: ws, season: null }
    }
    // The season the show's own names state, in words or by a numeral
    readonly property var ownSeason: {
        if (statedSeason !== null) return statedSeason
        for (var i = 0; i < ownNames.length; i++) { var s = numeralOf(ownNames[i]).season; if (s !== null) return s }
        return null
    }
    // The names a sequel's numeral may follow, as words: each own name cut before its
    // numeral (Clevatess from "Clevatess II: Majuu no Ou to ..."), and each cut before its
    // subtitle (Mushoku Tensei from "Mushoku Tensei: Isekai Ittara Honki Dasu")
    readonly property var numeralNames: {
        var out = [], seen = {}
        for (var i = 0; i < ownNames.length; i++) {
            var name = String(ownNames[i] || "")
            var m = /^(.*?)(?::\s+|\s-\s+)\S/.exec(name)
            var cuts = m ? [name, m[1]] : [name]
            for (var j = 0; j < cuts.length; j++) {
                var ws = numeralOf(cuts[j]).words, k = ws.join(" ").toLowerCase()
                if (ws.length && !seen[k]) { seen[k] = true; out.push(ws) }
            }
        }
        return out
    }
    // The season a release states by a numeral right after one of those names, outside its
    // leading [group]: "[Grp] Clevatess II - 01" is the second season of the show named
    // Clevatess. Only the name's first place counts, so a pack of both seasons (Clevatess +
    // Clevatess II) states none
    function releaseNumeral(title) {
        var ws = rawWords(String(title || "").replace(/^\s*\[[^\]]*\]/, ""))
        for (var i = 0; i < numeralNames.length; i++) {
            var name = numeralNames[i]
            for (var at = 0; at + name.length <= ws.length; at++) {
                var same = true
                for (var k = 0; k < name.length && same; k++) same = ws[at + k].toLowerCase() === name[k].toLowerCase()
                if (same) { var n = at + name.length < ws.length ? numeral(ws[at + name.length]) : null; if (n !== null) return n; break }
            }
        }
        return null
    }
    // A numeral right after the show's name is AniList's own way of naming a sequel, which
    // keeps it an entry of its own: the first season, naming none, is season 1
    function numberedOther(title) {
        if (!show || !(show.anilistId > 0)) return false
        var n = releaseNumeral(title)
        return n !== null && n !== (ownSeason !== null ? ownSeason : 1)
    }
    function namesShow(title) {
        if (!showWords.length) return true
        var t = titleWords(title)
        return showWords.some(function(ws) {
            var hit = ws.filter(function(w) { return t.indexOf(" " + w) >= 0 }).length
            return hit >= Math.ceil(ws.length / 2)
        })
    }
    function ofShow(r) {
        if (!r || !r.items) return r
        var items = [], facts = []
        for (var i = 0; i < r.items.length; i++) if (namesShow(r.items[i].title) && !numberedOther(r.items[i].title) && !anotherSeason(r.items[i].title, r.facts[i])) { items.push(r.items[i]); facts.push(r.facts[i]) }
        if (items.length === r.items.length) return r
        var out = {}
        for (var k in r) out[k] = r[k]
        out.items = items; out.facts = facts; out.dropped = r.items.length - items.length
        return out
    }
    readonly property int total: {
        var t = show && show.total > 0 ? show.total : libCodes.length
        // A finished show's own count is the count: a stray number in a release name
        // (Naruto - 1080 something) must not stretch the grid past the last episode
        // (an episode a torrent is actually fetching still counts)
        if (show && show.total > 0 && !show.airing) {
            var fixed = show.total
            for (var x in inFlight) fixed = Math.max(fixed, Number(x))
            return Math.min(fixed, 2000)
        }
        if (current && current.items) for (var i = 0; i < current.facts.length; i++) {
            var f = current.facts[i]
            if (f && !f.batch && f.episode !== null && f.episode !== undefined && f.episode === Math.floor(f.episode)) t = Math.max(t, f.episode)
            if (f && f.batch && f.last_episode) t = Math.max(t, f.last_episode)
            var inside = f && f.batch && !f.first_episode ? contentsOf(current.items[i]) : null
            if (inside && inside.length) t = Math.max(t, inside[inside.length - 1])
        }
        // A show made from a torrent has no count of its own: its torrent's episodes are the count
        for (var k in inFlight) t = Math.max(t, Number(k))
        return Math.min(t, 2000)
    }
    // Episode number to how far along its torrent is, for every episode a torrent of this
    // show carries and has not finished; a batch is read file by file
    readonly property var inFlight: {
        var out = {}
        for (var i = 0; i < torrents.length; i++) {
            var t = torrents[i]
            if ((t.progress || 0) >= 1) continue
            var files = t.files || []
            if (files.length) {
                for (var j = 0; j < files.length; j++) {
                    var f = files[j], n = f.episode
                    if (n === null || n === undefined || n !== Math.floor(n) || f.priority === 0) continue
                    out[n] = f.progress || 0
                }
            } else if (t.episode !== null && t.episode !== undefined) out[t.episode] = t.progress || 0
        }
        return out
    }
    // The torrents of this show that have not finished, in episode order
    function stoppedState(t) { var st = String(t.state || ""); return st.indexOf("paused") === 0 || st.indexOf("stopped") === 0 }
    readonly property var activeTorrents: torrents.filter(function(t) { return (t.progress || 0) < 1 })
        .sort(function(a, b) { return root.firstEpisode(a) - root.firstEpisode(b) || String(a.name || "").localeCompare(String(b.name || "")) })
    // The lowest episode a torrent carries, from the page, so Activity orders the same way
    property var firstEpisode: function(t) { return 1e9 }
    readonly property var runningTorrents: activeTorrents.filter(function(t) { return !root.stoppedState(t) })
    readonly property bool downloading: Object.keys(inFlight).some(function(n) { return inFlight[n] < 1 })
    readonly property int downloadingCount: Object.keys(inFlight).filter(function(n) { return inFlight[n] < 1 }).length
    // The episodes with a file here, from the card. The cubes mark one watched elsewhere as
    // watched with no file here, so with this list only what is in it counts as had (#156).
    // The same rule as the core's releases::grid::library, which the phone uses; keep the two
    // alike.
    readonly property var here: show && show.here ? show.here : null
    readonly property int lastHere: here && here.length ? here[here.length - 1] : 0
    readonly property var library: {
        var out = []
        for (var n = 1; n <= total; n++) {
            var c = n <= libCodes.length ? libCodes[n - 1] : "g"
            if ((c === "w" || c === "l") && here && here.indexOf(n) < 0) c = n < lastHere ? "m" : "g"
            var p = inFlight[n]
            if (p !== undefined && c !== "w" && c !== "l") c = p >= 1 ? "d" : "t"
            out.push(c)
        }
        return out
    }
    readonly property var libraryFills: library.map(function(c, i) { var p = root.inFlight[i + 1]; return p === undefined ? null : p })
    // Had: on disk, or on its way (a torrent already carries it). A had episode can still be
    // picked, on purpose, to replace it; the automatic picks never take one.
    function have(n) { var c = library[n - 1]; return c === "d" || c === "l" || c === "w" || c === "t" }
    function onTheWay(n) { return library[n - 1] === "t" }

    // ---- The active provider's releases as rows: group and quality, best-seeded per episode.
    // A batch is a row of its own: one torrent that lights every episode it names (all of
    // them when it names none, a season pack), picked and dropped as one.
    function seedsOf(item) { return item && item.seeders !== null && item.seeders !== undefined ? item.seeders : -1 }
    // ---- What a batch with no range in its title holds, counted from its torrent's file
    // list by the core: link -> { state: "queued" | "asking" | "done", episodes, files, videos, folders, extras }
    property var contents: ({})
    property var inspectQueue: []
    property var inspectInFlight: ({})
    readonly property int inspectConcurrency: 4
    // Keyed by the link as the core answers it, trimmed
    function linkOf(item) { return item && item.link ? String(item.link).trim() : "" }
    function contentsRecord(item) { var c = item && root.contents[linkOf(item)]; return c && c.state === "done" ? c : null }
    function contentsOf(item) { var c = contentsRecord(item); return c ? c.episodes : null }
    function isInspecting(link) {
        var c = link && root.contents[link]
        return !!(c && (c.state === "asking" || c.state === "queued"))
    }
    function pumpInspections() {
        if (!root.inspectQueue.length) return
        var active = Object.keys(root.inspectInFlight).length
        var nextContents = null
        var nextInFlight = Object.assign({}, root.inspectInFlight)
        var remaining = root.inspectQueue.slice()
        while (active < root.inspectConcurrency && remaining.length > 0) {
            var lnk = remaining.shift()
            var existing = (nextContents || root.contents)[lnk]
            if (existing && (existing.state === "done" || existing.state === "asking")) continue
            if (!nextContents) nextContents = JSON.parse(JSON.stringify(root.contents))
            var r = Door.call("InspectRelease", { link: lnk })
            if (r && r.error) {
                // A refused call never answers: the batch stays the whole show by its title
                nextContents[lnk] = { state: "done", episodes: [], files: 0, videos: 0, folders: [], extras: [] }
            } else {
                nextContents[lnk] = { state: "asking", episodes: [], files: 0, videos: 0, folders: [], extras: [] }
                nextInFlight[lnk] = true
                active++
            }
        }
        root.inspectQueue = remaining
        root.inspectInFlight = nextInFlight
        if (nextContents) root.contents = nextContents
    }
    function inspectBatches() {
        // Drop any unsent queue from a previous show or source so the current view runs first
        // in strict seeder order.
        var next = null
        for (var k in root.contents) {
            if (root.contents[k] && root.contents[k].state === "queued") {
                if (!next) next = JSON.parse(JSON.stringify(root.contents))
                delete next[k]
            }
        }
        var keep = {}
        if (current && current.items) {
            for (var ci = 0; ci < current.items.length; ci++) {
                var cl = linkOf(current.items[ci])
                if (cl && root.inspectInFlight[cl]) keep[cl] = true
            }
        }
        root.inspectQueue = []
        root.inspectInFlight = keep
        if (!current || !current.items) {
            if (next) root.contents = next
            return
        }
        var seen = {}, order = []
        for (var i = 0; i < current.items.length; i++) {
            var f = current.facts[i] || {}, link = linkOf(current.items[i])
            var existing = (next || root.contents)[link]
            if (!f.batch || f.first_episode || !link || seen[link] || existing) continue
            seen[link] = true
            order.push({ link: link, seeds: seedsOf(current.items[i]) })
        }
        if (!order.length) {
            if (next) root.contents = next
            return
        }
        order.sort(function(a, b) { return b.seeds - a.seeds })
        if (!next) next = JSON.parse(JSON.stringify(root.contents))
        var queue = []
        for (var j = 0; j < order.length; j++) {
            next[order[j].link] = { state: "queued", episodes: [], files: 0, videos: 0, folders: [], extras: [] }
            queue.push(order[j].link)
        }
        root.contents = next
        root.inspectQueue = queue
        pumpInspections()
    }
    onCurrentChanged: inspectBatches()
    Connections {
        target: Door
        function onReleaseInspected(link, summary) {
            if (root.inspectInFlight[link]) {
                var inflight = Object.assign({}, root.inspectInFlight)
                delete inflight[link]
                root.inspectInFlight = inflight
            }
            if (root.contents[link] !== undefined) {
                var next = JSON.parse(JSON.stringify(root.contents))
                var eps = summary && summary.episodes ? summary.episodes : []
                var folders = summary && summary.folders ? summary.folders : []
                var extras = summary && summary.extras ? summary.extras : []
                next[link] = {
                    state: "done",
                    episodes: eps.map(Number).sort(function(a, b) { return a - b }),
                    files: Number(summary && summary.files) || 0,
                    videos: Number(summary && summary.videos) || 0,
                    folders: folders.map(String),
                    extras: extras.map(String)
                }
                root.contents = next
            }
            pumpInspections()
        }
    }
    // Localizes a canonical extra-content token from the core (`ova`, `ovas`, `specials`,
    // `movie`, `movies`, `extras`).
    function extraLabel(token) {
        if (token === "ovas") return words.t("get-show-extra-ovas")
        if (token === "ova") return words.t("get-show-extra-ova")
        if (token === "specials") return words.t("get-show-extra-specials")
        if (token === "movies") return words.t("get-show-extra-movies")
        if (token === "movie") return words.t("get-show-extra-movie")
        if (token === "extras") return words.t("get-show-extra-extras")
        return ""
    }
    // What else a batch carries beyond this show's episodes, or whether it names a different
    // related entry (such as a Zero sequel when viewing the base show). Reads structured fields
    // from `ReleaseFacts` and `ReleaseInspected`.
    function batchScope(it, f, rowCount, inspected) {
        var title = String(it && it.title ? it.title : "")
        var body = title.replace(/^\s*\[[^\]]*\]\s*/, "")
        var showTitle = show ? String(show.title || "") : ""
        var showLower = ownNames.map(function(n) { return String(n || "").toLowerCase() }).join(" ")
        var showHas = function(re) { return re.test(showLower) }

        var spanSeasons = seasonSaid(body).span
        var completePack = !!(f && f.complete_pack) || spanSeasons

        // Check whether the title names a different Zero entry or whether a complete-series
        // pack bundles that entry in its title or inspected folders.
        var otherEntry = ""
        var bundledOther = ""
        if (showTitle !== "" && !showHas(/\b(?:0|zero)\b/)) {
            var trimmedTitle = showTitle.replace(/^[^A-Za-z0-9]+|[^A-Za-z0-9]+$/g, "")
            var baseEsc = trimmedTitle.replace(/[^A-Za-z0-9]+/g, "[^A-Za-z0-9]+")
            var label0 = words.t("get-show-other-zero", { title: showTitle })
            if (baseEsc.length > 0) {
                var zeroRe = null
                try {
                    // Reject ranges like "Show 0-12" where 0 is the starting episode, not a Zero title.
                    zeroRe = new RegExp(baseEsc + "[^A-Za-z0-9-]*\\s+(?:0|zero)\\b(?!\\s*[-~\\u2013\\u2014]\\s*\\d)", "i")
                } catch (e) {
                    zeroRe = null
                }
                if (zeroRe) {
                    var zeroHit = zeroRe.exec(body)
                    if (zeroHit) {
                        if (zeroHit.index < 6) otherEntry = label0
                        else bundledOther = label0
                    } else if (inspected && inspected.folders && inspected.folders.length) {
                        for (var fi = 0; fi < inspected.folders.length; fi++) {
                            if (zeroRe.test(inspected.folders[fi])) { bundledOther = label0; break }
                        }
                    }
                }
            }
            if (completePack && otherEntry === "" && bundledOther === "" && /(?:\+|&|\/)\s*(?:0|zero)\b/i.test(body)) {
                bundledOther = label0
            }
        }

        // Merge canonical extra tokens from the release title (`f.extras`) and `.torrent` paths
        // (`inspected.extras`), skipping anything already named in the show's own title.
        var tokenSet = {}
        var absorbTokens = function(list) {
            if (!list || !list.length) return
            for (var k = 0; k < list.length; k++) tokenSet[String(list[k])] = true
        }
        absorbTokens(f ? f.extras : null)
        absorbTokens(inspected ? inspected.extras : null)

        var contentTags = []
        var pushContent = function(t) { if (t && contentTags.indexOf(t) < 0) contentTags.push(t) }
        if (bundledOther !== "") pushContent(bundledOther)
        if ((tokenSet.ovas || tokenSet.ova) && !showHas(/\bovas?\b/)) pushContent(extraLabel(tokenSet.ovas ? "ovas" : "ova"))
        if (tokenSet.specials && !showHas(/\bspecials?\b/)) pushContent(extraLabel("specials"))
        if ((tokenSet.movies || tokenSet.movie) && !showHas(/\bmovies?\b|\bfilms?\b/)) pushContent(extraLabel(tokenSet.movies ? "movies" : "movie"))
        if (tokenSet.extras && !showHas(/\bextras?\b/)) pushContent(extraLabel("extras"))

        // Episodes present in the torrent past this show's episode count (e.g. ep 25 OVA)
        var extraEps = []
        if (f && f.last_episode && total > 0 && f.last_episode > total) {
            for (var xe = total + 1; xe <= f.last_episode; xe++) extraEps.push(xe)
        } else if (inspected && inspected.episodes && total > 0) {
            for (var xi = 0; xi < inspected.episodes.length; xi++) {
                if (inspected.episodes[xi] > total) extraEps.push(inspected.episodes[xi])
            }
        }
        if (extraEps.length > 0 && contentTags.length === 0) {
            pushContent(words.t("get-show-extra-ep", { runs: runs(extraEps) }))
        }

        // Count only video files so archives, fonts, or .nfo attachments never inflate extras.
        var totalVideos = inspected ? (inspected.videos || 0) : 0
        var inspectionRan = !!(inspected && inspected.state === "done" && totalVideos > 0)
        var extraCount = 0
        if (totalVideos > rowCount) extraCount = totalVideos - rowCount
        else if (extraEps.length > 0) extraCount = extraEps.length

        // A one-season batch titled "Complete Series" whose inspected file list holds only this
        // show's episodes carries nothing extra; count `completePack` only when seasons span,
        // when inspection did not run, or when bundled entries / extra videos confirm more.
        var effectiveComplete = completePack && (spanSeasons || !inspectionRan || bundledOther !== "" || extraCount > 5)
        var tags = []
        if (effectiveComplete) {
            tags.push(spanSeasons && !/\b(complete\s+series|complete\s+collection|all\s+seasons)\b/i.test(body)
                ? words.t("get-show-extra-multi-season")
                : words.t("get-show-extra-complete-series"))
        }
        for (var ct = 0; ct < contentTags.length; ct++) {
            if (tags.indexOf(contentTags[ct]) < 0) tags.push(contentTags[ct])
        }

        var hasMore = effectiveComplete || tags.length > 0 || extraCount > 0
        var extraStrong = effectiveComplete || extraCount > 5
        var extraBadge = extraCount > 0 ? words.t("get-show-extra-badge-count", { count: extraCount }) : (hasMore ? words.t("get-show-extra-badge-more") : "")

        // Shown once: `otherEntry` becomes the spanPrefix pill before `Episodes 1-24`, while
        // `spanNote` names the extra contents after a quiet hairline.
        var spanNote = ""
        if (tags.length > 0) {
            spanNote = effectiveComplete ? tags.join(", ") : words.t("get-show-span-note-plus", { items: tags.join(", ") })
        } else if (extraCount > 0) {
            spanNote = words.t("get-show-extra-count", { count: extraCount })
        }

        var summaryBits = []
        if (otherEntry !== "") {
            summaryBits.push(words.t("get-show-plan-other-summary", {
                other: otherEntry,
                show: showTitle || words.t("get-show-plan-other-fallback")
            }))
        }
        if (tags.length > 0) {
            if (effectiveComplete) {
                summaryBits.push(tags.length > 1
                    ? words.t("get-show-plan-complete-with", { items: tags.slice(1).join(", ") })
                    : words.t("get-show-plan-complete-only"))
            } else {
                var joined = tags.length === 2
                    ? words.t("get-show-and", { first: tags[0], second: tags[1] })
                    : tags.join(", ")
                summaryBits.push(otherEntry !== ""
                    ? words.t("get-show-plan-includes", { items: joined })
                    : words.t("get-show-plan-items", { items: joined }))
            }
        } else if (extraCount > 0) {
            summaryBits.push(words.t("get-show-plan-extra-beyond", { count: extraCount }))
        }

        return {
            completePack: effectiveComplete,
            otherEntry: otherEntry,
            tags: tags,
            totalFiles: totalVideos,
            extraCount: extraCount,
            hasMore: hasMore,
            extraStrong: extraStrong,
            extraBadge: extraBadge,
            spanNote: spanNote,
            summary: summaryBits.join(" ")
        }
    }
    // Episode numbers as short runs: 1-12, 14, 20-24
    function runs(list) {
        var out = [], i = 0
        while (i < list.length) {
            var j = i
            while (j + 1 < list.length && list[j + 1] === list[j] + 1) j++
            out.push(j > i ? list[i] + "-" + list[j] : String(list[i]))
            i = j + 1
        }
        return out.join(", ")
    }
    readonly property var rows: {
        if (!current || !current.items) return []
        var by = {}, order = [], packs = []
        for (var i = 0; i < current.items.length; i++) {
            var f = current.facts[i] || {}, it = current.items[i]
            var gname = f.group || root.active
            var key = gname + "|" + (f.resolution || "")
            if (f.batch) {
                // The episodes it holds: the title's range, else the counted file list, else
                // (still counting, or a magnet with no list) the whole show by its title
                var list = []
                if (f.first_episode) for (var m = f.first_episode; m <= Math.min(f.last_episode || total, total); m++) list.push(m)
                else {
                    var inside = contentsOf(it)
                    if (inside && inside.length) list = inside.filter(function(x) { return x >= 1 && x <= total })
                    else for (var w = 1; w <= total; w++) list.push(w)
                }
                var state = f.first_episode ? "title" : contentsOf(it) && contentsOf(it).length ? "counted" : root.isInspecting(linkOf(it)) ? "counting" : "unknown"
                var scope = batchScope(it, f, list.length, contentsRecord(it))
                var b = { key: "batch|" + i, itemIndex: i, title: it.title || "", group: gname, resolution: f.resolution || "", batch: true, list: list, state: state,
                          first: list.length ? list[0] : 0, last: list.length ? list[list.length - 1] : 0, label: runs(list),
                          eps: {}, count: 0, seeds: Math.max(0, seedsOf(it)), size: f.size_bytes || 0,
                          scope: scope }
                for (var q = 0; q < list.length; q++) { b.eps[list[q]] = i; b.count++ }
                packs.push(b)
                continue
            }
            if (f.episode === null || f.episode === undefined || f.episode !== Math.floor(f.episode)) continue
            var r = by[key]
            if (!r) {
                r = by[key] = { key: key, group: gname, resolution: f.resolution || "", batch: false, eps: {}, count: 0, seeds: 0, size: 0 }
                order.push(r)
            }
            var n = f.episode, prev = r.eps[n]
            if (prev === undefined || seedsOf(it) > seedsOf(current.items[prev])) r.eps[n] = i
        }
        for (var k = 0; k < order.length; k++) {
            var row = order[k]
            for (var e in row.eps) { row.count++; row.seeds += Math.max(0, seedsOf(current.items[row.eps[e]])); var fb = current.facts[row.eps[e]]; row.size += fb && fb.size_bytes ? fb.size_bytes : 0 }
        }
        order = order.concat(packs)
        order.sort(function(a, b) { return b.count - a.count || (a.batch ? 1 : 0) - (b.batch ? 1 : 0) || b.seeds - a.seeds })
        return order
    }
    // Whether the source in view has a feed to follow: one that answers JSON has none (#507)
    readonly property bool activeFollowable: {
        for (var i = 0; i < endpoints.length; i++) if (endpoints[i].name === active) return endpoints[i].followable !== false
        return true
    }
    // The feed a pick follows: a batch row follows its group's episode row, when there is one
    function followOf(row) {
        if (!activeFollowable) return null
        if (!row || !row.batch) return row
        for (var i = 0; i < rows.length; i++) if (!rows[i].batch && rows[i].key === row.group + "|" + row.resolution) return rows[i]
        return null
    }

    // ---- The picks: episode number -> item index, and the row the plan follows
    property var picks: ({})
    property string chosen: ""
    // Whether the picks are the automatic pick, which picks again whenever the rows change
    property bool autoPick: false
    // The batches picked whole: row key -> the episodes it held then. When its count adds
    // episodes it did not hold, those gaps are picked too. An episode it held then is never
    // picked again, so one the user dropped, here or through another row, stays dropped. A
    // batch picked for one replacement, or whose gaps were dropped, is not in here.
    property var wholeBatches: ({})
    property bool follow: !!show && !!show.airing
    // Swap the episodes the library has for the picked releases; off until asked for
    property bool replaceOn: false
    // Fetch the new torrents in order, as qBittorrent's option does
    property bool sequential: false
    // Roll a long pick a window of episodes at a time: null follows the settings, which roll
    // anything over their count by themselves; a batch whose count is not known yet is
    // judged by the core once the client lists its files
    property var rollChoice: null
    property var rollSettings: null
    readonly property var rollDefaults: rollSettings || ({ big: true, ahead: 12, over: 30, delete_watched: true })
    readonly property bool rollAuto: rollDefaults.big !== false && planList.length > rollDefaults.over
    readonly property bool rolling: rollChoice === null ? rollAuto : rollChoice
    Component.onCompleted: { var r = Door.call("GetDownloads", {}); if (!r.error && r.reply.status.settings.rolling) rollSettings = r.reply.status.settings.rolling }
    // Get was clicked with a download of this show to cancel: waiting for a yes
    property bool confirming: false
    function clearPicks() { picks = ({}); chosen = ""; autoPick = false; wholeBatches = ({}); replaceOn = false; confirming = false; rollChoice = null }
    onActiveChanged: clearPicks()
    onShowChanged: { clearPicks(); sequential = false; planned = false; follow = !!show && !!show.airing }
    // When the action went through, the picks are spent
    onActionLineChanged: if (actionLine !== "") clearPicks()
    onPicksChanged: confirming = false
    onReplaceOnChanged: confirming = false
    // The download it would cancel finished or went: nothing left to ask about
    onHadOnTheWayChanged: if (!hadOnTheWay.length) confirming = false
    // When a provider's releases arrive, pick the group that covers the most gaps. The
    // automatic pick follows the rows: a batch counted after it was picked can lose to
    // another group (#1374).
    onRowsChanged: {
        if (autoPick || chosen === "") {
            if (rows.length) pickRow(bestRow(), false)
            else if (chosen !== "") { picks = ({}); chosen = ""; autoPick = false; wholeBatches = ({}) }
            return
        }
        settlePicks()
        if (chosen === "" && rows.length) pickRow(bestRow(), false)
    }
    // The rows changed under the user's picks: a batch was counted after it was picked, or the
    // releases changed. Only picks a row still holds stay, a batch picked whole takes the gaps
    // its new count adds, and when the chosen row went the row holding most of what is left
    // becomes the choice. When the rows took every pick away, the automatic pick runs
    // again; picks the user cleared by hand stay cleared (#1374).
    function settlePicks() {
        var p = {}, changed = false, held = {}, whole = {}
        for (var r = 0; r < rows.length; r++) for (var e in rows[r].eps) held[e + "|" + rows[r].eps[e]] = true
        for (var n in picks) { if (held[n + "|" + picks[n]]) p[n] = picks[n]; else changed = true }
        for (var k = 0; k < rows.length; k++) {
            var row = rows[k]
            var was = wholeBatches[row.key]
            if (!row.batch || was === undefined) continue
            whole[row.key] = was.concat(row.list.filter(function(x) { return was.indexOf(x) < 0 }))
            wanted(row).forEach(function(x) { if (p[x] === undefined && was.indexOf(x) < 0) { p[x] = row.eps[x]; changed = true } })
        }
        wholeBatches = whole
        if (changed) picks = p
        // The rows took every pick away: the automatic pick looks for a group that has them
        if (changed && !Object.keys(p).length) { chosen = ""; wholeBatches = ({}); return }
        if (rows.some(function(row) { return row.key === chosen })) return
        var most = 0, best = ""
        for (var j = 0; j < rows.length; j++) {
            var c = 0
            for (var m in p) if (rows[j].eps[m] === p[m]) c++
            if (c > most) { most = c; best = rows[j].key }
        }
        chosen = best
    }
    function samePicks(a, b) {
        var ka = Object.keys(a), kb = Object.keys(b)
        if (ka.length !== kb.length) return false
        return ka.every(function(n) { return b[n] === a[n] })
    }
    function wanted(row) {
        var out = []
        for (var n = 1; n <= total; n++) if (!have(n) && row.eps[n] !== undefined) out.push(n)
        return out
    }
    function bestRow() {
        var best = rows[0], score = -1
        for (var i = 0; i < rows.length; i++) { var s = wanted(rows[i]).length * 1000 + rows[i].count; if (s > score) { score = s; best = rows[i] } }
        return best
    }
    function covered(row) {
        var out = []
        for (var n = 1; n <= total; n++) if (row.eps[n] !== undefined) out.push(n)
        return out
    }
    // `explicit` is a click on the row: with nothing missing it takes everything the row
    // covers, to replace it. The automatic pick never does.
    function pickRow(row, explicit) {
        if (!row) return
        var p = {}, w = wanted(row)
        if (!w.length && explicit) w = covered(row)
        for (var i = 0; i < w.length; i++) p[w[i]] = row.eps[w[i]]
        var whole = {}
        if (row.batch && w.length) whole[row.key] = row.list.slice()
        wholeBatches = whole
        autoPick = !explicit
        // The automatic pick runs on every change of the rows: only a different pick is news
        if (explicit || !samePicks(p, picks)) picks = p
        chosen = row.key
    }
    // Ctrl-click on a row's name or any of its cubes: every episode the library lacks that this
    // row has is picked from it, and the picks of episodes it lacks stay, so several groups
    // fill one show. A second Ctrl-click on a row whose missing episodes are all picked from it
    // drops them.
    function addRow(row) {
        if (!row) return
        var p = JSON.parse(JSON.stringify(picks)), w = wanted(row)
        var mine = w.filter(function(n) { return p[n] === row.eps[n] })
        var whole = JSON.parse(JSON.stringify(wholeBatches))
        if (w.length && mine.length === w.length) { w.forEach(function(n) { delete p[n] }); delete whole[row.key] }
        else { w.forEach(function(n) { p[n] = row.eps[n] }); if (row.batch && w.length) whole[row.key] = row.list.slice() }
        wholeBatches = whole
        autoPick = false
        picks = p
        chosen = row.key
    }
    function toggleCube(row, n) {
        if (row.eps[n] === undefined) return
        var p = JSON.parse(JSON.stringify(picks))
        // A batch comes whole, so a click on a gap takes or drops every gap it fills; a click
        // on an episode the library has picks just that one, to replace it
        if (row.batch && !have(n)) {
            // One torrent: a click on any of its episodes takes or drops all of them
            var on = p[n] === row.eps[n], w = wanted(row)
            for (var i = 0; i < w.length; i++) { if (on) { if (p[w[i]] === row.eps[w[i]]) delete p[w[i]] } else p[w[i]] = row.eps[w[i]] }
            var whole = JSON.parse(JSON.stringify(wholeBatches))
            if (on) delete whole[row.key]; else whole[row.key] = row.list.slice()
            wholeBatches = whole
            autoPick = false
            picks = p
            chosen = row.key
            return
        }
        if (p[n] === row.eps[n]) delete p[n]; else p[n] = row.eps[n]
        autoPick = false
        picks = p
        chosen = row.key
    }
    // A folded cube (a long show) stands for a few episodes: a click takes them all, or
    // drops them all when every one of them is already picked from this row
    function toggleRange(row, a, z) {
        if (row.batch) { for (var m = a; m <= z; m++) if (row.eps[m] !== undefined) { toggleCube(row, m); return } return }
        var p = JSON.parse(JSON.stringify(picks)), all = true, any = false
        for (var n = a; n <= z; n++) if (row.eps[n] !== undefined) { any = true; if (p[n] !== row.eps[n]) all = false }
        if (!any) return
        for (var k = a; k <= z; k++) if (row.eps[k] !== undefined) { if (all) delete p[k]; else p[k] = row.eps[k] }
        autoPick = false
        picks = p
        chosen = row.key
    }
    function codesOf(row) {
        var out = []
        for (var n = 1; n <= total; n++) {
            if (row.eps[n] === undefined) out.push("n")
            else if (picks[n] === row.eps[n]) out.push("p")
            else if (have(n)) out.push(library[n - 1] === "t" ? "t" : "o")
            else out.push("a")
        }
        return out
    }
    readonly property var pickList: {
        var out = []
        for (var n in picks) out.push({ n: Number(n), i: picks[n] })
        out.sort(function(a, b) { return a.n - b.n })
        return out
    }
    // The picks of episodes the library has, and whether replacing them is on: with it off
    // they are left out of the plan, and the plan says so
    readonly property var hadPicked: pickList.filter(function(p) { return root.have(p.n) })
    readonly property var hadOnDisk: hadPicked.filter(function(p) { return !root.onTheWay(p.n) })
    readonly property var hadOnTheWay: hadPicked.filter(function(p) { return root.onTheWay(p.n) })
    readonly property bool replacing: replaceOn && hadPicked.length > 0
    // What Get will fetch
    readonly property var planList: replacing ? pickList : pickList.filter(function(p) { return !root.have(p.n) })
    // The torrents behind the picks: a batch is one however many episodes it covers
    readonly property var pickItems: {
        var seen = {}, out = []
        for (var k = 0; k < planList.length; k++) { var i = planList[k].i; if (!seen[i]) { seen[i] = true; out.push(i) } }
        return out
    }
    readonly property real pickBytes: {
        var s = 0
        for (var k = 0; k < pickItems.length; k++) { var f = current && current.facts[pickItems[k]]; s += f && f.size_bytes ? f.size_bytes : 0 }
        return s
    }
    readonly property var chosenRow: { for (var i = 0; i < rows.length; i++) if (rows[i].key === chosen) return rows[i]; return null }
    readonly property var followRow: followOf(chosenRow)
    readonly property var pickGroups: {
        var seen = {}, out = []
        for (var k = 0; k < pickItems.length; k++) { var f = current && current.facts[pickItems[k]]; var gname = f && f.group ? f.group : root.active; var g = f && f.batch ? words.t("get-show-group-batch", { group: gname }) : gname; if (!seen[g]) { seen[g] = true; out.push(g) } }
        return out
    }
    // Batches in the current plan that carry extra content or are named for a different entry
    readonly property var pickedBatchNotices: {
        var out = [], byItem = {}
        for (var r = 0; r < rows.length; r++) if (rows[r].batch) byItem[rows[r].itemIndex] = rows[r]
        for (var k = 0; k < pickItems.length; k++) {
            var row = byItem[pickItems[k]]
            if (row && row.scope && (row.scope.hasMore || row.scope.otherEntry !== "")) out.push(row)
        }
        return out
    }
    readonly property int pickedTotalFiles: {
        var n = 0, byItem = {}
        for (var r = 0; r < rows.length; r++) if (rows[r].batch) byItem[rows[r].itemIndex] = rows[r]
        for (var k = 0; k < pickItems.length; k++) {
            var row = byItem[pickItems[k]]
            if (row && row.scope && row.scope.totalFiles > 0) n += row.scope.totalFiles
            else if (row && row.batch) n += row.count
            else n += 1
        }
        return n
    }
    // "Episodes 1 to 4, 7", or with `inline` the form for the middle of a sentence
    function episodesPhrase(list, inline) {
        var ns = list.map(function(p) { return p.n })
        if (!ns.length) return ""
        // Runs: 1 to 4, 7, 9 to 12
        var parts = [], a = ns[0], b = ns[0]
        for (var i = 1; i <= ns.length; i++) {
            if (i < ns.length && ns[i] === b + 1) { b = ns[i]; continue }
            parts.push(a === b ? String(a) : words.t("get-show-run", { first: a, last: b }))
            if (i < ns.length) { a = ns[i]; b = ns[i] }
        }
        return words.t(inline ? "get-show-episodes-inline" : "get-show-episodes", { count: ns.length, list: parts.join(", ") })
    }
    // The unfinished torrents of this show that carry an episode being replaced; the core
    // decides, file by file, whether each goes whole or only loses those files
    function cancelHashes() {
        var eps = {}, out = []
        for (var k = 0; k < hadOnTheWay.length; k++) eps[hadOnTheWay[k].n] = true
        for (var i = 0; i < activeTorrents.length; i++) {
            var t = activeTorrents[i], files = t.files || [], hit = false
            if (files.length) { for (var j = 0; j < files.length; j++) if (files[j].episode !== null && files[j].episode !== undefined && eps[files[j].episode]) hit = true }
            else if (t.episode !== null && t.episode !== undefined && eps[t.episode]) hit = true
            if (hit) out.push(t.hash)
        }
        return out
    }
    // What the download asks for beyond the releases: order, and the episodes replaced, each
    // under the position of its release in `items`
    function options() {
        var replace = []
        if (replacing) {
            var by = {}
            for (var k = 0; k < hadPicked.length; k++) {
                var pos = pickItems.indexOf(hadPicked[k].i)
                if (pos < 0) continue
                if (!by[pos]) by[pos] = []
                by[pos].push(hadPicked[k].n)
            }
            for (var key in by) replace.push({ item: Number(key), episodes: by[key] })
        }
        return { sequential: sequential, provider: active, series: inLibrary ? show.seriesId : null, replace: replace, cancel: replacing ? cancelHashes() : [], rolling: replacing ? false : rollChoice }
    }
    // Get: a download that cancels another asks first
    function go() {
        if (replacing && hadOnTheWay.length && !confirming) { confirming = true; return }
        confirming = false
        getAndFollow(plan())
    }
    function plan() {
        var items = pickItems.map(function(i) { return current.items[i] })
        var row = followRow
        return { endpoint: active, query: current ? current.query : "", items: items, options: options(), follow: follow && !!row,
                 followQuery: row ? (current.query + " " + row.group + (row.resolution ? " " + row.resolution : "")).trim() : "",
                 followItems: row ? Object.keys(row.eps).map(function(n) { return current.items[row.eps[n]] }) : [],
                 name: show ? show.folderName || show.saveName || show.title : "" }
    }
    readonly property var pickedOtherBatch: {
        for (var i = 0; i < pickedBatchNotices.length; i++) if (pickedBatchNotices[i].scope.otherEntry !== "") return pickedBatchNotices[i]
        return null
    }
    readonly property int pickedExtraCount: {
        var n = 0
        for (var i = 0; i < pickedBatchNotices.length; i++) n += pickedBatchNotices[i].scope.extraCount || 0
        return n
    }
    readonly property bool pickedHasMore: {
        for (var i = 0; i < pickedBatchNotices.length; i++) if (pickedBatchNotices[i].scope.hasMore) return true
        return false
    }
    readonly property string planHeading: {
        if (!planList.length) return pickList.length ? words.t("get-show-nothing-new-picked") : current && current.state === "done" ? words.t("get-show-nothing-picked") : words.t("get-show-pick-provider")
        if (pickedOtherBatch && pickItems.length === 1) return words.t("get-show-go-other", { title: pickedOtherBatch.scope.otherEntry })
        var base = words.t("get-show-go", { count: planList.length })
        if (pickedExtraCount > 0) return words.t("get-show-go-more-count", { base: base, count: pickedExtraCount })
        if (pickedHasMore) return words.t("get-show-go-more", { base: base })
        return base
    }
    readonly property string goText: {
        var n = planList.length
        if (acting) return words.t("get-show-sending-to", { client: clientName })
        if (n && !replacing && !(follow && followRow)) {
            if (pickedOtherBatch && pickItems.length === 1) return words.t("get-show-go-other-batch", { title: pickedOtherBatch.scope.otherEntry })
            var base = words.t("get-show-go", { count: n })
            if (pickedExtraCount > 0) return words.t("get-show-go-more-count", { base: base, count: pickedExtraCount })
            if (pickedHasMore) return words.t("get-show-go-more", { base: base })
        }
        if (n && follow && followRow) return words.t(replacing ? "get-show-go-replace-subscribe" : "get-show-go-subscribe", { count: n })
        if (n) return words.t(replacing ? "get-show-go-replace" : "get-show-go", { count: n })
        if (follow && followRow) return words.t("get-show-subscribe")
        return pickList.length ? words.t("get-show-nothing-new") : words.t("get-show-pick-episode")
    }
    function epsWords(list) { return episodesPhrase(list, true) }
    // The line under the Replace switch: what it does now, on or off
    readonly property string replaceWords: {
        if (!hadPicked.length) return ""
        var eps = epsWords(hadPicked)
        if (!replaceOn) return words.t("get-show-replace-off", { episodes: eps })
        var out = words.t("get-show-replace-on", { episodes: eps })
        if (hadOnTheWay.length) out = [out, words.t("get-show-replace-on-the-way", { count: hadOnTheWay.length, episodes: episodesPhrase(hadOnTheWay) })].join(" ")
        return out
    }

    // ---- Provider words
    function kindWords(e) {
        if (e.on_demand) return words.t("get-show-kind-on-demand")
        if (e.kind === "filtered-rss") return words.t("get-show-kind-rss-search")
        if (e.kind === "rss") return words.t("get-show-kind-rss-feed")
        if (e.kind === "json-feed" || e.kind === "json") return words.t("get-show-kind-json-search")
        if (e.kind === "torznab") return words.t("get-show-kind-indexer-search")
        return e.kind
    }
    function readyWords(e) {
        if (!e.on_demand) return words.t("get-show-ready")
        return e.running === true ? words.t("get-show-running") : words.t("get-show-not-running")
    }
    function resultWords(e) {
        // A source that is not running says so in its state column; the row adds no hint
        if (!root.sourceOn(e.name)) return e.on_demand && e.running !== true ? "" : words.t("get-show-switched-off")
        var r = ofShow(results[e.name])
        if (!r || r.state === "idle") return ""
        if (r.state === "searching") return words.t("get-show-searching-elapsed", { label: r.label || words.t("get-show-searching"), seconds: Math.floor(r.elapsed || 0) })
        if (r.state === "error") return r.error
        // Each release marks what it holds; a batch by its range, its counted files, or the show
        var has = {}
        for (var i = 0; i < r.items.length; i++) {
            var f = r.facts[i]
            if (!f) continue
            if (!f.batch) { if (f.episode >= 1 && f.episode <= total) has[f.episode] = true; continue }
            var inside = f.first_episode ? null : root.contentsOf(r.items[i])
            if (inside && inside.length) inside.forEach(function(x) { has[x] = true })
            else for (var n = f.first_episode || 1; n <= Math.min(f.last_episode || total, total); n++) has[n] = true
        }
        var cover = 0
        for (var k in has) if (Number(k) <= total) cover++
        return total ? words.t("get-show-releases-covered", { count: r.items.length, cover: cover, total: total }) : words.t("get-show-releases", { count: r.items.length })
    }

    Column {
        id: body
        width: parent.width
        spacing: theme.space(6)

        // ---- The band: poster, title, what the library has
        Item {
            width: parent.width
            height: Math.max(poster.height, foot.y + foot.height) + theme.space(2)
            Corner {
                id: poster
                width: theme.space(34); height: width * 1.5
                radius: theme.radiusMd
                smoothing: theme.cornerSmoothing
                color: theme.tileSunken
                Image {
                    id: posterImage
                    visible: false
                    anchors.fill: parent
                    source: !root.show || !root.show.poster ? "" : String(root.show.poster).indexOf("://") > 0 ? root.show.poster : Fmt.fileUrl(root.show.poster)
                    sourceSize: theme.posterDecodeSize
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                }
                fillItem: posterImage.status === Image.Ready ? posterImage : null
            }
            // The title and its facts at the poster's top; where the show stands, and its
            // episodes, at its foot
            // The series' own page: everything about it, and where its episodes play; Plan to
            // watch beside it for a show with an AniList id (#734)
            Row {
                id: seriesButton
                anchors.right: parent.right
                anchors.top: poster.top
                spacing: theme.space(2)
                visible: root.inLibrary || root.canPlan
                Button {
                    id: planButton
                    objectName: "get-plan-to-watch"
                    visible: root.canPlan
                    height: theme.space(11.75)
                    text: root.planned ? words.t("get-show-on-your-list") : words.t("get-show-plan-to-watch")
                    icon: root.planned ? "check" : "bookmark"
                    enabled: !root.planned
                    onClicked: root.planned = frame.planToWatch(root.show.anilistId, root.show.title)
                    Tooltip { text: root.planned ? words.t("get-show-on-your-list-tip") : words.t("get-show-plan-to-watch-tip") }
                }
                Button {
                    objectName: "get-open-series"
                    visible: root.inLibrary
                    height: theme.space(11.75)
                    msg: "action-open-series"
                    icon: "arrow-up-right"
                    onClicked: frame.go("series", { id: root.show.seriesId }, root.show.title)
                    Tooltip { msg: "get-show-open-series-tip" }
                }
            }
            Column {
                id: bandText
                anchors.left: poster.right
                anchors.leftMargin: theme.space(7)
                anchors.right: seriesButton.visible ? seriesButton.left : parent.right
                anchors.rightMargin: seriesButton.visible ? theme.space(4) : 0
                anchors.top: poster.top
                spacing: theme.space(3)
                Label {
                    width: parent.width
                    text: root.show ? root.show.title : ""
                    role: "display"
                    font.pointSize: theme.typePage
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    lineHeight: 0.9
                }
                Flow {
                    width: parent.width
                    spacing: theme.space(5)
                    Repeater {
                        model: {
                            var s = root.show, out = []
                            if (!s) return out
                            if (s.format) out.push(s.format)
                            if (s.year) out.push(String(s.year))
                            if (s.airing) out.push(s.nextAiring ? words.t("get-show-next-in", { number: s.nextAiring.episode, wait: words.countdown(s.nextAiring.at - root.nowMs / 1000) }) : words.t("get-show-airing"))
                            else if (s.status === "Finished") out.push(words.t("get-show-finished"))
                            if (s.total > 0) out.push(words.t("get-show-total-episodes", { count: s.total }))
                            return out
                        }
                        Label { required property string modelData; text: modelData; role: "ui"; font.pointSize: theme.typeNormal * 1.1; color: theme.textDim }
                    }
                }
            }
            // At the poster's foot when the title leaves room, else right under the facts
            Column {
                id: foot
                anchors.left: bandText.left
                anchors.right: parent.right
                y: Math.max(bandText.y + bandText.height + theme.space(5), poster.y + poster.height - height)
                spacing: theme.space(3)
                Label {
                    objectName: "get-standing"
                    text: root.downloading ? words.t("get-show-downloading-episodes", { count: root.downloadingCount })
                        : root.activeTorrents.length ? words.t("get-show-downloading-torrents", { count: root.activeTorrents.length })
                        : root.inLibrary ? words.t("get-show-in-library") : words.t("get-show-not-in-library")
                    role: "ui"; font.pointSize: theme.typeNormal * 1.1; color: theme.textDim
                }
                EpisodeCubes {
                    width: Math.min(parent.width, theme.space(220))
                    height: implicitHeight
                    visible: root.library.length > 0
                    codes: root.library
                    fills: root.libraryFills
                    numbered: true
                    cubeSize: theme.space(7.75)
                    minSize: theme.space(2.5)
                    maxRows: 2
                }
            }
        }

        // ---- What is downloading now, from where, and how far along
        Column {
            id: dlSection
            objectName: "get-downloading"
            visible: root.activeTorrents.length > 0
            width: parent.width
            spacing: theme.space(2)
            Item {
                width: parent.width
                height: theme.space(14)
                Label { id: dlTitle; anchors.left: parent.left; anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(2); msg: "get-show-downloading"; role: "display"; font.pointSize: theme.typeHeading; font.variableAxes: ({ "wdth": 70, "wght": 420 }) }
                // Every torrent at once, when there is more than one
                Row {
                    visible: root.activeTorrents.length > 1
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: theme.space(2)
                    spacing: theme.space(2)
                    Button {
                        objectName: "get-all-toggle"
                        readonly property bool stopping: root.runningTorrents.length > 0
                        readonly property var targets: stopping ? root.runningTorrents : root.activeTorrents
                        busy: targets.some(function(t) { var w = root.busyOf(t.hash); return w === "Stop" || w === "Start" })
                        primary: !stopping && !busy
                        text: stopping ? words.t("get-show-stop-all") : words.t("get-show-start-all")
                        icon: stopping ? "pause" : "play"
                        onClicked: root.controlAll(targets.map(function(t) { return t.hash }), stopping ? "Stop" : "Start")
                        Tooltip { text: parent.stopping ? words.t("get-show-stop-all-tip") : words.t("get-show-start-all-tip") }
                    }
                    Button {
                        id: cancelAllButton
                        objectName: "get-all-cancel"
                        danger: true
                        busy: root.activeTorrents.some(function(t) { return root.busyOf(t.hash) === "Cancel" })
                        msg: "get-show-cancel-all"
                        icon: "x"
                        onClicked: root.cancelAll(cancelAllButton, root.activeTorrents)
                        Tooltip { msg: "get-show-cancel-all-tip" }
                    }
                }
            }
            Repeater {
                model: root.activeTorrents
                TorrentCard { required property var modelData; t: modelData }
            }
        }

        // ---- Available sources, and the plan beside it
        Item {
            width: parent.width
            // Narrow, the plan sits under the grid, so the page has to scroll to it
            height: root.wide ? Math.max(left.implicitHeight, planTile.height) : planTile.y + planTile.height
            Column {
                id: left
                width: root.wide ? parent.width - root.planWidth - root.colGap : parent.width
                spacing: theme.space(5)

                Item {
                    width: parent.width
                    height: theme.space(12)
                    Label { id: whereTitle; anchors.left: parent.left; anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(2); msg: "get-show-sources"; role: "display"; font.pointSize: theme.typeHeading; font.variableAxes: ({ "wdth": 70, "wght": 420 }) }
                    Button { id: checkButton; anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(1); msg: "get-show-check-again"; icon: "refresh-cw"; flat: true; small: true; onClicked: root.checkSources(); Tooltip { msg: "get-show-check-again-tip" } }
                }

                Tile {
                    width: parent.width
                    implicitHeight: providerList.implicitHeight + padding * 2
                    height: implicitHeight
                    padding: theme.space(2)
                    lit: false
                    Column {
                        id: providerList
                        width: parent.width
                        Repeater {
                            model: root.endpoints
                            Item {
                                id: prow
                                required property var modelData
                                required property int index
                                readonly property bool on: root.sourceOn(modelData.name)
                                readonly property bool isActive: root.active === modelData.name
                                readonly property var res: root.results[modelData.name] || null
                                objectName: "provider-" + modelData.name
                                width: parent.width
                                height: theme.space(19)
                                Rectangle {
                                    anchors.fill: parent
                                    radius: theme.radiusMd
                                    color: prow.isActive ? theme.accentSoft : rowMouse.containsMouse && prow.on ? theme.glassFloat : "transparent"
                                }
                                MouseArea {
                                    Accessible.role: Accessible.Button
                                    Accessible.onPressAction: root.fetch(prow.modelData.name)
                                    Accessible.name: theme.nameNear(parent)
                                    id: rowMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: prow.on
                                    cursorShape: enabled ? Qt.PointingHandCursor : undefined
                                    onClicked: root.fetch(prow.modelData.name)
                                }
                                // Ready, running or not: a dot in its colour
                                Rectangle {
                                    id: readyDot
                                    x: theme.space(4)
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: theme.space(2.5); height: width; radius: width / 2
                                    color: !prow.modelData.on_demand || prow.modelData.running === true ? theme.green : theme.textFaint
                                }
                                Column {
                                    anchors.left: readyDot.right
                                    anchors.leftMargin: theme.space(4)
                                    anchors.right: stateCol.left
                                    anchors.rightMargin: theme.space(4)
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: theme.space(1)
                                    opacity: prow.on ? 1 : 0.6
                                    Row {
                                        width: parent.width
                                        spacing: theme.space(3)
                                        Label { id: pname; width: Math.min(implicitWidth, parent.width); text: prow.modelData.name; role: "title"; font.pointSize: theme.typeLarge; elide: Text.ElideRight }
                                        Label { anchors.baseline: pname.baseline; width: Math.max(0, Math.min(implicitWidth, parent.width - pname.width - parent.spacing)); text: root.kindWords(prow.modelData); role: "ui"; color: theme.textDim; elide: Text.ElideRight }
                                    }
                                    Label {
                                        visible: text !== ""
                                        width: parent.width
                                        text: root.resultWords(prow.modelData)
                                        role: "ui"
                                        color: prow.res && prow.res.state === "error" ? theme.red : prow.res && prow.res.state === "searching" ? theme.text : theme.textDim
                                        elide: Text.ElideRight
                                    }
                                }
                                Row {
                                    id: stateCol
                                    anchors.right: parent.right
                                    anchors.rightMargin: theme.space(4)
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: theme.space(4)
                                    Label { anchors.verticalCenter: parent.verticalCenter; text: root.readyWords(prow.modelData); role: "ui"; color: !prow.modelData.on_demand || prow.modelData.running === true ? theme.text : theme.textFaint }
                                    Switch {
                                        objectName: "provider-switch-" + prow.modelData.name
                                        accessibleName: words.t("get-show-search-source", { name: prow.modelData.name })
                                        anchors.verticalCenter: parent.verticalCenter
                                        checked: prow.on
                                        onToggled: function(on) { root.sourceToggled(prow.modelData.name, on) }
                                    }
                                    // What a click on the row does, as a button: it asks this source for
                                    // the show's releases. Kept in place once they are up, so the
                                    // switches stay in one column.
                                    Button {
                                        readonly property bool shown: prow.on && !(prow.isActive && !!prow.res && prow.res.state === "done")
                                        readonly property bool failed: !!prow.res && prow.res.state === "error"
                                        objectName: "provider-fetch-" + prow.modelData.name
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: theme.space(46)
                                        opacity: shown ? 1 : 0
                                        enabled: shown && !busy
                                        primary: root.suggested === prow.modelData.name
                                        busy: !!prow.res && prow.res.state === "searching"
                                        text: busy ? words.t("get-show-searching") : failed ? words.t("get-show-try-again") : words.t("get-show-show-releases")
                                        icon: failed ? "refresh-cw" : "search"
                                        onClicked: root.fetch(prow.modelData.name)
                                    }
                                }
                                Rectangle { visible: prow.index < root.endpoints.length - 1; anchors.bottom: parent.bottom; x: theme.space(4); width: parent.width - theme.space(8); height: 1; color: theme.line }
                            }
                        }
                    }
                }

                // ---- The active provider's releases, as a grid of cubes
                Column {
                    id: grid
                    visible: !!root.current && root.current.state === "done"
                    width: parent.width
                    spacing: theme.space(2)
                    readonly property real whoWidth: theme.space(66)
                    readonly property real cubeWidth: width - whoWidth - theme.space(4)
                    Item {
                        width: parent.width
                        height: theme.space(14)
                        Label { id: gridTitle; anchors.left: parent.left; anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(2); text: root.active; role: "display"; font.pointSize: theme.typeHeading; font.variableAxes: ({ "wdth": 70, "wght": 420 }) }
                        Button { id: listButton; anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(1); msg: "get-show-release-list"; icon: "list"; flat: true; small: true; onClicked: root.openList(root.active) }
                    }
                    // The library's own row first, so the gaps line up
                    GridRow {
                        title: words.t("get-show-your-library")
                        line: {
                            var have = root.library.filter(function(c) { return c === "d" || c === "l" || c === "w" }).length
                            var parts = []
                            if (have > 0) parts.push(words.t("get-show-library-on-disk", { have: have, total: root.total }))
                            if (root.downloadingCount > 0) parts.push(words.t("get-show-library-downloading", { count: root.downloadingCount }))
                            return parts.length ? parts.join(", ") : words.t("get-show-library-nothing")
                        }
                        codes: root.library
                        fills: root.libraryFills
                        lit: true
                    }
                    Repeater {
                        model: root.rows.filter(function(r) { return r.count > 0 })
                        GridRow {
                            required property var modelData
                            title: modelData.batch ? words.t("get-show-row-batch", { group: modelData.group }) : modelData.group
                            line: {
                                var d = modelData, parts = []
                                if (d.resolution) parts.push(d.resolution)
                                if (!d.batch) {
                                    // Which episodes it carries, not only how many (#1004)
                                    // A row whose episodes all lie past the count still says how many
                                    var named = root.episodesPhrase(root.covered(d).map(function(n) { return { n: n } }))
                                    parts.push(named || words.t("count-episodes", { count: d.count }))
                                    if (d.size > 0) parts.push(words.bytes(d.size))
                                } else {
                                    if (d.size > 0) parts.push(words.bytes(d.size))
                                    if (d.state === "counting") parts.push(words.t("get-show-batch-counting-short"))
                                    else if (d.state === "unknown") parts.push(words.t("get-show-batch-unlisted"))
                                    else if (d.scope && d.scope.totalFiles > d.count) parts.push(words.t("get-show-extra-videos", { count: d.scope.totalFiles }))
                                    else if (d.scope && d.scope.hasMore) parts.push(words.t("get-show-extra-episodes-more", { episodes: words.t("count-episodes", { count: d.count }) }))
                                    else parts.push(words.t("count-episodes", { count: d.count }))
                                }
                                return parts.join(", ")
                            }
                            codes: root.codesOf(modelData)
                            chosen: root.chosen === modelData.key
                            clickable: true
                            rowData: modelData
                            onPicked: function(mods) { if (mods & Qt.ControlModifier) root.addRow(modelData); else root.pickRow(modelData, true) }
                            onCubePicked: function(i, mods) { if (mods & Qt.ControlModifier) root.addRow(modelData); else root.toggleCube(modelData, i + 1) }
                            onRangePicked: function(a, z, mods) { if (mods & Qt.ControlModifier) root.addRow(modelData); else root.toggleRange(modelData, a + 1, z + 1) }
                        }
                    }
                }
                // What the colours mean, read from the same table the cubes are
                Flow {
                    visible: grid.visible
                    width: parent.width
                    spacing: theme.space(5)
                    Repeater {
                        model: ["w", "l", "d", "g", "m", "a", "p", "o"]
                        Row {
                            required property string modelData
                            spacing: theme.space(2)
                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: theme.space(3); height: width; radius: width * 0.3
                                color: theme.cubeState(parent.modelData).fill
                                border.width: theme.cubeState(parent.modelData).edge === "transparent" ? 0 : 1
                                border.color: theme.cubeState(parent.modelData).edge
                            }
                            Label { text: theme.cubeState(parent.modelData).label; role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim }
                        }
                    }
                }
                // Searching or failed: one line where the grid will be
                Label {
                    visible: !!root.current && root.current.state !== "done" && root.current.state !== "idle"
                    width: parent.width
                    text: root.current ? (root.current.state === "error" ? root.current.error : words.t("get-show-searching-elapsed", { label: root.current.label || words.t("get-show-searching-source", { name: root.active }), seconds: Math.floor(root.current.elapsed || 0) })) : ""
                    role: "ui"
                    font.pointSize: theme.typeLarge
                    color: root.current && root.current.state === "error" ? theme.red : theme.textDim
                    wrapMode: Text.Wrap
                }
            }

            // ---- The plan: what Get will do
            Tile {
                id: planTile
                objectName: "get-plan"
                x: root.wide ? parent.width - root.planWidth : 0
                y: root.wide ? 0 : left.implicitHeight + theme.space(6)
                width: root.wide ? root.planWidth : parent.width
                implicitHeight: planBody.implicitHeight + padding * 2
                height: implicitHeight
                padding: theme.space(6)
                lit: false
                Column {
                    id: planBody
                    width: parent.width
                    spacing: theme.space(4)
                    Label {
                        width: parent.width
                        text: root.planHeading
                        role: "display"; font.pointSize: theme.typeHeading; font.variableAxes: ({ "wdth": 70, "wght": 420 })
                        wrapMode: Text.Wrap
                    }
                    Label {
                        width: parent.width
                        text: {
                            if (root.planList.length) return words.t("get-show-plan-line", {
                                episodes: root.episodesPhrase(root.planList),
                                groups: root.pickGroups.reduce(function(a, b) { return words.t("get-show-and", { first: a, second: b }) }),
                                source: root.active })
                            if (root.pickList.length) return words.t("get-show-library-has", { count: root.pickList.length, episodes: root.epsWords(root.pickList) })
                            return ""
                        }
                        visible: text !== ""
                        role: "ui"; color: theme.textDim; wrapMode: Text.Wrap
                    }
                    // Flat left-ruled note when a picked batch carries extra content or names
                    // another show: no nested card inside planTile.
                    Repeater {
                        model: root.planList.length > 0 ? root.pickedBatchNotices : []
                        Item {
                            id: scopeNote
                            required property var modelData
                            readonly property var sc: modelData.scope
                            readonly property bool isOther: sc && sc.otherEntry !== ""
                            readonly property bool strong: isOther || (sc && sc.extraStrong)
                            objectName: "get-plan-scope"
                            width: parent.width
                            implicitHeight: scopeCol.implicitHeight + theme.space(1)
                            height: implicitHeight
                            Rectangle {
                                x: 0
                                y: theme.space(0.5)
                                width: 2
                                height: parent.height - theme.space(1)
                                radius: 1
                                color: scopeNote.strong ? theme.orange : theme.lineStrong
                            }
                            Column {
                                id: scopeCol
                                anchors.left: parent.left
                                anchors.leftMargin: theme.space(3.5)
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: theme.space(1)
                                Row {
                                    width: parent.width
                                    spacing: theme.space(1.5)
                                    Icon {
                                        visible: scopeNote.isOther
                                        anchors.verticalCenter: parent.verticalCenter
                                        glyph: "triangle-alert"
                                        size: theme.space(3.75)
                                        color: theme.orange
                                    }
                                    Label {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: parent.width - (scopeNote.isOther ? theme.space(5.25) : 0)
                                        text: scopeNote.isOther ? words.t("get-show-plan-different-show") : words.t("get-show-plan-also")
                                        role: "title"
                                        font.pointSize: theme.typeSmall
                                        color: scopeNote.strong ? theme.orange : theme.textDim
                                        elide: Text.ElideRight
                                    }
                                }
                                Label {
                                    visible: text !== ""
                                    width: parent.width
                                    text: scopeNote.sc ? scopeNote.sc.summary : ""
                                    role: "ui"
                                    font.pointSize: theme.typeNormal
                                    color: theme.text
                                    wrapMode: Text.Wrap
                                }
                            }
                        }
                    }
                    Flow {
                        visible: root.planList.length > 0
                        width: parent.width
                        spacing: theme.space(6)
                        Column { Label { text: words.bytes(root.pickBytes); role: "figure"; font.pointSize: theme.typeLarge }
                            Label { text: root.pickedBatchNotices.length > 0 ? words.t("get-show-plan-whole-torrent") : words.t("get-show-together"); role: "ui"; font.pointSize: theme.typeSmall; color: theme.textFaint } }
                        Column { visible: root.pickedTotalFiles > root.planList.length
                            Label { text: String(root.pickedTotalFiles); role: "figure"; font.pointSize: theme.typeLarge }
                            Label { text: words.t("get-show-plan-videos-unit", { count: root.pickedTotalFiles }); role: "ui"; font.pointSize: theme.typeSmall; color: theme.textFaint } }
                        Column { Label { text: String(root.pickItems.length); role: "figure"; font.pointSize: theme.typeLarge }
                            Label { text: words.t("get-show-torrents-unit", { count: root.pickItems.length }); role: "ui"; font.pointSize: theme.typeSmall; color: theme.textFaint } }
                    }
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    // The picks include episodes the library has: say what replacing them does
                    Item {
                        visible: root.hadPicked.length > 0
                        width: parent.width
                        height: visible ? Math.max(replaceSwitch.height, replaceText.implicitHeight) : 0
                        Switch {
                            id: replaceSwitch
                            accessibleName: words.t("get-show-replace")
                            objectName: "get-replace"
                            checked: root.replaceOn
                            onToggled: function(on) { root.autoPick = false; root.replaceOn = on }
                        }
                        Column {
                            id: replaceText
                            anchors.left: replaceSwitch.right
                            anchors.leftMargin: theme.space(4)
                            anchors.right: parent.right
                            spacing: theme.space(1)
                            Label { msg: "get-show-replace"; role: "title"; font.pointSize: theme.typeNormal }
                            Label { objectName: "get-replace-words"; width: parent.width; text: root.replaceWords; role: "ui"; font.pointSize: theme.typeSmall; color: root.replaceOn ? theme.text : theme.textDim; wrapMode: Text.Wrap }
                        }
                    }
                    OptionRow {
                        objectName: "get-sequential"
                        title: words.t("get-show-sequential")
                        checked: root.sequential
                        onToggled: function(on) { root.autoPick = false; root.sequential = on }
                        tip: root.sequential ? words.t("get-show-sequential-on") : words.t("get-show-sequential-off")
                    }
                    OptionRow {
                        objectName: "get-rolling"
                        visible: !root.replacing
                        title: words.t("get-show-rolling")
                        checked: root.rolling
                        onToggled: function(on) { root.autoPick = false; root.rollChoice = on }
                        tip: root.rolling ? words.t(root.rollDefaults.delete_watched !== false ? "get-show-rolling-on-delete" : "get-show-rolling-on", { count: root.rollDefaults.ahead })
                            : words.t("get-show-rolling-off")
                    }
                    OptionRow {
                        objectName: "get-follow"
                        title: words.t("get-show-subscribe")
                        checked: root.follow
                        onToggled: function(on) { root.autoPick = false; root.follow = on }
                        tip: !root.follow ? words.t("get-show-follow-off")
                            : !root.activeFollowable ? words.t("get-show-follow-no-feed", { source: root.active })
                            : !root.chosenRow ? words.t("get-show-follow-pick-group")
                            : !root.followRow ? words.t("get-show-follow-batch-only", { group: root.chosenRow.group })
                            : words.t("get-show-follow-on", { feed: [root.followRow.group, root.followRow.resolution].filter(Boolean).join(" "), source: root.active })
                    }
                    // Cancelling a download is asked for here, once, before it goes
                    Column {
                        visible: root.confirming
                        width: parent.width
                        spacing: theme.space(3)
                        Label {
                            objectName: "get-confirm-words"
                            width: parent.width
                            text: words.t("get-show-confirm", { count: root.hadOnTheWay.length, episodes: root.episodesPhrase(root.hadOnTheWay) })
                            role: "ui"; wrapMode: Text.Wrap
                        }
                        Button { objectName: "get-confirm"; width: parent.width; msg: "get-show-confirm-go"; icon: "trash-2"; primary: true; onClicked: root.go() }
                        Button { objectName: "get-confirm-back"; width: parent.width; msg: "action-back"; flat: true; onClicked: root.confirming = false }
                    }
                    // Before any source is asked, the button asks the first one; while one
                    // searches, it says so
                    Button {
                        objectName: "get-go"
                        visible: !root.confirming
                        width: parent.width
                        text: root.askFirst ? words.t("get-show-show-releases-on", { name: root.suggested })
                            : root.searchingNow ? words.t("get-show-searching-source", { name: root.active }) : root.goText
                        icon: root.askFirst ? "search" : root.follow && root.followRow ? "rss" : "download"
                        primary: true
                        enabled: root.askFirst || (!root.acting && !root.searchingNow && (root.planList.length > 0 || (root.follow && !!root.followRow)))
                        busy: root.acting || root.searchingNow
                        onClicked: root.askFirst ? root.fetch(root.suggested) : root.go()
                    }
                    // What the last Get or Subscribe did, until the next pick
                    Label { objectName: "get-action-line"; visible: root.actionLine !== "" && root.actionError === "" && root.planList.length === 0
                        width: parent.width; text: root.actionLine; role: "ui"; font.pointSize: theme.typeSmall; color: theme.caughtUp; wrapMode: Text.Wrap }
                    ErrorLine {
                        objectName: "get-action-error"
                        width: parent.width
                        text: root.actionError
                        detail: root.actionErrorDetail
                        actionText: root.acting ? "" : root.actionFixLabel
                        action: root.actionRetry
                    }
                }
            }
        }
    }

    // A plan switch: its name, and an info glyph whose hover tip says what on and off do,
    // so the panel stays two lines instead of two paragraphs
    component OptionRow: Item {
        id: opt
        property string title: ""
        property string tip: ""
        property bool checked: false
        signal toggled(bool on)
        width: parent ? parent.width : 0
        height: Math.max(optSwitch.height, optTitle.implicitHeight)
        Switch {
            id: optSwitch
            accessibleName: opt.title
            anchors.verticalCenter: parent.verticalCenter
            checked: opt.checked
            onToggled: function(on) { opt.toggled(on) }
        }
        Label {
            id: optTitle
            anchors.left: optSwitch.right
            anchors.leftMargin: theme.space(4)
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, parent.width - optSwitch.width - info.width - theme.space(6))
            text: opt.title; role: "title"; font.pointSize: theme.typeNormal; elide: Text.ElideRight
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: optSwitch.toggle(); Accessible.role: Accessible.Button; Accessible.name: theme.nameNear(parent)
                Accessible.onPressAction: optSwitch.toggle() }
        }
        Item {
            id: info
            objectName: opt.objectName !== "" ? opt.objectName + "-info" : ""
            anchors.left: optTitle.right
            anchors.leftMargin: theme.space(2)
            anchors.verticalCenter: parent.verticalCenter
            width: theme.space(7); height: theme.space(7)
            Icon { anchors.centerIn: parent; glyph: "info"; size: theme.space(4); color: infoTip.hovered ? theme.text : theme.textFaint }
            Tooltip { id: infoTip; text: opt.tip }
        }
    }

    // One word for what the client says a torrent is doing
    function stateWords(t) {
        var st = String(t.state || "")
        if (st === "error") return words.t("get-show-state-error")
        if (st === "missingFiles") return words.t("get-show-state-files-missing")
        if (stoppedState(t)) return words.t("get-show-state-stopped")
        if (st === "stalledDL") return words.t("get-show-state-waiting-peers")
        if (st === "metaDL" || st === "forcedMetaDL") return words.t("get-show-state-metadata")
        if (st === "queuedDL") return words.t("get-show-state-queued")
        if (st === "checkingDL" || st === "checkingResumeData" || st === "checkingUP") return words.t("get-show-state-checking")
        if (st === "allocating") return words.t("get-show-state-allocating")
        if (st === "moving") return words.t("get-show-state-moving")
        if (st === "downloading" || st === "forcedDL") return words.t("get-show-downloading")
        return st === "" ? words.t("get-show-state-waiting") : st
    }
    // One torrent of this show: its name, where it comes from and goes, how far along, the
    // episodes as cubes, and the controls
    component TorrentCard: Tile {
        id: card
        property var t: ({})
        readonly property bool stopped: root.stoppedState(t)
        readonly property bool broken: t.state === "error" || t.state === "missingFiles"
        readonly property var files: t.files || []
        readonly property var eps: {
            var out = []
            for (var i = 0; i < files.length; i++) {
                var n = files[i].episode
                if (n === null || n === undefined || n !== Math.floor(n) || n < 1) continue
                out.push({ n: n, p: files[i].progress || 0, skip: files[i].priority === 0 })
            }
            return out.sort(function(a, b) { return a.n - b.n })
        }
        readonly property int epsDone: eps.filter(function(e) { return e.p >= 1 }).length
        readonly property var live: eps.filter(function(e) { return !e.skip })
        readonly property bool seq: !!t.seq_dl
        // The episodes in words: "Episodes 1 to 12", or the one a single file carries
        readonly property string episodeWords: {
            if (live.length > 1) return root.episodesPhrase(live)
            if (live.length === 1) return words.t("episode-number", { number: live[0].n })
            if (t.episode !== null && t.episode !== undefined) return words.t("episode-number", { number: t.episode })
            return t.batch ? words.t("get-show-a-batch") : ""
        }
        readonly property string release: {
            var bits = []
            if (t.group) bits.push(t.group)
            if (t.resolution) bits.push(t.resolution)
            return bits.length ? bits.join(", ") : words.t("get-show-no-group")
        }
        // The endpoint Anibeam picked it on, when it did; else the one whose name the release
        // group carries (a group that runs its own source), said to be a guess
        readonly property string guess: {
            var g = String(t.group || "").toLowerCase()
            if (g === "") return ""
            for (var i = 0; i < root.endpoints.length; i++) if (g.indexOf(String(root.endpoints[i].name).toLowerCase()) >= 0) return root.endpoints[i].name
            return ""
        }
        readonly property string source: {
            var bits = []
            if (t.provider) bits.push(t.provider)
            else if (guess !== "") bits.push(words.t("get-show-likely", { source: guess }))
            if (t.tracker) bits.push(words.t("get-show-tracker", { tracker: t.tracker }))
            return bits.length ? bits.join(", ") : words.t("get-show-not-known")
        }
        width: parent ? parent.width : 0
        implicitHeight: cardBody.implicitHeight + padding * 2
        height: implicitHeight
        padding: theme.space(5)
        lit: false
        Column {
            id: cardBody
            width: parent.width
            spacing: theme.space(5)
            // What it carries and how far along on the left; its controls on the right
            // The controls hang over the tile row's right end, so the tiles start right under
            // the figures
            Item {
                width: parent.width
                height: headCol.implicitHeight
                z: 1
                Column {
                    id: headCol
                    anchors.left: parent.left
                    anchors.right: controls.left
                    anchors.rightMargin: theme.space(4)
                    spacing: theme.space(1.5)
                    Label { visible: card.episodeWords !== ""; text: card.episodeWords; role: "ui"; color: theme.textDim }
                    // The figures wrap under the percentage rather than run under the controls
                    Row {
                        id: figuresRow
                        width: parent.width
                        spacing: theme.space(3)
                        Label {
                            id: stateLabel
                            objectName: "get-torrent-state"
                            text: card.broken ? root.stateWords(card.t) : Math.floor((card.t.progress || 0) * 100) + "%"
                            role: "title"; font.pointSize: theme.typeLarge
                            color: card.broken ? theme.red : theme.text
                        }
                        Label {
                            objectName: "get-torrent-figures"
                            anchors.baseline: stateLabel.baseline
                            width: Math.min(implicitWidth, figuresRow.width - stateLabel.width - figuresRow.spacing)
                            wrapMode: Text.Wrap
                            text: {
                                var t = card.t, bits = []
                                bits.push(words.t("get-show-bytes-of", { done: words.bytes(Math.round((t.size || 0) * (t.progress || 0))), size: words.bytes(t.size || 0) }))
                                if ((t.dlspeed || 0) > 0) bits.push(words.t("get-show-speed-down", { speed: words.bytes(t.dlspeed) }))
                                if (!card.stopped && t.eta > 0 && t.eta < 8640000) bits.push(words.t("get-show-time-left", { wait: words.countdown(t.eta) }))
                                return bits.join(", ")
                            }
                            role: "figure"; font.pointSize: theme.typeLarge; color: theme.textDim
                        }
                    }
                    RollControls { width: parent.width; roll: card.t.roll || null }
                }
                Column {
                    id: controls
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: theme.space(3)
                    Row {
                        anchors.right: parent.right
                        spacing: theme.space(2)
                        Button {
                            objectName: "get-torrent-toggle"
                            readonly property string waiting: root.busyOf(card.t.hash)
                            busy: waiting === "Stop" || waiting === "Start"
                            primary: card.stopped && !busy
                            text: waiting === "Stop" ? words.t("get-show-stopping") : waiting === "Start" ? words.t("get-show-starting") : card.stopped ? words.t("action-start") : words.t("get-show-stop")
                            icon: card.stopped ? "play" : "pause"
                            onClicked: root.control(card.t.hash, card.stopped ? "Start" : "Stop")
                            Tooltip { text: card.stopped ? words.t("get-show-start-tip") : words.t("get-show-stop-tip") }
                        }
                        Button {
                            id: cancelButton
                            objectName: "get-torrent-cancel"
                            danger: true
                            busy: root.busyOf(card.t.hash) === "Cancel"
                            text: busy ? words.t("get-show-cancelling") : words.t("action-cancel")
                            icon: "x"
                            onClicked: root.cancelTorrent(cancelButton, card.t)
                            Tooltip { msg: "get-show-cancel-tip" }
                        }
                    }
                    // The client's own option, per torrent
                    Row {
                        anchors.right: parent.right
                        spacing: theme.space(3)
                        Label { anchors.verticalCenter: parent.verticalCenter; msg: "get-show-episode-order"; role: "title"; font.pointSize: theme.typeNormal }
                        Switch {
                            id: seqSwitch
                            accessibleName: words.t("get-show-episode-order")
                            objectName: "get-torrent-sequential"
                            anchors.verticalCenter: parent.verticalCenter
                            checked: card.seq
                            onToggled: function(on) { root.control(card.t.hash, on ? "Sequential" : "Unsequential"); settle.restart() }
                            // The poll after the change brings the client's answer; if the change did not
                            // take, the switch goes back to what the client says
                            Binding { target: seqSwitch; property: "checked"; value: card.seq }
                            Timer { id: settle; interval: 4000; onTriggered: seqSwitch.checked = card.seq }
                            Tooltip { text: card.seq ? words.t("get-show-episode-order-on") : words.t("get-show-sequential-off") }
                        }
                    }
                }
            }
            // One tile per episode, filling from the bottom as its file comes in; the one
            // furthest along that is not done says how far
            EpisodeCubes {
                visible: card.eps.length > 1
                width: parent.width - controls.width - theme.space(8)
                height: implicitHeight
                codes: card.eps.map(function(e) { return e.skip ? "o" : e.p >= 1 ? "d" : "t" })
                fills: card.eps.map(function(e) { return e.p })
                numbered: true
                numbers: card.eps.map(function(e) { return e.n })
                cubeSize: theme.space(12.25)
                minSize: theme.space(4)
                maxRows: 3
                badgeIndex: {
                    var best = -1, p = 0
                    for (var i = 0; i < card.eps.length; i++) { var e = card.eps[i]; if (!e.skip && e.p < 1 && e.p > p) { p = e.p; best = i } }
                    return best
                }
                badgeText: badgeIndex >= 0 ? Math.floor(card.eps[badgeIndex].p * 100) + "%" : ""
                tipFor: function(i, code) { var e = card.eps[i]; return e.skip ? words.t("get-show-cube-skipped", { number: e.n }) : e.p >= 1 ? words.t("get-show-cube-done", { number: e.n }) : words.t("get-show-cube-percent", { number: e.n, percent: Math.floor(e.p * 100) }) }
            }
            EpisodeCubes {
                visible: card.eps.length <= 1
                width: parent.width
                height: implicitHeight
                codes: theme.cubeSteps(card.t.progress || 0, 40, card.broken ? "e" : "t", "g")
                cubeSize: theme.space(2.5)
                minSize: 2
                maxRows: 1
                tipLimit: 0
            }
            // What it is, where from, where to
            Column {
                width: parent.width
                spacing: theme.space(1.5)
                Fact { objectName: "get-torrent-name"; key: words.t("get-show-fact-torrent"); value: card.t.name || "" }
                Fact { key: words.t("get-show-fact-release"); value: card.release }
                Fact { key: words.t("get-show-fact-from"); value: card.source }
                Fact { key: words.t("get-show-fact-saving-to"); value: card.t.save_path || card.t.content_path || ""; folder: true }
            }
        }
    }

    // A key and its value on one line
    component Fact: Item {
        property string key: ""
        property string value: ""
        width: parent ? parent.width : 0
        height: Math.max(keyLabel.implicitHeight, valueLabel.implicitHeight, openBtn.visible ? openBtn.height : 0)
        Label { id: keyLabel; width: theme.textSpace(18); text: parent.key; role: "ui"; font.pointSize: theme.typeSmall; color: theme.textFaint }
        Label { id: valueLabel; x: theme.textSpace(18); width: parent.width - x - (openBtn.visible ? openBtn.width + theme.space(2) : 0); text: parent.value; role: "ui"; color: theme.textDim; elide: Text.ElideMiddle }
        // A folder opens from its line
        property bool folder: false
        Button { id: openBtn; visible: parent.folder && parent.value !== ""; anchors.right: parent.right; anchors.verticalCenter: valueLabel.verticalCenter
            small: true; flat: true; icon: "folder-open"; msg: "action-open"; onClicked: frame.openLink(Fmt.fileUrl(parent.value)) }
    }

    // One row of the grid: who, one line, and the cubes; a click on the name picks the row
    component GridRow: Item {
        id: gr
        property string title: ""
        property string line: ""
        property var codes: []
        property var fills: null
        property bool chosen: false
        property bool lit: false
        property bool clickable: false
        property var rowData: null
        signal picked(int modifiers)
        signal cubePicked(int index, int modifiers)
        signal rangePicked(int first, int last, int modifiers)
        width: grid.width
        height: Math.max(theme.space(15), cubes.implicitHeight + theme.space(5))
        Rectangle {
            anchors.fill: parent
            radius: theme.radiusMd
            color: gr.chosen ? theme.accentSoft : gr.lit ? theme.glassFloat : whoHover.hovered ? theme.glassFloat : "transparent"
            border.width: gr.chosen ? 1 : 0
            border.color: theme.accentEdge
        }
        MouseArea {
            Accessible.role: Accessible.Button
            Accessible.name: theme.nameNear(parent)
            Accessible.onPressAction: gr.picked(0)
            id: whoMouse
            width: grid.whoWidth; height: parent.height
            enabled: gr.clickable
            hoverEnabled: enabled
            cursorShape: enabled ? Qt.PointingHandCursor : undefined
            onClicked: function(mouse) { gr.picked(mouse.modifiers) }
            // The hover through a handler, as the cubes take theirs
            HoverHandler { id: whoHover; enabled: gr.clickable }
        }
        Column {
            x: theme.space(4)
            width: grid.whoWidth - theme.space(6)
            anchors.verticalCenter: parent.verticalCenter
            spacing: theme.space(0.5)
            Label { width: parent.width; text: gr.title; role: "title"; font.pointSize: theme.typeNormal; elide: Text.ElideRight }
            Label { width: parent.width; text: gr.line; role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim; elide: Text.ElideRight }
        }
        EpisodeCubes {
            id: cubes
            objectName: gr.clickable ? "get-cubes-pick" : "get-cubes"
            x: grid.whoWidth
            anchors.verticalCenter: parent.verticalCenter
            width: grid.cubeWidth
            height: implicitHeight
            codes: gr.codes
            fills: gr.fills
            numbered: true
            // A long show trades cube size for rows before it folds episodes together: a
            // season keeps big cubes, a few hundred episodes stay one cube each
            cubeSize: root.total <= 60 ? theme.space(6) : root.total <= 160 ? theme.space(4) : theme.space(3)
            minSize: theme.space(2.5)
            maxRows: root.total <= 60 ? 4 : 10
            clickable: gr.clickable
            spanFirst: gr.rowData && gr.rowData.batch ? gr.rowData.first : 0
            spanLast: gr.rowData && gr.rowData.batch ? gr.rowData.last : 0
            spanLabel: !gr.rowData || !gr.rowData.batch ? "" : gr.rowData.state === "counting" ? words.t("get-show-span-counting") : gr.rowData.state === "unknown" ? words.t("get-show-span-unknown", { runs: gr.rowData.label }) : words.t("get-show-span-episodes", { runs: gr.rowData.label })
            spanPrefix: gr.rowData && gr.rowData.scope ? gr.rowData.scope.otherEntry : ""
            spanNote: gr.rowData && gr.rowData.scope ? gr.rowData.scope.spanNote : ""
            extraBadge: gr.rowData && gr.rowData.scope ? gr.rowData.scope.extraBadge : ""
            extraStrong: !!(gr.rowData && gr.rowData.scope && gr.rowData.scope.extraStrong)
            extraTip: {
                if (!gr.rowData || !gr.rowData.batch || !gr.rowData.scope) return ""
                var idx = gr.rowData.itemIndex
                var it = idx !== undefined && root.current && root.current.items ? root.current.items[idx] : null
                var f = idx !== undefined && root.current && root.current.facts ? root.current.facts[idx] : null
                var bits = []
                if (it && it.title) bits.push(it.title)
                if (gr.rowData.scope.summary) bits.push(gr.rowData.scope.summary)
                if (it && it.seeders !== null && it.seeders !== undefined) bits.push(words.t("get-show-seeders", { count: it.seeders }))
                if (f && f.size_bytes) bits.push(words.bytes(f.size_bytes))
                return bits.join("\n")
            }
            spanChosen: gr.chosen
            tipFor: gr.rowData ? function(i, code) {
                var idx = gr.rowData.eps[i + 1]
                if (idx === undefined) return words.t("get-show-cube-no-release", { number: i + 1, group: gr.rowData.group })
                var it = root.current.items[idx], f = root.current.facts[idx]
                var bits = [it.title]
                if (gr.rowData.scope && gr.rowData.scope.summary) bits.push(gr.rowData.scope.summary)
                if (it.seeders !== null && it.seeders !== undefined) bits.push(words.t("get-show-seeders", { count: it.seeders }))
                if (f && f.size_bytes) bits.push(words.bytes(f.size_bytes))
                if (code === "o") bits.push(words.t("get-show-cube-on-disk"))
                if (code === "t") bits.push(words.t("get-show-cube-downloading"))
                return bits.join("\n")
            } : null
            onCubeClicked: function(i, mods) { gr.cubePicked(i, mods) }
            onRangeClicked: function(a, z, mods) { gr.rangePicked(a, z, mods) }
            onExtraClicked: function(mods) { gr.picked(mods) }
            lit: gr.litCells
        }
        // What a click would pick, lit in the cubes before the click: the hovered episode,
        // a whole batch for a gap in it, and with Ctrl held every missing episode the row has
        // (the row's name, clicked, picks those too)
        readonly property bool hot: cubes.hoverCell >= 0 || cubes.spanHot || whoHover.hovered
        readonly property var litCells: {
            var row = gr.rowData, out = ({})
            if (!gr.clickable || !row || !gr.hot) return out
            var cellOf = function(n) { return Math.floor((n - 1) / cubes.fold) }
            var light = function(list) { for (var i = 0; i < list.length; i++) out[cellOf(list[i])] = true }
            if (Keyboard.ctrl || whoHover.hovered || (row.batch && cubes.spanHot && cubes.hoverCell < 0)) {
                var w = root.wanted(row)
                if (!w.length && !Keyboard.ctrl) w = root.covered(row)
                light(w)
                return out
            }
            var cell = cubes.hoverCell
            var n = cell * cubes.fold + 1
            if (row.batch && !root.have(n)) { light(root.wanted(row)); return out }
            out[cell] = true
            return out
        }
    }
}
