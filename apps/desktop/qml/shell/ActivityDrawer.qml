// The activity panel: rises over the status strip, which opens and closes it, as its own header
// does. It says what happened, one row per show and day ("Watched episodes 1 to 7"), and
// leaves out what nobody can act on. With developer options on (`technical`) a second tab, Log,
// shows the core's event stream at Info and above in the developer's words, newest first, with
// the stage and level filters, Copy and Clear, and runs of identical lines folded into one row.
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
    readonly property real panelHeight: logging ? maxHeight : Math.min(maxHeight, header.height + 1 + Math.max(theme.space(16), feed.contentHeight + feed.anchors.topMargin + theme.space(3)))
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

    property real openness: 0
    readonly property real target: open ? 1 : 0
    FrameAnimation {
        running: Math.abs(root.openness - root.target) > 0.001
        onTriggered: root.openness += (root.target - root.openness) * (1 - Math.exp(-14 * frameTime))
    }
    height: Math.round(panelHeight * openness)
    visible: openness > 0.001
    clip: true

    function backfill() {
        var r = Door.recentEvents(2000)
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
    // core's own words, for lines from before the core kept their IDs. Each entry is worded
    // once, when it arrives, and again for every entry when the language changes, so a
    // switch reaches lines already in the log without wording 2000 rows on every event.
    function sayOf(w, said) { return w ? words.t(w.id, w.args) : (said || "") }
    function toEntry(e) { return { at: e.at, time: stampOf(e.at), stage: e.stage, level: e.level, msg: e.message, plain: sayOf(e.plain_words, e.plain), plainWords: e.plain_words || null, said: e.plain || "", seq: e.seq, body: e.body } }
    Connections {
        target: words
        function onLangChanged() { root.reword() }
        // A translation file saved on disk (#1583)
        function onGenerationChanged() { root.reword() }
    }
    function reword() {
        root.entries = root.entries.map(function(x) { return Object.assign({}, x, { time: root.stampOf(x.at), plain: root.sayOf(x.plainWords, x.said) }) })
    }
    Connections {
        target: Door
        function onEvent(envelope) {
            if (envelope.level === "Debug") return
            if (!root.backfilled) return
            root.entries = [root.toEntry(envelope)].concat(root.entries).slice(0, 2000)
        }
    }

    // Titles and posters by series id, read as the panel opens
    property var cards: ({})
    function readCards() {
        var by = {}
        ;["All", "Watched"].forEach(function(tab) {
            var r = Door.listLibrary(tab, "", "LastViewed", "Desc", false)
            if (!r.error) r.reply.series.forEach(function(c) { by[c.id] = { title: c.title, poster: c.poster } })
        })
        cards = by
    }
    function toggle() { open ? close() : show() }
    function show() { if (!backfilled) backfill(); readCards(); open = true; forceActiveFocus(); Door.markLogSeen(); frame.escapeStack.push("drawer", root) }
    function close() { if (!open) return; open = false; frame.escapeStack.pop(root); closed() }
    Component.onDestruction: root.close()

    // The drawer is not rebuilt on navigation, unlike a page's own popovers, so it survives
    // a page switch on its own; Frame's reclaimFrameOwned() keeps its escape-stack entry
    // through the clear on every navigation, so Escape still reaches it after a page
    // change. Nothing here needs to react to navigation. On close, Frame hands key focus
    // back to the page (onClosed), since show() took it.

    function anyOn(o) { for (var k in o) if (o[k]) return true; return false }
    function flip(o, k) { var n = {}; for (var j in o) n[j] = o[j]; n[k] = !n[k]; return n }
    function levelColor(l) { return l === "Error" ? theme.red : l === "Warn" ? theme.yellow : theme.text }

    // ---- What happened: the events that name a show, one row per show and day, and the plain
    // lines worth a row of their own. Newest first.
    readonly property var lists: ({ Watching: "status-watching", Planning: "status-planning", Completed: "status-completed", Paused: "status-on-hold", Dropped: "status-dropped", Repeating: "status-rewatching" })
    readonly property var told: ["core-library-episodes-removed", "core-library-finished-removed", "core-library-source-back", "core-downloads-added", "core-downloads-added-movie",
                                 "core-downloads-rolled", "core-downloads-unfollowed", "core-trackers-on-hold-moved", "core-trackers-oauth-connected"]
    function dayOf(d) {
        var now = new Date(), before = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1)
        return d.toDateString() === now.toDateString() ? words.t("activity-column-today")
             : d.toDateString() === before.toDateString() ? words.t("activity-drawer-yesterday") : Qt.formatDate(d, words.t("home-day-date-format"))
    }
    readonly property var happened: {
        if (!visible || logging) return []
        var out = [], day = "", at = {}
        for (var i = 0; i < entries.length; i++) {
            var e = entries[i], b = e.body || {}
            var f = e.level !== "Info" ? null : b.Marked || b.Scored || b.ListStatusSet || null
            var aired = b.EpisodeOut ? b.EpisodeOut.episode : null
            var id = f ? f.series : aired ? aired.series : null
            var wordId = e.plainWords ? e.plainWords.id : ""
            // A problem in general words ("Something went wrong with show info") has nothing to do
            var line = e.plain !== "" && (e.level === "Info" ? !!aired || told.indexOf(wordId) >= 0 : wordId !== "" && wordId.indexOf("event-problem-") !== 0)
            if ((id === null || id === undefined) && !line) continue
            var d = new Date(e.at * 1000), name = dayOf(d)
            if (name !== day) { day = name; at = {}; out.push({ day: name }) }
            var show = id !== null && id !== undefined
            var key = show ? "s" + id : "l" + e.plain
            var row = at[key]
            if (!row) {
                row = at[key] = { series: show ? id : null, title: show ? (aired ? aired.title : e.plainWords && e.plainWords.args ? e.plainWords.args.show || "" : "") : e.plain,
                                  time: frame.formatTime(d), problem: e.level !== "Info", seen: [], score: null, list: "", out: 0 }
                out.push(row)
            }
            if (b.Marked && f && row.seen.indexOf(f.episode) < 0) row.seen.push(f.episode)
            else if (b.Scored && f && row.score === null) row.score = f.score
            else if (b.ListStatusSet && f && row.list === "") row.list = f.status
            else if (aired && !row.out) row.out = aired.episode
        }
        return out
    }
    function seenOf(eps) {
        var n = eps.slice().sort(function(a, b) { return a - b }), last = n[n.length - 1]
        if (n.length === 1) return words.t("activity-drawer-watched-one", { episode: last })
        if (last - n[0] === n.length - 1) return words.t("activity-drawer-watched-run", { first: n[0], last: last })
        return words.t("activity-drawer-watched-list", { list: n.join(", ") })
    }
    function factsOf(r) {
        var out = []
        if (r.seen.length) out.push(seenOf(r.seen))
        if (r.score) out.push(words.t("activity-drawer-scored", { score: words.score(r.score) }))
        if (lists[r.list]) out.push(words.t("activity-drawer-moved", { list: words.t(lists[r.list]) }))
        if (r.out) out.push(words.t("activity-drawer-out", { episode: r.out }))
        return out.join("  \u00b7  ")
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
            run = { time: e.time, stage: e.stage, level: e.level, msg: e.msg, count: 1, key: e.seq, items: [e] }
            out.push(run)
        }
        var flat = []
        out.forEach(function(r) {
            // An unfolded run keeps a fold chip on its first line, to fold it back up
            if (r.count > 1 && expanded[r.key]) r.items.forEach(function(e, n) { flat.push({ time: e.time, stage: e.stage, level: e.level, msg: e.msg, count: 1, key: -1, foldKey: n === 0 ? r.key : -1 }) })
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
    // One line, by a click on it
    function copyLine(r) { frame.copyText(lineOf(r), words.t("activity-drawer-copied-line")) }
    // Clear empties the log for good: the first click asks, the second clears
    property bool clearArmed: false
    Timer { id: clearDisarm; interval: 4000; onTriggered: root.clearArmed = false }
    Item {
        id: body
        width: parent.width
        height: root.panelHeight
        anchors.bottom: parent.bottom

        Frost { anchors.fill: parent; radius: theme.radiusTile }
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
            height: theme.space(11)
            // The header closes it, as the strip under the panel does
            MouseArea {
                objectName: "activity-header"
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.close()
                Accessible.role: Accessible.Button
                Accessible.name: words.t("action-close")
                Accessible.onPressAction: root.close()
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
                    glyph: "activity"
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: words.t("activity-drawer-title")
                    color: theme.text
                    font.family: theme.fontSans
                    font.pointSize: theme.typeNormal
                    font.weight: Font.Bold
                }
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
                        color: selected ? theme.accentSoft : theme.tileSunken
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
                        color: selected ? theme.accentSoft : theme.tileSunken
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
                        Door.clearEvents(); root.entries = []; root.expanded = ({})
                    }
                }
            }
            Icon { visible: !root.logging; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; glyph: "chevron-down"; color: theme.textDim }
        }
        Rectangle { visible: root.logging; anchors.top: header.bottom; width: parent.width; height: 1; color: theme.line }

        ListView {
            id: feed
            objectName: "activity-feed"
            visible: !root.logging
            anchors.top: header.bottom
            anchors.topMargin: 1
            anchors.bottom: parent.bottom
            anchors.left: parent.left; anchors.leftMargin: theme.space(2)
            anchors.right: parent.right; anchors.rightMargin: theme.space(2)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.happened
            WheelStep { flick: feed }
            delegate: Item {
                id: told
                required property var modelData
                required property int index
                readonly property bool heading: modelData.day !== undefined
                readonly property bool show: !heading && modelData.series !== null
                readonly property var card: show && root.cards[modelData.series] || ({})
                readonly property string facts: show ? root.factsOf(modelData) : ""
                width: feed.width
                height: heading ? theme.textSpace(index === 0 ? 7 : 10) : show ? theme.space(16) : Math.max(theme.space(11), lineText.implicitHeight + theme.space(4))
                Label {
                    visible: told.heading
                    anchors.left: parent.left; anchors.leftMargin: theme.space(2)
                    anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(1.5)
                    text: told.heading ? told.modelData.day : ""
                    color: theme.textDim
                    font.pointSize: theme.typeSmall
                }
                Corner {
                    anchors.fill: parent
                    radius: theme.radiusSm
                    color: toldMouse.containsMouse ? theme.tileHover : "transparent"
                }
                Corner {
                    id: art
                    visible: !!told.card.poster
                    anchors.left: parent.left; anchors.leftMargin: theme.space(2)
                    anchors.verticalCenter: parent.verticalCenter
                    width: theme.space(9); height: theme.space(12)
                    radius: theme.radiusSm
                    color: theme.tileSunken
                    fillItem: artImg.status === Image.Ready ? artImg : null
                    Image {
                        id: artImg
                        visible: false
                        width: art.width; height: art.height
                        source: told.card.poster ? Fmt.fileUrl(told.card.poster) : ""
                        sourceSize: theme.posterDecodeSize
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                    }
                }
                Icon {
                    id: lineIcon
                    visible: !told.heading && !art.visible
                    anchors.horizontalCenter: art.horizontalCenter
                    anchors.verticalCenter: parent.verticalCenter
                    glyph: told.modelData.problem ? "circle-alert" : "activity"
                    color: told.modelData.problem ? theme.yellow : theme.textDim
                }
                Column {
                    visible: !told.heading
                    anchors.left: art.right; anchors.leftMargin: theme.space(3)
                    anchors.right: when.left; anchors.rightMargin: theme.space(3)
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(0.5)
                    Label {
                        id: lineText
                        width: parent.width
                        text: told.heading ? "" : told.card.title || told.modelData.title
                        role: "ui"
                        wrapMode: told.show ? Text.NoWrap : Text.Wrap
                        elide: told.show ? Text.ElideRight : Text.ElideNone
                    }
                    Label { visible: told.facts !== ""; width: parent.width; text: told.facts; color: theme.textDim; font.pointSize: theme.typeSmall; elide: Text.ElideRight }
                }
                Label {
                    id: when
                    visible: !told.heading
                    anchors.right: parent.right; anchors.rightMargin: theme.space(3)
                    anchors.verticalCenter: parent.verticalCenter
                    text: told.heading ? "" : told.modelData.time
                    color: theme.textFaint
                    role: "ledger"
                }
                MouseArea {
                    id: toldMouse
                    anchors.fill: parent
                    enabled: told.show && !!told.card.title
                    hoverEnabled: enabled
                    cursorShape: Qt.PointingHandCursor
                    function open() { var id = told.modelData.series, title = told.card.title; root.close(); frame.go("series", { id: id }, title) }
                    onClicked: open()
                    Accessible.role: Accessible.Button
                    Accessible.name: lineText.text
                    Accessible.onPressAction: open()
                }
            }
            QC.ScrollBar.vertical: ThinScrollBar {}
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
                Rectangle { anchors.fill: parent; color: rowMouse.containsMouse ? theme.tileHover : "transparent"; radius: theme.radiusSm }
                MouseArea { id: rowMouse; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.copyLine(logRow.modelData); Accessible.role: Accessible.Button; Accessible.name: theme.nameNear(parent)
                    Accessible.onPressAction: root.copyLine(logRow.modelData) }
                Tooltip { msg: "activity-drawer-copy-tip" }
                Row {
                    id: line
                    anchors.fill: parent
                    spacing: theme.space(3)
                    Text {
                        id: stamp
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.time
                        color: theme.textFaint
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
                        color: theme.tileSunken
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
                        color: theme.tileSunken
                        textColor: theme.textDim
                        onClicked: { var n = {}; for (var k in root.expanded) n[k] = root.expanded[k]; n[modelData.key] = true; root.expanded = n }
                    }
                }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: theme.tileSunken }
            }
            QC.ScrollBar.vertical: ThinScrollBar {}
        }
        Label {
            visible: root.logging ? root.rows.length === 0 : root.happened.length === 0
            anchors.top: header.bottom; anchors.topMargin: theme.space(4)
            anchors.left: parent.left; anchors.leftMargin: theme.space(4)
            text: root.logging ? words.t("activity-drawer-empty-technical") : words.t("activity-drawer-empty")
            color: theme.textDim
        }
    }
}
