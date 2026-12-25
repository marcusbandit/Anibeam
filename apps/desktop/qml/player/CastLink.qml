// The TV this window is linked to (#1977), kept by the frame so the link outlives every page.
// Once linked, this window is the TV's remote: whatever is played anywhere goes to the TV
// (Frame.play), and the control panel and the mini bar read what is on it from here. The core
// owns the link: it opens the session, picks the tracks, ticks, skips and goes on to the next
// episode, and says every change as CastLinkChanged. This only shows `link` and sends calls.
//
// - The TV says where it is about once a second. Between two of those the place runs on by a
//   clock while playing, so a bar moves smoothly; a seek asked for here holds its place until
//   the TV has caught up with it.
// - Devices are looked for quietly and never on a timer: a little after start, whenever the
//   picker opens, and until one was found also when the window is come back to or the player's
//   controls show, at most every half minute.
// - Every call that reaches the TV runs off the Qt thread.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    visible: false
    // CastLink while linked, else null
    property var link: null
    readonly property bool linked: link !== null
    readonly property var device: linked ? link.device : null
    readonly property string deviceName: device ? device.name : ""
    readonly property var item: linked && link.item ? link.item : null
    // Connecting, Buffering, Playing, Paused, Ended, Failed or Stopped; empty with no link
    readonly property string state: linked ? String(link.state) : ""
    readonly property bool playing: state === "Playing"
    readonly property bool failed: state === "Failed"
    readonly property real duration: linked ? Number(link.duration || 0) : 0
    readonly property bool hasVolume: linked && link.volume !== null && link.volume !== undefined
    readonly property real volume: hasVolume ? Number(link.volume) : 0
    readonly property bool muted: linked && link.muted === true
    // The devices found so far, and whether one ever was this run: the cast button stays once
    // it showed, so a device dropping out never pulls it from under its open picker
    property var devices: []
    property bool seen: false
    onDevicesChanged: if (devices.length > 0) seen = true
    // The device a link is being made to, while CastConnect waits on it
    property string connecting: ""
    // The episode last asked for, which Try again asks for again
    readonly property real asked: linked && link.asked ? Number(link.asked) : -1
    // The episode the TV had last, and where, kept once the link is over: Play here goes on
    // from it in this window
    property var lastItem: null
    property real lastPosition: 0
    // Where the TV is, in seconds, moved on by the clock while it plays
    property real position: 0
    // What the last word said, and when it came
    property real base: 0
    property real baseAt: 0
    // A seek asked for here: its target, and until when an older place is not taken over it
    property real heldTo: -1
    property real heldUntil: 0

    // The series of what is on, read once per episode and when the control panel opens: the
    // panel lists its episodes, and the two questions below need its numbers
    property var episodes: []
    property real readSeries: -1
    property real readFile: -1
    property real episodeNumber: -1
    onItemChanged: if (item && item.file !== readFile) read()
    function read() {
        if (!item) return
        var file = item.file, series = item.series
        if (file !== readFile) { episodeNumber = -1; rewatchOf = null }
        if (series !== readSeries) episodes = []
        readFile = file
        readSeries = series
        frame.callAsync("GetSeries", { series: series }, function(r) {
            if (r.error || file !== root.readFile) return
            var d = r.reply.detail
            root.episodes = (d.episodes || []).filter(function(e) { return e.downloading === undefined || e.downloading === null })
            var ep = root.episodes.find(function(e) { return e.file === file })
            var stray = ep ? null : (d.unmatched_files || []).find(function(e) { return e.file === file })
            root.episodeNumber = ep ? ep.number : stray ? stray.number : -1
            Qt.callLater(root.counted)
            if (!ep || (d.asks_rewatch || []).indexOf(file) < 0) { root.rewatchAsked = -1; if (!root.rewatchStarted) root.rewatchOf = null; return }
            if (root.rewatchAsked !== series && !root.counts) root.rewatchOf = { series: series, number: ep.number, season: ep.season || null }
            root.rewatchAsked = series
        }, root)
    }
    // An episode of a show already finished may be a rewatch (#1915): asked once for a run of
    // episodes, while the first of them is on. Null with nothing to ask.
    property var rewatchOf: null
    property bool rewatchStarted: false
    property real rewatchAsked: -1
    // The episode counts as watched from its ending or 85 percent on, once: a rewatch started
    // after that would be one behind, and the mark of a last episode is on its way
    readonly property bool counts: item !== null && duration > 0 && position >= countsFrom
    // Later, since an episode just changed has the place of the last one for a moment
    onCountsChanged: Qt.callLater(counted)
    function counted() {
        if (!counts || episodeNumber < 0) return
        if (!rewatchStarted) rewatchOf = null
        if (item.is_last_episode) lastEpisode = { series: item.series, title: item.series_title, number: Math.floor(episodeNumber) }
    }
    readonly property real countsFrom: {
        var ws = item ? item.skip_windows || [] : [], from = duration * 0.85
        for (var i = 0; i < ws.length; i++) if (ws[i].kind === "Outro") from = Math.min(from, ws[i].start)
        return from
    }
    onRewatchOfChanged: rewatchStarted = false
    function startRewatch() {
        if (!rewatchOf || rewatchStarted) return
        rewatchStarted = true
        call("StartRewatch", { series: rewatchOf.series, episode: rewatchOf.number, season: rewatchOf.season }, function(r) { if (r.error) root.rewatchOf = null })
    }
    Timer { interval: 900; running: root.rewatchStarted; onTriggered: root.rewatchOf = null }
    // A series whose last episode was marked watched on the TV, { series, title }, until it is
    // rated or put off. The next season may be on by then.
    property var toRate: null
    // The last episode of a series that counts as watched, { series, title, number }, until
    // its mark lands, which can be once the next season is on
    property var lastEpisode: null
    // The series a score was sent for from here, until its trackers answer
    property real scoring: -1
    function saveScore(series, v) {
        if (toRate && toRate.series === series) toRate = null
        scoring = series
        var again = function() { root.saveScore(series, v) }
        var t = frame.callAsync("SetScore", { series: series, score: v < 0 ? null : v }, function(r) {
            if (!r.error && r.reply && r.reply.job !== undefined) return
            root.scoring = -1
            // A score kept on this device has no job to report back (#213)
            if (r.error) frame.fail(r.error, again)
            else frame.toast(words.t("player-rated", { score: words.score(v) }))
        }, root)
        if (t < 0) scoring = -1
    }
    Connections {
        target: Door
        function onMarked(series, episode, outcomes) {
            var last = root.lastEpisode
            // The episode before can be marked once the last one is already on
            if (!last || last.series !== series || last.number !== episode) return
            if (!root.asArray(outcomes).some(function(o) { return o.ok })) return
            root.toRate = last
            root.lastEpisode = null
        }
        function onScored(series, score, outcomes) {
            var ok = root.asArray(outcomes).every(function(o) { return o.ok })
            // Rated from anywhere else
            if (ok && root.toRate && root.toRate.series === series) root.toRate = null
            if (series !== root.scoring) return
            root.scoring = -1
            if (ok) frame.toast(words.t("player-rated", { score: words.score(score) }))
            else frame.toast(words.t("player-score-failed"), 8, words.t("action-try-again"), function() { root.saveScore(series, score) })
        }
    }

    // The words for each state, from the player's
    readonly property var stateWords: ({ Connecting: "player-cast-connecting", Buffering: "player-cast-loading", Playing: "player-cast-playing", Paused: "player-cast-paused",
                                         Ended: "player-cast-finished", Failed: "player-cast-stopped", Stopped: "player-cast-stopped" })
    function stateLine() { return stateWords[state] ? words.t(stateWords[state]) : "" }
    function kindOf(d) { return d.kind === "Chromecast" ? (d.model || "Chromecast") : words.t("player-cast-tv") }

    function asArray(v) { return v ? Array.prototype.slice.call(v) : [] }

    function take(l) {
        link = l || null
        if (!link) { position = 0; base = 0; heldTo = -1; readFile = -1; rewatchOf = null; rewatchAsked = -1; return }
        var now = Date.now()
        var p = Number(link.position || 0)
        // A seek from here holds until the TV reports a place near it
        if (heldTo >= 0 && now < heldUntil && Math.abs(p - heldTo) > 3) return
        heldTo = -1
        base = p
        baseAt = now
        position = p
        if (link.item) { lastItem = link.item; lastPosition = p }
    }
    function run() {
        if (!linked) return
        var p = base
        if (playing) p += (Date.now() - baseAt) / 1000
        position = duration > 0 ? Math.min(duration, p) : p
        if (item) lastPosition = position
    }
    Timer { interval: 200; repeat: true; running: root.playing; onTriggered: root.run() }

    // `done(reply)` once the core answers; a refusal shows as a toast unless `quiet`
    function call(name, args, done, quiet) {
        var t = frame.callAsync(name, args || {}, function(r) {
            if (r.error && !quiet) frame.fail(r.error)
            if (done) done(r)
        }, root)
        if (t < 0 && !quiet) frame.toast(words.t("player-cast-unreachable"))
        return t >= 0
    }
    Connections {
        target: Door
        function onEvent(envelope) {
            var b = envelope.body
            if (envelope.kind === "CastLinkChanged") {
                root.take(b.link)
                if (!b.link && b.error) frame.toast(b.error)
            } else if (envelope.kind === "CastDevicesChanged") root.devices = root.asArray(b.devices)
        }
    }
    Component.onCompleted: {
        var r = Door.call("GetCastLink", {})
        if (!r.error && r.reply) take(r.reply.link)
    }
    // Asking starts a look around the network; what turns up arrives as CastDevicesChanged.
    // A build without casting just never finds anything.
    property real lookedAt: 0
    function look() {
        lookedAt = Date.now()
        call("CastDevices", {}, function(r) { if (r.reply && r.reply.devices) root.devices = root.asArray(r.reply.devices) }, true)
    }
    // For a TV switched on since
    function lookAgain() { if (!seen && !linked && lookedAt > 0 && Date.now() - lookedAt > 30000) look() }
    Timer { interval: 4000; running: true; onTriggered: root.look() }
    Connections { target: Qt.application; function onStateChanged() { if (Qt.application.state === Qt.ApplicationActive) root.lookAgain() } }

    // Links to `d`, then runs `then()` once the TV answered
    function connect(d, then) {
        if (connecting !== "") return
        if (linked && device.id === d.id) { if (then) then(); return }
        connecting = d.id
        if (!call("CastConnect", { device: d.id }, function(r) {
            root.connecting = ""
            if (r.error) return
            if (r.reply) root.take(r.reply.link)
            if (then) then()
        })) connecting = ""
    }
    // An episode on the TV, from its resume point when `from` is not given
    function play(file, from) {
        if (!linked || !file) return
        call("CastEpisode", { file: file, from: from === undefined ? null : from }, function(r) { if (!r.error && r.reply) root.take(r.reply.link) })
    }
    function retry() { if (asked > 0) play(asked) }
    function togglePause() {
        if (failed) { retry(); return }
        if (!item) return
        if (state === "Ended") { play(item.file, 0); return }
        if (state === "Stopped") { play(item.file); return }
        call(playing ? "CastPause" : "CastPlay")
    }
    function seek(to) {
        if (!item) return
        var t = Math.max(0, duration > 0 ? Math.min(duration - 1, to) : to)
        heldTo = t
        heldUntil = Date.now() + 2500
        base = t
        baseAt = Date.now()
        position = t
        call("CastSeek", { to: t })
    }
    function nudge(d) { seek(position + d) }
    function previous() { if (item && item.prev) play(item.prev) }
    function next() { if (item && item.next) play(item.next) }
    function setAudio(id) { call("CastAudio", { track: id }) }
    function setSubtitles(id) { call("CastSubtitles", { track: id < 0 ? null : id }) }
    function setVolume(v) { call("CastVolume", { level: Math.max(0, Math.min(1, v)) }, null, true) }
    function setMuted(m) { call("CastMute", { muted: m }) }
    function stop() { call("CastStop") }

    // The skip window the TV is inside now, or null
    function windowNow() {
        if (!item) return null
        var ws = item.skip_windows || []
        for (var i = 0; i < ws.length; i++) if (position >= ws[i].start && position < ws[i].end - 1) return ws[i]
        return null
    }
}
