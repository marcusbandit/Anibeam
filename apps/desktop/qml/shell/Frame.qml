// The frame: the rail, the page area with the status strip at its foot and the drawer
// rising from it, and an overlay for menus and tips. Everything in spec 4.1 unit 1 that
// is not a page lives here. The player takes the whole window and hides the rest.
import QtQuick
import QtCore
import QtQuick.Window
import QtCore
import com.marcusrosado.Anibeam

FocusScope {
    id: frame
    // Named hostWindow, not window: a property named the same as the outer id it is bound
    // from ("window: window" in Main.qml) shadows that id with itself and never resolves,
    // a binding loop with no warning at the call site, only at the property it never sets.
    property Window hostWindow
    readonly property alias nav: nav
    readonly property alias overlay: overlay
    readonly property alias escapeStack: escapeStack
    // Read-only handles for --drive evals; named apart from the ids they alias (see above)
    readonly property alias menuPanel: menu
    readonly property alias drawerPanel: drawer
    readonly property Item sheetPanel: connectSheet.item
    readonly property alias tipShown: tip.visible
    readonly property Item pageItem: page.item
    readonly property bool fullWindow: page.item ? (page.item.fullWindow === true) : false
    // Where the Support menu and the Supporters tab send a donation, in one place
    readonly property string kofiUrl: "https://ko-fi.com/marcusbandit" // i18n: none
    readonly property string sponsorsUrl: "https://github.com/sponsors/marcusbandit" // i18n: none
    readonly property string patreonUrl: "https://www.patreon.com/marcusbandit" // i18n: none
    readonly property string windowTitle: words.t("frame-window-title", { page: page.item && page.item.title ? page.item.title : nav.current.label })

    Nav { id: nav; redirect: function(name, props, label) { return frame.castRedirect(name, props, label) } }
    QtObject {
        id: escapeStack
        // Openers push on open and pop on close, so entries is in opening order and the
        // last one is what the user opened most recently: Escape closes that one first.
        // kind is a record, not a rank: ranking by kind let the drawer outrank a picker
        // opened after it, so Escape closed the drawer and left the picker up.
        property var entries: []
        function push(kind, closer) { pop(closer); entries = entries.concat([{ kind: kind, closer: closer }]) }
        function pop(closer) { entries = entries.filter(function(e) { return e.closer !== closer }) }
        function clear() { entries = [] }
        // The newest entry the user can see. The drawer stays open, and on the stack, under
        // the full-window player, where it is hidden; Escape must not be spent on it there.
        // Checked by kind and fullWindow rather than closer.visible: the drawer's visible
        // also tracks its rise, which is still 0 for the first frame after show().
        function top() {
            for (var i = entries.length - 1; i >= 0; i--) {
                if (frame.fullWindow && entries[i].kind === "drawer") continue
                return entries[i]
            }
            return null
        }
    }
    // Named escapePressed, not escape: QML's compiler reserves "escape" (and unescape, eval,
    // isNaN, isFinite, parseInt, parseFloat, encodeURI, the legacy global JS functions) and
    // refuses it as a property, method or signal name on any object, frame included.
    function escapePressed() {
        var top = escapeStack.top()
        if (top) { top.closer.close(); return }
        if (page.item && page.item.escapePressed && page.item.escapePressed()) return
    }
    Keys.onEscapePressed: escapePressed()

    // Hands key focus back when a layer that took it closes: to `prev` (what had it before
    // the layer opened) while that is still on screen, else to the page. Only when the
    // focus is still inside the layer (or nowhere): a field the user clicked into while
    // the layer was up keeps its focus.
    function focusPage(layer, prev) {
        if (!page.item) return
        var f = frame.hostWindow ? frame.hostWindow.activeFocusItem : null
        for (var p = f; p; p = p.parent) if (p === layer) { f = null; break }
        if (f && f !== frame) return
        if (prev && prev.visible && prev !== frame && prev !== frame.hostWindow.contentItem) prev.forceActiveFocus()
        else page.item.forceActiveFocus()
    }

    // The theme maker (#1900): a new one, or one of the person's own
    function editThemes() { return themeEditor.need() }

    // Frame-owned overlays outlive a page. A navigation clears the stack, so they are
    // pushed back after the clear, in the order they were opened.
    function reclaimFrameOwned() {
        function framed(e) { return e.closer === drawer || e.closer === connectSheet.item || e.closer === onboarding || e.closer === roomSheet.item || e.closer === themeEditor.item || e.closer === tourLoader.item }
        var keep = escapeStack.entries.filter(framed)
        // The leaving page is kept (#1914), so what it has open is closed, not forgotten
        escapeStack.entries.filter(function(e) { return !framed(e) }).reverse().forEach(function(e) { if (e.closer && e.closer.close) e.closer.close() })
        escapeStack.clear()
        keep.forEach(function(e) {
            // The tour's first step may leave the page before the tour has faded in
            if (e.closer === drawer ? drawer.open : e.closer === tourLoader.item ? e.closer.active : e.closer.visible) escapeStack.push(e.kind, e.closer)
        })
        hoverSeries = hoverSeriesItem = hoverEpisodeRow = hoverReleaseItem = null
    }

    // Pages by name; a page task swaps its placeholder for the real file
    readonly property var pages: ({
        home: "../pages/HomePage.qml", library: "../pages/LibraryPage.qml", airing: "../pages/AiringPage.qml",
        feed: "../pages/FeedPage.qml", watching: "../pages/WatchingPage.qml", stats: "../pages/StatsPage.qml",
        metadata: "../pages/MetadataPage.qml", downloads: "../downloads/DownloadsPage.qml",
        settings: "../settings/SettingsPage.qml", series: "../series/SeriesPage.qml",
        player: "../player/PlayerPage.qml", show: "../series/ShowPage.qml", cast: "../player/CastPage.qml",
        recommended: "../pages/RecommendedPage.qml"
    })

    // The settings page's own state: the section open, by its id and kept across launches
    // too, and each section's scroll position by id, kept here rather than on the page itself
    // so they survive the page being torn down and rebuilt on every navigation away and back.
    property alias settingsTab: shellPrefs.settingsTab
    property var settingsScroll: ({})
    // Settings edits not saved yet, by tab, for this run
    property var settingsDrafts: ({})

    // The series Home's hero left off on and how far through its turn, for the next visit
    property var heroTurn: null

    function leavingScroll() { return page.item && page.item.scrollY !== undefined ? page.item.scrollY : 0 }
    function go(name, props, label) { nav.open(name, props, label, leavingScroll()) }
    // The next episode of a series in the library, else the series itself when nothing is
    // ready to play
    function playNext(id, title) {
        var r = Door.call("GetSeries", { series: id })
        var d = !r.error ? r.reply.detail : null
        var first = d && d.episodes && d.episodes.length ? d.episodes[0] : null
        var file = d ? (d.next_up ? d.next_up : (d.card.kind === "Movie" && first && (first.downloading === undefined || first.downloading === null) ? first.file : null)) : null
        if (file) go("player", { file: file }, title)
        else go("series", { id: id }, title)
    }
    function back() { nav.back(leavingScroll()) }
    function forward() { nav.forward(leavingScroll()) }

    // ---- The pages (#1914). A page left is kept, hidden, as it was left, and shown again in
    // the frame of the click that goes back to it. One of each rail page is kept and the last
    // few series and shows; the player never is. A hidden page does no work: it reads nothing
    // and its clocks stand still, and `returned(changed)` tells it that it is back, a moment
    // after it is on screen, with whether anything in the core has moved since it was left.
    // A page with no `returned` is kept only while nothing has moved, and one whose `keep` is
    // false when it is left (a sheet open, a job of its own running) goes at once.
    //
    // Which kept page answers a navigation goes by what was asked for. Back, Forward and the
    // rail want the page as it was left. Anything opened with props of its own (a search, a
    // settings tab) wants what the props say, so it is built from them; a series or a show is
    // its id and nothing more, so the kept one is the one asked for.
    //
    // Loaded by URL with props as an initial property, not a Component swapped onto a
    // standing Loader, so a page's own Component.onCompleted sees nav.current.props from
    // its very first tick rather than through a later Loader.onLoaded assignment.
    //
    // Scheduled through Qt.callLater(frame.loadPageNow), a bound method reference, not an
    // inline closure: Qt.callLater only dedups a repeat call to the very same function, and
    // two `Qt.callLater(function() { ... })` calls each build a fresh, distinct closure, so
    // it never saw them as the same request. The startup `--page X` path fires two
    // navigations in one tick (Frame's own Component.onCompleted opens the default
    // "library", then Main.qml's Loader.onLoaded immediately corrects to the requested
    // page), and with two distinct closures queued, both ran and the destination page was
    // built twice. A shared method reference lets Qt.callLater collapse the two calls into
    // one, so loadPageNow runs once per tick and still reads nav.current fresh at execution
    // time.
    function loadPage() { if (frame.devOn) devRecorder.begin(nav.current.page, nav.current.label); Qt.callLater(frame.loadPageNow) }
    readonly property var byId: ["series", "show"]
    // How many pages known by their id are kept at once
    readonly property int keptById: 4
    // Each page opened is one page open in the usage log (#1532), by its short id
    function loadPageNow() {
        // A live reload is taking this frame down, and the next one opens the page (#1585)
        if (frame.hostWindow && frame.hostWindow.reloadingQml) return
        var to = nav.current, key = nav.key(to), old = page.shown
        Door.call("NoteUsage", { page: to.page })
        var kept = null
        if (nav.asLeft || !Object.keys(to.props).length || byId.indexOf(to.page) >= 0)
            kept = page.slots.find(function(s) { return s !== old && s.key === key && s.item && (s.item.returned || s.generation === Door.generation()) }) || null
        // The same page asked for again, or a rail page with other props: built anew
        page.slots.filter(function(s) { return s !== kept && (s.key === key || (s.page === to.page && byId.indexOf(to.page) < 0)) }).forEach(page.drop)
        if (old && page.slots.indexOf(old) >= 0) page.leave(old, kept)
        if (kept) page.enter(kept)
        else page.build(to, key)
        if (frame.devOn) devRecorder.built()
    }
    // An answer that arrived for a hidden page: it reads again when it is back
    Connections { target: Door; function onReadRefreshed() { page.slots.forEach(function(s) { if (s !== page.shown) s.generation = -1 }) } }
    // A page's props can move while it is open (a search typed, a tab picked), so it is kept
    // under the ones it was left with
    Connections { target: nav; function onLeaving() { if (page.shown && page.shown.page === nav.current.page && !page.due) page.shown.key = nav.key(nav.current); page.due = true } }

    // ---- Developer options (#287). Off by default in every build: on under ANIBEAM_DEV=1,
    // else behind the switch in Settings, About. The switches live in shell.conf so a
    // measuring session survives a restart.
    Settings {
        id: devKept
        location: Shell.settingsUrl
        category: "developer"
        property bool enabled: false
        property bool images: true
        property bool hud: true
        property bool hitboxes: false
        property bool readCache: true
        property bool posterPool: true
    }
    readonly property alias devKept: devKept
    // Experimental features (#1785): off until the switch in Settings, Advanced turns on the
    // Experimental section. Kept in shell.conf beside the developer switch.
    Settings {
        id: experimentalKept
        location: Shell.settingsUrl
        category: "experimental"
        property bool enabled: false
    }
    readonly property alias experimentalKept: experimentalKept
    readonly property alias devRecorder: devRecorder
    readonly property bool devOn: Dev.forced || devKept.enabled
    function devApply() { Dev.configure(frame.devOn, devKept.images, devKept.readCache) }
    function devSetImages(on) { devKept.images = on; devRecorder.images = on; devApply() }
    onDevOnChanged: devApply()
    DevRecorder {
        id: devRecorder
        hostWindow: frame.hostWindow
        hostFrame: frame
        enabled: frame.devOn
        images: devKept.images
        onSetImages: function(on) { frame.devSetImages(on) }
    }
    Connections {
        target: frame.hostWindow
        enabled: frame.devOn
        function onFrameSwapped() { devRecorder.frame() }
    }
    // Start-up marks (ANIBEAM_TIMING=1): the first page's first painted frame
    property bool firstPageMarked: false
    property bool firstPagePainted: false
    Connections {
        id: firstPaint
        target: frame.hostWindow
        enabled: false
        function onFrameSwapped() { firstPaint.enabled = false; Dev.mark("first page painted"); frame.firstPagePainted = true } // i18n: none
    }
    // A window nobody sees (a hidden workspace) paints nothing, and starts the rest all the same
    Timer { interval: 2000; running: frame.firstPageMarked && !frame.firstPagePainted; onTriggered: frame.firstPagePainted = true }
    Component.onCompleted: { frame.devApply(); frame.loadPage() }
    // A hovered item destroyed by the navigation never fires its own exit handler, so a
    // tip or a menu opened on the leaving page would otherwise survive onto the next one.
    // The escape stack is cleared for the identical reason: a popover the leaving page
    // owns (a score picker, an inline confirm) is destroyed with it, and any entry it
    // pushed is now a zombie whose closer is gone, so the next escapePressed() would try
    // to call close() on a destroyed object and throw before ever reaching the new page.
    // The drawer and the connect sheet are the exceptions: the frame owns them, they stay
    // open across a navigation (the sheet keeps a typed client id), and
    // reclaimFrameOwned() keeps their entries, in this same handler, so Escape still
    // reaches them; a second Connections on nav.changed would race this one with no
    // ordering guarantee between them.
    Connections { target: nav; function onChanged() { frame.loadPage(); frame.hideTip(); frame.closeMenu(); removeSheet.close(); aboutSheet.close(); sendSheet.close(); whatsNew.close(); scanSummary.close(); frame.reclaimFrameOwned() } }

    Rail {
        id: rail
        visible: !frame.fullWindow
        anchors.left: parent.left; anchors.top: parent.top; anchors.bottom: parent.bottom
        // The control panel belongs to the TV's own icon, whatever place it was opened from
        page: nav.current.page === "cast" ? "" : nav.railPages[nav.railIndex]
        downloadsBadge: frame.downloadsAttention
        settingsBadge: updateNotice.pending
        settingsNote: updateNotice.pending ? updateNotice.headline : ""
        // A rail page opens as it was left; the icon of the page already open takes it back
        // to its top
        onPicked: function(p) {
            // The badge counts complete subscriptions, which the Following lens lists
            if (p === "downloads" && frame.downloadsAttention > 0) {
                frame.downloadsLens = "following"
                if (nav.current.page === p && page.item && page.item.lens !== undefined) page.item.lens = "following"
            }
            // From a page the place holds (Stats under Library) it is a sideways move, as the
            // place's own tabs make, so Back still leaves the place
            if (rail.holders[nav.current.page] === p) nav.sideways(p, frame.leavingScroll())
            else if (nav.current.page !== p) nav.openRail(p, frame.leavingScroll())
            else if (page.item && page.item.scrollY !== undefined) page.item.scrollY = 0
        }
        inRoom: roomState.inRoom
        roomOpen: roomSheet.item !== null && roomSheet.item.open
        onRoomClicked: frame.toggleRoom()
        castShown: castLink.seen || castLink.linked
        castOn: castLink.linked || nav.current.page === "cast" || frame.menuTag === "cast"
        castTip: castLink.linked ? words.t("player-chrome-casting-to", { device: castLink.device.name }) : words.t("player-chrome-cast")
        onCastClicked: function(anchor) { frame.openCastMenu(anchor) }
        supportOpen: frame.menuTag === "support"
        onSupportClicked: function(anchor) {
            // Every click toggles, whether or not the menu is still animating in or out
            if (frame.menuTag === "support") { menu.close(); return }
            var p = anchor.mapToItem(frame, anchor.width + rail.pad + theme.space(2), anchor.height / 2)
            frame.openMenu(p.x, p.y, [
                { text: words.t("rail-support-github-sponsors"), icon: "githubsponsors", iconColor: theme.brand.githubSponsors, action: function() { frame.openLink(frame.sponsorsUrl) } },
                // Patreon's brand colour is black; its logo goes white on a dark surface
                { text: words.t("rail-support-patreon"), icon: "patreon", iconColor: theme.inkLight, action: function() { frame.openLink(frame.patreonUrl) } },
                { text: words.t("rail-support-kofi"), icon: "kofi", iconColor: theme.brand.kofi, action: function() { frame.openLink(frame.kofiUrl) } }
            ], { centred: true, popover: true, tag: "support", opener: anchor, from: anchor })
        }
    }

    Item {
        id: content
        anchors.left: frame.fullWindow ? parent.left : rail.right
        anchors.right: parent.right; anchors.top: parent.top; anchors.bottom: parent.bottom
        // The pages take the whole width so the wheel scrolls them from anywhere; each page
        // centres its own content in a column no wider than theme.contentMax (PageScroll,
        // SettingsTab).

        FocusScope {
            id: page
            x: 0
            width: content.width
            anchors.top: parent.top
            anchors.bottom: frame.fullWindow ? parent.bottom : strip.top
            focus: true
            // The kept pages, the one used last at the end, and the one on screen
            property var slots: []
            property var shown: null
            // A navigation is on its way to loadPageNow
            property bool due: false
            readonly property Item item: shown ? shown.item : null

            function build(to, key) {
                due = false
                var slot = slotOf.createObject(page, { page: to.page, key: key, width: page.width, height: page.height })
                slots = slots.concat([slot])
                shown = slot
                slot.setSource(Qt.resolvedUrl(frame.pages[to.page] || "../ui/PagePlaceholder.qml"), { props: to.props })
                if (!slot.item) return
                if (!frame.firstPageMarked) { frame.firstPageMarked = true; Dev.mark("first page built: " + to.page); firstPaint.enabled = true } // i18n: none
                if (nav.pendingScroll > 0 && slot.item.scrollY !== undefined) Qt.callLater(function() { if (page.shown === slot && slot.item) slot.item.scrollY = nav.pendingScroll })
                slot.item.forceActiveFocus()
                frame.startNotes()
            }
            function enter(slot) {
                due = false
                if (!nav.asLeft && slot.item.reopened) slot.item.reopened()
                slots = slots.filter(function(s) { return s !== slot }).concat([slot])
                shown = slot
                if (slot.item.scrollY !== undefined) slot.item.scrollY = Math.max(0, nav.pendingScroll)
                slot.item.forceActiveFocus()
                back.slot = slot
                back.restart()
                frame.startNotes()
            }
            // `next` is the kept page about to be shown, which is not the one to make room
            function leave(slot, next) {
                if (slot.page === "player" || !slot.item || slot.item.keep === false) { drop(slot); return }
                // Left before it could read again, it still owes what happened since it was read
                if (!back.running || back.slot !== slot) slot.generation = Door.generation()
                var few = slots.filter(function(s) { return s !== next && frame.byId.indexOf(s.page) >= 0 })
                few.slice(0, Math.max(0, few.length - frame.keptById)).forEach(drop)
            }
            function drop(slot) {
                slots = slots.filter(function(s) { return s !== slot })
                if (shown === slot) shown = null
                slot.source = ""
                slot.destroy()
            }
            // After the page's first frame back, so what it reads never holds the click up
            Timer {
                id: back
                property var slot: null
                interval: 50
                onTriggered: if (slot && slot === page.shown && slot.item && slot.item.returned) slot.item.returned(Door.generation() !== slot.generation)
            }
            Component {
                id: slotOf
                Loader {
                    id: slot
                    // Its name on the rail, the entry it answers to, and the core's state when left
                    property string page
                    property string key
                    property real generation: 0
                    readonly property bool on: parent.shown === slot
                    visible: on
                    focus: on
                    asynchronous: false
                    // A hidden page keeps the size it was left at, so a resize lays out one page
                    Binding { slot.width: slot.parent.width; slot.height: slot.parent.height; when: slot.on; restoreMode: Binding.RestoreNone }
                }
            }
        }

        // Right-click anywhere outside the player: a menu that always offers Back
        MouseArea {
            anchors.fill: page
            enabled: !frame.fullWindow
            acceptedButtons: Qt.RightButton
            cursorShape: undefined
            propagateComposedEvents: true
            onPressed: function(m) { frame.openContextMenu(mapToItem(frame, m.x, m.y)) }
        }
        // The keyboard's way to the same menu: Shift+F10 or the Menu key, at the focused item
        Shortcut { sequences: ["Shift+F10", "Menu"]; enabled: !frame.fullWindow; onActivated: frame.openContextMenuAtFocus() }

        // The episode on a linked TV, along the foot of every page but its own panel (#1977).
        // The strip and the page end on its top, so it covers nothing.
        CastBar {
            id: castBar
            link: castLink
            shown: !frame.fullWindow && (castLink.item !== null || castLink.failed) && nav.current.page !== "cast"
            anchors.left: parent.left; anchors.right: parent.right
            anchors.bottom: parent.bottom
            onOpened: frame.openCast()
        }
        // The drawer is a floating panel over the page: it lives outside content, above it
        // in z, and rises from the strip's top edge, so the strip that opens it closes it.
        // Seen only while there is something to say (#1012): a job running, an error not yet
        // seen, the drawer open, or developer options on. Idle it keeps its height, so a job
        // starting or ending never moves the page, and fades out; a click on the empty band and
        // Ctrl+L still open the drawer.
        StatusStrip {
            id: strip
            visible: !frame.fullWindow
            speaking: job !== null || Door.unseenErrors > 0 || frame.devOn
            // One band with the rail's foot tile: the same height, the same bottom joint
            height: visible ? rail.footHeight + theme.grout : 0
            open: drawer.open
            joined: drawer.visible
            // Read what the panel says once the arrow is out, before the click
            Timer { interval: 150; running: strip.hovered; onTriggered: drawer.prepare() }
            // Read for the click that follows, not for a later one
            onHoveredChanged: if (!hovered) drawer.ready = false
            openWidth: drawer.width - 1
            maxWidth: content.width
            anchors.left: parent.left
            anchors.bottom: castBar.top
            readonly property var job: Door.runningJobs.length ? Door.runningJobs[0] : null
            // A person reads the plain line; with developer options on, the technical one
            readonly property var line: frame.devOn ? Door.latestLine : Door.latestPlain
            // The plain line in the language the app speaks now (#792): its message ID and
            // arguments, else the words the core said it in, for a line from before IDs
            // A problem in general words says nothing to act on; the log has it
            function plainOf(l) { return l.plain_words && l.plain_words.id.indexOf("event-problem-") === 0 ? "" : l.plain_words ? words.t(l.plain_words.id, l.plain_words.args) : l.plain }
            // A kind or stage as words: "ConnectTracker" reads "Connect tracker", "metadata"
            // reads "Metadata"
            function wordsOf(k) {
                var w = String(k).replace(/([a-z])([A-Z])/g, "$1 $2").replace(/_/g, " ").toLowerCase()
                return w.charAt(0).toUpperCase() + w.slice(1)
            }
            // Nothing has happened yet this run: it says so, rather than a bare stage chip
            stage: frame.devOn ? (job ? wordsOf(job.kind) : (line && line.stage ? wordsOf(line.stage) : words.t("frame-strip-ready"))) : ""
            readonly property string doing: job ? (frame.devOn ? (job.label || wordsOf(job.kind)) : (job.doing || wordsOf(job.kind))) : ""
            // A copy counts bytes, which read as sizes; every other job counts things
            readonly property bool inBytes: !!job && job.kind === "SendToHost"
            message: job ? (job.total > 0 ? words.t("frame-strip-progress", { doing: doing, done: inBytes ? words.bytes(job.done) : job.done, total: inBytes ? words.bytes(job.total) : job.total }) : doing)
                         : (line ? (frame.devOn ? line.message : plainOf(line)) || words.t("frame-strip-idle") : words.t("frame-strip-idle"))
            time: job || !line || !line.at || (!frame.devOn && plainOf(line) === "") ? "" : frame.formatTime(new Date(line.at * 1000))
            running: job !== null
            fraction: job && job.total > 0 ? job.done / job.total : 0
            unseenErrors: Door.unseenErrors
            onClicked: frame.toggleDrawer()
        }
    }
    DevHud {
        visible: frame.devOn && devKept.hud && !frame.fullWindow
        recorder: devRecorder
        // Bottom right, over the page's foot: the top right is where pages put search
        anchors.right: content.right; anchors.rightMargin: theme.space(4)
        anchors.bottom: content.bottom; anchors.bottomMargin: strip.height + castBar.height + theme.space(2)
        z: 450
    }
    // In the window itself, over the popup layer Controls keeps at z 1000001, so an open
    // dropdown's rows are boxed too
    Loader {
        id: hitboxLoader
        parent: frame.hostWindow ? frame.hostWindow.contentItem : frame
        anchors.fill: parent
        z: 1000002
        active: frame.devOn && devKept.hitboxes
        source: "../dev/HitboxOverlay.qml"
        onLoaded: item.targetRoot = Qt.binding(function() { return hitboxLoader.parent })
    }
    // A click beside the panel closes it too
    MouseArea {
        // The log stays up beside a page in use
        enabled: drawer.open && !drawer.logging && !frame.fullWindow; visible: enabled
        anchors.left: content.left; anchors.right: content.right; anchors.top: content.top
        anchors.bottom: content.bottom; anchors.bottomMargin: strip.height + castBar.height
        z: 499
        hoverEnabled: true
        cursorShape: Qt.ArrowCursor
        onClicked: drawer.close()
    }
    ActivityDrawer {
        id: drawer
        technical: frame.devOn
        visible: !frame.fullWindow && openness > 0.001
        // Over the rail's hairline, so the two are one surface
        x: content.x - 1
        width: logging ? content.width + 1 : Math.min(content.width, theme.space(116))
        anchors.bottom: content.bottom; anchors.bottomMargin: strip.height + castBar.height
        maxHeight: Math.round(page.height * 0.66)
        z: 500
        onClosed: frame.focusPage(drawer)
    }
    function toggleDrawer() { drawer.toggle() }

    // Tracker sign-in. It lives here, not on a page, because the frame is the one thing
    // always loaded: a connect started from the Watching page, the library's nudge or the
    // sheet over either must still open the browser and still hear back after the page
    // that started it is gone. Every surface that shows a connect reads these maps, keyed
    // by tracker ("Anilist" or "Mal"), and none of them listens to Door on its own.
    readonly property string redirectUrl: "http://127.0.0.1:53682/callback"
    property var connecting: ({})      // the running connect job's id
    property var signInUrls: ({})      // the authorize url, to open it again
    property var connectErrors: ({})   // why the last connect did not finish
    // The same sign-in errors as the bridge gave them, for their plain words (connectErrors
    // keeps the core's text, which the client secret check reads)
    property var connectProblems: ({})
    function connectWords(t) {
        // MyAnimeList asking for the app's client secret is a refusal the core words for
        // people, and the row's Add client secret button is its fix: those words stay
        if (needsSecret(t)) return connectErrors[t]
        var e = connectProblems[t]
        return e ? plainText(e) : connectErrors[t] || ""
    }
    function needsSecret(t) { return /client secret/i.test(connectErrors[t] || "") }
    function connectFailed(t, e) {
        connectErrors = withKey(connectErrors, t, errorText(e))
        connectProblems = withKey(connectProblems, t, e)
    }
    property var connectedAs: ({})     // who the last connect signed in as
    // Bookkeeping by job id rather than by tracker, because the core's events are: a late
    // event of a replaced job must never touch the job that replaced it.
    property var jobTrackers: ({})     // job id -> tracker, for every connect started here
    property var latestJob: ({})       // tracker -> the job id of its most recent connect
    property var expectedCancels: ({}) // job id -> true, for the cancels asked for here
    function trackerName(t) { return t === "Mal" ? "MyAnimeList" : "AniList" }
    // A refusal is a rule the core applied, not something that went wrong, so it reads as a
    // sentence; the bare enum name is what the core sends and is not for anyone to read.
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
    function listIcon(s) { return { Watching: "play", Repeating: "rotate-ccw", Completed: "circle-check", Paused: "pause", Dropped: "ban", Planning: "bookmark" }[s] || "bookmark" }
    // A show from a list or a feed that has a series in the library
    function owned(s) { return s.owned !== null && s.owned !== undefined }
    // The host alone: a login in the address (user:key@host) is never shown
    function feedHost(url) { var m = String(url || "").match(/^[a-z]+:\/\/([^\/?#]+)/i); return m ? m[1].replace(/^.*@/, "") : String(url || "") }
    // A metadata provider as people write it: the core's enum word in, the brand out
    function providerName(p) { return ({ Anilist: "AniList", Mal: "MyAnimeList", Tmdb: "TMDB", Tvmaze: "TVmaze" })[p] || p || "" }
    function trackerAccount(t) { return (t === "Mal" ? Door.trackers.mal : Door.trackers.anilist) || ({}) }
    // Bundled with the build or pasted earlier: either way one click is all a connect needs.
    function hasCredentials(t) { var a = trackerAccount(t); return a.bundled_credentials === true || (a.client_id || "") !== "" }
    // The core runs one sign-in at a time (they share the loopback port), so starting one
    // tracker's would cancel the other's mid-flow. Every Connect asks this first and stands
    // disabled, with the reason as its tip, while the other tracker's browser is out.
    function connectBlockedBy(t) {
        var other = t === "Mal" ? "Anilist" : "Mal"
        return connecting[other] !== undefined ? other : ""
    }
    function blockedTip(t) {
        var other = connectBlockedBy(t)
        return other === "" ? "" : words.t("frame-finish-sign-in", { tracker: trackerName(other) })
    }
    function withKey(map, key, value) {
        var out = {}
        for (var k in map) if (k !== String(key)) out[k] = map[k]
        if (value !== undefined) out[key] = value
        return out
    }
    // The core's error message reads "MyAnimeList did not respond: ..." or "Invalid client
    // id: ...", the shape the log wants; a line that shows it inline wants the sentence
    // after it. A toast goes through fail() instead, which has the plain words and a fix.
    function errorText(e) {
        var m = String(e && e.message ? e.message : "")
        m = m.replace(/^(AniList|MyAnimeList|TMDB|Anilist|Mal|Jikan|Tmdb)( did not respond)?: /, "").replace(/^(io|internal|[Ii]nvalid [a-z_ ]+): /, "")
        return m === "" ? words.t("frame-did-not-work") : m.charAt(0).toUpperCase() + m.slice(1)
    }
    // Downloads wants a source list: searches can run and there is nothing to search (#1003).
    // The settings index dots Downloads by it, and the Source lists group carries the same dot
    // so the page says what the index meant (#1426)
    function wantsSourceList(status) {
        if (!status) return false
        return (status.endpoints || []).length === 0
    }
    // A call error on one line of a page: the bridge's plain words and what to do next, else
    // the core's message trimmed for a person
    function plainText(e) {
        if (e && e.plain) return e.plain + (e.next ? " " + e.next : "")
        return errorText(e)
    }
    // A call error as a toast: what happened and what to do, the button that does it
    // (`retry` runs the same thing again, a settings fix opens that tab), and the core's
    // own message one click away under Details.
    function fail(e, retry) {
        if (!e) return
        var fix = String(e.fix || ""), label = "", act = null
        if (fix === "retry" && retry) { label = words.t("action-try-again"); act = retry }
        else if (fix.indexOf("settings:") === 0) {
            var tab = fix.slice(9)
            label = words.t("action-open-settings"); act = function() { frame.go("settings", { tab: tab }) }
        }
        var said = e.plain ? e.plain + (e.next ? " " + e.next : "") : errorText(e), raw = String(e.message || "")
        frame.toast(said, 8, label, act, raw !== "" && raw !== said ? raw : "")
    }
    // Saves `changes` (preference keys to their new values) over a copy of the current
    // preferences and hands back the reply. A failure goes to fail() with `retry` as its
    // Try again: a function, true to try this same save again, or nothing for no Try again.
    // A caller that handles the error itself, or ignores it, passes false.
    function setPrefs(changes, retry) {
        var p = JSON.parse(JSON.stringify(Door.preferences))
        for (var k in changes) p[k] = changes[k]
        var r = Door.call("SetPreferences", { preferences: p })
        if (r.error && retry !== false) fail(r.error, retry === true ? function() { frame.setPrefs(changes, true) } : retry)
        return r
    }
    // A call off the Qt thread (Door.callAsync), for one that waits on the network or the
    // disk: `done(reply)` runs when the core answers, unless `owner` (the page or panel that
    // asked) is gone by then. Hands back the token, or -1 when the call could not start. A
    // caller that only wants its newest answer keeps the token and checks it in `done`.
    property var asyncCalls: ({})
    function callAsync(name, args, done, owner) {
        var t = Door.callAsync(name, args)
        if (t >= 0) asyncCalls[t] = { done: done, owner: owner || frame }
        return t
    }
    Connections {
        target: Door
        function onCallDone(token, reply) {
            var c = frame.asyncCalls[token]
            if (!c) return
            delete frame.asyncCalls[token]
            if (Qt.isQtObject(c.owner)) c.done(reply)
        }
    }
    // Starts the flow; the browser opens when the core says the listener is up. True when
    // a job started, false with the reason in connectErrors when the call was refused or
    // the other tracker's sign-in is still out.
    function connectTracker(t) {
        if (connectBlockedBy(t) !== "") { toast(blockedTip(t)); return false }
        connectErrors = withKey(connectErrors, t)
        connectProblems = withKey(connectProblems, t)
        connectedAs = withKey(connectedAs, t)
        signInUrls = withKey(signInUrls, t)
        // A second connect of the same tracker replaces the first: the core cancels it,
        // and that cancel was asked for.
        if (connecting[t] !== undefined) expectedCancels = withKey(expectedCancels, connecting[t], true)
        var r = Door.call("ConnectTracker", { tracker: t })
        if (r.error) { connectFailed(t, r.error); return false }
        moveOffers = withKey(moveOffers, t, true)
        connecting = withKey(connecting, t, r.reply.job)
        jobTrackers = withKey(jobTrackers, r.reply.job, t)
        latestJob = withKey(latestJob, t, r.reply.job)
        return true
    }
    function cancelConnect(t) {
        if (connecting[t] === undefined) return
        expectedCancels = withKey(expectedCancels, connecting[t], true)
        Door.call("CancelJob", { job: connecting[t] })
    }
    // Every link in the shell: the desktop's handler through xdg-open (Shell.openUrl), with
    // a toast when it could not start. The file manager for a local path the same way.
    function openLink(url) {
        var u = String(url || "")
        if (u === "") return
        if (!Shell.openUrl(u)) frame.toast(words.t("frame-could-not-open"), 8, words.t("frame-copy"), function() { frame.copyText(u, words.t("frame-copied")) }, u)
    }
    function reopenSignIn(t) { if (signInUrls[t]) frame.openLink(signInUrls[t]) }
    // One click: with credentials the browser opens at once and the sheet only says where
    // to finish; without them the sheet walks the set-up first.
    function openConnect(t) {
        t = t || "Anilist"
        if (connectBlockedBy(t) !== "") { toast(blockedTip(t)); return }
        if (hasCredentials(t) && connecting[t] === undefined) connectTracker(t)
        connectSheet.need().openFor(t)
    }
    Connections {
        target: Door
        // A status write that a tracker refused says so, with the tracker's own reason
        function onListStatusSet(series, status, outcomes) {
            var failed = outcomes.filter(function(o) { return !o.ok }).map(function(o) {
                var tracker = frame.trackerName(o.tracker)
                return o.message ? words.t("frame-status-refused-why", { tracker: tracker, why: o.message }) : words.t("frame-status-refused", { tracker: tracker })
            })
            if (failed.length) frame.toast(failed.join("; "))
        }
        // A connection's first read list is when the list kept here is offered to it (#580).
        // The offer is made when the connect starts, since the read can finish before the
        // connect's own end arrives, and one tracker's offer never takes another's place.
        function onProgressRefreshed(t) {
            var key = String(t).toLowerCase() === "mal" ? "Mal" : "Anilist"
            if (frame.moveOffers[key] !== true) return
            frame.moveOffers = frame.withKey(frame.moveOffers, key)
            moveListsSheet.need().openFor(key)
        }
        function onListsMoved(t, moved, failed) {
            if (failed > 0) frame.toast(words.t("frame-lists-refused", { tracker: frame.trackerName(t), count: failed }))
            else if (moved > 0) frame.toast(words.t("frame-lists-moved", { tracker: frame.trackerName(t), count: moved }))
        }
        // Notes a tracker refused say so the same way; saved ones say where they went
        function onNotesSet(series, outcomes) {
            var failed = outcomes.filter(function(o) { return !o.ok }).map(function(o) {
                var tracker = frame.trackerName(o.tracker)
                return o.message ? words.t("frame-notes-refused-why", { tracker: tracker, why: o.message }) : words.t("frame-notes-refused", { tracker: tracker })
            })
            if (failed.length) frame.toast(failed.join("; "))
            else if (outcomes.length) frame.toast(words.t("frame-notes-saved"))
        }
        // Only the url of the job this tracker is waiting on: one from a flow since replaced
        // would open a sign-in page whose listener is already gone.
        function onAuthUrlReady(t, openUrl, redirectUrl, job) {
            if (frame.connecting[t] !== job) return
            frame.signInUrls = frame.withKey(frame.signInUrls, t, openUrl)
            // A capture run draws the waiting state; it never opens the owner's browser.
            if (Shell.shoot === "" && Shell.driveOut === "") frame.openLink(openUrl)
        }
        // Door sends this ahead of the body's own signal for every terminal event, so it is
        // where a finished job stops being the one a tracker waits on, by id: a replaced
        // job's late end cannot clear the job that replaced it.
        function onJobFinished(job, kind, ok) {
            if (kind !== "ConnectTracker") return
            var t = frame.jobTrackers[job]
            if (t === undefined) return
            if (frame.connecting[t] === job) frame.connecting = frame.withKey(frame.connecting, t)
            if (ok) frame.jobTrackers = frame.withKey(frame.jobTrackers, job)
        }
        // The toast, the receipt and the raise; the bookkeeping is onJobFinished's.
        function onTrackerConnected(t, username) {
            frame.connectedAs = frame.withKey(frame.connectedAs, t, username || frame.trackerName(t))
            frame.toast(words.t("frame-connected", { tracker: frame.trackerName(t), user: username || "?" }))
            // The user is in the browser tab that just closed; bring them back to the app.
            if (frame.hostWindow) Shell.raiseWindow(frame.hostWindow, "")
        }
        function onJobFailed(job, kind, error) {
            if (kind !== "ConnectTracker") return
            var t = frame.jobTrackers[job]
            if (t === undefined) return
            frame.jobTrackers = frame.withKey(frame.jobTrackers, job)
            if (frame.latestJob[t] !== job) return
            // A connect that failed has nothing to offer the list kept here to
            frame.moveOffers = frame.withKey(frame.moveOffers, t)
            frame.connectFailed(t, error)
            // The sheet says it inline when it is up for this tracker; a toast as well would
            // be the same sentence twice.
            if (!connectSheet.visible || connectSheet.item.tracker !== t) {
                // Asking again cannot help a missing secret: the row's button is the fix
                if (frame.needsSecret(t)) frame.toast(frame.connectWords(t), 8)
                else frame.fail(error, function() { frame.connectTracker(t) })
            }
        }
        // A cancel nobody here asked for is a sign-in that stopped under the user. Nothing in
        // the shell starts a connect behind the frame's back today, so this is the guard for
        // the day something does and replaces this one: the user is told, not left waiting.
        function onJobCancelled(job, kind) {
            if (kind !== "ConnectTracker") return
            var t = frame.jobTrackers[job]
            if (t === undefined) return
            frame.jobTrackers = frame.withKey(frame.jobTrackers, job)
            var asked = frame.expectedCancels[job] === true
            frame.expectedCancels = frame.withKey(frame.expectedCancels, job)
            if (!asked && frame.latestJob[t] === job) frame.toast(words.t("frame-sign-in-stopped", { tracker: frame.trackerName(t) }), 8, words.t("action-try-again"), function() { frame.connectTracker(t) })
        }
    }

    // The first run (#193): over the whole frame, the rail included, and under the overlay,
    // so the connect sheet, toasts and tips still draw over it.
    // Built in the background once the first page is up, not with the frame (#1623): it is
    // the largest thing the frame holds and most launches never show it.
    Loader {
        id: onboardingLoader
        anchors.fill: parent
        z: 550
        active: false
        // A first run shows it before the main screen, and a capture drives it straight
        // after asking, so those build it at once
        asynchronous: onboardingKept.done && Shell.shoot === "" && Shell.driveOut === ""
        sourceComponent: Component { Onboarding {} }
        // Callers waiting for it; a walkthrough that fails to build hands them null, so
        // what comes after it in a launch still runs
        property var waiting: []
        function flush() { var w = waiting; waiting = []; w.forEach(function(f) { f(item) }) }
        onLoaded: flush()
        onStatusChanged: if (status === Loader.Error) flush()
    }
    // The walkthrough's own record, read here to know whether this launch is a first run
    Settings {
        id: onboardingKept
        location: Shell.settingsUrl
        category: "onboarding"
        property bool done: false
    }
    readonly property Item onboarding: onboardingLoader.item
    readonly property bool onboardingShown: !!(onboarding && onboarding.visible)
    function withOnboarding(f) {
        if (onboardingLoader.item || onboardingLoader.status === Loader.Error) { f(onboardingLoader.item); return }
        onboardingLoader.waiting.push(f)
        onboardingLoader.active = true
    }
    function openOnboarding(step) { whatsNew.close(); if (tourLoader.item) tourLoader.item.close(); frame.withOnboarding(function(o) { if (o) o.open(step) }) }
    readonly property Item onboardingPanel: onboarding

    // Post-onboarding quick spotlight tour on Home (skippable, runs once unless re-triggered)
    Loader {
        id: tourLoader
        anchors.fill: parent
        z: 560
        asynchronous: true
        source: Qt.resolvedUrl("TourOverlay.qml")
    }
    readonly property Item tourPanel: tourLoader.item
    function startTour(force) { if (tourLoader.item) tourLoader.item.open(force === true) }

    // ---- A linked TV (#1977): the frame keeps the link, so it outlives every page. While
    // linked, an episode played anywhere goes to the TV and its control panel opens, from
    // this one place rather than from each page: a room plays here all the same, and so does
    // the player's own next episode and anything opened with `here`.
    CastLink { id: castLink }
    readonly property alias cast: castLink
    function castRedirect(name, props, label) {
        if (name !== "player" || !castLink.linked || props.here || nav.current.page === "player" || !props.file) return false
        castLink.play(props.file, props.from)
        if (nav.current.page !== "cast") nav.open("cast", {}, label, leavingScroll())
        return true
    }
    function openCast() {
        if (nav.current.page === "cast") return
        var l = castLink.item ? castLink.item.series_title : ""
        go("cast", {}, l)
    }
    // The devices, the linked one lit; picking it opens its panel, picking another links to it
    function castMenuItems() {
        var rows = [], devs = castLink.devices
        if (!devs.length) rows.push({ text: words.t("player-cast-looking"), icon: "loader-circle", enabled: false })
        devs.forEach(function(d) {
            var on = castLink.linked && castLink.device.id === d.id
            rows.push({ text: words.t("player-cast-device", { device: d.name, kind: castLink.kindOf(d) }), icon: on ? "cast" : "tv", iconColor: on ? theme.accent : undefined,
                        enabled: castLink.connecting === "",
                        action: function() { castLink.connect(d, function() { frame.openCast() }) } })
        })
        if (castLink.linked) rows.push({ text: words.t("player-cast-stop", { device: castLink.device.name }), icon: "x", gapBefore: true, action: function() { castLink.stop() } })
        return rows
    }
    function openCastMenu(anchor) {
        if (frame.menuTag === "cast") { menu.close(); return }
        castLink.look()
        var p = anchor.mapToItem(frame, anchor.width + rail.pad + theme.space(2), anchor.height / 2)
        frame.openMenu(p.x, p.y, castMenuItems(), { centred: true, popover: true, tag: "cast", opener: anchor, from: anchor })
    }
    // What turns up while the menu is open joins it
    Connections {
        target: castLink
        function onDevicesChanged() { if (frame.menuTag === "cast") menu.items = frame.castMenuItems() }
        function onLinkedChanged() { if (frame.menuTag === "cast") menu.items = frame.castMenuItems() }
    }

    // Watch together (#846): the room outlives the player, so the frame keeps it. The player
    // opens its own panel from its chrome; anywhere else Ctrl+J and the rail open this one.
    Room { id: roomState }
    readonly property alias room: roomState
    readonly property Item roomSheetPanel: roomSheet.item
    function openRoom() {
        whatsNew.close()
        if (page.item && page.item.openRoomPanel) page.item.openRoomPanel()
        else roomSheet.need().openAt(null)
    }
    function toggleRoom() {
        if (page.item && page.item.toggleRoomPanel) page.item.toggleRoomPanel()
        else if (roomSheet.item && roomSheet.item.open) roomSheet.close()
        else frame.openRoom()
    }
    // A link (anibeam://room/<code>) from the command line or a second launch
    function joinRoomLink(code) {
        if (!code) return
        if (!(page.item && page.item.openRoomPanel)) roomSheet.need().openAt(null)
        else page.item.openRoomPanel()
        roomState.join(code)
    }
    Connections { target: Shell; function onRoomLinkOpened(code) { frame.joinRoomLink(code) } }
    // A magnet link (#1391) from the command line or a second launch: Downloads, with the link
    // in its field. A Downloads page already open takes it where it is; one that opens for it
    // takes it once from here, never from its props, which the rail would hand it again
    property string pendingMagnet: ""
    function openMagnet(link) {
        if (!link) return
        if (nav.current.page === "downloads" && page.item && page.item.takeMagnet) { page.item.takeMagnet(link); return }
        frame.pendingMagnet = link
        frame.go("downloads", {}, words.t("nav-downloads"))
    }
    function takePendingMagnet() { var link = frame.pendingMagnet; frame.pendingMagnet = ""; return link }
    Connections { target: Shell; function onMagnetLinkOpened(link) { frame.openMagnet(link) } }
    // A source list link (#1406, anibeam://add-repo?url=...) from the command line or a second
    // launch: Settings, Downloads, where the source lists panel asks before adding it. A web
    // page can hand over the link but never the yes. `refused` says why a link adds nothing.
    // The panel reads this and clears it on Add or Cancel; a newer link replaces an older one.
    // A first run's walkthrough covers the whole frame, so while it shows the link waits here
    // and Settings, Downloads opens with it once the walkthrough closes, however it closes.
    property var repoLink: null
    function openRepoLink(url, host, refused) {
        if (!url && !refused) return
        frame.repoLink = { url: url, host: host, refused: refused }
        if (!frame.onboardingShown) frame.showRepoLink()
    }
    function showRepoLink() {
        if (!frame.repoLink) return
        var focus = words.t("endpoint-repos-panel-title")
        if (nav.current.page === "settings" && page.item && page.item.open) { page.item.open("downloads", focus); return }
        frame.go("settings", { tab: "downloads", focus: focus }, words.t("nav-settings"))
    }
    Connections { target: Shell; function onRepoLinkOpened(url, host, refused) { frame.openRepoLink(url, host, refused) } }
    // Later, so the walkthrough's own last page (Library, or Settings) is gone first
    Connections { target: onboarding; function onVisibleChanged() { if (!frame.onboardingShown && frame.repoLink) Qt.callLater(frame.showRepoLink) } }
    // Discord (#966): an Ask to Join comes up as an island, and a Join or an accepted invite
    // takes the same road as a room link
    Connections {
        target: Door
        function onEvent(envelope) {
            var b = envelope.body
            if (envelope.kind === "DiscordJoinAsk") discordAsk.add({ user_id: b.user_id, name: b.name, avatar: b.avatar || "", in_room: b.in_room })
            else if (envelope.kind === "DiscordAskGone") discordAsk.drop(b.user_id)
            else if (envelope.kind === "DiscordJoin") frame.takeDiscordJoin()
        }
    }
    // Taken from the core rather than the event, so a join that came before this window
    // was up (Discord launched the app for it) still lands, and only once
    function takeDiscordJoin() {
        var r = Door.call("DiscordTakeJoin", {})
        if (!r.error && r.reply.code) frame.joinRoomLink(r.reply.code)
    }

    // The tracker connect sheet, over everything: the Watching page's empty
    // list, the library's nudge and the Trackers panel all send the user here.
    Later {
        id: connectSheet
        parent: overlay
        sheet: ConnectSheet { objectName: "connect-sheet"; z: 10 }
    }

    // The sheets over a page, none built before it is first opened
    Later { id: roomSheet; parent: overlay; sheet: RoomPanel { } }
    Later { id: themeEditor; parent: overlay; sheet: ThemeEditor { } }
    Later { id: removeSheet; parent: overlay; sheet: RemoveSheet { } }
    Later { id: moveListsSheet; parent: overlay; sheet: MoveListsSheet { } }
    Later { id: aboutSheet; parent: overlay; sheet: AboutEpisodeSheet { } }
    Later { id: sendSheet; parent: overlay; sheet: SendToHostSheet { } }
    Later { id: whatsNew; parent: overlay; sheet: WhatsNew { } }
    Later { id: scanSummary; parent: overlay; sheet: ScanSummary { } }
    Later { id: frameKeys; parent: overlay; sheet: KeyHelp { } }

    // Overlay: menus, tips, toasts, sheets. Above the drawer (z 500), so a menu or a
    // sheet opened over the drawer's region draws over it, not under it.
    Item {
        id: overlay
        anchors.fill: parent
        z: 600
        Menu { id: menu }
        DiscordAsk {
            id: discordAsk
            z: 22
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: parent.top; anchors.topMargin: theme.space(4)
        }
        // A device asking to pair (#557): under a Discord ask when both are up
        PairAsk {
            id: pairAsk
            z: 22
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: discordAsk.visible ? discordAsk.bottom : parent.top
            anchors.topMargin: theme.space(4)
            // Onboarding's devices step shows the request itself; every other step lets
            // the island through
            covered: frame.onboardingShown && frame.onboarding.steps[frame.onboarding.step].key === "devices"
        }
        // Whose computer this is, on one tagged in the tailnet (#1830): under the asks a
        // person waits on, never over an episode, nor over Settings, which has the same pick
        OwnerAsk {
            z: 22
            held: ["player", "settings"].indexOf(nav.current.page) >= 0
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: pairAsk.visible ? pairAsk.bottom : discordAsk.visible ? discordAsk.bottom : parent.top
            anchors.topMargin: theme.space(4)
        }
        UpdateNotice {
            id: updateNotice
            covered: frame.fullWindow || whatsNew.visible || removeSheet.visible || connectSheet.visible || roomSheet.visible || frame.onboardingShown || scanSummary.visible
                     || aboutSheet.visible || sendSheet.visible || moveListsSheet.visible || themeEditor.visible
            anchors.right: parent.right; anchors.rightMargin: theme.space(4)
            anchors.bottom: parent.bottom; anchors.bottomMargin: rail.footHeight + theme.space(4)
        }
        Frost {
            id: tip
            visible: false
            z: 23
            radius: theme.radiusTile
            // A long tip breaks into short lines of about the same length, not one line across
            // the window and not a full line with a single word under it
            readonly property real most: Math.min(theme.textSpace(76), (overlay.width - theme.space(10)) / 1.25)
            readonly property int rows: Math.max(1, Math.ceil(tipLine.advanceWidth / most))
            width: (rows > 1 ? tipText.contentWidth + theme.space(6) : tipText.implicitWidth + theme.space(4)); height: tipText.implicitHeight + theme.space(rows > 1 ? 4 : 2)
            TextMetrics { id: tipLine; font: tipText.font; text: tipText.text }
            Label {
                id: tipText
                x: theme.space(tip.rows > 1 ? 3 : 2); anchors.verticalCenter: parent.verticalCenter
                role: "ui"; font.pointSize: theme.typeSmall
                // Room for the lines to break at words, so the last one never spills a word over
                width: tip.rows > 1 ? tipLine.advanceWidth / tip.rows * 1.25 : implicitWidth
                wrapMode: tip.rows > 1 ? Text.Wrap : Text.NoWrap
            }
        }
        // Privacy mode reveal popover: opened by an active click on any PrivacyBlur item.
        // Clicking the eye pill reveals the item; clicking outside or pressing Escape dismisses it.
        Item {
            id: privacyPopover
            objectName: "privacy-reveal-popover"
            anchors.fill: parent
            visible: false
            z: 25
            property Item target: null
            property var onConfirm: null
            function open(item, confirmFn) {
                target = item
                onConfirm = confirmFn
                var c = item.mapToItem(overlay, item.width / 2, item.height / 2)
                var pad = theme.space(2)
                privacyPill.x = Math.max(pad, Math.min(c.x - privacyPill.width / 2, overlay.width - privacyPill.width - pad))
                privacyPill.y = Math.max(pad, Math.min(c.y - privacyPill.height / 2, overlay.height - privacyPill.height - pad))
                visible = true
                frame.escapeStack.push("popover", privacyPopover)
            }
            function close() {
                if (!visible) return
                visible = false
                target = null
                onConfirm = null
                frame.escapeStack.pop(privacyPopover)
            }
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: privacyPopover.close()
            }
            Frost {
                id: privacyPill
                objectName: "privacy-reveal-button"
                radius: theme.radiusTile
                width: privacyPillRow.implicitWidth + theme.space(4)
                height: Math.max(theme.space(8), privacyPillRow.implicitHeight + theme.space(2))
                borderColor: privacyPillMouse.containsMouse ? theme.accent : theme.lineStrong
                Row {
                    id: privacyPillRow
                    anchors.centerIn: parent
                    spacing: theme.space(1.5)
                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "eye"; size: theme.space(4); color: theme.accentInk }
                    Label { anchors.verticalCenter: parent.verticalCenter; msg: "privacy-show-content"; role: "ui"; font.pointSize: theme.typeSmall; color: theme.text }
                }
                PressArea {
                    id: privacyPillMouse
                    anchors.fill: parent
                    Accessible.name: words.t("privacy-show-content")
                    onActivated: {
                        var fn = privacyPopover.onConfirm
                        privacyPopover.close()
                        if (fn) fn()
                    }
                }
            }
        }
        // A toast: one line, an optional action (Undo), and an x. The pointer on it holds it,
        // so a long line is never taken away mid-read
        Frost {
            id: toastBox
            objectName: "frame-toast"
            visible: false
            z: 22
            radius: theme.radiusTile
            // Centred at the foot, and never on the update island: moved left of it where
            // it fits there, clear of the rail, and set above it where it does not (#1108)
            readonly property real gap: theme.space(4)
            readonly property real centredX: (parent.width - width) / 2
            readonly property real footY: parent.height - theme.space(10) - height
            readonly property bool meetsIsland: updateNotice.visible
                && centredX + width > updateNotice.x - gap
                && footY < updateNotice.y + updateNotice.height + gap && footY + height > updateNotice.y - gap
            readonly property real leftEdge: (rail.visible ? rail.x + rail.width : 0) + gap
            readonly property bool besideIsland: updateNotice.x - gap - width >= leftEdge
            x: !meetsIsland ? centredX : besideIsland ? updateNotice.x - gap - width : centredX
            y: meetsIsland && !besideIsland ? Math.max(0, updateNotice.y - gap - height) : footY
            // An island coming or going under a toast that is up moves it, never jumps it
            Behavior on x { enabled: toastBox.visible; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
            Behavior on y { enabled: toastBox.visible; NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
            width: Math.min(parent.width - theme.space(8), toastRow.implicitWidth + theme.space(4))
            height: toastCol.implicitHeight + theme.space(1)
            property var action: null
            property var dismiss: null
            property string detail: ""
            property bool detailOpen: false
            HoverHandler { id: toastHover }
            Column {
                id: toastCol
                anchors.centerIn: parent
                width: toastRow.implicitWidth
            Row {
                id: toastRow
                spacing: theme.space(2)
                height: theme.controlHeight
                Label {
                    id: toastText
                    anchors.verticalCenter: parent.verticalCenter
                    leftPadding: theme.space(2)
                    width: Math.min(implicitWidth, toastBox.parent.width - theme.space(toastBox.detail !== "" ? 60 : 40))
                    elide: Text.ElideRight
                    role: "ui"
                    // The whole line when the window cuts it; hovering also holds the toast up
                    Tooltip { side: "top"; text: toastText.truncated ? toastText.text : "" }
                }
                Button {
                    id: toastAct
                    objectName: "frame-toast-action"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: text !== ""
                    flat: true; takesFocus: false
                    onClicked: { var a = toastBox.action; toastBox.visible = false; if (a) a() }
                }
                Button {
                    objectName: "frame-toast-details"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: toastBox.detail !== ""
                    text: toastBox.detailOpen ? words.t("frame-toast-hide-details") : words.t("frame-toast-details")
                    flat: true; takesFocus: false
                    onClicked: {
                        toastBox.detailOpen = !toastBox.detailOpen
                        if (toastBox.detailOpen) frame.copyQuiet(toastBox.detail)
                    }
                    Tooltip { text: toastBox.detailOpen ? "" : words.t("frame-toast-details-tip") }
                }
                Button {
                    objectName: "frame-toast-close"
                    anchors.verticalCenter: parent.verticalCenter
                    round: true; flat: true; takesFocus: false
                    icon: "x"
                    onClicked: { toastBox.visible = false; if (toastBox.dismiss) toastBox.dismiss() }
                    Tooltip { msg: "action-close" }
                }
            }
                // The raw text, copied on open, so a report can carry it word for word
                Label {
                    objectName: "frame-toast-detail"
                    visible: toastBox.detailOpen
                    width: parent.width
                    leftPadding: theme.space(2); rightPadding: theme.space(2); bottomPadding: theme.space(2)
                    text: toastBox.detail + "\n" + words.t("frame-copied")
                    role: "ledger"; color: theme.textDim
                    wrapMode: Text.Wrap
                }
            }
            Timer { id: toastTimer; onTriggered: if (toastHover.hovered) restart(); else toastBox.visible = false }
        }
    }
    // What's new: once the first page is up, so the page taking focus as it loads does not
    // take the keys from the sheet. Never in a capture run, which draws what it was asked to;
    // a drive opens it with frame.openWhatsNew(). The check for a newer release goes out
    // at the same moment, under the same rule; a drive shows it with updatePanel.show().
    property bool notesStarted: false
    function startNotes() {
        if (notesStarted) return
        notesStarted = true
        // Before What's new, which keeps a fresh install's version as read: a fresh install
        // gets the first run instead, an older one only has it marked done. A launch after
        // that has nothing to ask the walkthrough, so it never builds it.
        if (!onboardingKept.done) frame.withOnboarding(function(o) { if (o) o.start() })
        if (frame.firstPagePainted) frame.startRest()
        // Started from a room link: join it once the first page is up
        if (Shell.roomLink !== "") Qt.callLater(function() { frame.joinRoomLink(Shell.roomLink) })
        if (Shell.magnetLink !== "") Qt.callLater(function() { frame.openMagnet(Shell.magnetLink) })
        if (Shell.repoLinkUrl !== "" || Shell.repoLinkRefused !== "") Qt.callLater(function() { frame.openRepoLink(Shell.repoLinkUrl, Shell.repoLinkHost, Shell.repoLinkRefused) })
        Qt.callLater(frame.takeDiscordJoin)
    }
    // What a launch does that nobody waits for: behind the first page's first frame
    onFirstPagePaintedChanged: if (notesStarted) startRest()
    function startRest() {
        if (Shell.shoot === "" && Shell.driveOut === "") { whatsNew.need().start(); updateNotice.check() }
        frame.showTrackerNotice()
        frame.noteSources()
        roomState.refresh()
    }
    function openWhatsNew() { whatsNew.need().open() }
    // The core signed MyAnimeList out at launch and asks for a new sign-in (#1416). Once a
    // run; the core brings it back next launch until its x is pressed or the account connects.
    // The core starts beside the window, so it is asked again when the trackers change.
    property bool trackerNoticeShown: false
    Connections { target: Door; enabled: frame.firstPagePainted; function onTrackersChanged() { frame.showTrackerNotice() } }
    function showTrackerNotice() {
        if (frame.trackerNoticeShown || Shell.shoot !== "" || Shell.driveOut !== "") return
        var r = Door.call("GetTrackerNotice", {})
        if (r.error || !r.reply.message) return
        frame.trackerNoticeShown = true
        frame.toast(r.reply.message, 12, words.t("action-connect"), function() { frame.openConnect("Mal") })
        toastBox.dismiss = function() { Door.call("DismissTrackerNotice", {}) }
    }

    // ---- The first scan of a folder added while the app runs (#206): once its scan and the
    // lookup after it settle, the summary says what it found. Folders known at start are the
    // baseline, so a launch never summarises a library it already had.
    property var knownSources: null
    property var firstScans: ({})   // by source id: { path, scanned }
    readonly property Item scanSummaryPanel: scanSummary.item
    function noteSources() {
        var r = Door.call("ListSources", {})
        if (r.error) return
        var ids = {}, add = Object.assign({}, frame.firstScans), fresh = false
        r.reply.sources.forEach(function(src) {
            ids[src.id] = true
            if (frame.knownSources !== null && !frame.knownSources[src.id]) { add[src.id] = { path: src.path, scanned: false }; fresh = true }
        })
        for (var k in add) if (!ids[k]) { delete add[k]; fresh = true }
        frame.knownSources = ids
        if (fresh) frame.firstScans = add
    }
    function scanBusy() {
        var jobs = Door.runningJobs
        for (var i = 0; i < jobs.length; i++) if (/^(Scan|AutoMatch)$/.test(String(jobs[i].kind))) return true
        return false
    }
    function settleFirstScans() {
        var ready = Object.keys(frame.firstScans).filter(function(k) { return frame.firstScans[k].scanned })
        if (!ready.length) return
        // Still working, or the first-run walkthrough is up and shows the same result itself
        var ob = frame["onboardingPanel"]
        if (frame.scanBusy() || (ob && ob.visible) || scanSummary.visible || whatsNew.visible) { firstScanSettle.restart(); return }
        var left = Object.assign({}, frame.firstScans)
        var id = ready[0], path = left[id].path
        delete left[id]
        frame.firstScans = left
        var sum = Door.scanSummary(path)
        if (!sum.error && sum.shows > 0) scanSummary.need().open(path, sum)
        if (ready.length > 1) firstScanSettle.restart()
    }
    // After a scan the lookup starts once the folder settles, a few seconds on; this waits that
    // out, and AutoMatchFinished shortens it
    Timer { id: firstScanSettle; interval: 8000; onTriggered: frame.settleFirstScans() }
    Connections {
        target: Door
        function onSourceChanged(src) { frame.noteSources() }
        // Any scan's end counts, not only one naming the new folder: a folder added while a
        // scan runs is queued onto that job, whose ScanFinished names its first pass's source.
        // The settle step still waits for every Scan and AutoMatch job, so no folder is
        // summarised before its own pass has run.
        function onScanFinished(source, added, changed, removed) {
            var keys = Object.keys(frame.firstScans)
            if (!keys.length) return
            var left = {}
            keys.forEach(function(k) { left[k] = { path: frame.firstScans[k].path, scanned: true } })
            frame.firstScans = left
            firstScanSettle.interval = 8000
            firstScanSettle.restart()
        }
        function onAutoMatchFinished(backfilled, matched, unmatched) {
            if (!Object.keys(frame.firstScans).length) return
            firstScanSettle.interval = 1500
            firstScanSettle.restart()
        }
    }
    // The shell's own choices that more than one page reads, kept in shell.conf. One object
    // for all of them: two Settings on one file do not see each other's writes until they sync.
    Settings {
        id: shellPrefs
        location: Shell.settingsUrl
        category: "shell"
        // The auto-next pill names the next episode; off, it says only its number
        property bool nextNamesEpisode: true
        // The player crops black bars burned into a film's picture (#1632); off, it shows the whole frame
        property bool cropBlackBars: true
        // The Settings section open last, by id; an older number reads as no section
        property string settingsTab: "appearance"
        // Downloads comes back with its last search
        property bool keepDownloadsQuery: true
        // Privacy mode: blurs accounts, emails, tailnet devices, addresses, and local paths
        property bool privacyMode: false
        // Date and time display format: "system", "24h", "12h" and "system", "ymd", "dmy", "mdy"
        property string timeFormat: "system"
        property string dateFormat: "system"
    }
    function formatTime(d) {
        if (shellPrefs.timeFormat === "24h") return Qt.formatTime(d, "HH:mm") // i18n: none
        if (shellPrefs.timeFormat === "12h") return Qt.formatTime(d, "h:mm AP") // i18n: none
        return Qt.formatTime(d, words.t("frame-strip-time-format"))
    }
    function formatDate(d) {
        if (shellPrefs.dateFormat === "ymd") return Qt.formatDate(d, "yyyy-MM-dd") // i18n: none
        if (shellPrefs.dateFormat === "dmy") return Qt.formatDate(d, "dd/MM/yyyy") // i18n: none
        if (shellPrefs.dateFormat === "mdy") return Qt.formatDate(d, "MM/dd/yyyy") // i18n: none
        return Qt.formatDate(d, Qt.DefaultLocaleShortDate)
    }
    function formatDateTime(d) {
        if (shellPrefs.dateFormat === "system" && shellPrefs.timeFormat === "system")
            return Qt.formatDateTime(d, words.t("activity-drawer-stamp-format"))
        return formatDate(d) + " " + formatTime(d)
    }
    PrivacyBlur { id: namesVeil; visible: false }
    // The Tailscale users a computer can belong to, as buttons and lists name them: two of one
    // name are told apart by their login, and privacy mode hides them all
    function userNames(users) {
        return users.map(function(u) {
            var same = users.filter(function(o) { return o.name === u.name }).length > 1
            var name = same && u.login ? u.login : u.name
            return namesVeil.privacyOn ? namesVeil.mask(name) : name
        })
    }
    function askPrivacyReveal(item, confirmFn) { privacyPopover.open(item, confirmFn) }
    function closePrivacyReveal(item) { if (!item || privacyPopover.target === item) privacyPopover.close() }
    // The last Downloads search, for this run only
    property string downloadsQuery: ""
    readonly property alias prefs: shellPrefs
    readonly property Item notesPanel: whatsNew.item
    readonly property alias updatePanel: updateNotice
    // How far the update island reaches into the page, for a page that pins something to its
    // foot (Home's tracker nudge) to lift it clear: up from the page's bottom edge and in from
    // its right edge, both 0 while the island is away (#1093)
    readonly property real islandRise: updateNotice.visible ? Math.max(0, content.y + page.y + page.height - overlay.y - updateNotice.y) : 0
    readonly property real islandReach: updateNotice.visible ? updateNotice.width + updateNotice.anchors.rightMargin : 0

    // The right-click menu at a point: Back and Forward, then what is under the pointer (an
    // episode, a card), the page's own rows, deleting a card's files, and About episode last.
    // `row` is the episode row the menu is for, when the keys opened it; else the one under
    // the pointer.
    function openContextMenu(p, row) {
        if (!row) row = hoverEpisodeRow
        var items = [{ split: [{ text: words.t("action-back"), icon: "arrow-left", action: frame.back, enabled: nav.canBack },
                               { text: words.t("frame-forward"), icon: "arrow-right", action: frame.forward, enabled: nav.canForward, trailing: true }] }]
        // Each kind of row is its own group, with a line between groups
        function group(list) {
            if (!list || !list.length) return
            list[0].gapBefore = true
            items = items.concat(list)
        }
        group(frame.releaseItems())
        group(frame.episodeItems(row))
        group(frame.seriesCardItems())
        if (page.item && page.item.contextItems) group(page.item.contextItems())
        group(frame.seriesDeleteItems())
        group(frame.aboutEpisodeItems(row))
        frame.openMenu(p.x, p.y, items)
    }
    // From the keys: at the focused item, or the middle of the page when nothing has focus
    function openContextMenuAtFocus() {
        var f = frame.hostWindow ? frame.hostWindow.activeFocusItem : null
        var p = f && f !== frame ? f.mapToItem(frame, theme.space(4), Math.min(f.height, theme.space(10))) : Qt.point(frame.width / 2, frame.height / 3)
        openContextMenu(p, frame.episodeRowOf(f))
    }
    // `above`: (x, y) is the menu's bottom right corner, for an opener at the window's foot.
    // `opts` is Menu.openAt's ({ above, centred, popover, tag }); a bare true still means above
    function openMenu(x, y, items, opts) { menu.openAt(x, y, items, opts === true ? { above: true } : opts) }
    readonly property string menuTag: menu.open ? menu.tag : ""
    function closeMenu() { menu.close() }
    // A tip belongs to the area the pointer is over (`area`, the anchor item itself unless a
    // caller anchors the tip on part of a bigger hover area, the way Card anchors on its
    // title). It is refused when the pointer is not inside that area by the time the
    // 600 ms intent fires, and it goes as soon as the area is destroyed (a wall's Loader
    // deactivating the tile, a page change), hidden, moved (a scroll, a re-layout after a
    // search) or left by the pointer: a tip naming a title not under the cursor is a lie.
    property Item tipArea: null
    property point tipOrigin: Qt.point(0, 0)
    onTipAreaChanged: if (!tipArea && tip.visible) tip.visible = false
    HoverHandler { id: pointerWatch }
    function pointerInside(area) {
        if (!area || !pointerWatch.hovered || !area.visible) return false
        var p = area.mapFromItem(frame, pointerWatch.point.position.x, pointerWatch.point.position.y)
        return p.x >= 0 && p.y >= 0 && p.x <= area.width && p.y <= area.height
    }
    // Where the area is, read at its centre: a hover lift scales a card about its centre, so
    // the centre holds still while it grows and only a real move or scroll shifts it (#198)
    function tipCentre(area) { return area.mapToItem(overlay, area.width / 2, area.height / 2) }
    // A tip shown for keyboard focus stays while the item has focus, wherever the pointer is
    property bool tipByFocus: false
    function tipStillTrue() {
        if (!tipArea) return false
        if (tipByFocus ? !tipArea.activeFocus : !pointerInside(tipArea)) return false
        var o = tipCentre(tipArea)
        return Math.abs(o.x - tipOrigin.x) < 1 && Math.abs(o.y - tipOrigin.y) < 1
    }
    // A tip whose area moved or went goes at once. One the pointer only left waits out
    // tipGrace first: crossing the gap to the next item of a row keeps a tip on screen, and
    // that item's tip takes its place in the same spot instead of blinking off and back.
    Timer {
        interval: 100; repeat: true; running: tip.visible
        onTriggered: {
            if (frame.tipStillTrue()) { tipGrace.stop(); return }
            if (!frame.tipArea || !frame.tipArea.visible) { frame.hideTip(); return }
            var o = frame.tipCentre(frame.tipArea)
            if (Math.abs(o.x - frame.tipOrigin.x) >= 1 || Math.abs(o.y - frame.tipOrigin.y) >= 1) frame.hideTip()
            else if (!tipGrace.running) tipGrace.start()
        }
    }
    Timer { id: tipRetry; interval: 32; property var ask: null; onTriggered: if (ask) frame.showTip(ask.item, ask.text, ask.area, true, false, ask.side) }
    Timer { id: tipGrace; interval: 150; onTriggered: if (!frame.tipStillTrue()) frame.hideTip() }
    // A hover leaving `area`: its tip goes after the grace, unless another item's tip has
    // already taken over (the next item's hover can arrive before this one's leave)
    function releaseTip(area) { if (tip.visible && tipArea === area && !tipGrace.running) tipGrace.start() }
    // The item's own hover can reach it before the frame's pointerWatch has seen the same
    // move, so a tip refused for a pointer not yet inside is asked again once, a frame on
    // `byFocus`: the item took keyboard focus, so where the pointer is does not matter
    // `side` is where the tip opens from the item: "bottom" (the default, flipping above when
    // there is no room), "top", "right" or "left" (vertically centred on the item). Every side
    // flips to the opposite one when it would leave the window, and is clamped inside it after.
    function showTip(item, text, area, retried, byFocus, side) {
        area = area || item
        if (!byFocus) {
            if (item && !retried && !frame.pointerInside(area)) { tipRetry.ask = { item: item, text: text, area: area, side: side }; tipRetry.restart(); return }
            if (!item || !frame.pointerInside(area)) { frame.hideTip(); return }
        }
        tipRetry.stop()
        tipGrace.stop()
        tipArea = area
        tipOrigin = tipCentre(area)
        tipByFocus = !!byFocus
        tipText.text = text
        var gap = theme.space(1), edge = theme.space(2)
        var box = item.mapToItem(overlay, 0, 0)
        var inTile = false
        for (var a = item; a; a = a.parent) if (a.objectName === "player-controls") { inTile = true; break }
        var want = inTile ? "top" : (side || "bottom")
        var roomRight = box.x + item.width + gap + tip.width <= overlay.width - edge
        var roomLeft = box.x - gap - tip.width >= edge
        var roomBelow = box.y + item.height + gap + tip.height <= overlay.height - edge
        var roomAbove = box.y - gap - tip.height >= edge
        if (want === "right" && !roomRight && roomLeft) want = "left"
        else if (want === "left" && !roomLeft && roomRight) want = "right"
        else if (want === "bottom" && !roomBelow) want = "top"
        else if (want === "top" && !roomAbove && roomBelow && !inTile) want = "bottom"
        var x, y
        if (want === "right" || want === "left") {
            x = want === "right" ? box.x + item.width + gap : box.x - gap - tip.width
            y = box.y + item.height / 2 - tip.height / 2
        } else {
            x = box.x + item.width / 2 - tip.width / 2
            y = want === "bottom" ? box.y + item.height + gap : box.y - tip.height - gap
        }
        tip.x = Math.max(edge, Math.min(x, overlay.width - tip.width - edge))
        tip.y = Math.max(edge, Math.min(y, overlay.height - tip.height - edge))
        tip.visible = true
    }
    function hideTip() { tipGrace.stop(); tipRetry.stop(); if (tip.visible) tipWarmUntil = Date.now() + 1500; tip.visible = false; tipArea = null }
    // Someone who waited for one tip is reading tips: for a moment after one goes, the next
    // item's tip comes at once instead of after the hover intent
    property real tipWarmUntil: 0
    function tipWarm() { return tip.visible || Date.now() < tipWarmUntil }
    // `actionText` and `action` add a button, Undo for one; it closes the toast and runs.
    // `detail` adds Details, which opens the raw text under the line and copies it.
    function toast(text, seconds, actionText, action, detail) {
        toastBox.detail = detail || ""
        toastBox.detailOpen = false
        toastText.text = text
        toastAct.text = actionText || ""
        toastBox.action = action || null
        toastBox.dismiss = null
        toastBox.visible = true
        toastTimer.interval = (seconds || (action ? 8 : 4)) * 1000
        toastTimer.restart()
    }

    // ---- The removal sheet: every removal on the downloads page asks through it
    readonly property bool removalOpen: removeSheet.visible
    function askRemoval(anchor, spec, done) { removeSheet.need().openAt(anchor, spec, done) }

    // ---- Deleting a series' files from its card (#236). A card or a week row under the
    // pointer names itself here, and the right-click menu then offers its watched episodes
    // or all of them, to the trash, through the removal sheet. Only a library series with
    // files on disk offers it.
    property var hoverSeries: null
    property Item hoverSeriesItem: null
    function hoverCard(item, data, on) {
        if (on) { hoverSeriesItem = item; hoverSeries = data }
        else if (hoverSeriesItem === item) { hoverSeriesItem = null; hoverSeries = null }
    }
    // The menu rows come off the card alone; the files are read only once a row is picked
    // The kind of file a series holds, for the delete rows' words to pick by
    function seriesNoun(c) { return c.kind === "Movie" ? "film" : "episode" }
    // The episode row under the pointer, for its own rows in the right-click menu
    property var hoverEpisodeRow: null
    function hoverEpisode(row, on) {
        if (on) hoverEpisodeRow = row
        else if (hoverEpisodeRow === row) hoverEpisodeRow = null
    }
    // The release row under the pointer, on Downloads
    property var hoverReleaseItem: null
    function hoverRelease(item, on) {
        if (on) hoverReleaseItem = item
        else if (hoverReleaseItem === item) hoverReleaseItem = null
    }
    function releaseItems() {
        var r = hoverReleaseItem
        if (!r || !r.link) return []
        var magnet = String(r.link).indexOf("magnet:") === 0
        var out = [{ text: magnet ? words.t("frame-copy-magnet") : words.t("frame-copy-link"), icon: "link", action: function() { frame.copyText(r.link, magnet ? words.t("frame-magnet-copied") : words.t("frame-link-copied")) } }]
        if (r.page) out.push({ text: words.t("frame-open-release-page"), icon: "external-link", action: function() { frame.openLink(r.page) } })
        return out
    }
    // The episode row that holds `item` (the row itself or anything in it), or null
    function episodeRowOf(item) {
        for (var a = item; a; a = a.parent) if (a.isEpisodeRow === true) return a
        return null
    }
    // The series page that holds `item`, or null
    function seriesPageOf(item) {
        for (var a = item; a; a = a.parent) if (a.objectName === "series-page") return a
        return null
    }
    function episodeItems(row) {
        if (!row || !row.episode || !row.episode.path) return []
        var path = row.episode.path
        var out = []
        if (row.playable && !row.picking) out.push({ text: words.t("action-play"), icon: "play", action: function() { row.play() } })
        // A file on another device comes by name alone: no folder to open here
        if (/[\\/]/.test(path)) {
            out.push({ text: words.t("frame-open-folder"), icon: "folder-open", action: function() { frame.openLink(Fmt.fileUrl(path.replace(/[\\/][^\\/]*$/, ""))) } })
            out.push({ text: words.t("frame-copy-path"), icon: "copy", action: function() { frame.copyText(path, words.t("frame-path-copied")) } })
        }
        if (row.trackable && !row.picking) out.push({ text: row.watched ? words.t("frame-mark-unwatched") : words.t("frame-mark-watched"), icon: "check-check", action: function() { row.marker() } })
        // Send to host (#1779): a whole episode on this device, to each host that takes one
        // A film's page lists its file as a row too: a film is not sent. Both cores go by
        // our own kind, not the provider's format, and so does this
        var seriesPage = frame.seriesPageOf(row)
        var film = !!seriesPage && seriesPage.card.kind === "Movie"
        if (!film && row.playable && !row.onlyThere && row.episode.file !== undefined && Number(row.episode.file) < 4503599627370496) {
            var ep = row.episode
            var title = ep.number !== undefined && ep.number !== null ? words.t("episode-number", { number: ep.number }) : row.title
            frame.receivingHosts().forEach(function(h) {
                out.push({ text: words.t("frame-send-to-host", { device: h.device }), icon: "send", action: function() { sendSheet.need().openFor(ep, title, h) } })
            })
        }
        return out
    }
    // The hosts that take an episode from this device, from the last read of the host libraries
    function receivingHosts() {
        var r = Door.call("ListTargets", {})
        return r.error || !r.reply ? [] : (r.reply.hosts || []).filter(function(h) { return h.receives })
    }
    // A send that started: a toast now, and another when the host has it (Door.sentToHost)
    property var sendJobs: ({})
    function sendingToHost(job, device) {
        var m = Object.assign({}, frame.sendJobs); m[job] = device; frame.sendJobs = m
        frame.toast(words.t("frame-sending-to-host", { device: device }))
    }
    Connections {
        target: Door
        function onSentToHost(job, result) {
            var m = Object.assign({}, frame.sendJobs); delete m[job]; frame.sendJobs = m
            frame.toast(words.t(result.copied ? "frame-sent-to-host-copied" : "frame-sent-to-host", { device: result.device }))
        }
        function onJobFailed(job, kind, error) {
            if (frame.sendJobs[job] === undefined) return
            var m = Object.assign({}, frame.sendJobs); delete m[job]; frame.sendJobs = m
            frame.fail(error)
        }
    }
    // About episode (#1562), the menu's last row: the file behind the row under the pointer
    function aboutEpisodeItems(row) {
        if (!row || !row.episode || !row.episode.path) return []
        var ep = row.episode, title = row.title, isExtra = ep.kind !== undefined
        var isFilm = !isExtra && !!page.item && page.item.isMovie === true
        return [{ text: words.t(isExtra ? "frame-about-file" : isFilm ? "frame-about-film" : "frame-about-episode"), icon: "info",
                  action: function() { aboutSheet.need().openFor(ep, title, isExtra, isFilm) } }]
    }
    // A card's own rows, above the delete ones: open it, its folder, its title, its page
    function seriesCardItems() {
        var c = hoverSeries
        // A card with no folder is not the library's (Airing, a Watching ghost): its id is not ours
        if (!c || !c.path || c.id === undefined || c.id === null) return []
        var out = [{ text: words.t("action-open"), icon: "layers", action: function() { frame.go("series", { id: c.id }, c.title) } },
                   { text: words.t("frame-open-folder"), icon: "folder-open", action: function() { frame.openLink(Fmt.fileUrl(c.path)) } }]
        out.push({ text: words.t("frame-copy-title"), icon: "copy", action: function() { frame.copyText(c.title) } })
        var site = c.site_url || (c.match_info && c.match_info.anilist_id ? "https://anilist.co/anime/" + c.match_info.anilist_id : "")
        if (site) out.push({ text: words.t("frame-open-on-anilist"), icon: "external-link", action: function() { frame.openLink(site) } })
        if (frame.canSetListStatus(c)) {
            // The lists are a group of their own in the menu
            var lists = frame.listStatusItems(c.id, c.list_status)
            lists[0].gapBefore = true
            out = out.concat(lists)
        }
        return out
    }
    // A list status is offered for every series but a hidden one, whose tracker sync is off. It
    // goes to every connected tracker that carries an id for the series, and stays on this
    // device when none does (#213).
    // The trackers a fresh connection will offer the list kept here to, once their list is read
    property var moveOffers: ({})
    // The move sheet for a tracker, from Settings; answers whether there was anything to move
    function openMoveLists(t) { return moveListsSheet.need().openFor(t) }
    // A series Anibeam put a name to: any provider id at all. Show info's sections and Help's
    // count both read it, so the two never disagree.
    function hasMatch(card) {
        return !!card && !!card.match_info && ["anilist_id", "mal_id", "tvmaze_id", "tmdb_id"].some(function(k) { return card.match_info[k] !== null && card.match_info[k] !== undefined })
    }
    function trackerOn(t) { return !!Door.trackers && !!Door.trackers[t] && Door.trackers[t].connected === true }
    function canSetListStatus(c) {
        return !!c && !c.hidden
    }
    // Whether a series' status and score reach a tracker, or stay on this device (#213): a
    // series with no match, or with no account behind its ids, keeps them here
    function listsOnline(c) {
        if (!c || !c.match_info) return false
        return (frame.trackerOn("anilist") && !!c.match_info.anilist_id) || (frame.trackerOn("mal") && !!c.match_info.mal_id)
    }
    // Where a series' status and score go, in a line for a tooltip
    function listHome(c) {
        if (frame.listsOnline(c)) return words.t("frame-list-home-online")
        var m = c && c.match_info
        if (!m || (!m.anilist_id && !m.mal_id)) return words.t("frame-list-home-unmatched")
        if (frame.trackerOn("anilist") || frame.trackerOn("mal")) return words.t("frame-list-home-not-carried")
        return words.t("frame-list-home-offline")
    }
    // The lists a status pill or a card's right-click moves a series to, the one it is on
    // already greyed out. The core writes it to every connected tracker.
    function listStatusItems(id, current) {
        // The core's status code, in menu order, to its words and its icon
        var ids = { Watching: "status-watching", Repeating: "status-rewatching", Planning: "status-planning", Completed: "status-completed", Paused: "status-on-hold", Dropped: "status-dropped" }
        var icons = { Watching: "play", Repeating: "rotate-ccw", Planning: "bookmark", Completed: "circle-check", Paused: "pause", Dropped: "ban" }
        var lists = Object.keys(ids).map(function(code) { return { status: code, text: words.t(ids[code]), icon: icons[code] } })
        return lists.map(function(l) {
            return { text: l.text, icon: l.icon, status: l.status, enabled: l.status !== current,
                     action: function() { frame.setListStatus(id, l.status, l.text) } }
        })
    }
    // True when the write started, so a caller can go on (Start watching plays next)
    function setListStatus(id, status, label) {
        return frame.saidMoved(Door.call("SetListStatus", { series: id, status: status }), label)
    }
    // Done rewatching, back to Completed (#1915)
    function stopRewatch(id) { return frame.saidMoved(Door.call("StopRewatch", { series: id }), words.t("status-completed")) }
    function saidMoved(r, label) {
        if (r.error) { frame.fail(r.error); return false }
        // No job is the list kept on this device, already moved
        frame.toast(r.reply && r.reply.job !== undefined ? words.t("frame-moving-to", { list: label }) : words.t("frame-moved-to", { list: label }))
        return true
    }
    // Plan to watch (#734): Planning on every connected tracker, from a search hit or a Get
    // view. A show already on a list keeps its place there (the core never moves an entry).
    // True when the call went through, whether it started a write or found the show listed.
    function planToWatch(anilistId, title) {
        var t = Door.trackers
        if (!(t && ((t.anilist && t.anilist.connected) || (t.mal && t.mal.connected)))) { openConnect("Anilist"); return false }
        var r = Door.call("PlanToWatch", { anilist_id: anilistId })
        if (r.error) { fail(r.error); return false }
        toast(r.reply && r.reply.job !== undefined ? words.t("frame-plan-added", { title: title }) : words.t("frame-plan-listed", { title: title }))
        return true
    }
    // Text onto the clipboard, and a word that it went
    function copyText(text, what) {
        copyQuiet(text)
        frame.toast(what || words.t("frame-copied"))
    }
    // Text onto the clipboard with no toast, for a caller that shows its own sign
    function copyQuiet(text) {
        clipboardLoader.active = true
        var buf = clipboardLoader.item
        buf.text = String(text || "")
        buf.selectAll()
        buf.copy()
    }
    // A TextEdit only to reach the clipboard, made on the first copy: built with the frame
    // it was 8 ms of every launch (#289)
    Loader { id: clipboardLoader; active: false; sourceComponent: TextEdit { visible: false } }

    // The subtitle defaults, one draft for the Playback and Subtitles tabs: the setting as
    // saved, with the edits still waiting on the 250 ms debounce laid over it. A refresh
    // while edits wait rebuilds the draft from the new setting and lays them on again, so
    // neither side's change is lost; a save the core rejects drops them and shows the
    // setting as it stands.
    property var subtitleDefaults: subtitleSaved()
    property var subtitlePending: []
    function subtitleSaved() { return JSON.parse(JSON.stringify(Door.settings.subtitle_defaults || {})) }
    function subtitleRebuild() {
        var d = subtitleSaved()
        for (var i = 0; i < subtitlePending.length; i++) subtitlePending[i](d)
        if (JSON.stringify(d) !== JSON.stringify(subtitleDefaults)) subtitleDefaults = d
    }
    Connections { target: Door; function onSettingsChanged() { frame.subtitleRebuild() } }

    // ---- Episode out (#212): the core says when an episode of a show on the Watching list
    // airs; the desktop shows it unless Settings turned it off. A click raises the window on
    // the series, or on Get episodes when the library does not have the show.
    Connections {
        target: Door
        function onEpisodeOut(ep) {
            if (Door.preferences.episode_notifications === false) return
            frame.episodesOut[ep.anilist_id] = ep
            Shell.notifyEpisode(ep)
        }
    }
    // The episodes said this run, by AniList id, so a click on one can hand Downloads its titles
    property var episodesOut: ({})
    Connections {
        target: Shell
        function onNotificationOpened(series, anilistId, title, token) {
            if (frame.hostWindow) Shell.raiseWindow(frame.hostWindow, token)
            if (series >= 0) frame.go("series", { id: series }, title)
            else {
                // Downloads searches by the latin titles, so each goes over as AniList has it
                var ep = frame.episodesOut[anilistId] || {}
                frame.go("downloads", { hit: { id: anilistId, title: title, romaji: ep.romaji || title, english: ep.english || "",
                                               native: ep.native || "", cover_url: "", episodes: 0, format: "", year: 0 } }, words.t("nav-downloads"))
            }
        }
    }
    Timer { id: subtitleSave; interval: 250; onTriggered: frame.flushSubtitleDefaults() }
    function editSubtitleDefaults(f) {
        var d = JSON.parse(JSON.stringify(subtitleDefaults))
        f(d)
        subtitlePending = subtitlePending.concat([f])
        subtitleDefaults = d
        subtitleSave.restart()
    }
    // Writes the waiting edits now. The settings tabs call it as they close, while Door is
    // still up, so leaving Settings within the debounce keeps the edit.
    function flushSubtitleDefaults() {
        subtitleSave.stop()
        if (!subtitlePending.length) return
        subtitlePending = []
        var r = Door.call("SetSubtitleDefaults", { defaults: subtitleDefaults })
        if (r.error) { frame.fail(r.error); subtitleRebuild() }
    }
    Component.onDestruction: if (Door.ready) flushSubtitleDefaults()
    function seriesDeleteItems() {
        var c = hoverSeries, anchor = hoverSeriesItem
        if (!c || !c.path || !(c.episodes_on_disk > 0)) return []
        var noun = seriesNoun(c), n = c.episodes_on_disk
        var out = []
        if ((c.watched || 0) > 0 && c.kind !== "Movie")
            out.push({ text: words.t("frame-delete-watched", { kind: noun }), icon: "trash-2", action: function() { frame.askDeleteFiles(anchor, c, true) } })
        out.push({ text: words.t(frame.rulesOf(c.id).length ? "frame-delete-all-unfollow" : "frame-delete-all", { count: n, kind: noun }), icon: "trash-2",
                   action: function() { frame.askDeleteFiles(anchor, c, false) } })
        return out
    }
    // The subscriptions that fill a show's folder, by name, as the last read linked them
    function rulesOf(series) {
        var out = []
        for (var i = 0; i < downloadsRules.length; i++)
            if (downloadsRules[i].show && downloadsRules[i].show.series_id === series) out.push(downloadsRules[i].name)
        return out
    }
    // `whole` (Downloads' On disk, #266) takes the extras too, so the series leaves the disk
    function askDeleteFiles(anchor, c, watchedOnly, whole) {
        var r = Door.call("GetSeries", { series: c.id })
        if (r.error || !r.reply.detail) { r.error ? frame.fail(r.error) : frame.toast(words.t("frame-series-gone")); return }
        // An episode a torrent is still writing is not offered, nor one only a host holds
        // (#1778): the host's files are the host's
        function onlyThere(e) { return !!e.places && e.places.length > 0 && !e.places.some(function(p) { return p.holder === "Here" }) }
        var files = (r.reply.detail.episodes || [])
            .filter(function(e) { return (e.downloading === undefined || e.downloading === null) && (!watchedOnly || e.watched) && !onlyThere(e) })
            .map(function(e) { return e.file })
        var extras = whole ? (r.reply.detail.extras || []).map(function(x) { return x.file }) : []
        // Delete all stops those downloads too, so none finishes and brings the show back
        // (#1495); Delete watched never touches one. Only the episodes the sheet names
        var downloading = watchedOnly ? [] : ((r.reply.detail.card || {}).downloading || []).map(function(d) { return d.number })
        if (!files.length && !extras.length && !downloading.length) { frame.toast(watchedOnly ? words.t("frame-delete-none-watched", { title: c.title }) : words.t("frame-delete-none", { title: c.title })); return }
        var noun = seriesNoun(c)
        // Episodes, not files: two releases of one episode, or a downloading episode with an
        // older whole copy here, are one episode
        var trashed = [], eps = r.reply.detail.episodes || []
        for (var i = 0; i < eps.length; i++)
            if (files.indexOf(eps[i].file) >= 0 && trashed.indexOf(eps[i].number) < 0) trashed.push(eps[i].number)
        var counted = trashed.slice()
        downloading.forEach(function(n) { if (counted.indexOf(n) < 0) counted.push(n) })
        // A film is one film, whatever number its file reads as (#1500)
        if (noun === "film") { counted = counted.slice(0, 1); trashed = trashed.slice(0, 1) }
        var extrasNamed = extras.length ? words.t("frame-delete-extras", { count: extras.length }) : ""
        function phrase(n) {
            var named = n ? words.t("frame-delete-files", { count: n, kind: noun, watched: watchedOnly ? "yes" : "no" }) : ""
            return named && extrasNamed ? words.t("frame-delete-and", { first: named, second: extrasNamed }) : named || extrasNamed
        }
        // The heading names everything that goes; the done toast only what went to the trash
        var what = phrase(counted.length), done = phrase(trashed.length)
        files = files.concat(extras)
        // Delete all stops following the show too (#1483); Delete watched never does. Only
        // when the sheet names the rules, so nothing goes that it did not say
        var rules = watchedOnly ? [] : frame.rulesOf(c.id), unfollow = rules.length > 0
        var base = words.t("frame-delete-base")
        if (rules.length) base += " " + words.t("frame-delete-unfollow-base", { count: rules.length, names: rules.join(", ") })   // i18n: none
        if (downloading.length) base += " " + words.t("frame-delete-downloading", { count: downloading.length, episodes: downloading.join(", "), kind: noun })   // i18n: none
        removeSheet.need().openAt(anchor, {
            heading: words.t("frame-delete-heading", { what: what, title: c.title }),
            base: base,
            rule: false, torrentCount: 0, canFiles: false,
            confirmText: words.t(rules.length ? "frame-delete-unfollow-confirm" : "frame-delete-confirm")
        }, function() {
            frame.callAsync("DeleteEpisodes", { series: c.id, files: files, stop_following: unfollow, stop_downloading: downloading }, function(reply) {
                // A Delete all of only downloading episodes put nothing in the trash, so no toast
                if (reply.error) frame.fail(reply.error)
                else if (done) frame.toast(words.t("frame-delete-done", { what: done, title: c.title }))
            })
        })
    }
    // Delete watched across the library (#266): the frame keeps the reply, so its toast still
    // comes when the page has gone, and one runs at a time
    property real deleteWatchedToken: -1
    // Every series with a file on disk, the watched and hidden ones too, which the All tab
    // leaves out: what Delete watched counts from Downloaded and from Settings (#1484)
    function diskCards(all) {
        var seen = {}, out = []
        ;[all || Door.call("ListLibrary", { tab: "All", query: "", sort: "LastViewed", direction: "Desc", reveal_hidden: false }), Door.call("ListLibrary", { tab: "Watched", query: "", sort: "LastViewed", direction: "Desc", reveal_hidden: false }), Door.call("ListLibrary", { tab: "Hidden", query: "", sort: "LastViewed", direction: "Desc", reveal_hidden: false })].forEach(function(t) {
            if (t.error) return
            ;(t.reply.series || []).forEach(function(c) { if (!seen[c.id] && (c.bytes_on_disk || 0) > 0) { seen[c.id] = true; out.push(c) } })
        })
        return out
    }
    function watchedOf(cards) {
        var finished = cards.filter(function(c) { return c.finished_watched === true })
        return {
            bytes: cards.reduce(function(n, c) { return n + (c.watched_bytes || 0) }, 0),
            episodes: cards.reduce(function(n, c) { return n + (c.watched_on_disk || 0) }, 0),
            finished: finished,
            finishedBytes: finished.reduce(function(n, c) { return n + (c.bytes_on_disk || 0) }, 0)
        }
    }
    function someTitles(cards) {
        var t = cards.slice().sort(function(a, b) { return (b.bytes_on_disk || 0) - (a.bytes_on_disk || 0) }).map(function(c) { return c.title })
        if (t.length <= 3) return t.length === 1 ? t[0] : words.t("downloads-titles-and", { list: t.slice(0, -1).join(", "), last: t[t.length - 1] })
        return words.t("downloads-titles-more", { list: t.slice(0, 3).join(", "), count: t.length - 3 })
    }
    // The torrent client in use by the name it was saved under, once there is more than one
    // to tell apart (the saved ones and Anibeam's own); with one, the client's own name
    function clientNameOf(s) {
        var plain = s && s.torrent_client && s.torrent_client !== "Qbittorrent" ? String(s.torrent_client) : "qBittorrent"
        var saved = s && s.saved_clients ? s.saved_clients : []
        if (!s || saved.length === 0) return plain
        if (s.torrent_mode === "Managed") return words.t("downloads-builtin-client")
        if (saved.length < 2) return plain
        for (var i = 0; i < saved.length; i++) if (saved[i].id === s.active_client) return saved[i].name
        return plain
    }
    // The two choices, every watched episode or every show confirmed done with, picked from
    // a menu at the button and confirmed in the removal sheet. Files only: subscriptions stay.
    // `cards` is a function, read again at each step, so a scan landing while the menu is
    // open never leaves the sheet counting what was there before
    function askDeleteWatched(anchor, cards, client) {
        var w = frame.watchedOf(cards())
        var p = anchor.mapToItem(frame, 0, anchor.height + theme.space(1))
        frame.openMenu(p.x, p.y, [
            { text: words.t("downloads-delete-watched-menu", { count: w.episodes, size: words.bytes(w.bytes) }), icon: "trash-2",
              action: function() { frame.confirmDeleteWatched(anchor, cards, client, false) } },
            { text: words.t("downloads-delete-finished-menu", { count: w.finished.length, size: words.bytes(w.finishedBytes) }), icon: "trash-2",
              action: function() { frame.confirmDeleteWatched(anchor, cards, client, true) } }
        ], { from: anchor })
    }
    function confirmDeleteWatched(anchor, cards, client, finished) {
        var w = frame.watchedOf(cards())
        if (finished ? !w.finished.length : !w.episodes) {
            frame.toast(finished ? words.t("downloads-delete-finished-none") : words.t("downloads-delete-watched-none"))
            return
        }
        frame.askRemoval(anchor, finished ? {
            heading: words.t("downloads-delete-finished-heading", { count: w.finished.length, size: words.bytes(w.finishedBytes) }),
            base: words.t("downloads-delete-finished-base", { titles: frame.someTitles(w.finished), client: client }),
            rule: false, torrentCount: 0, canFiles: false, confirmText: words.t("downloads-move-to-trash")
        } : {
            heading: words.t("downloads-delete-watched-heading", { count: w.episodes, size: words.bytes(w.bytes) }),
            base: words.t("downloads-delete-watched-base", { client: client }),
            rule: false, torrentCount: 0, canFiles: false, confirmText: words.t("downloads-move-to-trash")
        }, function() { frame.deleteWatched(finished) })
    }
    function deleteWatched(finished) {
        if (frame.deleteWatchedToken >= 0) return
        frame.deleteWatchedToken = frame.callAsync("DeleteWatched", { finished_shows: finished }, function(reply) {
            frame.deleteWatchedToken = -1
            var d = reply.reply || {}
            frame.toast(reply.error ? frame.errorText(reply.error)
                : d.episodes > 0 || d.series > 0 ? words.t("frame-delete-watched-done", { count: d.episodes, size: words.bytes(d.bytes) })
                : words.t("frame-delete-nothing"))
        })
    }

    // ---- Quick fixes (#170). The frame sends them and takes the reply, so what follows a fix
    // (the toast, a ticked issue) still happens after the sheet or the page has gone
    function applyFixes(series, changes, report, agent) {
        var fixed = changes.filter(function(c) { return c.reading !== null }).map(function(c) { return c.file })
        return frame.callAsync("FixFiles", { series: series, fixes: changes }, function(reply) {
            // The sheet says why when it is still up; the toast says it when it is not
            if (reply.error) { frame.toast(words.t("frame-fix-not-saved", { error: frame.errorText(reply.error) }), 8); return }
            if (report && fixed.length > 0) frame.reportFix(series, fixed, agent || "")
            else if (fixed.length === 0) frame.toast(words.t("frame-fix-undone", { count: changes.length }))
            else frame.toast(words.t("frame-fix-done", { count: changes.length }))
        })
    }
    // A quick fix's GitHub issue: drafted off the Qt thread, a coding agent's triage first when
    // one is installed, which can take minutes
    function reportFix(series, files, agent) {
        var token = frame.callAsync("ReportFix", { series: series, files: files, app: Shell.release }, function(reply) {
            if (reply.error) { frame.toast(words.t("frame-report-failed", { error: frame.errorText(reply.error) }), 8); return }
            var report = reply.reply.report
            frame.openLink(report.url)
            frame.toast(report.triage_error ? words.t("frame-report-untriaged", { error: report.triage_error })
                        : words.t("frame-report-open"), 8)
        })
        if (token < 0) { frame.toast(words.t("frame-fix-not-drafted")); return }
        frame.toast(agent ? words.t("frame-fix-agent", { agent: agent }) : words.t("frame-fix-opening"), agent ? 8 : 4)
    }

    // ---- Downloads: the subscriptions as last read, shared by the rail's badge and the
    // page. Read once a little after start, then
    // again when the library has settled after a change, since a new episode on disk can
    // finish a show. No poll: a read follows something that happened.
    property var downloadsRules: []
    // The downloads page's two bands, grid or list, for the session
    property string downloadsSubView: "grid"
    property string downloadsDlView: "grid"
    // The Downloads page's lens, and the sources switched by hand (name -> on), for the session
    property string downloadsLens: ""
    property var downloadsSources: ({})
    property bool downloadsRulesRead: false
    property string downloadsRulesError: ""
    readonly property int downloadsAttention: {
        var n = 0
        for (var i = 0; i < downloadsRules.length; i++) if (downloadsRules[i].show && downloadsRules[i].show.complete) n++
        return n
    }
    // Put off while the removal sheet is up: a fresh list rebuilds what it was opened from
    // Another torrent client is in use: the rules read so far were the last one's
    function forgetDownloadsRules() { downloadsRules = []; downloadsRulesRead = false; downloadsRulesError = "" }
    function readDownloadsRules() {
        if (!Door.ready) return
        if (frame.removalOpen) { downloadsReread.restart(); return }
        Door.call("ListSubscriptionRules", {})
        // One torrent read too, so the library knows what is still downloading before
        // the Downloads page is ever opened (the core keeps it fresh while it lasts)
        Door.call("ListTorrents", {})
    }
    Connections {
        target: Door
        function onSubscriptionsRead(rules) { frame.downloadsRules = rules; frame.downloadsRulesRead = true; frame.downloadsRulesError = "" }
        function onDownloadsUnavailable(what, error) {
            if (what !== "subscriptions") return
            frame.downloadsRulesRead = true
            frame.downloadsRulesError = error && error.message ? error.message : words.t("frame-downloads-not-read")
        }
        // A run of removals (Remove RSS for all) asks once, after the last
        function onSubscriptionRemoved(name) { downloadsReread.restart() }
        function onSubscribed(job, result) { downloadsReread.restart() }
        function onScanFinished(source, added, changed, removed) { downloadsSettle.restart() }
        function onSeriesChanged(cards) { downloadsSettle.restart() }
    }
    Timer { interval: 4000; running: Door.ready; onTriggered: frame.readDownloadsRules() }
    Timer { id: downloadsSettle; interval: 10000; onTriggered: frame.readDownloadsRules() }
    Timer { id: downloadsReread; interval: 1500; onTriggered: frame.readDownloadsRules() }

    // ---- Library health badge: unmatched, missing folders, and incomplete finished series,
    // computed in Rust (`Door.libraryHealthCount`) and refreshed only while a Library tab is
    // on screen so playback and other pages pay zero cost on seriesChanged events.
    property int libraryHealthCount: 0
    property bool libraryHealthLoaded: false
    property bool libraryHealthDirty: false
    readonly property bool inLibraryArea: nav.current.page === "library" || nav.current.page === "watching"
                                          || nav.current.page === "metadata" || nav.current.page === "stats"
    function ensureLibraryHealth() {
        if (!libraryHealthLoaded || libraryHealthDirty) Qt.callLater(frame.refreshLibraryHealth)
    }
    function refreshLibraryHealth() {
        if (!Door.ready) return
        if (!frame.inLibraryArea) { frame.libraryHealthDirty = true; return }
        libraryHealthCount = Door.libraryHealthCount(Door.revealHidden)
        libraryHealthLoaded = true
        libraryHealthDirty = false
    }
    function markLibraryHealthDirty() {
        frame.libraryHealthDirty = true
        if (frame.inLibraryArea) healthDebounce.restart()
    }
    Timer { id: healthDebounce; interval: 600; onTriggered: if (frame.inLibraryArea) frame.refreshLibraryHealth() }
    Connections {
        target: Door
        function onSeriesChanged() { frame.markLibraryHealthDirty() }
        function onSeriesRemoved() { frame.markLibraryHealthDirty() }
        function onMatchApplied() { frame.markLibraryHealthDirty() }
        function onRevealHiddenChanged() { frame.markLibraryHealthDirty() }
        function onJobFinished(job, kind, ok) { if (kind === "ClearMatch" || kind === "Refresh") frame.markLibraryHealthDirty() }
    }

    // A search behind What's new would take the keys the sheet still shows, so both close it.
    // On a Library subpage with its own search (On my list, Library health), focus it in place.
    Shortcut {
        sequence: "Ctrl+K"
        onActivated: {
            whatsNew.close()
            var stay = (nav.current.page === "library" || nav.current.page === "watching" || nav.current.page === "metadata")
                       && page.item && page.item.focusSearch
            if (!stay && nav.current.page !== "library") frame.go("library")
            Qt.callLater(function() { if (page.item && page.item.focusSearch) page.item.focusSearch() })
        }
    }
    // Any page with a search takes "/" (the library, metadata)
    Shortcut { sequence: "/"; enabled: !!(page.item && page.item.focusSearch); onActivated: { whatsNew.close(); if (page.item && page.item.focusSearch) page.item.focusSearch() } }
    // Ctrl+F is the browser's own key for the same thing
    Shortcut { sequence: "Ctrl+F"; enabled: !!(page.item && page.item.focusSearch); onActivated: { whatsNew.close(); if (page.item && page.item.focusSearch) page.item.focusSearch() } }
    Shortcut { sequence: "Ctrl+,"; onActivated: if (nav.current.page !== "settings") frame.go("settings") }
    Shortcut { sequence: "Ctrl+L"; enabled: !frame.fullWindow; onActivated: frame.toggleDrawer() }
    // Watch together: the room panel, the player's own while it is up
    Shortcut { sequence: "Ctrl+J"; enabled: !frame.onboardingShown; onActivated: frame.toggleRoom() }
    Shortcut { sequence: "Ctrl+Q"; onActivated: Qt.quit() }
    // The mouse's own back and forward buttons, anywhere in the window. No other area takes
    // these two buttons, so a press reaches this one from under whatever it lands on.
    // It lies over everything, so it gives up the arrow a MouseArea has by default: the cursor
    // is for what is under it.
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.BackButton | Qt.ForwardButton
        cursorShape: undefined
        onPressed: function(m) { if (m.button === Qt.BackButton) frame.back(); else frame.forward() }
    }
    Shortcut { sequence: "Alt+Left"; onActivated: frame.back() }
    Shortcut { sequence: "Alt+Right"; onActivated: frame.forward() }
    // ? anywhere outside the player, which keeps its own list
    Shortcut { sequence: "?"; enabled: !frame.fullWindow; onActivated: frameKeys.item && frameKeys.item.open ? frameKeys.close() : frameKeys.need().show() }
    Shortcut { sequence: "F11"; onActivated: frame.hostWindow.visibility = frame.hostWindow.visibility === Window.FullScreen ? Window.Windowed : Window.FullScreen }
    // A sequence of two keys: while it is enabled Qt takes every F3 and the key after it
    Shortcut { sequence: "F3, G"; enabled: frame.devOn; onActivated: devKept.hitboxes = !devKept.hitboxes } // i18n: none
}
