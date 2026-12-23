// The On my list page: what the user is watching or rewatching on AniList, then what they
// plan to watch, as sections of uniform cards. The core owns the cache and the refresh (ListWatching replies the cached
// list at once plus the id of a RefreshWatching job when it started one; WatchingRefreshed
// brings the fresh list). An entry the library owns opens the series in-app; the rest are
// ghost cards that open AniList. ListWatching reads the cache only; RefreshWatching goes
// to AniList, on open when the cache is over five minutes old and from Refresh when asked.
// The page reads on open and on tracker and watching events, never on library changes.
// The sections: Airing (a next episode is scheduled), Episodes waiting (behind on a
// finished run), Up to date, and Not in the library (the ghosts). Without AniList the
// page is one empty state with the connect button.
//
// A click on any card opens Get for that show and asks the first source at
// once (#734): the library's own show by its series, an AniList-only one by its AniList entry.
// The card's other actions (Start watching, Play next, Open series, AniList) are its right-click
// menu.
//
// Planning (#210), the last section: the entries on AniList's Planning list, off the same
// refresh (ListPlanning reads the cache). On disk first, then the rest. It sits on this page
// rather than behind a second tab switch, so the header keeps one level of tabs (Library's).
// Start watching, in the card's menu, moves a show to Watching on every connected tracker and
// plays the first episode.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: page
    objectName: "watching-page"
    property var props: ({})
    property string title: words.t("library-tab-on-my-list")
    property alias scrollY: scroll.contentY
    function escapePressed() { return false }

    property var entries: []
    property var planned: []
    property bool planningFailed: false
    property bool anilistConnected: false
    property bool loadFailed: false
    property real nowMs: Date.now()
    property real cutAt: Date.now()
    property bool refreshing: false

    function entryItem(e) {
        return {
            id: e.owned !== null && e.owned !== undefined ? e.owned : -e.anilist_id,
            title: e.title,
            poster: e.poster || "",
            watched: e.progress > 0 ? e.progress : null,
            total_episodes: e.total || null,
            total_is_estimate: false,
            watched_state: "Unknown",
            strip: null,
            code: e.progress > 0 ? words.t("home-card-episode", { number: Math.floor(e.progress) }) : "",
            community_score: e.score !== null && e.score !== undefined ? e.score : null,
            my_score: null,
            hidden: false,
            next_airing: e.next_airing || null,
            episodes_on_disk: 0,
            site_url: e.owned ? "" : (e.site_url || "https://anilist.co/anime/" + e.anilist_id)
        }
    }

    // The cards, cut once per reload against that moment's clock. Owned entries go by
    // state: a next episode scheduled is Airing, a finished run with episodes left is
    // waiting, the rest up to date. Every entry the library does not own is a ghost.
    // Watching's sections, then Planning as one section, the shows on disk first
    readonly property var sections: watchingSections.concat(planningSections)
    readonly property var planningSections: {
        if (!anilistConnected || planned.length === 0) return []
        var here = [], away = []
        for (var i = 0; i < planned.length; i++) {
            var e = planned[i]
            var item = entryItem(e)
            var x = { id: item.id, item: item, raw: e, ghost: !frame.owned(e), planning: true,
                      meta: frame.owned(e) ? words.t("watching-on-disk") : (e.total ? words.t("count-episodes", { count: e.total }) : words.t("watching-on-anilist")) }
            if (frame.owned(e)) here.push(x)
            else away.push(x)
        }
        return [{ key: "planning", title: words.t("status-planning"), cards: here.concat(away), accent: false,
                  fact: here.length ? words.t("watching-planning-on-disk", { count: here.length }) : "" }]
    }
    readonly property var watchingSections: {
        if (!anilistConnected || entries.length === 0) return []
        var now = page.cutAt / 1000
        var airing = [], waiting = [], done = [], ghosts = []
        for (var i = 0; i < entries.length; i++) {
            var e = entries[i]
            var item = entryItem(e)
            var airs = item.next_airing && item.next_airing.at > now
            // The airing countdown says more than "updated 3d ago" when one runs
            var x = { id: item.id, item: item, raw: e, ghost: !frame.owned(e),
                      meta: airs ? "" : (e.updated_at ? words.t("watching-anilist-updated", { when: words.relative(e.updated_at, nowMs / 1000) }) : "") }
            if (!frame.owned(e)) ghosts.push(x)
            else if (airs) airing.push(x)
            else if (e.total && e.progress >= e.total) done.push(x)
            else waiting.push(x)
        }
        airing.sort(function(a, b) { return a.item.next_airing.at - b.item.next_airing.at })
        var out = []
        var next = airing.length ? airing[0] : null
        if (airing.length) out.push({ key: "airing", title: words.t("watching-airing"), cards: airing, accent: true,
                                      fact: next ? words.t("watching-next-in", { title: next.item.title, wait: words.shortCountdown(next.item.next_airing.at - now) }) : "" })
        if (waiting.length) out.push({ key: "episodes-waiting", title: words.t("watching-episodes-waiting"), cards: waiting, accent: false, fact: "" })
        if (done.length) out.push({ key: "up-to-date", title: words.t("watching-up-to-date"), cards: done, accent: false, fact: "" })
        if (ghosts.length) out.push({ key: "not-in-the-library", title: words.t("watching-not-in-library"), cards: ghosts, accent: false, fact: words.t("watching-anilist-only") })
        return out
    }
    // The head's one line: what the watching list has to say right now
    readonly property string summary: {
        if (!anilistConnected || entries.length === 0) return ""
        var now = nowMs / 1000, waiting = 0, next = null
        for (var i = 0; i < entries.length; i++) {
            var e = entries[i]
            var n = e.next_airing
            if (n && n.at > now) { if (!next || n.at < next.at) next = { at: n.at, title: e.title } }
            else if (frame.owned(e) && !(e.total && e.progress >= e.total)) waiting++
        }
        if (waiting > 0) return words.t("watching-summary-waiting", { count: waiting })
        if (next) return words.t("watching-next-in", { title: next.title, wait: words.shortCountdown(next.at - now) })
        return words.t("watching-caught-up")
    }

    function reload() {
        var t = Door.call("GetTrackers", {})
        // A failed read keeps what the frame last knew, rather than calling AniList not connected
        page.anilistConnected = !t.error ? !!(t.reply.state.anilist.connected) : !!(Door.trackers.anilist && Door.trackers.anilist.connected)
        if (!page.anilistConnected) { page.entries = []; return }
        var r = Door.call("ListWatching", {})
        // Planning reads its own cache, so a failed Watching read still shows it. Quietly: the
        // frame keeps one toast, and Watching's, with its retry, is the one to keep
        if (r.error) { page.loadFailed = true; frame.fail(r.error, page.reload); page.readPlanning(true); return }
        page.loadFailed = false
        page.cutAt = Date.now()
        page.nowMs = page.cutAt
        page.entries = r.reply.list.entries || []
        if (r.reply.refreshing !== null && r.reply.refreshing !== undefined) page.refreshing = true
        page.readPlanning()
    }
    // The toast's Try again: a read the user asked for says its failure again
    function retryPlanning() { page.planningFailed = false; page.readPlanning() }
    // `quiet` leaves a failure to the Planning slot on the page, with no toast
    function readPlanning(quiet) {
        if (!page.anilistConnected) { page.planned = []; return }
        var r = Door.call("ListPlanning", {})
        if (r.error) {
            // Said once, with a retry; the Planning section then stays away rather than showing old cards
            if (!page.planningFailed && !quiet) frame.fail(r.error, page.retryPlanning)
            page.planningFailed = true
            page.planned = []
            return
        }
        page.planningFailed = false
        page.planned = r.reply.list.entries || []
    }
    // Start watching (#210): Watching on every connected tracker, then the first episode
    function startWatching(e) {
        if (frame.setListStatus(e.owned, "Watching", words.t("status-watching"))) frame.playNext(e.owned, e.title)
    }
    // Downloads searches by the latin titles, so each goes over as AniList has it. The search
    // starts at once on the first source that is on (#734).
    function getEpisodes(e) {
        if (frame.owned(e)) { frame.go("downloads", { series: e.owned, search: true }); return }
        frame.go("downloads", { search: true, hit: { id: e.anilist_id, title: e.title, romaji: e.romaji || "", english: e.english || "",
                                       native: e.native || "", cover_url: e.poster || "", episodes: e.total || 0,
                                       format: "", year: 0 } })
    }
    // What a right-click on a card offers: the actions a click used to take, now that a click
    // opens Get
    function actionsOf(x) {
        var e = x.raw, items = []
        if (frame.owned(e)) {
            if (x.planning) items.push({ text: words.t("watching-start-watching"), icon: "play", action: function() { page.startWatching(e) } })
            else items.push({ text: words.t("watching-play-next"), icon: "play", action: function() { page.playSeries(e.owned, e.title) } })
            items.push({ text: words.t("action-open-series"), icon: "layers", action: function() { frame.go("series", { id: e.owned }, e.title) } })
        }
        items.push({ text: words.t("watching-open-on-anilist"), icon: "external-link", action: function() { frame.openLink(e.site_url || "https://anilist.co/anime/" + e.anilist_id) } })
        return items
    }
    property var hoverEntry: null
    property Item hoverItem: null
    function hoverOn(item, x, on) {
        if (on) { page.hoverItem = item; page.hoverEntry = x }
        else if (page.hoverItem === item) { page.hoverItem = null; page.hoverEntry = null }
    }
    function contextItems() { return page.hoverEntry ? page.actionsOf(page.hoverEntry) : [] }
    // To AniList: `force` from Refresh, else only when the cache is stale. The core
    // answers Ok without a fetch when no account is connected, so the page always asks.
    property int refreshAsked: 0   // for a --drive eval: the open asked once
    function refresh(force) {
        refreshAsked++
        var r = Door.call("RefreshWatching", { force: force === true })
        if (r.error) { page.loadFailed = page.entries.length === 0; frame.fail(r.error, function() { page.refresh(force) }); return }
        if (r.reply && r.reply.job !== undefined) page.refreshing = true
    }
    // Unlike frame.playNext, a movie with nothing next up opens its page here instead of
    // playing again from the start
    function playSeries(id, title) {
        var r = Door.call("GetSeries", { series: id })
        var d = !r.error ? r.reply.detail : null
        if (d && d.next_up) frame.go("player", { file: d.next_up }, title)
        else frame.go("series", { id: id }, title)
    }
    // Tracker events come in bursts (connect, then the state push): one read for them
    Timer { id: debounce; interval: 400; onTriggered: page.reload() }
    Timer { interval: 30000; running: page.visible && page.entries.length > 0; repeat: true; onTriggered: page.nowMs = Date.now() }
    Connections {
        target: Door
        enabled: page.visible
        function onWatchingRefreshed(list) { page.refreshing = false; page.loadFailed = false; page.cutAt = Date.now(); page.nowMs = page.cutAt; page.entries = list.entries || []; page.readPlanning() }
        // Start watching, or a status changed anywhere, moves an entry between the sections
        function onJobFinished(job, kind, ok) { if (kind === "SetStatus") page.reload() }
        function onTrackersChanged() { debounce.restart() }
        function onJobFailed(job, kind, error) { if (kind === "RefreshWatching") { page.refreshing = false; page.loadFailed = page.entries.length === 0; frame.fail(error, function() { page.refresh(true) }) } }
        function onJobCancelled(job, kind) { if (kind === "RefreshWatching") page.refreshing = false }
    }
    Component.onCompleted: { reload(); refresh(false) }
    // Shown again: see Frame.qml, the pages. A refresh that ended meanwhile is in the read
    function returned(changed) {
        page.nowMs = Date.now()
        if (changed) { page.refreshing = false; page.reload() }
        page.refresh(false)
    }

    // ---- The grid's geometry: as many columns as the width holds at the poster width
    readonly property real gap: theme.space(4)
    readonly property int cols: theme.gridCols(scroll.innerWidth, theme.posterWidth, gap)
    // Fractional, as Library keeps it, so the last column meets the head's right edge
    readonly property real cardWidth: theme.cellWidth(scroll.innerWidth, cols, gap)

    PageScroll {
        id: scroll
        anchors.fill: parent

        // ---- The shared Library header: title, summary, centred LibraryTabs and Refresh
        LibraryHeader {
            here: "watching"
            title: words.t("library-tab-on-my-list")
            subtitle: page.summary
            subtitleObjectName: "watching-summary"

            Button {
                id: refreshBtn
                objectName: "watching-refresh"
                visible: page.anilistConnected
                anchors.verticalCenter: parent.verticalCenter
                text: page.refreshing ? words.t("watching-refreshing") : words.t("action-refresh")
                icon: "refresh-cw"
                busy: page.refreshing
                flat: true
                onClicked: if (!page.refreshing) page.refresh(true)
            }
        }

        // ---- No watching list to show: a title and the way forward, in a plain box in the column.
        // Above the sections, so with Watching empty or failed it sits over Planning.
        Item {
            visible: page.watchingSections.length === 0
            width: parent.width
            height: visible ? theme.space(60) : 0
            EmptyState {
                objectName: "watching-connect-tile"
                visible: !page.anilistConnected
                icon: "log-in"
                title: words.t("watching-connect-title")
                // One click: the browser opens on it when the build carries AniList's id
                ConnectButton {
                    objectName: "watching-connect"
                    tracker: "Anilist"
                    text: frame.connecting.Anilist !== undefined ? words.t("watching-connect-waiting") : words.t("watching-connect-anilist")
                    icon: frame.connecting["Anilist"] !== undefined ? "clock" : "log-in"
                    primary: true
                    onClicked: frame.openConnect("Anilist")
                }
            }
            EmptyState {
                visible: page.anilistConnected && page.loadFailed
                icon: "triangle-alert"
                title: words.t("watching-load-failed-title")
                Button { msg: "action-try-again"; icon: "refresh-cw"; onClicked: { page.reload(); page.refresh(true) } }
            }
            EmptyState {
                visible: page.anilistConnected && !page.loadFailed
                icon: "eye"
                title: words.t("watching-empty-title")
                Button { msg: "watching-open-anilist"; icon: "external-link"; flat: true; onClicked: frame.openLink("https://anilist.co/home") }
            }
        }

        // ---- The sections: a heading in the display cut with its count and one fact,
        // over a grid of uniform cards
        Repeater {
            model: page.sections
            Column {
                id: section
                required property var modelData
                required property int index
                objectName: "watching-section-" + modelData.key
                width: parent.width
                spacing: theme.space(3)
                topPadding: index > 0 ? theme.space(2) : 0
                SectionHead {
                    text: section.modelData.title
                    textColor: section.modelData.accent ? theme.accentInk : theme.text
                    count: section.modelData.cards.length
                    fact: section.modelData.fact
                }
                Flow {
                    // Half a pixel wider than the column so a row of exactly-fitting
                    // fractional cards never wraps its last card on rounding
                    width: parent.width + 0.5
                    spacing: page.gap
                    Repeater {
                        model: section.modelData.cards
                        LazyTile {
                            id: tile
                            required property var modelData
                            width: page.cardWidth
                            height: Math.round(page.cardWidth * 1.5) + theme.cardPlateHeight
                            sourceComponent: Card {
                                id: watchCard
                                objectName: "tile-" + tile.modelData.id
                                item: tile.modelData.item
                                metaOverride: tile.modelData.meta
                                ghost: tile.modelData.ghost
                                posterWidth: page.cardWidth
                                nowMs: page.nowMs
                                onOpened: page.getEpisodes(tile.modelData.raw)
                                // Space plays what the library has; on Planning it starts watching
                                // the show, and a show the library does not have has nothing to play
                                onPlayed: tile.modelData.ghost ? page.getEpisodes(tile.modelData.raw)
                                          : tile.modelData.planning ? page.startWatching(tile.modelData.raw)
                                          : page.playSeries(tile.modelData.raw.owned, tile.modelData.raw.title)
                                // Under the pointer or holding the keyboard: the menu key reaches the same actions
                                HoverHandler { id: hoverTrack; onHoveredChanged: page.hoverOn(watchCard, tile.modelData, hovered || watchCard.activeFocus) }
                                onActiveFocusChanged: page.hoverOn(watchCard, tile.modelData, activeFocus || hoverTrack.hovered)
                                Component.onDestruction: page.hoverOn(watchCard, null, false)
                            }
                        }
                    }
                }
            }
        }

        // ---- Planning could not be read: its place says so and offers the read again, so a
        // failure never looks like an empty list once the toast has gone
        Item {
            objectName: "planning-failed"
            visible: page.anilistConnected && page.planningFailed
            width: parent.width
            height: visible ? theme.space(40) : 0
            EmptyState {
                icon: "triangle-alert"
                title: words.t("watching-planning-failed-title")
                Button { msg: "action-try-again"; icon: "refresh-cw"; onClicked: page.retryPlanning() }
            }
        }

    }
}
