// The activity panel: grows out of the status strip in the bottom left corner, on the rail's own
// surface, and the strip, now its foot, closes it again. One row per show and day, with its
// poster, what was watched and how far that got; whatever is not about a show is left to the
// log. With developer options on (`technical`) a second tab, Log, shows the core's event stream
// at Info and above in the developer's words, newest first, with the stage and level filters,
// Copy and Clear, and runs of identical lines folded into one row.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Item {
    id: root
    property bool open: false
    property real maxHeight: theme.space(100)
    property var entries: []
    property bool backfilled: false
    property bool technical: false
    // The Log tab, across the whole strip
    property bool logTab: false
    readonly property bool logging: technical && logTab
    readonly property real panelHeight: logging ? maxHeight : Math.min(maxHeight, header.height + 1 + Math.max(theme.textSpace(16), feed.contentHeight))
    signal closed()

    readonly property var stages: ["Library", "Metadata", "Trackers", "Franchise", "Playback", "Store", "System", "Downloads"]
    readonly property var levels: ["Info", "Warn", "Error"]
    // What each stage and level chip reads, by message ID
    readonly property var stageWords: ({ Library: "activity-drawer-stage-library", Metadata: "activity-drawer-stage-metadata", Trackers: "activity-drawer-stage-trackers",
                                         Franchise: "activity-drawer-stage-franchise", Playback: "activity-drawer-stage-playback", Store: "activity-drawer-stage-store",
                                         System: "activity-drawer-stage-system", Downloads: "activity-drawer-stage-downloads" })
    readonly property var levelWords: ({ Info: "activity-drawer-level-info", Warn: "activity-drawer-level-warn", Error: "activity-drawer-level-error" })
    property var stageOn: ({})
    property var levelOn: ({})
    property var expanded: ({})

    // A sheet that slides up from behind the strip and back down behind it
    property real openness: open ? 1 : 0
    Behavior on openness {
        enabled: !theme.reducedMotion
        NumberAnimation { duration: root.open ? theme.motionNormal : theme.motionFast; easing.type: root.open ? theme.easeOut : theme.easeInOut }
    }
    height: panelHeight
    visible: openness > 0.001
    clip: true

    function backfill() {
        var r = Door.call("RecentEvents", { limit: 2000 })
        if (r.error) return
        entries = r.reply.events.slice().reverse().map(toEntry)
        backfilled = true
    }
    // Today's lines say the time; older ones say the day too, so yesterday's error does not
    // read as a fresh one
    function stampOf(at) {
        var d = new Date(at * 1000), now = new Date()
        return d.toDateString() === now.toDateString() ? frame.formatTime(d) : frame.formatDateTime(d)
    }
    // `plainWords` is the plain line as a message ID and its arguments (#792); `said` is the
    // core's own words, for lines from before the core kept their IDs. Worded only where shown,
    // so 2000 lines of log cost nothing until they are.
    function sayOf(w, said) { return w ? words.t(w.id, w.args) : (said || "") }
    // A change to several shows at once comes as one line about none of them
    function manyOf(w) { return !!w && /^core-trackers-(written|on-hold-moved)/.test(w.id) }
    // A kept event names its kind around its fields; a live one has the kind beside them
    function toEntry(e) {
        var b = e.kind ? ({ [e.kind]: e.body }) : e.body
        return { at: e.at, stage: e.stage, level: e.level, msg: e.message, plainWords: e.plain_words || null, said: e.plain || "", seq: e.seq, body: b,
                 about: !!(b && (b.Marked || b.ProgressSet || b.Scored || b.ListStatusSet || b.EpisodeOut || b.TorrentsAdded)) || manyOf(e.plain_words) }
    }
    // A problem is told when it says more than "something went wrong"
    function tells(e) { return e.about || (e.level !== "Info" && (e.plainWords ? e.plainWords.id.indexOf("event-problem-") !== 0 : e.said !== "")) }
    // The rows are made anew once for a burst of lines, and not behind the log
    function retell() { if (open && !logging) { readCards(); tell() } }
    Timer { id: soon; interval: 200; onTriggered: root.retell() }
    onLoggingChanged: Qt.callLater(retell)
    Connections {
        target: words
        function onLangChanged() { root.ready = false; if (root.open) root.tell() }
        // A translation file saved on disk (#1583)
        function onGenerationChanged() { root.ready = false; if (root.open) root.tell() }
    }
    Connections {
        target: Door
        function onEvent(envelope) {
            if (envelope.level === "Debug") return
            if (!root.backfilled) return
            var e = root.toEntry(envelope)
            root.entries = [e].concat(root.entries).slice(0, 2000)
            // Only for a line the panel says something about: its rows are made anew
            if (!root.tells(e)) return
            root.ready = false
            if (root.open && !soon.running) soon.start()
        }
    }

    // Cards by series id, read as the panel opens; a show no longer on disk is asked for by id
    property var cards: ({})
    property var folders: ({})
    property var gone: ({})
    function readCards() {
        var by = {}, at = {}
        ;["All", "Watched"].forEach(function(tab) {
            var r = Door.call("ListLibrary", { tab, query: "", sort: "LastViewed", direction: "Desc", reveal_hidden: false })
            if (!r.error) r.reply.series.forEach(function(c) { by[c.id] = c; if (c.titles && c.titles.folder) at[c.titles.folder] = c.id })
        })
        entries.forEach(function(e) {
            var b = e.body || {}, f = b.Marked || b.ProgressSet || b.Scored || b.ListStatusSet || (b.EpisodeOut ? b.EpisodeOut.episode : null)
            if (!f || f.series === null || by[f.series] !== undefined) return
            if (gone[f.series] === undefined) {
                var r = Door.call("GetSeries", { series: f.series })
                gone[f.series] = r.error || !r.reply.detail ? null : r.reply.detail.card
            }
            by[f.series] = gone[f.series]
        })
        folders = at
        cards = by
    }
    function toggle() { open ? close() : show() }
    // Everything the panel says, read while the pointer is on its way to the click
    property bool ready: false
    function prepare() {
        if (open || ready) return
        if (!backfilled) backfill()
        readCards()
        tell()
        ready = true
    }
    onEntriesChanged: if (!entries.length) { ready = false; if (open) tell() }
    function show() { prepare(); ready = false; feed.contentY = 0; open = true; forceActiveFocus(); Door.markLogSeen(); frame.escapeStack.push("drawer", root) }
    function close() { if (!open) return; open = false; Door.markLogSeen(); frame.escapeStack.pop(root); closed() }
    Component.onDestruction: root.close()

    // The drawer is not rebuilt on navigation, unlike a page's own popovers, so it survives
    // a page switch on its own; Frame's reclaimFrameOwned() keeps its escape-stack entry
    // through the clear on every navigation, so Escape still reaches it after a page
    // change. Nothing here needs to react to navigation. On close, Frame hands key focus
    // back to the page (onClosed), since show() took it.

    function anyOn(o) { for (var k in o) if (o[k]) return true; return false }
    function flip(o, k) { var n = {}; for (var j in o) n[j] = o[j]; n[k] = !n[k]; return n }
    function levelColor(l) { return l === "Error" ? theme.red : l === "Warn" ? theme.yellow : theme.text }

    // ---- What happened: one row per show and day, newest first, and today's problems that say
    // more than "something went wrong".
    readonly property var lists: ({ Watching: "status-watching", Planning: "status-planning", Completed: "status-completed", Paused: "status-on-hold", Dropped: "status-dropped", Repeating: "status-rewatching" })
    function dayOf(d) {
        var now = new Date(), before = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1)
        return d.toDateString() === now.toDateString() ? words.t("activity-column-today")
             : d.toDateString() === before.toDateString() ? words.t("activity-drawer-yesterday") : Qt.formatDate(d, words.t("home-day-date-format"))
    }
    property var happened: []
    // Problems from this run stay past midnight, so a counted one can always be read
    readonly property real started: Date.now() / 1000
    Label { id: gauge; visible: false; width: feed.width - theme.space(20.5); role: "ui"; wrapMode: Text.Wrap }
    function tell() {
        var out = [], day = "", at = {}, now = new Date(), midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate()) / 1000
        for (var i = 0; i < entries.length; i++) {
            var e = entries[i]
            if (e.level === "Info" ? !e.about : e.at < Math.min(midnight, started)) continue
            var b = e.body || {}, d = new Date(e.at * 1000)
            var f = e.level === "Info" ? b.Marked || b.ProgressSet || b.Scored || b.ListStatusSet || null : null
            var aired = b.EpisodeOut ? b.EpisodeOut.episode : null
            var added = b.TorrentsAdded ? b.TorrentsAdded.result : null
            var id = f ? f.series : aired ? aired.series : added ? folders[String(added.save_path || "").split(/[\\/]/).pop()] : null
            // A show with no files here is told by its title; the core gives it no id
            var known = id !== null && id !== undefined && id !== 0
            // A hidden show is hidden here too
            if (known && cards[id] && cards[id].hidden && !Door.revealHidden) continue
            // A show not on disk has its episode news under its own title
            var show = known || !!aired || !!f
            var many = e.level === "Info" && manyOf(e.plainWords)
            var titled = e.plainWords && e.plainWords.args ? e.plainWords.args.show || e.plainWords.args.title || "" : ""
            if (f && !known && titled === "") continue
            var plain = !show && (added || many || e.level !== "Info") && !(e.plainWords && e.plainWords.id.indexOf("event-problem-") === 0) ? sayOf(e.plainWords, e.said) : ""
            if (!show && plain === "") continue
            var name = dayOf(d)
            if (name !== day) { day = name; at = {}; out.push({ day: name }) }
            var key = known ? "s" + id : show ? aired ? "a" + aired.anilist_id : "t" + titled : added || many ? "d" + e.seq : "l" + plain
            var row = at[key]
            if (!row) {
                row = at[key] = { series: known ? id : null, show: show, glyph: e.level !== "Info" ? "circle-alert" : many ? "check-check" : "download", title: show ? (aired && !known ? aired.title : titled) : plain,
                                  seen: [], reached: undefined, score: undefined, list: "", out: 0, added: 0 }
                out.push(row)
            }
            // Newest first: an episode marked before the progress went back below it was taken back
            if (b.Marked && f) { if (row.seen.indexOf(f.episode) < 0 && !(f.episode > row.reached)) row.seen.push(f.episode) }
            else if (b.ProgressSet && f) { if (row.reached === undefined) row.reached = f.progress }
            else if (b.Scored && f && row.score === undefined) row.score = f.score
            else if (b.ListStatusSet && f && row.list === "") row.list = f.status
            else if (aired && !row.out) row.out = aired.episode
            else if (added) row.added += added.count
        }
        // Where each row stands, so the scroll knows its whole length from the start
        var y = 0
        out.forEach(function(r) { r.facts = r.seen ? factsOf(r) : [] })
        // A cleared score or progress says nothing, nor does a day of only those
        out = out.filter(function(r) { return !r.show || r.facts.length || r.score })
        out = out.filter(function(r, n) { return r.day === undefined || (n + 1 < out.length && out[n + 1].day === undefined) })
        out.forEach(function(r, n) {
            if (r.show === false) gauge.text = r.title
            r.y = y
            r.h = r.day !== undefined ? theme.textSpace(n === 0 ? 7 : 11)
                : !r.show ? Math.max(theme.textSpace(9), gauge.contentHeight + theme.space(4))
                : theme.space(4) + Math.max(theme.space(17), theme.textSpace(5.5) * (1 + r.facts.length) + theme.space(3))
            y += r.h
        })
        feedHeight = y + theme.space(3)
        happened = out
    }
    property real feedHeight: 0
    function seenOf(eps) {
        var n = eps.slice().sort(function(a, b) { return a - b }), last = n[n.length - 1]
        if (n.length === 1) return words.t("activity-drawer-watched-one", { episode: last })
        if (last - n[0] === n.length - 1) return words.t("activity-drawer-watched-run", { first: n[0], last: last })
        return words.t("activity-drawer-watched-list", { list: n.join(", ") })
    }
    function factsOf(r) {
        var out = []
        var film = r.series !== null && cards[r.series] && cards[r.series].film
        if (film && (r.seen.length || r.reached)) out.push(words.t("series-film-watched"))
        else {
            // Episodes watched right after the ones marked carry the run on
            var top = r.reached && r.seen.indexOf(r.reached) < 0 ? r.reached : 0
            while (top && r.seen.indexOf(top + 1) >= 0) top++
            var rest = r.seen.filter(function(n) { return n > top })
            if (top) out.push(words.t("activity-drawer-reached", { episode: top }))
            if (rest.length) out.push(seenOf(rest))
        }
        if (lists[r.list]) out.push(words.t("activity-drawer-moved", { list: words.t(lists[r.list]) }))
        if (r.out) out.push(words.t("activity-drawer-out", { episode: r.out }))
        if (r.added) out.push(words.t("activity-column-downloads", { count: r.added }))
        return out
    }

    // Filter, then fold runs of identical consecutive lines; an expanded run is laid out again.
    // A run's key is the seq of its OLDEST member, not its position in entries and not the seq
    // it was first created with. entries is newest first, so the loop meets a run's newest
    // member first and its oldest member last; every live event is prepended (see onEvent
    // above), which only ever adds a new newest member in front of an existing run, so keying
    // on the newest member (or on the array index, the first attempt at this fix) still changes
    // under growth and re-collapses an already-expanded row. Keying on the oldest member, kept
    // up to date on every merge below, never changes as the run grows at the top: seq is the
    // core's own monotonic id for the event and is never reused or altered under it.
    readonly property var rows: {
        if (!logging) return []
        var sAny = anyOn(stageOn), lAny = anyOn(levelOn)
        var out = []
        var run = null
        for (var i = 0; i < entries.length; i++) {
            var e = entries[i]
            if (sAny && !stageOn[e.stage]) continue
            if (lAny && !levelOn[e.level]) continue
            if (run && run.stage === e.stage && run.level === e.level && run.msg === e.msg) {
                run.count += 1
                run.items.push(e)
                run.key = e.seq
                continue
            }
            run = { time: stampOf(e.at), stage: e.stage, level: e.level, msg: e.msg, count: 1, key: e.seq, items: [e] }
            out.push(run)
        }
        var flat = []
        out.forEach(function(r) {
            // An unfolded run keeps a fold chip on its first line, to fold it back up
            if (r.count > 1 && expanded[r.key]) r.items.forEach(function(e, n) { flat.push({ time: stampOf(e.at), stage: e.stage, level: e.level, msg: e.msg, count: 1, key: -1, foldKey: n === 0 ? r.key : -1 }) })
            else flat.push(r)
        })
        return flat
    }

    // The rows on screen, one line each, a folded run carrying its count.
    function lineOf(r) { return r.time + "  " + (r.stage ? r.stage + "  " + r.level + "  " : "") + r.msg + (r.count > 1 ? "  ×" + r.count : "") }
    property bool copied: false
    Timer { id: copiedTimer; interval: 2000; onTriggered: root.copied = false }
    function copyAll() {
        frame.copyQuiet(rows.map(lineOf).join("\n"))
        copied = true
        copiedTimer.restart()
    }
    // Scrolls the feed just far enough to show a row that took the keyboard
    function reveal(row) {
        var y = row.mapToItem(feed.contentItem, 0, 0).y
        if (y < feed.contentY) feed.contentY = y
        else if (y + row.height > feed.contentY + feed.height) feed.contentY = Math.min(feed.contentHeight - feed.height, y + row.height - feed.height)
    }
    // One line, by a click on it
    function copyLine(r) { frame.copyText(lineOf(r), words.t("activity-drawer-copied-line")) }
    // Clear empties the log for good: the first click asks, the second clears
    property bool clearArmed: false
    Timer { id: clearDisarm; interval: 4000; onTriggered: root.clearArmed = false }
    Item {
        id: body
        width: parent.width
        height: root.panelHeight
        y: Math.round(height * (1 - root.openness))

        // The rail's surface: its left and bottom run on into the rail and the strip
        Rectangle { anchors.fill: parent; anchors.leftMargin: -2; anchors.bottomMargin: -2; topRightRadius: theme.radiusTile; color: theme.bg }
        Rectangle { anchors.fill: parent; anchors.leftMargin: -2; anchors.bottomMargin: -2; topRightRadius: theme.radiusTile; color: theme.tile; border.width: 1; border.color: theme.line }
        // Under the header and the list (declared before them), so they keep their buttons
        // and WheelStep; the gaps between them no longer pass a right-click, a wheel or a
        // hover to the page beneath.
        Blocker { anchors.fill: parent; scrim: false }

        Item {
            id: header
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: theme.space(4)
            anchors.rightMargin: theme.space(4)
            height: theme.space(root.logging ? 11 : 14)
            z: 1
            // The header closes it, as the strip under the panel does
            PressArea {
                id: headerMouse
                objectName: "activity-header"
                anchors.fill: parent
                // With the log's filters and buttons beside it, only the arrow and the title
                anchors.leftMargin: -theme.space(4)
                anchors.rightMargin: root.logging ? parent.width - heading.x - heading.width : -theme.space(4)
                onActivated: root.close()
                Accessible.name: words.t("action-close")
                // Inside the area: it runs to the panel's own edges, where a ring outside
                // would leave the panel
                ring: false
                FocusRing { shown: headerMouse.activeFocus; outset: 0; anchors.margins: theme.space(1); targetRadius: theme.radiusSm }
            }

            Row {
                id: left
                anchors.left: parent.left
                anchors.right: actions.left
                anchors.rightMargin: theme.space(4)
                anchors.verticalCenter: parent.verticalCenter
                spacing: theme.space(2)
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    glyph: "chevron-down"
                    color: headerMouse.containsMouse ? theme.text : theme.textDim
                    // Leans the way the panel goes
                    transform: Translate { y: headerMouse.containsMouse ? 1 : 0; Behavior on y { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } } }
                }
                Label { id: heading; anchors.verticalCenter: parent.verticalCenter; msg: "activity-drawer-title"; role: "title" }
                Item { width: theme.space(2); height: 1 }
                Seg {
                    visible: root.technical
                    anchors.verticalCenter: parent.verticalCenter
                    small: true
                    options: [{ text: words.t("activity-drawer-title") }, { text: words.t("activity-drawer-log") }]
                    index: root.logTab ? 1 : 0
                    onPicked: function(i) { root.logTab = i === 1 }
                }
                Repeater {
                    model: root.logging ? root.stages : []
                    Chip {
                        required property string modelData
                        anchors.verticalCenter: parent.verticalCenter
                        text: words.t(root.stageWords[modelData])
                        small: true
                        clickable: true
                        selected: root.stageOn[modelData] === true
                        // Sunken at rest, and still the chip's hover fill under the pointer
                        color: selected ? (hovered ? theme.tone(theme.accentSoft, theme.accent, 0.14) : theme.accentSoft)
                             : hovered ? theme.glassPressed : theme.tileSunken
                        textColor: theme.textDim
                        onClicked: root.stageOn = root.flip(root.stageOn, modelData)
                    }
                }
                Item { visible: root.logging; width: theme.space(2); height: 1 }
                Repeater {
                    model: root.logging ? root.levels : []
                    Chip {
                        required property string modelData
                        anchors.verticalCenter: parent.verticalCenter
                        text: words.t(root.levelWords[modelData])
                        small: true
                        clickable: true
                        selected: root.levelOn[modelData] === true
                        // Sunken at rest, and still the chip's hover fill under the pointer
                        color: selected ? (hovered ? theme.tone(theme.accentSoft, theme.accent, 0.14) : theme.accentSoft)
                             : hovered ? theme.glassPressed : theme.tileSunken
                        textColor: modelData === "Info" ? theme.textDim : root.levelColor(modelData)
                        onClicked: root.levelOn = root.flip(root.levelOn, modelData)
                    }
                }
            }
            Row {
                id: actions
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: theme.space(1)
                visible: root.logging
                Button { text: root.copied ? words.t("activity-drawer-copied") : words.t("activity-drawer-copy"); icon: root.copied ? "check" : "copy"; flat: true; small: true; onClicked: root.copyAll() }
                Button {
                    text: root.clearArmed ? words.t("activity-drawer-clear-every") : words.t("action-clear"); icon: "trash-2"; flat: true; small: true; danger: root.clearArmed
                    onClicked: {
                        if (!root.clearArmed) { root.clearArmed = true; clearDisarm.restart(); return }
                        root.clearArmed = false
                        Door.call("ClearEvents", {}); root.entries = []; root.expanded = ({})
                    }
                }
            }
        }
        Rectangle { visible: root.logging; anchors.top: header.bottom; width: parent.width; height: 1; color: theme.line }

        Flickable {
            id: feed
            objectName: "activity-feed"
            visible: !root.logging
            anchors.top: header.bottom
            anchors.bottom: parent.bottom; anchors.bottomMargin: 1
            anchors.left: parent.left; anchors.leftMargin: theme.space(2)
            anchors.right: parent.right; anchors.rightMargin: theme.space(2)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            contentHeight: root.feedHeight
            WheelStep { flick: feed }
            // Rows near the view only; the rest are just their place
            Repeater {
                model: root.happened
                Loader {
                    required property var modelData
                    required property int index
                    y: modelData.y
                    width: feed.width
                    height: modelData.h
                    active: y + height > feed.contentY - 300 && y < feed.contentY + root.maxHeight + 300
                    sourceComponent: toldRow
                }
            }
            // Beside the whole panel, header included, so its ends are the panel's ends
            QC.ScrollBar.vertical: ThinScrollBar {
                parent: body
                z: 2
                anchors.right: parent.right
                anchors.top: parent.top; anchors.topMargin: theme.space(2.5)
                anchors.bottom: parent.bottom
                visible: size < 1 && !root.logging
            }
        }
        Component {
            id: toldRow
            Item {
                id: told
                readonly property var modelData: parent ? parent.modelData : ({ day: "" })
                readonly property bool heading: modelData.day !== undefined
                readonly property bool show: !heading && modelData.show
                readonly property var card: show && root.cards[modelData.series] || ({})
                Label {
                    visible: told.heading
                    anchors.left: parent.left; anchors.leftMargin: theme.space(2)
                    anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(1.5)
                    text: told.heading ? told.modelData.day : ""
                    color: theme.textDim
                }
                Corner {
                    anchors.fill: parent
                    // Concentric around the poster set space(2) inside it
                    radius: theme.radiusSm + theme.space(2)
                    color: toldMouse.containsMouse ? theme.tileHover : "transparent"
                    // Inside the row: the feed clips at the row's sides
                    FocusRing { shown: toldMouse.activeFocus; outset: 0 }
                }
                PosterImage {
                    id: art
                    visible: told.show
                    anchors.left: parent.left; anchors.leftMargin: theme.space(2)
                    anchors.verticalCenter: parent.verticalCenter
                    width: theme.space(12); height: theme.space(17)
                    radius: theme.radiusSm
                    source: told.card.poster ? Fmt.fileUrl(told.card.poster) : ""
                }
                Icon {
                    visible: !told.heading && !told.show
                    anchors.horizontalCenter: art.horizontalCenter
                    anchors.verticalCenter: parent.verticalCenter
                    glyph: told.modelData.glyph || "download"
                    color: glyph === "circle-alert" ? theme.yellow : theme.textDim
                }
                Column {
                    id: lines
                    visible: !told.heading
                    anchors.left: art.right; anchors.leftMargin: theme.space(3.5)
                    anchors.right: parent.right; anchors.rightMargin: theme.space(3)
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(1)
                    Label {
                        id: lineText
                        width: parent.width - (rated.visible ? rated.width + theme.space(3) : 0)
                        text: told.heading ? "" : told.card.title || told.modelData.title
                        role: "ui"
                        font.weight: theme.roleWeight(told.show ? "title" : "ui")
                        wrapMode: told.show ? Text.NoWrap : Text.Wrap
                        elide: told.show ? Text.ElideRight : Text.ElideNone
                    }
                    Repeater {
                        model: told.show ? told.modelData.facts : []
                        Label { required property string modelData; width: lines.width; text: modelData; color: theme.textDim; elide: Text.ElideRight }
                    }
                    // How far the show had come: seen before in green, this day's episodes in light
                    // green. A long run folds several episodes into a cell.
                    Row {
                        id: reach
                        readonly property int last: told.show ? Math.max.apply(null, told.modelData.seen.concat(told.modelData.reached || 0)) : 0
                        // The core sends the first 400 episodes; past them there is no bar to draw
                        readonly property string codes: last > 0 && last <= (told.card.cubes || "").length ? told.card.cubes : ""
                        readonly property int fold: Math.max(1, Math.ceil(codes.length / 60))
                        readonly property int cells: Math.ceil(codes.length / fold)
                        readonly property color green: theme.cubeState("w").fill
                        visible: cells > 0
                        width: lines.width
                        topPadding: theme.space(1)
                        spacing: theme.space(0.5)
                        Repeater {
                            model: reach.cells
                            Rectangle {
                                required property int index
                                readonly property int from: index * reach.fold
                                readonly property bool lit: told.modelData.seen.some(function(n) { return n > from && n <= from + reach.fold })
                                width: (reach.width + reach.spacing) / reach.cells - reach.spacing
                                height: theme.space(1)
                                radius: height / 2
                                color: lit ? theme.tone(reach.green, theme.inkLight, 0.25) : from < reach.last ? theme.edgeOf(reach.green) : theme.cubeState("g").fill
                            }
                        }
                    }
                }
                Row {
                    id: rated
                    visible: told.show && !!told.modelData.score
                    anchors.right: parent.right; anchors.rightMargin: theme.space(3)
                    anchors.top: lines.top
                    spacing: theme.space(1)
                    Label { anchors.baseline: ratedScore.baseline; text: "\u2605"; color: theme.yellow; font.pointSize: theme.typeSmall }
                    Label { id: ratedScore; text: rated.visible ? words.score(told.modelData.score) : "" }
                }
                PressArea {
                    id: toldMouse
                    anchors.fill: parent
                    enabled: told.show && !!told.card.title
                    hoverEnabled: enabled
                    // Qt keeps a disabled area's cursor, so it is unset there
                    cursorShape: enabled ? Qt.PointingHandCursor : undefined
                    onActivated: { if (!enabled) return; var id = told.modelData.series, title = told.card.title; root.close(); frame.go("series", { id: id }, title) }
                    Accessible.name: lineText.text
                    Accessible.ignored: !enabled
                    // A Tab stop that opens the series on Return; its ring is the row's own
                    ring: false
                    // Tab walks down the feed: a focused row comes into view
                    onActiveFocusChanged: if (activeFocus) root.reveal(told)
                }
            }
        }
        ListView {
            id: list
            visible: root.logging
            anchors.top: header.bottom
            anchors.topMargin: 1
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: theme.space(4)
            anchors.rightMargin: theme.space(4)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.rows
            WheelStep { flick: list }
            delegate: Item {
                id: logRow
                required property var modelData
                width: list.width
                height: theme.textSpace(7)
                Rectangle {
                    anchors.fill: parent; color: rowMouse.containsMouse ? theme.tileHover : "transparent"; radius: theme.radiusSm
                    // Inside the row: the list clips at the row's sides
                    FocusRing { shown: rowMouse.activeFocus; outset: 0 }
                }
                PressArea { id: rowMouse; anchors.fill: parent; ring: false; onActivated: root.copyLine(logRow.modelData); Accessible.name: theme.nameNear(parent) }
                Tooltip { msg: "activity-drawer-copy-tip" }
                Row {
                    id: line
                    anchors.fill: parent
                    spacing: theme.space(3)
                    Text {
                        id: stamp
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.time
                        color: theme.textDim
                        font.family: theme.fontUi
                        font.pointSize: theme.typeSmall
                    }
                    Chip {
                        id: stageChip
                        visible: modelData.stage !== ""
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.stage
                        small: true
                        color: theme.tileSunken
                        textColor: theme.textDim
                        width: theme.space(16)
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, line.width - stamp.width - (stageChip.visible ? stageChip.width + line.spacing : 0) - line.spacing - (fold.visible ? fold.width + line.spacing : 0))
                        textFormat: Text.PlainText
                        text: modelData.msg
                        color: root.levelColor(modelData.level)
                        elide: Text.ElideRight
                        font.family: theme.fontSans
                        font.pointSize: theme.typeSmall
                    }
                    Chip {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: modelData.foldKey !== undefined && modelData.foldKey >= 0
                        msg: "activity-drawer-fold"
                        small: true
                        clickable: true
                        color: hovered ? theme.glassPressed : theme.tileSunken
                        textColor: theme.textDim
                        onClicked: { var n = {}; for (var k in root.expanded) if (Number(k) !== modelData.foldKey) n[k] = root.expanded[k]; root.expanded = n }
                    }
                    Chip {
                        id: fold
                        anchors.verticalCenter: parent.verticalCenter
                        visible: modelData.count > 1
                        text: "×" + modelData.count
                        small: true
                        clickable: true
                        color: hovered ? theme.glassPressed : theme.tileSunken
                        textColor: theme.textDim
                        onClicked: { var n = {}; for (var k in root.expanded) n[k] = root.expanded[k]; n[modelData.key] = true; root.expanded = n }
                    }
                }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: theme.tileSunken }
            }
            QC.ScrollBar.vertical: ThinScrollBar {}
        }
        // The strip is the panel's foot
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: theme.line; z: 1 }
        Label {
            visible: root.logging ? root.rows.length === 0 : root.happened.length === 0
            anchors.top: header.bottom; anchors.topMargin: theme.space(4)
            anchors.left: parent.left; anchors.leftMargin: theme.space(4)
            anchors.right: parent.right; anchors.rightMargin: theme.space(4)
            wrapMode: Text.Wrap
            text: root.logging ? words.t("activity-drawer-empty-technical") : words.t("activity-drawer-empty")
            color: theme.textDim
        }
    }
}
