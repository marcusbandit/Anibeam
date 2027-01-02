// The library (#1665): shared LibraryHeader (title, count, centred LibraryTabs, search),
// a sub-bar with filter tabs on the left (All, Series, Movies, plus Watched/Hidden when
// present) and compact right-side controls (combined Sort + direction pill, Group dropdown,
// the Franchises together chip, and Display popover for Grid style and Watched shows), then
// the series in sections. When Franchises together is on, under any Group cut, Nothing
// included, multi-release franchises collapse into a stacked
// FranchiseStackCard inside their lead series' section; clicking a stack opens a filtered
// franchise view showing every release in release order with an All library pill to return.
//
// Several at once (#208): Ctrl+click or a held press picks a card, Shift+click picks every card
// from the last pick to this one, Ctrl+Space and Shift+Space do the same from the keyboard and
// Ctrl+A picks every card shown. While anything is picked a bar at the foot counts the picks
// and acts on all of them in one call (ActOnSeries): Hide, Rate, a list, Rescan and Find a
// match. The core writes one line to the activity log for the lot; Escape or Cancel stops.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Item {
    id: page
    objectName: "library-page"   // a --drive target, and the evals below
    property var props: ({})
    property alias scrollY: scroll.contentY
    function focusSearch() { scroll.contentY = 0; search.focusInput() }
    // "escape" is reserved by the QML compiler; the frame's hook is named escapePressed.
    function escapePressed() {
        if (page.selecting) { page.clearPicks(); return true }
        if (page.franchiseId !== "") { page.clearFranchise(); return true }
        return false
    }
    // The arrows with nothing focused go to the scroll's grid keys (Down lands on the first card).
    // Ctrl+A picks every card shown; the search field keeps it for its own text.
    Keys.onPressed: function(event) {
        if (event.key === Qt.Key_A && (event.modifiers & Qt.ControlModifier) && !search.editing && page.view.count > 0) {
            page.pickAll(); event.accepted = true; return
        }
        scroll.keyPressed(event)
    }

    // ---- Picking several (#208): the picks by series id, and the one a Shift range runs from
    property var picked: ({})
    // A real: the id of a show another device holds is past what an int keeps (#2008)
    property real anchorId: -1
    readonly property int pickedCount: Object.keys(picked).length
    readonly property bool selecting: pickedCount > 0
    // Every direct series card in the order the page shows them, each once (stacks open
    // their own franchise view rather than being bulk-selected directly)
    function shownIds() {
        var seen = {}, out = []
        for (var i = 0; i < sections.length; i++) {
            var items = sections[i].items || []
            for (var j = 0; j < items.length; j++) {
                if (items[j].kind === "stack") continue
                var id = items[j].id
                if (!seen[id]) { seen[id] = true; out.push(id) }
            }
        }
        return out
    }
    function togglePick(id) {
        var next = Object.assign({}, page.picked)
        if (next[id]) delete next[id]
        else next[id] = true
        page.picked = next
        page.anchorId = id
    }
    function togglePickMany(ids) {
        if (!ids || ids.length === 0) return
        var allPicked = ids.every(function(id) { return !!page.picked[id] })
        var next = Object.assign({}, page.picked)
        for (var i = 0; i < ids.length; i++) {
            if (allPicked) delete next[ids[i]]
            else next[ids[i]] = true
        }
        page.picked = next
        page.anchorId = ids[0]
    }
    function pickRange(id) {
        var ids = page.shownIds()
        var from = page.selecting ? ids.indexOf(page.anchorId) : -1, to = ids.indexOf(id)
        if (from < 0 || to < 0) { page.togglePick(id); return }
        var next = Object.assign({}, page.picked)
        for (var i = Math.min(from, to); i <= Math.max(from, to); i++) next[ids[i]] = true
        page.picked = next
    }
    function pickAll() {
        var next = {}
        page.shownIds().forEach(function(id) { next[id] = true })
        page.picked = next
    }
    function clearPicks() { page.picked = ({}); page.anchorId = -1 }
    function pickedIds() { return Object.keys(page.picked).map(Number) }
    // A pick that left the view (a search, a tab, a hide) is no longer picked
    function keepShownPicks() {
        if (!page.selecting) return
        var shown = {}
        page.shownIds().forEach(function(id) { shown[id] = true })
        var next = {}, moved = false
        for (var k in page.picked) { if (shown[k]) next[k] = true; else moved = true }
        if (moved) page.picked = next
    }
    readonly property var pickedCards: { var out = []; for (var k in picked) out.push(Door.card(Number(k))); return out }
    // Rate and a list both need a pick a connected tracker carries
    readonly property bool pickedTracked: pickedCards.some(function(c) { return frame.canSetListStatus(c) })
    readonly property bool pickedUnmatched: pickedCards.some(function(c) { return !c.match_info })
    // One call for every pick. A refusal (nothing reachable, a folder that is away) is the toast
    function act(action, said) {
        var ids = page.pickedIds()
        var r = Door.call("ActOnSeries", { series: ids, action: action })
        if (r.error) { frame.fail(r.error); return null }
        page.clearPicks()
        if (said) frame.toast(said)
        return ids
    }
    function hidePicked() {
        var hide = page.tab !== "Hidden"
        var n = page.pickedCount
        var tracked = page.pickedCards.some(function(c) { return !!(c.match_info && (c.match_info.anilist_id || c.match_info.mal_id)) })
        var ids = page.act({ Hide: { hidden: hide } }, "")
        if (!ids) return
        frame.toast(hide ? words.t(tracked ? "library-hidden-sync-stops" : "library-hidden", { count: n })
                         : words.t("library-unhidden", { count: n }),
                    6, words.t("library-undo"), function() {
                        var u = Door.call("ActOnSeries", { series: ids, action: { Hide: { hidden: !hide } } })
                        if (u.error) frame.fail(u.error)
                    })
    }
    function ratePicked(score) {
        var n = page.pickedCount
        page.act({ Score: { score: score } }, score === null ? words.t("library-clearing-score", { count: n })
                                                             : words.t("library-rating", { count: n, score: words.score(score) }))
    }
    function listPicked(anchor) {
        var lists = frame.listStatusItems(-1, "")
        // Above the bar, clear of it: the menu's rows plus its own padding
        var p = anchor.mapToItem(frame, 0, 0)
        frame.openMenu(p.x, p.y - lists.length * theme.controlHeight - theme.space(8), lists.map(function(l) {
            return { text: l.text, icon: l.icon, action: function() {
                var n = page.pickedCount
                page.act({ ListStatus: { status: l.status } }, words.t("library-moving", { count: n, list: l.text }))
            } }
        }), { from: anchor })
    }
    function rescanPicked() { var n = page.pickedCount; page.act("Rescan", words.t("library-rescanning", { count: n })) }
    function matchPicked() {
        var n = page.pickedCards.filter(function(c) { return !c.match_info }).length
        page.act("FindMatch", words.t("library-finding-matches", { count: n }))
    }

    readonly property var tabs: ["All", "Series", "Movies"]
    // Each order as the core names it, with its words by message ID
    readonly property var sorts: [["LastViewed", "library-sort-last-viewed"], ["Downloaded", "library-sort-downloaded"], ["Alpha", "library-sort-title"],
                                  ["Progress", "library-sort-progress"], ["CommunityScore", "library-sort-average-score"], ["MyScore", "library-sort-my-score"]]
    // The direction in the words of the order it flips: a title runs A to Z, a date newest
    // first, a score highest first
    function directionWords(key, dir) {
        var asc = dir === "Asc"
        if (key === "Alpha") return words.t(asc ? "library-dir-a-to-z" : "library-dir-z-to-a")
        if (key === "LastViewed" || key === "Downloaded") return words.t(asc ? "library-dir-oldest" : "library-dir-newest")
        if (key === "Progress") return words.t(asc ? "library-dir-least-watched" : "library-dir-most-watched")
        return words.t(asc ? "library-dir-lowest" : "library-dir-highest")
    }
    // The cuts. A stored "Related" (the cut before the franchise toggle) reads as Season
    // with the toggle on, which is what it was.
    readonly property var arrangements: [["None", "library-group-none"], ["Season", "library-group-season"], ["Type", "library-group-type"], ["Genre", "library-group-genre"], ["WatchState", "library-group-watch-state"]]
    function cutOf(key) { return key === "Related" ? "Season" : key }
    // A section's title as shown. A season section comes from the core as its code and year,
    // "Fall 2025", and is worded in the app's language; any other title is shown as it came
    function sectionTitle(title) {
        var m = /^(Winter|Spring|Summer|Fall) (\d{4})$/.exec(title)   // i18n: none
        return m ? words.t("airing-season", { season: m[1], year: m[2] }) : title
    }
    // Loaded-with copies, not bindings on Door.preferences: seeded once in
    // Component.onCompleted, ordinary state from then on, so the preferences-changed
    // handler below can compare what moved.
    property string tab: "All"
    property string sort: "Alpha"
    property string direction: "Asc"
    property string titleLanguage: "Romaji"
    property bool showWatched: false
    property string arrange: "None"
    // Stack multi-release franchises into one stacked card inside their lead series' section
    property bool groupFranchises: true
    property string query: props.q || ""
    // A genre picked on Home: the grid holds that genre's series only, until cleared
    property string genre: props.genre || ""
    // A franchise stack opened from the grid: shows every release of that franchise unstacked
    property string franchiseId: props.franchise || ""
    property string franchiseTitle: props.franchiseTitle || ""
    property bool hiddenExist: false
    property bool watchedExist: false
    property bool libraryEmpty: false
    // A read that failed says so with Try again, never as an empty library
    property bool loadFailed: false
    function showAll() { tab = "All"; persist(); reload() }
    property real nowMs: Date.now()

    function syncProps() {
        var p = {}
        if (page.query !== "") p.q = page.query
        if (page.genre !== "") p.genre = page.genre
        if (page.franchiseId !== "") { p.franchise = page.franchiseId; p.franchiseTitle = page.franchiseTitle }
        frame.nav.current.props = p
    }
    function openFranchise(fid, title) {
        var label = String(title || "")
        frame.go("library", { franchise: String(fid || ""), franchiseTitle: label, q: page.query, genre: page.genre }, label)
    }
    function clearFranchise() {
        var back = frame.nav.canBack && frame.nav.trail && frame.nav.at > 0 ? frame.nav.trail[frame.nav.at - 1] : null
        if (back && back.page === "library" && !(back.props && back.props.franchise)) {
            frame.back()
            return
        }
        page.franchiseId = ""
        page.franchiseTitle = ""
        page.clearPicks()
        page.syncProps()
        page.reload()
    }
    function clearGenre() {
        page.genre = ""
        page.syncProps()
        frame.nav.relabel("")
        page.reload()
    }
    function persist() {
        var c = { library_sort: sort, library_direction: direction, library_arrange: arrange }
        if (tab !== "Hidden") c.library_tab = tab
        frame.setPrefs(c, false)
    }
    function pickArrange(key) { arrange = key; persist() }
    // Everything in one list, A to Z: no airing, franchise or dropped sections.
    function plain() { sort = "Alpha"; direction = "Asc"; arrange = "None"; persist(); reload() }
    function pickGroupFranchises(on) {
        frame.setPrefs({ library_group_franchises: on }, false)
    }
    function pickTab(i) { tab = tabNames[i]; clearPicks(); persist(); reload() }
    function pickSort(key) { sort = key; direction = key === "Alpha" ? "Asc" : "Desc"; persist(); reload() }
    function flipDirection() { direction = direction === "Asc" ? "Desc" : "Asc"; persist(); reload() }
    function pickShowWatched(on) {
        frame.setPrefs({ library_show_watched: on }, false)
    }
    readonly property bool showHidden: Door.revealHidden && hiddenExist
    readonly property var tabNames: tabs.concat(watchedExist ? ["Watched"] : []).concat(showHidden ? ["Hidden"] : [])
    // How many each tab holds, from the last read
    property var tabCounts: ({})
    readonly property var tabOptions: tabNames.map(function(t) {
        var k = { All: "all", Series: "series", Movies: "movies", Watched: "watched", Hidden: "hidden" }[t]
        var said = { All: "library-tab-all", Series: "library-tab-series", Movies: "library-tab-movies", Watched: "library-tab-watched", Hidden: "library-tab-hidden" }[t]
        return { text: words.t(said), name: t.toLowerCase(), count: page.tabCounts[k] }
    })
    // What the count beside the title counts, by tab
    function countLine(n) {
        if (page.franchiseId !== "") return words.t("library-franchise-releases", { count: n })
        if (tab === "Movies") return words.t("library-count-movies", { count: n })
        if (tab === "Watched") return words.t("library-count-watched", { count: n })
        if (tab === "Hidden") return words.t("library-count-hidden", { count: n })
        return words.t("library-count-series", { count: n })
    }
    // A section heading's count: the series in it, a stack counting each of its releases
    function sectionCount(sec) { return sec.series_count !== undefined ? sec.series_count : sec.count }
    // The fact beside a section heading ("Next episode in 8h 11m"); the watch-state boxes
    // say all they need in their name, so they carry none
    function sectionFact(sec, fact) {
        if (sec.box === "In progress" || sec.box === "Caught up" || sec.box === "Not started" || sec.box === "On hold" || sec.box === "Completed")
            return ""
        return fact || ""
    }

    // The season now, which the Season cut (library_view.rs) keeps airing series out of
    readonly property var seasonWords: ["Winter", "Spring", "Summer", "Fall"]
    // As a card's season label reads it ("Fall 2026")
    readonly property string currentSeason: {
        var d = new Date(nowMs)
        return seasonWords[Math.floor(d.getMonth() / 3)] + " " + d.getFullYear()
    }
    // The sections, cut in Rust from the lean library read (Door.libraryView, #289): titles,
    // facts and item descriptors (series or franchise stacks), nothing per card.
    property var view: ({ ids: [], count: 0 })
    property var sections: []
    property var facts: []
    property var counts: ({})
    property string viewKey: ""
    function cut() {
        var r = Door.libraryView({ tab: tab, query: query, sort: sort, direction: direction, reveal: Door.revealHidden,
                                   arrange: arrange, group: groupFranchises, genre: genre, franchise: franchiseId,
                                   now: nowMs, season: currentSeason })
        loadFailed = !!r.error
        // A failed read is not an empty library, whatever the last read said
        if (r.error) { libraryEmpty = false; frame.fail(r.error, page.reload); return false }
        var v = r.reply
        counts = v.counts || {}
        if (v.key !== viewKey) {
            viewKey = v.key
            view = { ids: v.ids, count: v.count }
            sections = v.sections
        }
        facts = v.facts
        keepShownPicks()
        return true
    }
    // A change of cut re-cuts at once; the first reload and reload itself cut once, so a
    // visit asks the Door one time, not once per setting it seeds
    property bool settled: false
    onArrangeChanged: if (settled) cut()
    onGroupFranchisesChanged: if (settled) cut()
    onNowMsChanged: if (settled && !reloading) cut()
    property bool reloading: false
    readonly property int shownCount: view.count

    // For a --drive script's evals
    function cardIds() { return view.ids }
    function tileCount() { return view.count }
    function heroCount() { return 0 }
    function boxes() { return sections.filter(function(s) { return s.title !== "" }).map(function(s) { return { title: s.title, airing: s.airing, ids: s.ids } }) }
    function boxOf(id) {
        for (var i = 0; i < sections.length; i++) {
            var s = sections[i]
            if (s.title === "") continue
            if (s.ids && s.ids.indexOf(id) >= 0) return s.title
            var items = s.items || []
            for (var j = 0; j < items.length; j++) {
                if (items[j].ids && items[j].ids.indexOf(id) >= 0) return s.title
            }
        }
        return ""
    }
    function seriesWhere(text) { return view.ids.map(function(id) { return Door.card(id) }).filter(function(c) { return String(c.title).toLowerCase().indexOf(text) >= 0 }).map(function(c) { return { id: c.id, title: c.title, format: c.format, franchise: c.franchise === undefined ? "undefined" : c.franchise } }) }

    // The core's library read is served at once from the last answer while a fresh one
    // runs elsewhere; when that one differs, the page reads again (#289)
    Connections { target: Door; function onReadRefreshed() { if (page.visible) Qt.callLater(page.reload); else page.owed = true } }
    // A reread that came due while the page was hidden, made when it is shown again
    property bool owed: false
    function reload() {
        var keep = scroll.contentY
        owed = false
        reloading = true
        nowMs = Date.now()
        reloading = false
        settled = true
        if (!cut()) return
        var n = counts
        tabCounts = n
        watchedExist = (n.watched || 0) > 0
        hiddenExist = Door.revealHidden && (n.hidden || 0) > 0
        libraryEmpty = (n.all || 0) === 0 && !watchedExist && (n.hidden || 0) === 0
        scroll.contentY = Math.max(0, Math.min(keep, Math.max(0, scroll.contentHeight - scroll.height)))
    }
    Timer { id: debounce; interval: 400; onTriggered: if (page.visible) page.reload(); else page.owed = true }
    function soon() { if (!debounce.running) debounce.start() }
    Timer { id: queryDebounce; interval: 150; onTriggered: { page.query = search.text; page.syncProps(); page.reload() } }
    Timer { interval: 30000; running: page.visible && page.view.count > 0; repeat: true; onTriggered: page.nowMs = Date.now() }
    Connections {
        target: Door
        function onSeriesChanged() { page.soon() }
        function onSeriesRemoved() { page.soon() }
        function onPreferencesChanged(p) {
            var newTab = page.tab === "Hidden" ? page.tab : p.library_tab
            var changed = newTab !== page.tab || p.library_sort !== page.sort
                || p.library_direction !== page.direction || p.title_language !== page.titleLanguage
                || p.library_show_watched !== page.showWatched
            page.tab = newTab
            if (p.library_arrange !== undefined) page.arrange = page.cutOf(p.library_arrange)
            if (p.library_group_franchises !== undefined) page.groupFranchises = p.library_group_franchises === true
            page.sort = p.library_sort
            page.direction = p.library_direction
            page.titleLanguage = p.title_language
            page.showWatched = p.library_show_watched === true
            if (changed) page.soon()
        }
        function onRevealHiddenChanged() { if (page.tab === "Hidden" && !Door.revealHidden) page.tab = "All"; page.soon() }
        // Which libraries show changed (#2353)
        function onEvent(envelope) { if (envelope.kind === "LibrariesChanged") page.soon() }
    }
    Component.onCompleted: {
        // The other computers' libraries are read again on the way in, never on a timer
        // (#1778); what they change comes in as SeriesChanged
        Door.call("LookAtHosts", {})
        var p = Door.preferences
        tab = p.library_tab || "All"
        sort = p.library_sort || "Alpha"
        direction = p.library_direction || "Asc"
        titleLanguage = p.title_language || "Romaji"
        showWatched = p.library_show_watched === true
        arrange = cutOf(p.library_arrange || "None")
        groupFranchises = p.library_group_franchises !== false
        search.text = query
        var asked = props.arrange || (props.group === "Viewed" ? "WatchState" : props.group)
        if (arrangements.some(function(a) { return a[0] === cutOf(asked) })) arrange = cutOf(asked)
        if (props.sort && sorts.some(function(x) { return x[0] === props.sort })) { sort = props.sort; direction = props.sort === "Alpha" ? "Asc" : "Desc" }
        queryDebounce.stop()
        reload()
        // Home's See all names the box it stands for: the page opens on it
        if (props.box) Qt.callLater(page.revealBox, props.box)
    }
    // Shown again: see Frame.qml, the pages. Hidden, it still follows the preferences it shows
    function returned(changed) {
        Door.call("LookAtHosts", {})
        if (changed || page.owed) page.reload()
        else page.nowMs = Date.now()
    }
    function revealBox(title) { // title: the box key Home sends ("In progress", "On hold", or legacy "Watching")
        var key = title === "Watching" ? "In progress" : title // i18n: none
        for (var i = 0; i < boxRepeater.count; i++) {
            var it = boxRepeater.itemAt(i)
            if (it && (it.modelData.box || it.modelData.title) === key) { scroll.contentY = Math.max(0, it.mapToItem(scroll.contentItem, 0, 0).y - theme.space(4)); return }
        }
    }

    // ---- The grid's geometry: as many columns as the width holds at the poster width
    readonly property real gap: theme.space(4)
    readonly property int cols: theme.gridCols(scroll.innerWidth, theme.posterWidth, gap)
    // The columns stretch a little so the row ends on the head's right edge, the search
    // and the controls: every card is the same width, a fraction of a pixel included (#694)
    readonly property real cardWidth: theme.cellWidth(scroll.innerWidth, cols, gap)
    // Respects Comfortable Grid (#1662) when active; 0 plate height in Compact Grid
    readonly property real cardHeight: Math.round(cardWidth * 1.5) + (theme.cardPlateHeight || 0)

    PageScroll {
        id: scroll
        anchors.fill: parent
        visible: !page.libraryEmpty

        // ---- The shared Library header: title, count, centred LibraryTabs, search
        LibraryHeader {
            id: head
            here: "library"
            title: page.franchiseId !== "" ? page.franchiseTitle
                 : page.genre !== "" ? page.genre
                 : words.t("library-title")
            subtitle: page.countLine(page.shownCount)
            subtitleObjectName: "library-count"
            showClear: page.franchiseId !== "" || page.genre !== ""
            clearText: page.franchiseId !== "" ? words.t("library-all-library") : words.t("library-all-genres")
            clearIcon: page.franchiseId !== "" ? "arrow-left" : "x"
            clearObjectName: page.franchiseId !== "" ? "clear-franchise" : "clear-genre"
            onCleared: page.franchiseId !== "" ? page.clearFranchise() : page.clearGenre()

            // Which libraries show (#2353); hidden while no computer is added. The search
            // gives up the picker's width, so the trailing side is no wider than without it
            // and the tabs keep their place on the title's row.
            LibraryPicker { id: picker; anchors.verticalCenter: parent.verticalCenter }
            SearchField {
                id: search
                objectName: "library-search"
                anchors.verticalCenter: parent.verticalCenter
                width: Math.max(theme.space(40), Math.min(theme.space(72), Math.max(theme.space(40), head.width * 0.24))
                                - (picker.visible ? picker.width + theme.space(2.5) : 0))
                placeholder: words.t("library-search-placeholder")
                onTextChanged: queryDebounce.restart()
                onCleared: { queryDebounce.stop(); page.query = ""; page.syncProps(); page.reload() }
            }
        }

        // ---- Sub-bar: Library's own filter tabs (All, Series, Movies, Watched/Hidden) on
        // the left; combined Sort + direction pill, Group dropdown, Franchises together chip,
        // and Display popover on the right. Wraps cleanly onto two rows on narrow windows.
        Item {
            id: controls
            width: parent.width
            readonly property bool oneLine: filterSeg.implicitWidth + theme.space(6) + orderRow.naturalWidth <= width
            height: oneLine ? Math.max(filterSeg.height, orderRow.height) : filterSeg.height + theme.space(3) + orderRow.height

            Seg {
                id: filterSeg
                objectName: "library-filter-tabs"
                anchors.left: parent.left
                anchors.top: parent.top
                options: page.tabOptions
                index: Math.max(0, page.tabNames.indexOf(page.tab))
                accessibleName: words.t("rail-library")
                onPicked: function(i) { page.pickTab(i) }
            }

            // A Flow, so on a window too narrow for the controls in one row they wrap
            // again instead of running off the edge
            Flow {
                id: orderRow
                spacing: theme.space(2.5)
                // Every shown control side by side, read from the children so it never
                // drifts from what is in the row
                readonly property real naturalWidth: {
                    var w = 0, n = 0
                    for (var i = 0; i < children.length; i++) {
                        if (!children[i].visible) continue
                        w += children[i].width
                        n++
                    }
                    return w + Math.max(0, n - 1) * spacing
                }
                // A pixel of slack: Flow sums the widths in its own order, and a rounding
                // step must not wrap the last control while oneLine still says one row
                width: controls.oneLine ? Math.ceil(naturalWidth) + 1 : controls.width
                x: controls.oneLine ? controls.width - width : 0
                y: controls.oneLine ? Math.round((controls.height - height) / 2) : filterSeg.height + theme.space(3)

                Dropdown {
                    objectName: "sort-menu"
                    keepOpen: true
                    visible: page.franchiseId === ""
                    prefix: words.t("library-sort")
                    // Sized for the widest sort label + prefix + trailing direction arrow so
                    // changing sorts never widens the pill or flips controls.oneLine
                    minWidth: theme.space(66)
                    options: page.sorts.map(function(s) { return words.t(s[1]) })
                    index: Math.max(0, page.sorts.findIndex(function(s) { return s[0] === page.sort }))
                    trailingIcon: page.direction === "Asc" ? "arrow-up" : "arrow-down"
                    trailingTip: page.directionWords(page.sort, page.direction)
                    trailingObjectName: "sort-direction"
                    onPicked: function(i) { page.pickSort(page.sorts[i][0]) }
                    onTrailingClicked: page.flipDirection()
                }
                Dropdown {
                    objectName: "arrange-menu"
                    keepOpen: true
                    visible: page.franchiseId === ""
                    prefix: words.t("library-group")
                    minWidth: theme.space(42)
                    dividerAfter: 0
                    options: page.arrangements.map(function(a) { return words.t(a[1]) })
                    index: Math.max(0, page.arrangements.findIndex(function(a) { return a[0] === page.arrange }))
                    onPicked: function(i) { page.pickArrange(page.arrangements[i][0]) }
                }
                // Franchise stacking in plain sight beside Group, in play under every cut,
                // Nothing included, so a library with nothing grouped can still group (#1598)
                ToggleChip {
                    objectName: "group-franchises"
                    visible: page.franchiseId === ""
                    checked: page.groupFranchises
                    msg: "library-franchises-together"
                    onToggled: function(on) { page.pickGroupFranchises(on) }
                }
                Button {
                    id: displayBtn
                    objectName: "display-menu"
                    msg: "library-display"
                    icon: "sliders-horizontal"
                    onClicked: displayPop.opened ? displayPop.close() : displayPop.open()

                    QC.Popup {
                        id: displayPop
                        readonly property bool hasGridStyle: typeof Theme.pickGridStyle === "function"
                        // Right-aligned to the button, but never left of the controls: a
                        // wrapped row can put the button at the start of its own line
                        x: Math.max(-(orderRow.x + displayBtn.x), Math.min(0, displayBtn.width - width))
                        margins: theme.space(2)
                        y: displayBtn.height + theme.space(1.5)
                        width: Math.max(theme.space(66), displayCol.implicitWidth + theme.space(8))
                        padding: theme.space(4)
                        closePolicy: QC.Popup.CloseOnEscape | QC.Popup.CloseOnPressOutsideParent
                        // Grows out of the Display button and folds back into it
                        readonly property real originX: displayBtn.width / 2 - displayPop.x
                        readonly property real originY: displayBtn.height / 2 - displayPop.y
                        property real grow: 0
                        enter: Transition {
                            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: theme.motionFast; easing.type: theme.easeOut }
                            NumberAnimation { target: displayPop; property: "grow"; from: 0; to: 1; duration: theme.motionNormal; easing.type: theme.easeOut }
                        }
                        exit: Transition {
                            NumberAnimation { property: "opacity"; to: 0; duration: theme.motionFast; easing.type: theme.easeInOut }
                            NumberAnimation { target: displayPop; property: "grow"; to: 0; duration: theme.motionFast; easing.type: theme.easeInOut }
                        }
                        onOpened: { if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.push("popover", displayPop) }
                        onClosed: if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.pop(displayPop)
                        background: Corner {
                            transform: Scale {
                                origin.x: displayPop.originX; origin.y: displayPop.originY
                                xScale: 0.6 + 0.4 * displayPop.grow; yScale: xScale
                            }
                            radius: theme.radiusTile
                            smoothing: theme.cornerSmoothing
                            color: theme.glassFloat
                            borderColor: theme.lineStrong
                            borderWidth: 1
                        }
                        contentItem: Column {
                            id: displayCol
                            spacing: theme.space(3.5)
                            transform: Scale {
                                origin.x: displayPop.originX - displayPop.padding; origin.y: displayPop.originY - displayPop.padding
                                xScale: 0.6 + 0.4 * displayPop.grow; yScale: xScale
                            }

                            // Grid style switch (activates automatically when #1662 is present)
                            Column {
                                visible: displayPop.hasGridStyle
                                width: parent.width
                                spacing: theme.space(2)
                                Label { msg: "library-grid-style"; role: "ledger"; color: theme.textDim }
                                Seg {
                                    objectName: "display-grid-style"
                                    small: true
                                    options: [
                                        { text: words.t("library-grid-compact"), name: "compact" },
                                        { text: words.t("library-grid-comfortable"), name: "comfortable" }
                                    ]
                                    index: theme.comfortableGrid === true ? 1 : 0
                                    onPicked: function(i) {
                                        if (typeof Theme.pickGridStyle === "function")
                                            Theme.pickGridStyle(i === 1 ? "comfortable" : "compact")
                                    }
                                }
                            }
                            Rectangle {
                                visible: displayPop.hasGridStyle
                                width: parent.width; height: 1; color: theme.line
                            }
                            Item {
                                id: watchedRow
                                readonly property bool live: page.tab !== "Watched" && page.tab !== "Hidden"
                                width: parent.width
                                height: theme.controlHeight
                                opacity: live ? 1 : theme.disabledOpacity
                                // Hover wash, as a clickable setting row has
                                Rectangle {
                                    visible: watchedRow.live && watchedRowArea.containsMouse
                                    x: -theme.space(2); width: parent.width + theme.space(4)
                                    height: parent.height
                                    radius: theme.radiusSm
                                    color: theme.raised
                                }
                                // The whole row flips the switch, label included; the switch
                                // is the Tab stop and what a screen reader names
                                PressArea {
                                    id: watchedRowArea
                                    anchors.fill: parent
                                    anchors.margins: 0
                                    enabled: watchedRow.live
                                    takesFocus: false
                                    ring: false
                                    Accessible.ignored: true
                                    onActivated: page.pickShowWatched(!page.showWatched)
                                }
                                Label {
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    msg: "library-watched-shows"
                                    role: "ui"
                                }
                                Switch {
                                    objectName: "show-watched"
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    enabled: watchedRow.live
                                    checked: page.showWatched
                                    onToggled: function(on) { page.pickShowWatched(on) }
                                }
                            }
                        }
                    }
                }
            }
        }

        TrackerNudge { id: nudge; width: parent.width; height: implicitHeight }

        // ---- The sections
        // Each section is a LazyTile of its own known height (its SectionHead, then whole
        // rows of cards/stacks), so a page of 300 series builds only what is near the view.
        Repeater {
            id: boxRepeater
            model: page.sections
            LazyTile {
                id: box
                required property var modelData
                required property int index
                spends: false
                width: parent.width
                readonly property int rows: Math.ceil(modelData.count / page.cols)
                readonly property real headingHeight: modelData.title !== "" ? theme.textSpace(12) : 0
                height: (modelData.title !== "" ? headingHeight + theme.space(3) : 0)
                        + rows * page.cardHeight + Math.max(0, rows - 1) * page.gap
                sourceComponent: Column {
                    id: section
                    readonly property var modelData: box.modelData
                    readonly property int index: box.index
                    readonly property string slug: String(modelData.title).toLowerCase().replace(/[^a-z0-9]+/g, "-")
                    objectName: modelData.title !== "" ? "box-" + slug : "box-all"
                    width: parent.width
                    spacing: theme.space(3)
                    SectionHead {
                        visible: section.modelData.title !== ""
                        height: visible ? box.headingHeight : 0
                        text: page.sectionTitle(section.modelData.title)
                        textColor: section.modelData.airing ? theme.accentInk : section.modelData.dropped ? theme.textDim : theme.text
                        count: page.sectionCount(section.modelData)
                        fact: page.sectionFact(section.modelData, page.facts[section.index] || "")
                        elideFact: true
                    }
                    Flow {
                        // Half a pixel wider than the column so a row of exactly-fitting
                        // fractional cards never wraps its last card on rounding
                        width: parent.width + 0.5
                        spacing: page.gap
                        Repeater {
                            model: section.modelData.items || []
                            LazyTile {
                                id: tile
                                required property var modelData
                                width: page.cardWidth
                                height: page.cardHeight
                                sourceComponent: tile.modelData.kind === "stack" ? stackTileComp : seriesTileComp
                                Component {
                                    id: seriesTileComp
                                    Card {
                                        readonly property var series: Door.card(tile.modelData.id)
                                        objectName: "tile-" + series.id
                                        item: series
                                        posterWidth: page.cardWidth
                                        nowMs: page.nowMs
                                        selectable: true
                                        ranges: true
                                        selecting: page.selecting
                                        selected: !!page.picked[series.id]
                                        onSelectToggled: page.togglePick(series.id)
                                        onSelectRange: page.pickRange(series.id)
                                        onOpened: frame.go("series", { id: series.id }, series.title)
                                        onPlayed: frame.playNext(series.id, series.title)
                                    }
                                }
                                Component {
                                    id: stackTileComp
                                    FranchiseStackCard {
                                        readonly property var leadCard: Door.card(tile.modelData.id)
                                        objectName: "stack-" + tile.modelData.franchise_id
                                        stack: tile.modelData
                                        lead: leadCard
                                        posterWidth: page.cardWidth
                                        selecting: page.selecting
                                        onSelectToggled: page.togglePickMany(tile.modelData.ids)
                                        onOpened: page.openFranchise(tile.modelData.franchise_id, tile.modelData.title || leadCard.title || "")
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // EmptyState centres itself in its parent, so it gets a plain box in the column
        Item {
            visible: page.view.count === 0 && !page.libraryEmpty
            width: parent.width
            height: visible ? theme.space(60) : 0
            // What the tab holds, as the messages below pick their words by it
            readonly property string what: ({ Series: "series", Movies: "films", Watched: "watched", Hidden: "hidden" })[page.tab] || "shows"
            EmptyState {
                objectName: "library-nothing-here"
                icon: page.loadFailed ? "circle-alert" : "search"
                title: page.loadFailed ? words.t("library-load-failed-title")
                     : page.query !== "" ? words.t("library-no-matches", { query: page.query })
                     : page.genre !== "" ? words.t("library-none-in-genre", { genre: page.genre, what: parent.what })
                     : words.t("library-none-here", { what: parent.what })
                Button { visible: page.loadFailed; msg: "action-try-again"; icon: "refresh-cw"; primary: true; onClicked: page.reload() }
                Button { visible: !page.loadFailed && page.query !== ""; msg: "library-clear-search"; icon: "x"; onClicked: { search.text = ""; queryDebounce.stop(); page.query = ""; page.syncProps(); page.reload() } }
                Button { visible: !page.loadFailed && page.query === "" && page.franchiseId !== ""; msg: "library-all-library"; icon: "arrow-left"; onClicked: page.clearFranchise() }
                Button { visible: !page.loadFailed && page.query === "" && page.franchiseId === "" && page.genre !== ""; msg: "library-all-genres"; icon: "x"; onClicked: page.clearGenre() }
                Button { visible: !page.loadFailed && page.query === "" && page.franchiseId === "" && page.genre === "" && page.tab !== "All"; msg: "library-show-all"; icon: "layout-grid"; onClicked: page.showAll() }
            }
        }
    }

    // ---- Picking: how many, and what to do with all of them. Each action is greyed out when
    // no pick can take it: Rate and a list need a tracker, Find a match a pick without one.
    Rectangle {
        id: pickBar
        objectName: "library-picked"
        visible: page.selecting
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: theme.space(6)
        width: Math.min(parent.width - theme.space(8), pickRow.implicitWidth + theme.space(6))
        height: theme.controlHeight + theme.space(3)
        radius: theme.radiusTile
        color: theme.raised
        border.color: theme.accent
        border.width: 1
        // A click on the bar's own ground stays on the bar, not on the card under it
        MouseArea { anchors.fill: parent }
        // Small buttons on the bar take the pointer over its whole height (#1798); a greyed
        // action stays hoverable so its tip says why
        Row {
            id: pickRow
            anchors.centerIn: parent
            spacing: theme.space(3)
            Label {
                objectName: "library-picked-count"
                anchors.verticalCenter: parent.verticalCenter
                msg: "library-picked"; msgArgs: ({ count: page.pickedCount })
                role: "ui"
            }
            Button {
                objectName: "library-picked-all"
                small: true; flat: true
                hitHeight: pickBar.height
                visible: page.pickedCount < page.shownIds().length
                msg: "library-pick-all"; icon: "check-check"
                onClicked: page.pickAll()
                Tooltip { msg: "library-pick-all-tip" }
            }
            Button {
                objectName: "library-picked-hide"
                small: true
                hitHeight: pickBar.height
                text: page.tab === "Hidden" ? words.t("library-unhide") : words.t("library-hide")
                icon: page.tab === "Hidden" ? "eye" : "eye-off"
                onClicked: page.hidePicked()
            }
            Button {
                id: rateButton
                objectName: "library-picked-rate"
                small: true
                hitHeight: pickBar.height
                interactive: page.pickedTracked
                msg: "library-rate"; icon: "star"
                onClicked: pickScore.need().openAt(rateButton, -1)
                Tooltip { text: rateButton.interactive ? words.t("library-rate-tip") : words.t("library-needs-tracker") }
            }
            Button {
                id: listButton
                objectName: "library-picked-list"
                small: true
                hitHeight: pickBar.height
                interactive: page.pickedTracked
                msg: "library-move-to-list"; icon: "bookmark"
                onClicked: page.listPicked(listButton)
                Tooltip { text: listButton.interactive ? "" : words.t("library-needs-tracker") }
            }
            Button {
                objectName: "library-picked-rescan"
                small: true
                hitHeight: pickBar.height
                msg: "library-rescan"; icon: "refresh-cw"
                onClicked: page.rescanPicked()
            }
            Button {
                id: matchButton
                objectName: "library-picked-match"
                small: true
                hitHeight: pickBar.height
                interactive: page.pickedUnmatched
                msg: "library-find-match"; icon: "link"
                onClicked: page.matchPicked()
                Tooltip { text: matchButton.interactive ? words.t("library-find-match-tip") : words.t("library-all-matched") }
            }
            Button { objectName: "library-picked-cancel"; small: true; flat: true; hitHeight: pickBar.height; msg: "action-cancel"; onClicked: page.clearPicks() }
        }
    }
    Later { id: pickScore; parent: frame.overlay
        sheet: ScorePicker {
            onSaved: function(v) { page.ratePicked(v) }
            onCleared: page.ratePicked(null)
        }
    }

    // The shared LibraryHeader stays over an empty library too, so On my list, Library health,
    // and Stats can be reached before the first folder is added (#1012, #1665)
    LibraryHeader {
        visible: page.libraryEmpty
        x: Math.round((page.width - Math.min(page.width, theme.contentMax)) / 2) + theme.space(8)
        y: theme.space(4)
        width: Math.min(page.width, theme.contentMax) - theme.space(16)
        here: "library"
        title: words.t("library-title")
        subtitle: page.countLine(0)
        // A pick of this computer alone, with no folder of its own, can still be changed
        LibraryPicker { anchors.verticalCenter: parent.verticalCenter }
    }
    // The empty library: no folder, folders still being read, or folders with no video
    LibraryEmpty {
        objectName: "library-empty"
        anchors.centerIn: parent
        visible: page.libraryEmpty
    }
}
