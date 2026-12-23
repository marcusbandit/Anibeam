// Spec 4.4: the player. The one page that takes the whole window. libmpv draws through
// VideoItem; the shell draws every overlay and handles every key. The core owns the
// rules; the shell sends ticks and shows what comes back.
//
// The page holds the session, the mpv wiring, the rules and the keys; PlayerChrome.qml holds
// the header, the island, the skip intro tile, the auto-next pill and the replay button, and
// reads its state from here. The page contract the frame relies on (props, fullWindow,
// title, escapePressed, scrollY) stays on this object.
import QtQuick
import QtQuick.Window
import QtCore
import com.marcusrosado.Anibeam

FocusScope {
    id: page
    // The player is a dark room in either mode: its own tokens, forced dark, so the glass
    // over the picture and the text on it read the same on a light theme. Everything the
    // page and PlayerChrome build resolves `theme` here first.
    Tokens { id: theme; mode: "dark" }
    property var props: ({})
    readonly property bool fullWindow: true
    property var session: null
    property string title: session ? session.series_title : words.t("player-title")
    property real scrollY: 0
    readonly property alias video: video
    // For the drive script: the rating prompt, which otherwise needs a tracked last episode.
    readonly property alias ratingPrompt: rating

    // Observed mpv state
    property real timePos: 0
    property real duration: 0
    property bool paused: false
    property bool seeking: false
    property bool ended: false
    property bool loaded: false
    property string hwdec: ""
    property int drops: 0
    property var trackList: []
    property int aid: -1
    property int sid: -1
    // The subtitle track C turns back on, so switching off and on again lands where it was
    // rather than on the file's first track.
    property int lastSid: -1
    property real subDelay: 0
    property real audioDelay: 0
    // Seeded by the observation and refreshed at each step, since mpv notifies this one only
    // once. See the frame step section.
    property real frameNumber: 0

    // Chrome
    property bool chromeVisible: true
    property int openMenus: 0            // pickers, the delays, the rating picker and the key list
    // A popover's own button or row may have held the keyboard while it was up; the page
    // takes it back when the last one closes, so Space and the arrows work again at once.
    onOpenMenusChanged: if (openMenus === 0) forceActiveFocus()
    // A menu or a held scrub holds the chrome: the timer runs again rather than falling
    // through, so the chrome hides 2.5 s after either ends instead of staying up until the next move.
    // The pointer resting on a tile holds it too: hiding under it would only bring it back.
    Timer { id: hideTimer; interval: 2500; onTriggered: { if (page.openMenus > 0 || chrome.scrubbing || chrome.pointerOn()) restart(); else page.chromeVisible = false } }
    function showChrome() {
        chromeVisible = true; hideTimer.restart()
        // A TV switched on mid-episode turns up on the next look: one at most every 30 s.
        if (!castSeen && Date.now() - lastLook > 30000) lookForDevices(true)
    }
    // The pointer goes with the chrome, as an application override (see helpers.h)
    onChromeVisibleChanged: Shell.setCursorHidden(!chromeVisible)

    // ---- The picture's shape, as mpv shows it; 16:9 until the file says
    property real pictureWidth: 0
    property real pictureHeight: 0
    readonly property real pictureAspect: pictureWidth > 0 && pictureHeight > 0 ? pictureWidth / pictureHeight : 16 / 9
    // ---- Black bars burned into the picture (#1632). The session says where the picture is
    // inside the frame when an earlier play's scan found bars; PictureCropReady says so when
    // this play's scan finds them, which breaks the binding on purpose. mpv's video-crop takes
    // the frame's own pixels, and dwidth/dheight follow it, so pictureAspect and the controls
    // keep to the cropped picture. A file with no bars never touches the option.
    property var crop: session ? (session.crop || null) : null
    Connections { target: Door; function onPictureCropReady(session, c) { if (page.session && session === page.session.session) page.crop = c } }
    function applyCrop() {
        if (!video.isReady || !crop) return
        var box = frame.prefs.cropBlackBars ? crop.w + "x" + crop.h + "+" + crop.x + "+" + crop.y : "" // i18n: none
        video.setProperty("video-crop", box)
    }
    onCropChanged: applyCrop()
    Connections { target: frame.prefs; function onCropBlackBarsChanged() { page.applyCrop() } }

    // ---- Session
    // The device a cast carried over from the episode before, taken once: history entries
    // never hold it, so a Forward cannot start a cast nobody asked for (#756)
    property var carriedCast: null
    Component.onCompleted: {
        carriedCast = frame.castCarry
        frame.castCarry = null
        forceActiveFocus()
        // Another computer's episode (#1778) opens over the network, so the window does
        // not wait on it
        if (Number(props.file) >= page.hostIds
            && frame.callAsync("OpenPlayback", { file: props.file }, page.opened, page) >= 0) return
        opened(Door.call("OpenPlayback", { file: props.file }))
    }
    // Ids from this one up name what another computer holds (#1778)
    readonly property real hostIds: 4503599627370496
    function opened(r) {
        if (r.error) { frame.fail(r.error); Qt.callLater(frame.nav.back); return }
        session = r.reply.session
        readSeries()
        frame.room.playerOpened(page)
        if (video.isReady) start()
        // showChrome looks around the network up front, so the cast button only shows with a
        // device to cast to. Quiet: a build without casting just never shows it.
        showChrome()
    }
    // The session carries the series and the file, not the episode number and not the
    // tracker ids, so the detail is read once here. A failure costs the mark button and the
    // rating prompt and nothing else, so it warns rather than leaving the page.
    // `seriesTitles` is for Task 13's MPRIS metadata, which wants the untranslated titles.
    property bool trackerKnown: false
    // Tracked online: the second check on Mark watched. A press draws it while its
    // job runs, and the outcome settles it.
    property bool tracked: false
    property real markJob: -1
    // An episode streamed from another computer (#1778): its session is that computer's,
    // so Cast and Watch together, which need a session here, are not offered
    readonly property bool fromHost: !!session && session.session >= hostIds
    readonly property bool marked: tracked || markJob >= 0
    property var seriesTitles: ({})
    property real episodeNumber: -1
    // The number the core marks this file as: a file past the matched count is no episode of
    // the list above and still has one
    property real fileNumber: -1
    // A movie has no episodes: its file can still carry a number (an absolute 265), and the
    // player never shows it.
    property bool isMovie: false
    // A movie split over several files (a two-part film) names each by its title or file.
    property bool singleMovie: false
    // The header's second line: the episode's title, else "Episode N" through the shared
    // helper, else (an extra or an unmatched file, which have no number) the file's name.
    readonly property string episodeLine: !session ? ""
        : singleMovie && !session.is_extra ? words.t("series-film")
        : session.episode_title ? session.episode_title
        : !session.is_extra && !isMovie && episodeNumber >= 0 ? words.episodeName("", episodeNumber)
        : Fmt.baseName(session.path)
    readonly property bool canMark: trackerKnown && !!session && !session.is_extra && episodeNumber >= 0
    function readSeries() {
        var d = Door.call("GetSeries", { series: session.series })
        if (d.error) { page.sayError(d.error, page.readSeries); return }
        var card = d.reply.detail.card
        isMovie = card.kind === "Movie"
        singleMovie = isMovie && d.reply.detail.episodes.length === 1
        trackerKnown = !!(card.match_info && (card.match_info.anilist_id || card.match_info.mal_id))
        seriesTitles = card.titles || {}
        var ep = d.reply.detail.episodes.find(function(e) { return e.file === session.file })
        episodeNumber = ep ? ep.number : -1
        var stray = ep ? null : (d.reply.detail.unmatched_files || []).find(function(e) { return e.file === session.file })
        fileNumber = ep ? ep.number : stray ? stray.number : -1
        tracked = !!ep && ep.cube === "w"
        var next = session.next ? d.reply.detail.episodes.find(function(e) { return e.file === session.next }) : null
        nextEpisode = next ? { number: next.number, title: next.title || "" } : null
        asksRewatch = !!ep && (d.reply.detail.asks_rewatch || []).indexOf(session.file) >= 0
        rewatchOf = asksRewatch && props.rewatchAsked !== session.series ? { number: ep.number, season: ep.season || null } : null
    }
    // An episode of a show already finished may be a rewatch (#1915): the card over the
    // picture asks, once for a run of episodes. Null with nothing to ask, or once it went.
    property bool asksRewatch: false
    property var rewatchOf: null
    function startRewatch() {
        var args = { series: session.series, episode: rewatchOf.number, season: rewatchOf.season }
        // A host's list is moved over the network: the window does not wait on it (#1778)
        if (fromHost && frame.callAsync("StartRewatch", args, page.rewatchStarted, page) >= 0) return
        rewatchStarted(Door.call("StartRewatch", args))
    }
    function rewatchStarted(r) {
        if (r.error) { rewatchOf = null; page.sayError(r.error); return }
        rewatchCard.started = true
        // Seen before, and not yet this time
        tracked = false
    }
    // The episode auto-next goes to, for the pill: its number and, unless Settings says
    // number only, its title
    property var nextEpisode: null
    readonly property string nextLine: {
        if (session && session.next_is_season) return words.t("player-next-season")
        if (!nextEpisode) return words.t("player-next")
        var name = words.episodeName("", nextEpisode.number)
        return frame.prefs.nextNamesEpisode && nextEpisode.title ? words.join([name, nextEpisode.title]) : name
    }
    Component.onDestruction: {
        frame.room.playerClosed(page)
        Shell.setCursorHidden(false)
        flushVolume()
        close("Stopped")
        // The page going away is the one release keepAwake cannot see
        Player.setKeepAwake(false)
        // The page is the only thing that ever publishes; leaving it leaves nothing playing.
        Player.mprisUpdate("Stopped", "", "", "", 0, false, false, 1)
    }
    property bool closed: false
    function close(reason) {
        if (!session || closed) return
        closed = true
        tickTimer.stop()
        // The TV plays on only into the next episode; any other way out stops it
        if (castDevice && reason !== "Switched") castCall("CastStop", {})
        // The auto-next countdown is deliberately not stopped here: the end of the file
        // closes the session and the countdown is what carries us into the next episode.
        // Every other caller destroys the page, and the timer goes with it.
        var args = { session: session.session, position: timePos, reason }
        // A host's session closes over the network: the window does not wait on it (#1778)
        if (!fromHost || frame.callAsync("ClosePlayback", args, function() {}, frame) < 0)
            Door.call("ClosePlayback", args)
    }
    function leave() { close("Stopped"); frame.nav.back() }
    // The speed goes along: someone watching at 1.5x wants the next episode at 1.5x too
    // A cast goes on with the next episode on the same device (#756)
    // In a room the speed is the room's, so the next episode starts at 1x
    function openNeighbour(file) { if (!file) return; frame.castCarry = castDevice; close("Switched"); frame.nav.replace("player", { file: file, speed: roomed ? 1 : heldSpeed > 0 ? heldSpeed : speed, rewatchAsked: asksRewatch ? session.series : props.rewatchAsked }, page.title) }
    // N and P: the same neighbours, and the same rule, as the island's two buttons. An extra
    // has no place in the episode order, so it has neither.
    readonly property bool hasNext: !!(session && session.next && !session.is_extra)
    readonly property bool hasPrevious: !!(session && session.prev && !session.is_extra)
    // A key that can do nothing says why on the video, where the buttons say it in their tips
    function openNext() {
        if (hasNext) openNeighbour(session.next)
        else hud.flash(session && session.is_extra ? words.t("player-extra-no-next") : words.t("player-last-episode"))
    }
    function openPrevious() {
        if (hasPrevious) openNeighbour(session.prev)
        else hud.flash(session && session.is_extra ? words.t("player-extra-no-previous") : words.t("player-first-episode"))
    }
    // Named escapePressed, not escape: the QML compiler reserves "escape" as a member name
    // on any object, and the frame calls this one by that name.
    function escapePressed() { leave(); return true }

    // The layers, the owned options, then the file, seeking to the resume point before
    // the first frame through the start option.
    function start() {
        var layers = Player.configLayers
        for (var i = 0; i < layers.length; i++) video.include(layers[i])
        var owned = Player.ownedOptions
        for (var j = 0; j < owned.length; j++) video.setProperty(owned[j][0], owned[j][1])
        applyDefaults()
        video.setProperty("volume", page.volume)
        video.setProperty("mute", Player.mute)
        video.setProperty("start", session.resume_from ? String(session.resume_from) : "none")
        if (props.speed && props.speed !== 1) setSpeed(props.speed)
        // A cast that goes on with this episode plays on the TV, not here (#756)
        if (carriedCast) video.setProperty("pause", true)
        // S saves the frame, subtitles and all, into the pictures folder
        video.setProperty("screenshot-directory", Fmt.localPath(String(StandardPaths.writableLocation(StandardPaths.PicturesLocation))) + "/Anibeam")
        video.setProperty("screenshot-template", "%F %wH.%wM.%wS") // i18n: none
        applyCrop()
        video.command(["loadfile", session.path])
    }
    // Spec 4.4's subtitle table as mpv options. These are set before the file, so they are
    // in force for its first frame.
    function applyDefaults() { applySubtitleOptions(session.subtitle_defaults) }
    // The styling options, and the subtitle position they set noted for the lift below:
    // the lift is relative to the viewer's own position, and has to be set again after
    // them, since they would put the position back.
    function applySubtitleOptions(d) {
        var opts = Player.subtitleOptions(d)
        for (var i = 0; i < opts.length; i++) {
            if (opts[i][0] === "sub-pos") subPosSetting = Number(opts[i][1])
            video.setProperty(opts[i][0], opts[i][1])
        }
        video.setProperty("sub-pos", subPos)
        evenSize()
    }
    // A styled file brings its own text size, and no two releases agree on one. With the
    // track in, its header says which, and the scale evens it out (#1857).
    function evenSize() {
        var s = Player.subtitleScale(session.subtitle_defaults, String(video.getProperty("sub-ass-extradata") || ""))
        if (s > 0) video.setProperty("sub-scale", s)
    }
    // ---- The subtitle lift. While the controls tile is up it covers the foot of the
    // picture, where the subtitles are, so mpv's sub-pos (percent of the picture's height,
    // ASS included) is raised until the bottom line clears the tile by a grout, and put back
    // to the viewer's own setting when the controls go.
    property real subPosSetting: 100
    readonly property int subPos: chromeVisible && height > 0 && chrome.controlsTop > 0
        ? Math.max(0, Math.min(subPosSetting, Math.floor(100 * (chrome.controlsTop - theme.grout) / height)))
        : subPosSetting
    onSubPosChanged: if (video.isReady) video.setProperty("sub-pos", subPos)
    // Every sidecar the core found beside the file. `sub-auto=no` is one of the owned
    // options, so mpv adds none of its own and the list the core reports is the list.
    // These go on after the file is loaded, not with the options before it: sub-add acts
    // on the file mpv is playing, and before loadfile there is none, so mpv answers
    // MPV_ERROR_COMMAND and the sidecar never reaches the list the pick reads.
    // A host's sidecars come over the network (#1778), so they are added without waiting
    // and the subtitle pick is made again once they are all in the track list.
    function addSidecars() {
        for (var j = 0; j < session.sidecars.length; j++) {
            var s = session.sidecars[j]
            var add = ["sub-add", s.path, "auto", s.title || "", s.language || ""]
            if (fromHost) video.command(add)
            else video.commandBlocking(add)
        }
        sidecarsComing = fromHost && session.sidecars.length > 0
        if (sidecarsComing) sidecarsLate.restart()
    }
    property bool sidecarsComing: false
    property int pickedSid: -1
    function sidecarsIn(list) {
        return session.sidecars.every(function(s) {
            return list.some(function(t) { return t.type === "sub" && t.external && t["external-filename"] === s.path })
        })
    }
    // The pick again with the sidecars in, unless the viewer has picked since
    function sidecarsArrived() {
        sidecarsComing = false
        sidecarsLate.stop()
        if (sid !== pickedSid) return
        var p = Player.pickTracks(trackList, session.track_choice, session.subtitle_defaults)
        if (p.sid < 0 || p.sid === sid) return
        pickedSid = p.sid
        lastSid = p.sid
        video.setProperty("sid", String(p.sid))
    }
    Timer {
        id: sidecarsLate
        interval: 60000
        onTriggered: if (page.sidecarsComing) { page.sidecarsComing = false; page.checkSidecars(page.trackList) }
    }
    // commandBlocking's own answer says nothing usable: mpv returns an empty node on
    // success, which reaches JS as undefined, and MpvQt wraps a failure in an ErrorReturn
    // struct, which reaches JS as NaN, so no comparison against it can be true. The list
    // mpv ended up with is the answer, so the check is made against that instead.
    function checkSidecars(list) {
        for (var j = 0; j < session.sidecars.length; j++) {
            var p = session.sidecars[j].path
            var on = list.some(function(t) { return t.type === "sub" && t.external && t["external-filename"] === p })
            if (!on) console.warn("anibeam: sub-add did not load", p)
        }
    }
    // A settings change reaches a file already playing: the styling options are re-set on
    // the running core. The language orders only decide the next pick, so nothing re-picks.
    Connections {
        target: Door
        function onSettingsChanged() {
            // The door writes its own settings property before it emits, so the new value
            // is already here and a second GetSettings would only ask for what we hold.
            var d = page.session ? Door.settings.subtitle_defaults : null
            if (!d) return
            page.session.subtitle_defaults = d
            page.applySubtitleOptions(d)
        }
    }

    VideoItem {
        id: video
        anchors.fill: parent
        property bool isReady: false
        // mpv gave up on the file: say so on the picture, with a way to get it again
        onEnded: function(reason) {
            if (reason !== "error") return
            var series = page.session ? page.session.series : -1
            page.say(words.t("player-would-not-play"), words.t("player-get-it-again"),
                     series >= 0 ? function() { frame.go("downloads", { series: series }) } : null)
        }
        onReady: {
            isReady = true
            observe("time-pos", VideoItem.Double); observe("duration", VideoItem.Double); observe("pause", VideoItem.Flag)
            observe("eof-reached", VideoItem.Flag); observe("seeking", VideoItem.Flag); observe("volume", VideoItem.Double)
            observe("mute", VideoItem.Flag); observe("hwdec-current", VideoItem.String); observe("frame-drop-count", VideoItem.Int64)
            observe("track-list", VideoItem.Node); observe("chapter-list", VideoItem.Node); observe("aid", VideoItem.String)
            observe("sid", VideoItem.String); observe("sub-delay", VideoItem.Double); observe("estimated-frame-number", VideoItem.Int64)
            observe("speed", VideoItem.Double); observe("audio-delay", VideoItem.Double)
            observe("dwidth", VideoItem.Int64); observe("dheight", VideoItem.Int64)
            if (page.session) page.start()
        }
        onLoaded: {
            page.loaded = true
            setProperty("start", "none")
            var chapters = getProperty("chapter-list") || []
            var list = []
            for (var i = 0; i < chapters.length; i++) list.push({ title: String(chapters[i].title || ""), start: Number(chapters[i].time || 0) })
            page.chapters = list
            page.duration = Number(getProperty("duration") || 0)
            if (page.session && page.duration > 0) {
                var rc = Door.call("ReportChapters", { session: page.session.session, chapters: list, duration: page.duration })
                if (rc.error) console.warn("anibeam: chapters:", rc.error.message)
            }
            page.onFileLoaded()
            // What the room asked for before the file was there
            if (page.pendingApply) { var a = page.pendingApply; page.pendingApply = null; page.applyRoom(a.playing, a.seek, a.to, a.speed) }
            tickTimer.start()
        }
        onChanged: function(name, value) {
            if (name === "time-pos") { if (value !== null && value !== undefined) page.timePos = value }
            else if (name === "duration") { if (value) page.duration = value }
            else if (name === "pause") {
                var was = page.paused; page.paused = !!value
                if (was !== page.paused) {
                    page.tick()
                    // A paused player sends no ticks of its own: one more after the core's
                    // correction gap lets the room put right a pause it disagrees with
                    if (page.roomed && page.paused) roomCheck.restart()
                }
            }
            else if (name === "seeking") { var wasSeeking = page.seeking; page.seeking = !!value; if (wasSeeking && !page.seeking) page.tick() }
            else if (name === "eof-reached") { if (value && !page.ended) { page.ended = true; page.onEnded() } }
            else if (name === "hwdec-current") page.hwdec = value ? String(value) : ""
            else if (name === "dwidth") page.pictureWidth = Number(value || 0)
            else if (name === "dheight") page.pictureHeight = Number(value || 0)
            else if (name === "frame-drop-count") page.drops = Number(value || 0)
            else page.onObserved(name, value)
        }
        // A click on the picture pauses, a double-click toggles fullscreen. The click waits out
        // the double-click interval first, so a double-click never pauses at all: a pause is not
        // free, it ticks the core and cancels a running auto-next countdown.
        Timer { id: clickPause; interval: Qt.styleHints.mouseDoubleClickInterval; onTriggered: page.togglePause() }
        // A press held on the video plays at 2x until it lets go; Qt sends no click after it.
        // A double-click's second press never holds: Qt leaves the hold timer running through
        // the double-click, and a release lost while the window goes fullscreen would hold.
        MouseArea { anchors.fill: parent; onClicked: clickPause.restart(); onDoubleClicked: function() { doubled = true; clickPause.stop(); page.toggleFullscreen() }; hoverEnabled: true; onPositionChanged: function(mouse) { page.pointerMoved(mapToItem(page, mouse.x, mouse.y)) }; cursorShape: page.chromeVisible ? Qt.ArrowCursor : Qt.BlankCursor
            property bool doubled: false
            onPressed: doubled = false
            pressAndHoldInterval: 400
            onPressAndHold: if (!doubled) page.holdFast()
            onReleased: page.letGoFast()
            onCanceled: page.letGoFast() }
    }
    // The one place the track list is asked for rather than observed: the pick has to be
    // made before the first frame, and the observation for `track-list` may not have
    // arrived yet. Everything after this comes from `changed`.
    function onFileLoaded() {
        addSidecars()
        trackList = asArray(video.getProperty("track-list"))
        if (!sidecarsComing) checkSidecars(trackList)
        var p = Player.pickTracks(trackList, session.track_choice, session.subtitle_defaults)
        video.setProperty("aid", p.aid >= 0 ? String(p.aid) : "no")
        video.setProperty("sid", p.sid >= 0 ? String(p.sid) : "no")
        pickedSid = p.sid
        if (p.sid >= 0) lastSid = p.sid
        if (carriedCast) { var c = carriedCast; carriedCast = null; startCast(c, session.resume_from || 0, p.aid, p.sid, true); return }
        // Picked up where it was left: say so, with the way back to the start
        // Not in a room: where the room is wins, and Start over would move everyone
        if (session.resume_from && session.resume_from > 5 && !roomed && !pendingApply) {
            noticeUndo = function() { seekTo(0) }
            notice.show(words.t("player-resumed-at", { time: Fmt.clock(session.resume_from) }), words.t("player-start-over"), 6)
        }
    }
    function onObserved(name, value) {
        if (name === "track-list") {
            trackList = asArray(value)
            if (sidecarsComing && sidecarsIn(trackList)) sidecarsArrived()
        }
        else if (name === "aid") aid = value === "no" || value === null ? -1 : Number(value)
        else if (name === "sid") { sid = value === "no" || value === null ? -1 : Number(value); if (sid >= 0) lastSid = sid; evenSize() }
        else if (name === "sub-delay" || name === "audio-delay") {
            var v = Number(value || 0)
            if (name === "sub-delay") subDelay = v; else audioDelay = v
            hud.update(delayLine(name, v), name)
        }
        // mpv sends this one exactly once, when the observation is registered: it is not on
        // mpv's tick change list, so an observed value alone would read the number the file
        // opened on for the whole session. Kept because the spec's observe list has it and
        // it seeds the value; the number the HUD shows is read at the step. See readFrame().
        else if (name === "estimated-frame-number") frameNumber = Number(value || 0)
        else if (name === "speed") speed = Number(value || 1)
        else if (name === "chapter-list") {}
    }
    // The last frame is still on screen, because keep-open holds it: the replay button sits
    // on it, unless the countdown is already taking us to the next episode.
    function onEnded() { close("Ended"); if (!nextCounting) replayVisible = true }
    // Back from the end, by a seek or Home: the core closed the session at the end, so a
    // fresh one opens and the rewatch keeps its own place, and the replay button goes.
    function reopen() {
        // Tried once: a file gone since the end would otherwise be asked for every frame
        ended = false
        if (fromHost && frame.callAsync("OpenPlayback", { file: props.file }, page.reopened, page) >= 0) return
        reopened(Door.call("OpenPlayback", { file: props.file }))
    }
    function reopened(r) {
        if (r.error) { page.sayError(r.error, page.reopen); return }
        closed = false
        replayVisible = false
        session = r.reply.session
        frame.room.playerOpened(page)
        tickTimer.start()
    }
    property var chapters: []

    // ---- Tracks
    // mpv hands the list back as a QVariantList, which QML wraps in a sequence object:
    // Array.isArray says no and every element read converts a QVariant afresh. One copy
    // here and every reader after this point works on a plain array, and a null becomes
    // an empty one rather than a crash at the first filter.
    function asArray(v) {
        if (!v) return []
        var out = []
        for (var i = 0; i < v.length; i++) out.push(v[i])
        return out
    }
    readonly property var audioTracks: trackList.filter(function(t) { return t.type === "audio" }).map(function(t) { return { id: t.id, label: Player.trackLabel(t), track: t } })
    readonly property var subTracks: trackList.filter(function(t) { return t.type === "sub" }).map(function(t) { return { id: t.id, label: Player.trackLabel(t), track: t } })
    // The session's own track_choice keeps serde's shape, the string "Off" or
    // { Track: { track } }; the door takes {} for none and { off: true } for Off.
    function subtitleArg() {
        var s = session.track_choice.subtitle
        if (!s) return ({})
        return s === "Off" ? { off: true } : s
    }
    function audioArg() { return session.track_choice.audio ? session.track_choice.audio : ({}) }
    function storeChoice(audio, subtitle) {
        var r = Door.setTrackChoice(session.series, audio, subtitle)
        if (r.error) console.warn("anibeam: track choice:", r.error.message)
        return !r.error
    }
    // The id comes off a list that mpv can have replaced since the picker drew it, so a
    // track that is no longer there changes nothing rather than storing an empty choice.
    function pickAudio(id) {
        var t = trackList.find(function(x) { return x.type === "audio" && x.id === id })
        if (!t) return
        video.setProperty("aid", String(id))
        var ref = Player.trackRef(trackList, t)
        storeChoice(ref, subtitleArg())
        session.track_choice.audio = ref
        hud.flash(words.t("player-audio-track", { track: Player.trackLabel(t) }))
        recast(id, sid)
        showChrome()
    }
    function pickSubtitle(id) {
        var t = id < 0 ? null : trackList.find(function(x) { return x.type === "sub" && x.id === id })
        if (id >= 0 && !t) return
        video.setProperty("sid", id < 0 ? "no" : String(id))
        var choice = id < 0 ? { off: true } : { Track: { track: Player.trackRef(trackList, t) } }
        storeChoice(audioArg(), choice)
        session.track_choice.subtitle = id < 0 ? "Off" : choice
        hud.flash(t ? words.t("player-subtitles-track", { track: Player.trackLabel(t) }) : words.t("player-subtitles-off"))
        recast(aid, id)
        showChrome()
    }
    // C: off, then back to the track it was on. The choice is not stored, because a key
    // pressed to read one sign is not a decision about the series.
    function toggleSubtitles() {
        var on = -1
        if (sid >= 0) video.setProperty("sid", "no")
        else if (lastSid >= 0) on = lastSid
        else if (subTracks.length) on = subTracks[0].id
        else { hud.flash(words.t("player-no-subtitles")); return }
        if (on >= 0) video.setProperty("sid", String(on))
        var t = subTracks.find(function(x) { return x.id === on })
        hud.flash(on < 0 ? words.t("player-subtitles-off") : t ? words.t("player-subtitles-track", { track: t.label }) : words.t("player-subtitles-on"))
        recast(aid, on)
        showChrome()
    }
    // ---- Delays: sub-delay (z and Z) and audio-delay (a and A), stepped from the keys or the
    // delays panel and named by their mpv property. The page's own value moves first so a
    // second press within the round trip adds to the first rather than repeating it; the
    // observation then rewrites the value and the line with what mpv actually settled on, so
    // the HUD and the panel report the player, not the intent. Both reset when the next file
    // starts (reset-on-next-file), and the observation carries that back here too.
    function delayOf(prop) { return prop === "audio-delay" ? audioDelay : subDelay }
    // Tenths, or hundredths for a finer value from mpv.conf, so -0.04 never shows as -0.0.
    function delayText(v) {
        var r = Math.round(v * 100) / 100
        if (r === 0) return words.t("player-delay-seconds", { value: "0.0" })
        var fine = Math.abs(r * 10 - Math.round(r * 10)) > 1e-6
        return words.t("player-delay-seconds", { value: (r > 0 ? "+" : "") + r.toFixed(fine ? 2 : 1) })
    }
    function delayLine(prop, v) { return words.t(prop === "audio-delay" ? "player-audio-delay" : "player-subtitle-delay", { value: delayText(v) }) }
    function setDelay(prop, v) {
        // Hundredths, so a step from a fine mpv.conf value moves by exactly 0.1
        v = Math.round(v * 100) / 100
        if (prop === "audio-delay") audioDelay = v; else subDelay = v
        video.setProperty(prop, v)
        hud.flash(delayLine(prop, v), prop)
        showChrome()
    }
    function nudgeDelay(prop, d) { setDelay(prop, delayOf(prop) + d) }
    function resetDelay(prop) { setDelay(prop, 0) }

    // ---- Ticks: once a second while playing, once on pause, once after a seek, once on
    // close. The timer never asks mpv for anything: it sends the last observed time-pos,
    // which arrives on every frame, so this is the sampler, not a poll.
    Timer { id: tickTimer; interval: 1000; repeat: true; running: false; onTriggered: if (!page.paused) page.tick() }
    function tick() { if (session && !closed) Door.call("Tick", { session: session.session, position: timePos, paused }) }

    // ---- Transport
    // The resume the viewer asked for ends the step here rather than waiting on the pause
    // observation, which the step guard may still be swallowing.
    function togglePause() {
        // The TV is the player while casting: the buttons are its remote
        if (castDevice) { castCall(castState === "Playing" ? "CastPause" : "CastPlay", {}); showChrome(); return }
        if (paused) endStepping()
        video.setProperty("pause", !paused)
        // The observation has not landed yet, so `paused` is still the state being left
        if (roomed) roomMove(paused ? "Play" : "Pause", timePos)
        showChrome()
    }
    // Every seek announces itself: MPRIS's Seeked is what tells a widget the position moved
    // for a reason other than playing, and a key, the bar, a skip chip and a D-Bus call are
    // all that same reason. The clamped target is what is announced, not what was asked for.
    function seekTo(secs) {
        var t = Math.max(0, Math.min(duration > 0 ? duration : secs, secs))
        // The core takes the new position as its own the moment it is asked and says nothing
        // more of it, so the page moves its own now
        if (castDevice) { castCall("CastSeek", { to: t }); timePos = t }
        else video.command(["seek", String(t), "absolute"])
        if (roomed && !castDevice) roomMove("Seek", t)
        Player.mprisSeeked(t)
        showChrome()
    }
    // The volume the page plays at. mpv gets every step at once; Player.setVolume writes
    // player.toml, so it gets the value only once the steps stop (a held Up is about 30
    // steps a second) and again when the page goes. A change from outside the page is
    // adopted unless a step of ours is still waiting to be saved.
    property real volume: Player.volume
    Timer { id: volumeSave; interval: 500; onTriggered: Player.setVolume(page.volume) }
    function flushVolume() { if (volumeSave.running) { volumeSave.stop(); Player.setVolume(volume) } }
    function setVolume(v) { v = Math.max(0, Math.min(100, v)); volume = v; video.setProperty("volume", v); if (v > 0 && Player.mute) setMute(false); volumeSave.restart(); showChrome(); if (!chrome.volumeShown) hud.flash(words.t("player-volume", { volume: Math.round(v) })) }
    function setMute(m) { video.setProperty("mute", m); Player.setMute(m); showChrome() }
    // Playback speed, [ and ] in quarter steps between 0.25 and 3, Backspace back to 1. The
    // page's value moves first so presses inside the round trip add up; the observation then
    // settles it on what mpv took. The speed shows in the controls tile's time row, which the
    // key brings up, never as a line over the video, where top-placed signs would be. Each
    // page is its own mpv core, so the next episode gets the speed through openNeighbour.
    property real speed: 1
    function speedLine(v) { return words.t("player-speed", { speed: String(Number(v.toFixed(2))) }) }
    function setSpeed(v) {
        if (castDevice) { hud.flash(words.t("player-not-while-casting")); return }
        if (roomed) { if (v !== 1) hud.flash(words.t("player-room-speed")); return }
        v = Math.max(0.25, Math.min(3, Math.round(v * 4) / 4))
        speed = v
        video.setProperty("speed", v)
        showChrome()
    }
    function stepSpeed(d) { setSpeed(speed + d * 0.25) }
    // A press held on the video: 2x while it is down, then the speed it was. Not through
    // setSpeed, which would bring the controls up over what is being skimmed.
    property real heldSpeed: 0
    function holdFast() {
        if (!loaded || paused || heldSpeed > 0 || castDevice || roomed) return
        clickPause.stop()
        heldSpeed = speed
        video.setProperty("speed", 2)
        hud.hold(words.t("player-hold-fast"), "hold")
    }
    function letGoFast() {
        if (heldSpeed <= 0) return
        video.setProperty("speed", heldSpeed)
        heldSpeed = 0
        if (hud.kind === "hold") hud.clear()
    }
    // ---- Chapters: PageDown to the next one's start, PageUp to the start of this one, or
    // the one before when this one has only just begun
    function chapterJump(dir) {
        if (!chapters.length) { hud.flash(words.t("player-no-chapters")); return }
        var target = null
        if (dir > 0) target = chapters.find(function(c) { return c.start > timePos + 0.5 })
        else for (var i = chapters.length - 1; i >= 0; i--) if (chapters[i].start < timePos - 2) { target = chapters[i]; break }
        if (!target) { if (dir < 0) seekTo(0); else hud.flash(words.t("player-last-chapter")); return }
        seekTo(target.start)
        var n = chapters.indexOf(target) + 1
        hud.flash(target.title ? words.t("player-chapter-titled", { number: n, title: target.title }) : words.t("player-chapter", { number: n }))
    }
    // Home and End: the start, and the outro's start when one is known
    function seekHome() { seekTo(0) }
    function seekOutro() { if (outro) seekTo(outro.start) }
    function screenshot() {
        if (!loaded) return
        video.command(["screenshot", "subtitles"])
        hud.flash(words.t("player-screenshot-saved"))
    }
    function toggleFullscreen() { frame.hostWindow.visibility = frame.hostWindow.visibility === Window.FullScreen ? Window.Windowed : Window.FullScreen }

    // ---- Skip windows and auto-skip
    // The session opens with whatever the file's chapters gave; SkipWindowsReady replaces
    // the list when AniSkip answers for this episode, which breaks the binding on purpose.
    property var windows: session ? session.skip_windows : []
    Connections { target: Door; function onSkipWindowsReady(session, ws) { if (page.session && session === page.session.session) page.windows = page.asArray(ws) } }
    function windowOf(kind) { return windows.find(function(w) { return w.kind === kind }) || null }
    readonly property var intro: windowOf("Intro")
    readonly property var outro: windowOf("Outro")
    function inside(w, t) { return !!w && t >= w.start && t < w.end }
    function skipWindow(w) { if (w) seekTo(w.end) }
    // The skip intro tile's click: the same skip, then the controls and the pointer go at once
    // rather than staying up for the 2.5 s seekTo gives them, so the picture is clear the
    // moment the intro is. Ctrl+Right still brings them up, as every handled key does.
    // `at` is where the pointer rested for the click, in page coordinates.
    function skipAndHide(w, at) { skipWindow(w); hideTimer.stop(); chromeVisible = false; restingAt = at }
    // Once the seek lands the tile leaves from under the resting pointer, and Qt hovers the
    // picture at that same spot with nothing having moved. That hover must not call the
    // controls back up; the first real move does, and clears the spot.
    property var restingAt: null
    function pointerMoved(p) {
        if (restingAt && Math.abs(p.x - restingAt.x) < 1 && Math.abs(p.y - restingAt.y) < 1) return
        restingAt = null
        showChrome()
    }
    function skipForward() {
        if (inside(intro, timePos)) skipWindow(intro)
        else if (inside(outro, timePos)) skipWindow(outro)
        else seekTo(timePos + 90)
    }

    // Armed per kind for the length of the session; Undo disarms its kind for good, and a
    // new session on the same episode is armed again. `landed` says a seek put the position
    // inside the window: the user asked to be there, so the frames that follow must not
    // skip back out. Keyed by SkipKind so the two kinds share one rule.
    property var armed: ({ Intro: true, Outro: true })
    property var landed: ({ Intro: false, Outro: false })
    property real lastPos: -1
    // Read once per settings change rather than once per observed frame: Door.settings is a
    // QJsonObject and every read of it rebuilds the JavaScript object behind it.
    readonly property var autoSkip: Door.settings.auto_skip || ({})
    property var noticeUndo: null
    // Entering a window by playback or by the session's opening resume point fires the
    // auto-skip; a seek into it does not, and does not fire on the frame after either.
    // In a room only the host's player auto-skips, and its skip is a seek for the whole
    // room: one person's setting moves everyone once, and nobody's skip fights another's.
    // A press on Skip intro is anyone's own seek, as every other seek is.
    function autoSkipWindow(w, on, jumped) {
        if (!inside(w, timePos)) { if (w) landed[w.kind] = false; return }
        if (jumped) { landed[w.kind] = true; return }
        if (!on || !armed[w.kind] || landed[w.kind]) return
        if (roomed && !frame.room.host) return
        armed[w.kind] = false
        skipWindow(w)
        noticeUndo = function() { seekTo(w.start); armed[w.kind] = false }
        notice.show(w.kind === "Intro" ? words.t("player-skipped-intro") : words.t("player-skipped-outro"), words.t("player-undo"))
    }
    onTimePosChanged: {
        if (ended && duration > 0 && duration - timePos > 1.5) reopen()
        else if (replayVisible && duration > 0 && duration - timePos > 1.5) replayVisible = false
        var jumped = lastPos >= 0 && Math.abs(timePos - lastPos) > 2
        autoSkipWindow(intro, !!autoSkip.intro, jumped)
        autoSkipWindow(outro, !!autoSkip.outro, jumped)
        lastPos = timePos
        // A step has landed: the line is rewritten with where mpv actually went. While
        // playing this branch is never taken, since stepping only holds on a paused core.
        if (stepping) { readFrame(); hud.flash(frameLine(), "frame") }
        updateNext()
        // Not a signal: MPRIS's Position emits no PropertiesChanged, so this only keeps the
        // value a Get answers with. Seeked is emitted where a seek happens.
        Player.mprisPosition(timePos)
    }

    // ---- Auto-next and the replay. The pill and its countdown start together: with the
    // outro, and again with just the countdown left of the file.
    property bool nextVisible: false
    property bool nextCounting: false
    property bool nextDismissed: false
    property bool replayVisible: false
    readonly property int nextCountMs: 5000
    Timer {
        id: nextTimer
        interval: page.nextCountMs
        // Moving on by itself is the episode seen, wherever in the outro it was. "Ended" stops
        // a TV, which plays on into the next one.
        onTriggered: { if (!page.castDevice) page.close("Ended"); page.openNeighbour(page.session.next) }
    }
    function nextDue() {
        if ((duration - timePos) / Math.max(speed, 0.1) <= nextCountMs / 1000) return true
        // More than a preview after the outro is story, which plays first; in a room nobody
        // leaves the others in the outro
        if (!outro || roomed || duration - outro.end >= 60) return false
        // A seek into the outro (Undo of its skip, End) is someone who wants to see it
        if (landed.Outro) return false
        // A season's last outro gives the trackers time to answer, for the rating prompt. Past
        // the outro, by Skip outro say, what is left plays.
        return timePos >= outro.start + (session.is_last_episode ? 10 : 0) && timePos < outro.end
    }
    function updateNext() {
        if (!session || !session.next || session.is_extra || nextDismissed || !loaded || duration <= 0) { cancelNext(); nextVisible = false; return }
        var remaining = duration - timePos
        var due = nextDue()
        // The rating prompt at the end of a season holds the next one back until it is answered
        // or goes by itself (#1697)
        var count = !rating.visible && (!paused || remaining <= 0.5) && due
        // A seek back out of the counting zone stops the countdown: someone who rewinds off
        // the end of the episode is not done with it, and it starts again if they play back
        // into the zone. The pill is up for as long as the countdown runs, so the shell can
        // never switch episodes with no Stay on screen.
        if (count && !nextCounting) { nextCounting = true; replayVisible = false; nextTimer.restart() }
        else if (!count && nextCounting) cancelNext()
        nextVisible = due
    }
    function cancelNext() { nextCounting = false; nextTimer.stop() }
    function stay() { nextDismissed = true; nextVisible = false; cancelNext() }

    // ---- The tracker: Mark watched, the outcomes, and the rating prompt on the last
    // episode. The mark the core fires by itself at the outro or 85 percent arrives on the
    // same signal, so the notice and the prompt read the same either way.
    // An error on the picture in plain words: a refusal says why, and the line it lands in
    // does not say error; anything else is the bridge's sentence and what to do, never the
    // core's message alone
    function errorLine(e) {
        if (e.kind === "Refused") return words.t("player-not-tracked-because", { reason: frame.refusalWord(e.reason) })
        return frame.plainText(e)
    }
    // A notice with the button that does the fix; the notice's button runs `act`
    function say(text, label, act) {
        page.noticeUndo = act || null
        notice.show(text, act ? label : "", act ? 6 : 4)
    }
    // An error with the button its fix names: Try again runs `retry`, a settings fix opens
    // that tab, and any other fix gets no button, since pressing it could not help
    function sayError(e, retry) {
        var fix = String(e.fix || "")
        if (fix === "retry" && retry) page.say(errorLine(e), words.t("action-try-again"), retry)
        else if (fix.indexOf("settings:") === 0) {
            var tab = fix.slice(9)
            page.say(errorLine(e), words.t("action-open-settings"), function() { frame.go("settings", { tab: tab }) })
        } else page.say(errorLine(e))
    }
    function markWatched() {
        if (!canMark) return
        page.markEpisode(session.series, episodeNumber)
    }
    // The series and episode are kept, so a retry marks the one that failed, not the one
    // playing by the time it is pressed
    function markEpisode(series, episode) {
        // A host's episode is marked over the network: the window does not wait on it (#1778)
        if (series >= hostIds
            && frame.callAsync("MarkEpisode", { series, episode }, function(r) { page.markDone(r, series, episode) }, page) >= 0) return
        markDone(Door.call("MarkEpisode", { series, episode }), series, episode)
    }
    function markDone(r, series, episode) {
        if (r.error) page.sayError(r.error, function() { page.markEpisode(series, episode) })
        else if (page.session && series === page.session.series && episode === page.episodeNumber) {
            // A host's episode is marked on the host, with no job here to follow (#1778)
            if (r.reply && r.reply.job !== undefined) markJob = r.reply.job
            else tracked = true
        }
    }
    // A score kept on this device has no job to report back, so it says so here (#213)
    function saveScore(v) {
        var series = page.session.series
        var r = Door.call("SetScore", { series, score: v < 0 ? null : v })
        if (r.error) page.sayError(r.error, function() { page.saveScore(v) })
        else if (!r.reply || r.reply.job === undefined) page.say(words.t("player-rated", { score: words.score(v) }))
    }
    function outcomeText(o) {
        if (o.reason) return words.t("player-outcome-said", { tracker: frame.trackerName(o.tracker), words: frame.refusalWord(o.reason) })
        return o.message ? words.t("player-outcome-said", { tracker: frame.trackerName(o.tracker), words: o.message }) : words.t("player-outcome-failed", { tracker: frame.trackerName(o.tracker) })
    }
    function outcomeLine(outcomes) {
        var ok = outcomes.filter(function(o) { return o.ok }).map(function(o) {
            return o.progress === null || o.progress === undefined ? words.t("player-outcome-ok", { tracker: frame.trackerName(o.tracker) })
                 : words.t("player-outcome-at", { tracker: frame.trackerName(o.tracker), progress: o.progress })
        })
        var bad = outcomes.filter(function(o) { return !o.ok })
        var head = ok.length ? "tracked" : (bad.every(function(o) { return !!o.reason }) ? "not-tracked" : "failed")
        var all = ok.concat(bad.map(outcomeText))
        // "Tracked: AniList at 12; MyAnimeList at 12", not a list joined by double spaces.
        var ids = all.length ? { tracked: "player-outcome-tracked-list", "not-tracked": "player-outcome-not-tracked-list", failed: "player-outcome-failed-list" }
                             : { tracked: "player-outcome-tracked", "not-tracked": "player-outcome-not-tracked", failed: "player-outcome-could-not-update" }
        return words.t(ids[head], { list: all.join("; ") })
    }
    function markOutcome(outcomes, series, episode) {
        var list = asArray(outcomes)
        // A list that did not answer (not a refusal) gets Try again, which marks the same
        // episode again
        var failed = list.some(function(o) { return !o.ok && !o.reason })
        page.say(outcomeLine(list), words.t("action-try-again"), failed ? function() { page.markEpisode(series, episode) } : null)
        // The episode before can be tracked once this one is already open (a skipped ending
        // opens the next in seconds), and its outcome says nothing about this one
        if (episode !== Math.floor(fileNumber)) return
        markJob = -1
        if (!list.some(function(o) { return o.ok })) return
        tracked = true
        if (session && session.is_last_episode) rating.visible = true
    }
    Connections {
        target: Door
        function onMarked(series, episode, outcomes) { if (page.session && series === page.session.series) page.markOutcome(outcomes, series, episode) }
        // A mark that ends with no outcome takes the second check back
        function onJobFailed(job) { if (job === page.markJob) page.markJob = -1 }
        function onJobCancelled(job) { if (job === page.markJob) page.markJob = -1 }
        function onScored(series, score, outcomes) {
            if (!page.session || series !== page.session.series) return
            if (page.asArray(outcomes).every(function(o) { return o.ok })) page.say(words.t("player-rated", { score: words.score(score) }))
            else page.say(words.t("player-score-failed"), words.t("action-try-again"), function() { page.saveScore(score) })
        }
    }

    // ---- Frame step: mpv's own frame-step and frame-back-step on the paused core. Nothing
    // is anchored or predicted; the timestamp is the observed time-pos and the number is
    // mpv's own estimated-frame-number, read at the step (see readFrame).
    property bool stepping: false
    // mpv's own frame-step unpauses the core for one frame, so the observed `pause` dips to
    // false about a millisecond after the command and back about 40 ms later. Measured on
    // this box: frame-step dips, frame-back-step does not touch pause at all, so waiting for
    // pause to come back would hang on a backward step. A short guard after each step is what
    // separates that dip from the play the viewer asked for.
    // The guard's own expiry re-decides what it deferred: a play that landed inside the
    // 300 ms would otherwise leave `stepping` true for the rest of playback, and every
    // observed time-pos after it would read a property and rewrite a HUD line that never
    // cleared.
    Timer { id: stepGuard; interval: 300; onTriggered: if (!page.paused) page.endStepping() }
    function endStepping() { stepping = false; if (hud.kind === "frame") hud.clear() }
    function frameLine() { return words.t("player-frame", { number: frameNumber, time: Fmt.clockMs(timePos) }) }
    // One read per key press and one per landed step, both on an event, never on a timer:
    // mpv does not notify this property, so there is nothing to observe after the first value.
    function readFrame() { frameNumber = Number(video.getProperty("estimated-frame-number") || 0) }
    function step(dir) {
        if (castDevice) { hud.flash(words.t("player-not-while-casting")); return }
        if (!paused) { video.setProperty("pause", true); if (roomed) roomMove("Pause", timePos) }
        stepping = true
        stepGuard.restart()
        readFrame()
        hud.flash(frameLine(), "frame")               // the frame still on screen
        video.command([dir > 0 ? "frame-step" : "frame-back-step"])
    }
    // Play clears the frame line at once, and only the frame line: a delay put on
    // screen while paused is a different message and keeps its own 1.2 s. A step's own dip
    // through unpaused is not a play, so it clears nothing. A pause also stops the auto-next
    // countdown: the pill keeps Next and Stay, and playing back into the counting zone
    // starts it again through updateNext().
    onPausedChanged: {
        // mpv pauses by itself at the end of the file, which is no reason to stay
        if (paused) { if (duration - timePos > 0.5) cancelNext() }
        else if (!stepGuard.running) endStepping()
        publishNowPlaying()
    }

    // ---- Display sleep: mpv's own rule, a hold while playing and none while paused. The
    // render API has no window to take it, so the page asks. keep-open pauses at the end of
    // the file, so the end needs no term of its own, and a rewind and play after it holds
    // again. Only this page's player counts; the seek preview in the chrome is another core
    // and never reaches this. A frame step dips through unpaused, so it releases like the
    // pause it is. Leaving the page releases in onDestruction.
    readonly property bool keepAwake: loaded && !paused && !stepping
    onKeepAwakeChanged: Player.setKeepAwake(keepAwake)

    // ---- MPRIS: the two now-playing lines out, one command signal in. The show name is the
    // untranslated romaji first, because that is how the library and the trackers name a
    // series; the language switch is a shell preference and says nothing about D-Bus.
    function episodeNumberOf() { return session.is_extra || isMovie || episodeNumber < 0 ? -1 : Math.round(episodeNumber) }
    function publishNowPlaying() {
        if (!session) return
        var show = seriesTitles.romaji || seriesTitles.english || seriesTitles.folder || session.series_title
        var lines = Player.nowPlaying(show, episodeNumberOf(), session.episode_title || "", session.is_extra ? session.episode_title || session.code : "")
        Player.mprisUpdate(paused ? "Paused" : "Playing", lines[0], lines[1], session.artwork ? Player.artUrl(session.artwork) : "",
                           duration, !!session.next && !session.is_extra, !!session.prev && !session.is_extra, speed)
    }
    onDurationChanged: publishNowPlaying()
    onSpeedChanged: publishNowPlaying()
    onSessionChanged: publishNowPlaying()
    Connections {
        target: Player
        // A volume change from anywhere, the keys, the slider or the desktop, republishes,
        // so the desktop's own slider follows rather than snapping back at the next publish.
        function onVolumeChanged() { if (!volumeSave.running) page.volume = Player.volume; page.publishNowPlaying() }
        // Every command goes through the page's own transport, never at the mpv property:
        // that is what clears the frame-step guard on a resume and what persists a volume.
        function onMprisCommand(name, value) {
            if (name === "next") page.openNeighbour(page.session.next)
            else if (name === "previous") page.openNeighbour(page.session.prev)
            else if (name === "play") { if (page.paused) page.togglePause() }
            else if (name === "pause") { if (!page.paused) page.togglePause() }
            else if (name === "playPause") page.togglePause()
            else if (name === "stop") page.leave()
            else if (name === "seek") page.seekTo(page.timePos + value)     // seekTo announces
            else if (name === "setPosition") page.seekTo(value)
            else if (name === "setVolume") page.setVolume(value)   // the save republishes
        }
    }

    // ---- The chrome: header, preview, island, the skip intro tile, the auto-next pill and
    // the replay button
    PlayerChrome { id: chrome }

    // ---- The pickers and the delays. They fill the page and hold the chrome while they are
    // up. The chrome and the key map open them through these functions rather than by id, so
    // what the page offers its own parts is a contract rather than a reach up the context chain.
    function openAudioPicker(anchor) { audioPicker.openAt(anchor) }
    // The track picker that is up, for the keys: null when neither is
    readonly property var openPicker: audioPicker.open ? audioPicker : subPicker.open ? subPicker : castPicker.open ? castPicker : null
    function openSubPicker(anchor) { subPicker.openAt(anchor) }
    function openCastPicker(anchor) { if (fromHost) return; lookForDevices(); castPicker.openAt(anchor) }
    function openDelays(anchor) { delays.openAt(anchor) }
    // The chrome closes these when its right-hand group folds or unfolds: each is anchored on
    // a button the change hides.
    function closePopovers() { audioPicker.close(); subPicker.close(); castPicker.close(); delays.close() }
    function showHelp() { help.show() }
    function toggleHelp() { if (help.open) help.close(); else help.show() }
    TrackPicker { id: audioPicker; title: words.t("player-audio-title"); tracks: page.audioTracks; selected: page.aid; onPicked: function(id) { page.pickAudio(id) } }
    TrackPicker { id: subPicker; title: words.t("player-subtitles-title"); tracks: page.subTracks; selected: page.sid; offRow: true; onPicked: function(id) { page.pickSubtitle(id) } }
    PlayerDelays { id: delays }
    TrackPicker { id: castPicker; objectName: "cast-picker"; title: page.castDevices.length || page.casting ? words.t("player-cast-to") : words.t("player-cast-looking")
        tracks: page.castRows; selected: page.castSelected; onPicked: function(id) { page.pickCast(id) } }

    // ---- Casting (#756): the episode goes to a Chromecast or a DLNA TV, and this page is its
    // remote, with the phone's controls. The core serves the file and reads the TV back once a
    // second as CastChanged; mpv is paused where it was, and the page's position, pause state,
    // skip windows and ticks follow the TV, so the rules run as they do for local playback. A
    // cast ends back here, paused where the TV was, or goes on with the next episode.
    property var castDevices: []
    // Once a device has turned up the cast button stays for the session, so one dropping
    // out cannot pull the button from under its open picker or flip the controls' fold.
    property bool castSeen: false
    onCastDevicesChanged: if (castDevices.length > 0) castSeen = true
    property real lastLook: 0
    // The device the picture is on, or null; castState is the word the core last said for it:
    // Connecting, Buffering, Playing, Paused, Ended, Failed or Stopped
    property var castDevice: null
    property string castState: ""
    readonly property bool casting: castDevice !== null
    // The core's calls that wait on a device run off the Qt thread
    function castCall(name, args, done, quiet) {
        var t = frame.callAsync(name, args, function(reply) {
            if (reply.error && !quiet) page.castFailed(reply.error)
            if (done) done(reply)
        }, page)
        if (t < 0 && !quiet) notice.show(words.t("player-cast-unreachable"))
    }
    Connections {
        target: Door
        function onEvent(envelope) {
            if (envelope.kind === "CastDevicesChanged") page.castDevices = page.asArray(envelope.body.devices)
            else if (envelope.kind === "CastChanged") page.onCast(envelope.body.state)
        }
    }
    function castFailed(e) { notice.show(errorLine(e)) }
    // Asking starts a look around the network; what turns up arrives as CastDevicesChanged
    function lookForDevices(quiet) {
        lastLook = Date.now()
        castCall("CastDevices", {}, function(r) { if (r.reply && r.reply.devices) page.castDevices = page.asArray(r.reply.devices) }, quiet)
    }
    function castKind(d) { return d.kind === "Chromecast" ? (d.model || "Chromecast") : words.t("player-cast-tv") }
    // The picker's rows: Stop casting first while a cast is on, then the devices, by index
    readonly property var castRows: {
        var rows = []
        if (casting) rows.push({ id: -2, label: words.t("player-cast-stop", { device: castDevice.name }) })
        for (var i = 0; i < castDevices.length; i++) rows.push({ id: i, label: words.t("player-cast-device", { device: castDevices[i].name, kind: castKind(castDevices[i]) }) })
        return rows
    }
    readonly property int castSelected: {
        if (!casting) return -1
        for (var i = 0; i < castDevices.length; i++) if (castDevices[i].id === castDevice.id) return i
        return -1
    }
    function pickCast(id) {
        if (id === -2) { castCall("CastStop", {}); return }
        var d = castDevices[id]
        if (d) startCast(d, timePos, aid, sid, false)
    }
    // The Matroska track numbers of the audio and subtitles playing here, from mpv's list: an
    // embedded track's number is its ffmpeg index plus one; a subtitle file beside the episode
    // goes by its path
    // The ids come from the caller: the page's own aid and sid follow mpv a moment after a pick
    function castTracks(aidNow, sidNow) {
        var a = trackList.find(function(t) { return t.type === "audio" && t.id === aidNow })
        var s = trackList.find(function(t) { return t.type === "sub" && t.id === sidNow })
        var audio = a && a["ff-index"] !== undefined && a["ff-index"] !== null && !a.external ? Number(a["ff-index"]) + 1 : null
        var sub = "None"
        if (s && s.external && s["external-filename"]) sub = { File: { path: String(s["external-filename"]) } }
        else if (s && s["ff-index"] !== undefined && s["ff-index"] !== null) sub = { Track: { number: Number(s["ff-index"]) + 1 } }
        return { audio: audio, subtitle: sub }
    }
    // Hands the episode to `device` from `at` seconds, with the given tracks. Starting a cast
    // stops the one running, and that session's own Stopped arrives before the reply: it is not
    // this cast ending, so terminal words are held back while the start is in flight.
    property int castStarting: 0
    function startCast(device, at, aidNow, sidNow, carried) {
        if (!session) return
        var tr = castTracks(aidNow, sidNow)
        video.setProperty("pause", true)
        castDevice = device
        castState = "Connecting"
        paused = true
        castStarting++
        castCall("CastStart", { device: device.id, file: session.file, start: at, audio_track: tr.audio, subtitle: tr.subtitle }, function(r) {
            page.castStarting--
            if (!r.error) return
            // Refused (a file the TV cannot decode, a TV that went away): the page is local again,
            // and a cast carried from the last episode is still playing that one, so it stops
            if (page.castDevice && page.castDevice.id === device.id) page.castDevice = null
            if (carried) page.castCall("CastStop", {}, null, true)
        })
        showChrome()
    }
    // A new audio or subtitle choice while casting starts the cast again with it
    function recast(aidNow, sidNow) { if (castDevice) startCast(castDevice, timePos, aidNow, sidNow, false) }
    readonly property var castWords: ({ Connecting: "player-cast-connecting", Buffering: "player-cast-loading", Playing: "player-cast-playing", Paused: "player-cast-paused",
                                       Ended: "player-cast-finished", Failed: "player-cast-stopped", Stopped: "player-cast-stopped" })
    readonly property string castLine: castDevice && castWords[castState] ? words.t(castWords[castState]) : ""
    // What the TV said: its position drives the page and the ticks as local playback would; an
    // end, a failure or a stop hands the episode back to this window
    // The TV reached the end: on to the next episode, after the rating prompt when one is up
    property bool castHeld: false
    function castEnded() {
        if (hasNext && !nextDismissed) openNeighbour(session.next)
        else { castDevice = null; close("Ended"); replayVisible = true }
    }
    function onCast(st) {
        if (!castDevice || !session || st.file !== session.file || st.device !== castDevice.name) return
        castState = st.state
        if (st.state === "Playing" || st.state === "Paused" || st.state === "Buffering") {
            if (st.duration > 0) duration = st.duration
            var nowPaused = st.state !== "Playing"
            if (nowPaused !== paused) { paused = nowPaused; tick() }
            timePos = st.position
        } else if (st.state === "Ended") {
            timePos = Math.max(timePos, st.position)
            if (rating.visible) castHeld = true
            else castEnded()
        } else if (st.state === "Failed" || st.state === "Stopped") {
            if (castStarting > 0) return
            if (st.error) notice.show(st.error)
            castDevice = null
            // This window takes over where the TV was, paused
            if (st.position > 0) { video.command(["seek", String(st.position), "absolute"]); timePos = st.position }
            paused = true
        }
    }

    // ---- Watch together (#846). The room drives this player once its session is attached:
    // the person's own play, pause and seek go to the room as well (togglePause, seekTo,
    // step), and what the room says comes back as RoomApply, set on mpv directly so nothing
    // goes back. Speed is the room's while in one: the keys and hold-for-2x stand down, and
    // the core's small 1.05 and 0.95 corrections never show as a speed.
    readonly property bool roomed: frame.room.drivesPlayer
    property var pendingApply: null
    function applyRoom(playing, seek, to, speedNow) {
        if (!loaded) { pendingApply = { playing: playing, seek: seek, to: to, speed: speedNow }; return }
        if (playing && paused) endStepping()
        if (seek) { var t = Math.max(0, to); video.command(["seek", String(t), "absolute"]); Player.mprisSeeked(t) }
        video.setProperty("pause", !playing)
        video.setProperty("speed", speedNow)
        roomCheck.restart()
    }
    // A pause and a seek from the room can land inside the core's one correction a second, and
    // a paused player sends no ticks of its own, so it would stay where the first one left it.
    // One tick after the core's gap lets it see where this player ended up.
    Timer { id: roomCheck; interval: 1200; onTriggered: if (page.roomed && page.paused) page.tick() }
    Connections {
        target: Door
        function onRoomApply(session, playing, seek, to, speedNow) {
            if (page.session && session === page.session.session) page.applyRoom(playing, seek, to, speedNow)
        }
    }
    // Detach (#1639): while detached, this player's own moves stay here and the room's place
    // shows on the seek bar as a ghost. A member's move in a room only the host controls
    // detaches it, and says why once.
    readonly property bool roomDetached: roomed && frame.room.detached
    function roomMove(action, position) { frame.room.command(action, position) }
    // Set while the person's own Detach press is the reason, so only a detach the room
    // made (a move under the host's control, or one the relay refused) flashes why
    property bool detachAsked: false
    function toggleDetached() {
        if (roomDetached) { frame.room.resync(); return }
        detachAsked = true
        frame.room.detach()
        if (!roomDetached) detachAsked = false
    }
    // A correction may have left the player at 1.05 or 0.95; on its own it plays at 1
    onRoomDetachedChanged: {
        if (roomDetached && loaded) video.setProperty("speed", 1)
        if (roomDetached && !detachAsked) hud.flash(words.t("player-room-host-controls"))
        detachAsked = false
        placeGhost()
    }
    property real roomGhost: -1
    function placeGhost() { roomGhost = roomDetached ? frame.room.roomPosition() : -1 }
    Timer { interval: 250; repeat: true; running: page.roomDetached && frame.room.info.playing && page.chromeVisible; onTriggered: page.placeGhost() }
    Connections { target: frame.room; function onInfoChanged() { page.placeGhost() } }
    function openRoomPanel() { if (!fromHost) roomPanel.openAt(chrome.roomAnchor) }
    function toggleRoomPanel() { if (roomPanel.open) roomPanel.close(); else openRoomPanel() }
    RoomPanel { id: roomPanel; player: page }
    // The host's ready gate (#922) over the picture, while the room panel is closed: the room
    // holds paused until the host starts anyway or everyone is ready
    Corner {
        id: roomGateCard
        objectName: "player-room-gate"
        readonly property real pad: theme.space(5)
        visible: roomGate.shown && !roomPanel.open
        anchors.centerIn: parent
        z: 850
        width: Math.min(page.width - theme.space(8), Math.max(theme.space(90), roomGate.needed + pad * 2))
        height: roomGate.implicitHeight + pad * 2
        color: theme.glassFloat; borderColor: theme.lineStrong; borderWidth: 1; highlight: theme.glassHighlight
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
        RoomGate { id: roomGate; x: roomGateCard.pad; y: roomGateCard.pad; width: roomGateCard.width - roomGateCard.pad * 2; takesFocus: false }
    }

    // ---- The HUD line: one message over the picture, gone after 1.2 s. The two delays and
    // the frame step share it, each owning the line through its own kind. A
    // pane of the video glass like every other island on the player; its text is figures,
    // so ledger.
    Corner {
        id: hud
        objectName: "player-hud"
        // Shown at once, gone by a short fade
        property bool shown: false
        visible: opacity > 0
        opacity: shown ? 1 : 0
        Behavior on opacity { enabled: !theme.reducedMotion && !hud.shown; NumberAnimation { duration: theme.motionSlow } }
        // Under the rating prompt or the rewatch card while one is up, so neither covers the other
        readonly property Item over: rating.visible ? rating : rewatchCard.visible ? rewatchCard : null
        anchors.top: over ? over.bottom : parent.top
        anchors.topMargin: over ? theme.space(3) : theme.space(20)
        anchors.horizontalCenter: parent.horizontalCenter
        width: hudText.implicitWidth + theme.space(6); height: theme.controlHeight
        color: theme.glassVideo; borderColor: theme.glassVideoEdge; borderWidth: 1; highlight: theme.glassHighlight
        // Which key owns the line on screen, so an observation that lands afterwards can
        // rewrite its own line and no other. An omitted kind belongs to nobody.
        property string kind: ""
        readonly property alias text: hudText.text
        Label { id: hudText; anchors.centerIn: parent; role: "ledger"; font.pointSize: theme.typeNormal }
        Timer { id: hudTimer; interval: 1200; onTriggered: hud.clear() }
        function flash(text, kind) { hud.kind = kind || ""; hudText.text = text; shown = true; hudTimer.restart() }
        // Up until clear(), for as long as something is held
        function hold(text, kind) { hud.kind = kind || ""; hudText.text = text; shown = true; hudTimer.stop() }
        // The text alone, with the countdown left alone: a confirmation is not a new message.
        function update(text, kind) { if (shown && hud.kind === (kind || "")) hudText.text = text }
        function clear() { shown = false; hud.kind = ""; hudTimer.stop() }
    }

    // ---- The passing notice: Skipped intro and its Undo, and the tracker outcomes
    Notice { id: notice; onActed: if (page.noticeUndo) page.noticeUndo() }

    // ---- The rating prompt, on the last episode of a series once a mark has landed. A
    // raised tile at the top centre; its buttons never take the keyboard, so Space after a
    // click still pauses rather than opening the picker again.
    Tile {
        id: rating
        objectName: "player-rating"
        visible: false
        onVisibleChanged: {
            if (!visible && page.castHeld) { page.castHeld = false; page.castEnded() }
            else page.updateNext()
        }
        raised: true
        color: theme.glassVideo; borderColor: theme.glassVideoEdge
        padding: theme.space(3)
        anchors.horizontalCenter: parent.horizontalCenter; anchors.top: parent.top; anchors.topMargin: theme.space(24)
        width: ratingRow.implicitWidth + padding * 2; height: ratingRow.implicitHeight + padding * 2
        // The picture's own MouseArea is under the tile; a click on its padding must not pause.
        MouseArea { enabled: page.chromeVisible; anchors.fill: parent; anchors.margins: -rating.padding }
        // It goes by itself after a while, unless the score picker is open on it
        Timer { interval: 15000; running: rating.visible && !ratingPicker.open; onTriggered: rating.visible = false }
        Row {
            id: ratingRow
            anchors.centerIn: parent; spacing: theme.space(3)
            Icon { glyph: "check-check"; size: theme.space(4); anchors.verticalCenter: parent.verticalCenter }
            Label { anchors.verticalCenter: parent.verticalCenter; role: "ui"; msg: "player-rate-prompt" }
            Button { id: rateBtn; objectName: "player-rate"; anchors.verticalCenter: parent.verticalCenter; msg: "player-rate"; primary: true; takesFocus: false; onClicked: ratingPicker.openAt(rateBtn, -1) }
            Button { anchors.verticalCenter: parent.verticalCenter; msg: "player-not-now"; flat: true; takesFocus: false; onClicked: rating.visible = false }
        }
    }
    // ---- The rewatch card (#1915), on an episode of a show already finished: it comes down
    // where the rating prompt does and goes by itself. Pressed, it turns to a check first.
    Tile {
        id: rewatchCard
        objectName: "player-rewatch"
        property bool started: false
        readonly property bool up: page.loaded && !!page.rewatchOf && !rating.visible
        visible: opacity > 0
        opacity: up ? 1 : 0
        property real drop: up ? 0 : -theme.space(6)
        Behavior on opacity { NumberAnimation { duration: theme.reducedMotion ? 0 : theme.motionSlow } }
        Behavior on drop { NumberAnimation { duration: theme.reducedMotion ? 0 : theme.motionSlow; easing.type: Easing.OutCubic } }
        raised: true
        color: theme.glassVideo; borderColor: theme.glassVideoEdge
        padding: theme.space(3)
        anchors.horizontalCenter: parent.horizontalCenter; anchors.top: parent.top; anchors.topMargin: theme.space(24) + drop
        width: rewatchBtn.implicitWidth + padding * 2; height: rewatchBtn.implicitHeight + padding * 2
        // A click on the card's edge must not pause
        MouseArea { anchors.fill: parent; anchors.margins: -rewatchCard.padding }
        // The pointer on the card holds it
        HoverHandler { id: rewatchHover }
        Timer { interval: 8000; running: rewatchCard.up && !rewatchCard.started && !rewatchHover.hovered; onTriggered: page.rewatchOf = null }
        Timer { interval: 900; running: rewatchCard.started; onTriggered: page.rewatchOf = null }
        Button { id: rewatchBtn; objectName: "player-rewatching"; icon: rewatchCard.started ? "check" : "rotate-ccw"; msg: "player-rewatching"; interactive: !rewatchCard.started; opacity: 1; takesFocus: false; onClicked: page.startRewatch() }
    }
    // ScorePicker pushes itself on the frame's escape stack and pops on destruction, but it
    // knows nothing about the player's chrome, so the count that holds the chrome up while
    // it is open is kept here.
    ScorePicker {
        id: ratingPicker
        onOpenChanged: page.openMenus += open ? 1 : -1
        onSaved: function(v) { rating.visible = false; page.saveScore(v) }
    }

    // ---- The key list
    KeyHelp { id: help; player: page }

    // ---- Keys. The attached property stays here, on the item that holds focus; the map
    // itself is PlayerKeys.qml, beside the list KeyHelp.qml draws from it.
    PlayerKeys { id: keys }
    Keys.onPressed: function(e) { keys.handle(e) }
}
