// The control panel of a linked TV (#1977). There is no picture here, the TV has it, so the
// page is the show's poster beside what plays and the remote around it: where it is and the
// seek bar with its skip windows, the transport, skip intro or outro while inside one, the
// audio and subtitles, the TV's volume, and the other episodes of the series to pick from. It
// reads everything off the frame's link (CastLink.qml) and sends calls through it.
//
// With a link and nothing on it, it says so and offers the library. An episode that failed
// shows why, with Try again. Once the link is over the poster stays, with Play here to go on
// in this window from where the TV was.
import QtQuick
import com.marcusrosado.Anibeam

FocusScope {
    id: page
    property var props: ({})
    readonly property bool fullWindow: false
    readonly property var link: frame.cast
    readonly property var item: link.item ? link.item : !link.linked ? link.lastItem : null
    property string title: item ? item.series_title : words.t("nav-cast")
    property alias scrollY: scroll.contentY
    // What the page shows: the episode on the TV, the TV with nothing on it, an episode that
    // failed, or the link over
    readonly property string mode: !link.linked ? "over" : link.failed ? "failed" : link.item ? "on" : "idle"
    readonly property bool remote: mode === "on"
    // Another track may be what a failed episode needs
    readonly property bool picks: item !== null && (remote || mode === "failed")
    readonly property var skipNow: remote ? link.windowNow() : null

    Component.onCompleted: { forceActiveFocus(); link.read() }
    // The keys of the player: Space, the arrows, M, N and P
    Keys.onPressed: function(e) {
        if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return
        if (!remote) return
        e.accepted = true
        if (e.key === Qt.Key_Space || e.key === Qt.Key_K) link.togglePause()
        else if (e.key === Qt.Key_Left) link.nudge(-10)
        else if (e.key === Qt.Key_Right) link.nudge(10)
        else if (e.key === Qt.Key_Up && link.hasVolume) link.setVolume(link.volume + 0.05)
        else if (e.key === Qt.Key_Down && link.hasVolume) link.setVolume(link.volume - 0.05)
        else if (e.key === Qt.Key_M && link.hasVolume) link.setMuted(!link.muted)
        else if (e.key === Qt.Key_N) link.next()
        else if (e.key === Qt.Key_P) link.previous()
        else e.accepted = false
    }

    readonly property var episodes: link.episodes

    // ---- The band's colour, as on the series page: the poster's tone over a dark base, so
    // white ink holds in both modes
    readonly property string poster: item && item.artwork ? item.artwork : ""
    PosterTone { id: toneOf; source: page.poster !== "" ? Fmt.fileUrl(page.poster) : "" }
    readonly property color bandBase: theme.bandBase(toneOf.tone, 0.5)
    // With no poster there is no band, and the page's own ink
    readonly property bool onBand: poster !== ""
    readonly property color ink: onBand ? theme.onArt : theme.text
    readonly property color inkDim: onBand ? theme.onArtDim : theme.textDim
    readonly property color inkAccent: onBand ? theme.bandAccent(toneOf.tone, page.bandBase) : theme.accent

    function timeOf(s) { return Fmt.clock(Math.max(0, s)) }

    PageScroll {
        id: scroll
        anchors.fill: parent
        footInset: theme.space(8)

        Item {
            id: band
            objectName: "cast-panel"
            width: parent.width
            readonly property bool narrow: width < theme.space(220)
            readonly property real side: narrow ? 0 : theme.space(4)
            readonly property real posterH: Math.round(Math.max(theme.space(56), Math.min(theme.space(120), page.height * (narrow ? 0.46 : 0.52))))
            readonly property real topPad: narrow ? theme.space(8) : theme.space(12)
            height: topPad + Math.max(posterBox.height, remoteCol.implicitHeight) + theme.space(10)

            HeadArt {
                visible: page.onBand
                x: -scroll.gutter
                width: scroll.width
                // Up to the top of the page, over the column's own top margin
                y: -theme.space(7)
                height: band.height - y
                base: page.bandBase
                poster: page.poster
            }

            PosterImage {
                id: posterBox
                objectName: "cast-poster"
                x: band.side
                y: band.topPad
                visible: page.item !== null
                height: band.posterH
                width: Math.round(height * 2 / 3)
                color: theme.artGlass
                source: page.poster !== "" ? Fmt.fileUrl(page.poster) : ""
                sourceSize: Qt.size(Math.ceil(width * theme.devicePixelRatio), Math.ceil(height * theme.devicePixelRatio))
                glyph: "tv"; glyphColor: page.inkDim; glyphSize: theme.space(10)
            }

            Column {
                id: remoteCol
                x: posterBox.visible ? posterBox.x + posterBox.width + (band.narrow ? theme.space(6) : theme.space(10)) : band.side
                width: band.width - x - band.side
                // Sat on the poster's foot when it is taller, so the remote lines up with it
                y: band.topPad + Math.max(0, (posterBox.visible ? posterBox.height : 0) - implicitHeight)
                spacing: theme.space(3)

                // Where it plays, and how
                Row {
                    // With no episode to name, the title is the TV itself
                    visible: page.mode !== "failed" || page.item !== null
                    spacing: theme.space(2)
                    Icon { glyph: "cast"; size: theme.space(4.5); color: page.link.linked ? page.inkAccent : page.inkDim; anchors.verticalCenter: parent.verticalCenter }
                    Label {
                        objectName: "cast-panel-device"
                        anchors.verticalCenter: parent.verticalCenter
                        role: "ui"; color: page.ink; font.weight: theme.roleWeight("title")
                        text: page.mode === "over" ? words.t("player-cast-stopped")
                            : page.mode === "idle" ? page.link.stateLine()
                            : page.mode === "failed" ? page.link.deviceName
                            : page.link.state === "Ended" || page.link.state === "Stopped" ? words.join([page.link.deviceName, page.link.stateLine()])
                            : words.join([words.t("player-chrome-playing-on", { device: page.link.deviceName }), page.link.playing ? "" : page.link.stateLine()])
                    }
                }
                Label {
                    id: showTitle
                    objectName: "cast-panel-title"
                    width: parent.width
                    visible: text !== ""
                    role: "display"; color: page.ink
                    wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight
                    font.pointSize: band.narrow ? theme.typeHeading : theme.typeDisplay
                    text: page.item ? page.item.series_title : page.link.linked ? page.link.deviceName : ""
                }
                Row {
                    visible: !!page.item && !page.item.is_film
                    width: parent.width
                    spacing: theme.space(3)
                    Label { id: codeLabel; role: "ledger"; color: page.inkDim; text: page.item ? page.item.code : ""; anchors.baseline: epTitle.baseline }
                    Label { id: epTitle; role: "title"; color: page.ink; font.pointSize: theme.typeLarge; elide: Text.ElideRight
                        width: parent.width - codeLabel.width - parent.spacing
                        text: page.item && page.item.episode_title ? page.item.episode_title : "" }
                }

                Item { width: 1; height: theme.space(2) }

                // ---- The remote
                Column {
                    visible: page.remote
                    width: parent.width
                    spacing: theme.space(1)
                    Item {
                        width: parent.width; height: elapsed.implicitHeight
                        Label { id: elapsed; objectName: "cast-elapsed"; role: "ledger"; color: page.ink; text: page.timeOf(page.link.position) }
                        Label { anchors.right: parent.right; role: "ledger"; color: page.inkDim; text: page.timeOf(page.link.duration) }
                    }
                    SeekBar {
                        width: parent.width
                        position: page.link.position
                        duration: page.link.duration
                        windows: page.item ? page.item.skip_windows || [] : []
                        onSeeked: function(s) { page.link.seek(s) }
                    }
                }
                Item {
                    visible: page.remote
                    width: parent.width
                    height: transport.height
                    Row {
                        id: transport
                        spacing: theme.space(2)
                        Button { objectName: "cast-prev"; ghost: page.onBand; flat: !page.onBand; onArt: page.onBand; round: true; large: true; icon: "skip-back"; interactive: !!page.item && !!page.item.prev
                            accessibleName: interactive ? words.t("player-chrome-previous") : words.t("player-chrome-no-previous"); onClicked: page.link.previous()
                            Tooltip { text: parent.accessibleName } }
                        Button { objectName: "cast-back"; ghost: page.onBand; flat: !page.onBand; onArt: page.onBand; round: true; large: true; icon: "rotate-ccw"
                            accessibleName: words.t("cast-back-10"); onClicked: page.link.nudge(-10)
                            Tooltip { text: parent.accessibleName } }
                        Button { objectName: "cast-play"; primary: true; round: true; large: true; tint: page.inkAccent
                            icon: page.link.playing ? "pause" : "play"
                            busy: page.link.state === "Connecting" || page.link.state === "Buffering"
                            accessibleName: page.link.playing ? words.t("player-chrome-pause") : words.t("player-chrome-play"); onClicked: page.link.togglePause()
                            Tooltip { text: parent.accessibleName } }
                        Button { objectName: "cast-forward"; ghost: page.onBand; flat: !page.onBand; onArt: page.onBand; round: true; large: true; icon: "rotate-cw"
                            accessibleName: words.t("cast-forward-10"); onClicked: page.link.nudge(10)
                            Tooltip { text: parent.accessibleName } }
                        Button { objectName: "cast-next"; ghost: page.onBand; flat: !page.onBand; onArt: page.onBand; round: true; large: true; icon: "skip-forward"; interactive: !!page.item && !!page.item.next
                            accessibleName: interactive ? words.t("player-chrome-next") : words.t("player-chrome-no-next"); onClicked: page.link.next()
                            Tooltip { text: parent.accessibleName } }
                    }
                    Button {
                        objectName: "cast-skip"
                        visible: page.skipNow !== null
                        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                        ghost: page.onBand; flat: !page.onBand; onArt: page.onBand; icon: "skip-forward"
                        msg: page.skipNow && page.skipNow.kind === "Outro" ? "player-chrome-skip-outro" : "player-chrome-skip-intro"
                        onClicked: if (page.skipNow) page.link.seek(page.skipNow.end)
                    }
                }
                // ---- The rewatch question (#1915). Pressed, it turns to a check first.
                Button {
                    objectName: "cast-rewatching"
                    visible: page.remote && page.link.rewatchOf !== null
                    ghost: page.onBand; flat: !page.onBand; onArt: page.onBand
                    icon: page.link.rewatchStarted ? "check" : "rotate-ccw"
                    msg: "player-rewatching"
                    onClicked: page.link.startRewatch()
                }
                // ---- The rating, once the last episode of a series is marked. The next
                // season may be on by then, so it names the show it asks about.
                Flow {
                    objectName: "cast-rating"
                    visible: page.link.toRate !== null
                    width: parent.width
                    spacing: theme.space(2)
                    Label { height: theme.controlHeight; verticalAlignment: Text.AlignVCenter; role: "title"; color: page.ink; elide: Text.ElideRight
                        visible: text !== ""; width: Math.min(implicitWidth, parent.width)
                        text: page.link.toRate && (!page.item || page.item.series !== page.link.toRate.series) ? page.link.toRate.title : "" }
                    Label { height: theme.controlHeight; verticalAlignment: Text.AlignVCenter; role: "ui"; color: page.ink; msg: "player-rate-prompt"
                        wrapMode: Text.WordWrap; width: Math.min(implicitWidth, parent.width) }
                    Button { id: rateBtn; objectName: "cast-rate"; msg: "player-rate"; primary: true; tint: page.inkAccent
                        onClicked: { ratingPicker.series = page.link.toRate.series; ratingPicker.openAt(rateBtn, -1) } }
                    Button { objectName: "cast-rate-later"; ghost: page.onBand; flat: !page.onBand; onArt: page.onBand; msg: "player-not-now"; onClicked: page.link.toRate = null }
                }
                // ---- Failed: why, and again
                Label {
                    objectName: "cast-error"
                    visible: page.mode === "failed"
                    width: parent.width
                    wrapMode: Text.WordWrap
                    role: "ui"; color: page.ink
                    readonly property string said: page.link.linked && page.link.link.error ? String(page.link.link.error) : ""
                    text: said !== "" ? said.charAt(0).toUpperCase() + said.slice(1) : words.t("player-cast-stopped")
                }
                Row {
                    visible: page.mode === "failed" || page.mode === "idle" || page.mode === "over"
                    spacing: theme.space(2)
                    Button { objectName: "cast-retry"; visible: page.mode === "failed" && page.link.asked > 0; primary: true; tint: page.inkAccent
                        icon: "rotate-cw"; msg: "action-try-again"; onClicked: page.link.retry() }
                    Button { objectName: "cast-here"; visible: page.mode === "over" && page.item !== null; primary: true; tint: page.inkAccent
                        icon: "play"; msg: "cast-play-here"
                        onClicked: frame.nav.replace("player", { file: page.item.file, from: page.link.lastPosition, here: true }, page.item.series_title) }
                    Button { id: castAgain; objectName: "cast-again"; visible: page.mode === "over"; ghost: true; onArt: true
                        icon: "cast"; msg: "player-chrome-cast"; onClicked: frame.openCastMenu(castAgain) }
                    Button { objectName: "cast-library"; visible: page.mode === "idle" || (page.mode === "over" && page.item === null); ghost: true; onArt: true
                        icon: "library-big"; msg: "rail-library"; onClicked: frame.nav.openRail("library", frame.leavingScroll()) }
                }
                Flow {
                    visible: page.link.linked
                    width: parent.width
                    spacing: theme.space(2)
                    Dropdown {
                        objectName: "cast-audio"
                        visible: page.picks && page.item.audio.length > 1
                        prefix: words.t("player-audio-title")
                        minWidth: theme.space(36)
                        readonly property var tracks: page.item ? page.item.audio : []
                        options: tracks.map(function(t) { return t.label })
                        index: { for (var i = 0; i < tracks.length; i++) if (tracks[i].id === page.item.audio_on) return i; return 0 }
                        onPicked: function(i) { page.link.setAudio(tracks[i].id) }
                    }
                    Dropdown {
                        objectName: "cast-subtitles"
                        visible: page.picks && page.item.subtitles.length > 0
                        prefix: words.t("player-subtitles-title")
                        minWidth: theme.space(36)
                        readonly property var tracks: page.item ? page.item.subtitles : []
                        options: [words.t("track-picker-off")].concat(tracks.map(function(t) { return t.label }))
                        index: { if (!page.item || page.item.subtitle_on === null || page.item.subtitle_on === undefined) return 0
                                 for (var i = 0; i < tracks.length; i++) if (tracks[i].id === page.item.subtitle_on) return i + 1; return 0 }
                        onPicked: function(i) { page.link.setSubtitles(i === 0 ? -1 : tracks[i - 1].id) }
                    }
                    // The TV's own volume, where it can be set from here
                    Row {
                        visible: page.link.hasVolume
                        height: theme.controlHeight
                        spacing: theme.space(1)
                        Button { objectName: "cast-mute"; ghost: page.onBand; flat: !page.onBand; onArt: page.onBand; round: true; icon: page.link.muted || page.link.volume === 0 ? "volume-x" : "volume-2"
                            anchors.verticalCenter: parent.verticalCenter
                            accessibleName: page.link.muted ? words.t("player-chrome-unmute") : words.t("player-chrome-mute"); onClicked: page.link.setMuted(!page.link.muted)
                            Tooltip { text: parent.accessibleName } }
                        SliderRow {
                            objectName: "cast-volume"
                            anchors.verticalCenter: parent.verticalCenter
                            from: 0; to: 100; stepSize: 1
                            value: page.link.muted ? 0 : Math.round(page.link.volume * 100)
                            trackWidth: theme.space(28)
                            ground: page.onBand ? page.bandBase : theme.bg
                            onArt: page.onBand
                            onMoved: function(v) { volumeSend.level = v / 100; volumeSend.restart() }
                            Timer { id: volumeSend; property real level: 0; interval: 120; onTriggered: page.link.setVolume(level) }
                        }
                    }
                    Button {
                        objectName: "cast-stop"
                        visible: page.link.linked
                        ghost: page.onBand; flat: !page.onBand; onArt: page.onBand; icon: "x"
                        text: page.link.linked ? words.t("player-cast-stop", { device: page.link.deviceName }) : ""
                        onClicked: page.link.stop()
                    }
                }

            }
        }

        // ---- The other episodes of the series, the one on the TV marked
        Column {
            id: list
            objectName: "cast-episodes"
            visible: page.episodes.length > 1 && page.link.linked
            x: band.side
            width: band.width - band.side * 2
            topPadding: theme.space(8)
            spacing: theme.space(1)
            Label { role: "title"; msg: "series-episodes"; bottomPadding: theme.space(2) }
            Repeater {
                model: list.visible ? page.episodes : []
                Corner {
                    id: row
                    required property var modelData
                    readonly property bool on: !!page.item && modelData.file === page.item.file
                    width: list.width
                    height: theme.space(12)
                    radius: theme.radiusMd
                    color: on ? theme.accentSoft : hover.containsMouse ? theme.tile : "transparent"
                    Label { id: rowCode; x: theme.space(4); anchors.verticalCenter: parent.verticalCenter; width: theme.space(16); role: "ledger"
                        color: row.on ? theme.accentInk : theme.textDim; text: row.modelData.code || "" }
                    Label { anchors.left: rowCode.right; anchors.right: mark.left; anchors.rightMargin: theme.space(3); anchors.verticalCenter: parent.verticalCenter
                        role: "ui"; elide: Text.ElideRight
                        font.weight: theme.roleWeight(row.on ? "title" : "ui")
                        color: row.on ? theme.accentInk : row.modelData.watched ? theme.textDim : theme.text
                        text: row.modelData.title || words.episodeName("", row.modelData.number) }
                    Icon { id: mark; anchors.right: parent.right; anchors.rightMargin: theme.space(4); anchors.verticalCenter: parent.verticalCenter
                        size: theme.space(4.5)
                        visible: glyph !== ""
                        glyph: row.on ? "cast" : row.modelData.watched ? "check" : ""
                        color: row.on ? theme.accentInk : theme.textFaint }
                    PressArea { id: hover; anchors.fill: parent; Accessible.name: row.modelData.code || ""
                        onActivated: if (!row.on) page.link.play(row.modelData.file) }
                }
            }
        }
    }

    ScorePicker {
        id: ratingPicker
        parent: frame.overlay
        property real series: -1
        onSaved: function(v) { page.link.saveScore(series, v) }
    }
}
