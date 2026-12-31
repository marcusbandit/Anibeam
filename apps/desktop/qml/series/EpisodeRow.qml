// One episode as a flat row: its cube (the episode cubes' colour for its state, and a click
// that tracks or untracks to here), the code
// in the ledger cut, the title with "Next up" or the resume point beside it, an optional
// detail line (a stray file's name), the air date at the right, and a thin resume bar along
// the foot of a half-watched row. The next episode up sits on a filled row; the rest are
// bare, lifting to the tile fill on hover. Clicking the row plays. An episode a torrent is
// still writing reads "Downloading 34%" in the downloading purple with a thin bar along its
// foot, and does nothing when clicked: it is on disk but not whole, so it never plays. An
// absent episode (aired, no file) names its state beside the title and never plays either,
// and nor does one still to come, which shows its date, or its predicted date, at the right.
// With `gettable` set, an absent row reads "Get episode" on hover and a click asks for it
// (#169). While the page picks files to delete, the cube gives way to the phone's circle,
// filled red once picked, and a click on the row or the circle picks (#168).
// An episode the record has a still for shows it at the left, 16:9, its code on it, unless
// the page hides stills (#1453); one with no still shows the frame the core took from its own
// file in its place (#1653). One with a synopsis carries two lines of it under the title.
// A row with neither stays one line. Once a host library is read, a row a host holds says
// so beside the title (#1778): "On desk", or "Also on desk" when this device has it too.
import QtQuick
import com.marcusrosado.Anibeam

Corner {
    id: root
    property var episode: ({})
    // How the frame tells an episode row from what is in it, for a menu opened from the keys
    readonly property bool isEpisodeRow: true
    property bool extra: false
    property bool hasTracker: false
    property string title: episode.title || ""
    property string detailText: ""
    // The page's stills switch (#1453)
    property bool stillsShown: true
    // The frame the core took from the episode's own file (#1653); the series page hands it
    // in apart from the episode, so a read that only brings frames leaves the rows standing
    property string framePath: episode.frame || ""
    // The still, else a frame of the episode's own file
    readonly property string stillPath: episode.still || framePath
    // How long the episode runs: the file's own length once played, else the show's
    property int minutes: 0
    readonly property int lengthMinutes: episode.resume && episode.resume.duration > 0 ? Math.round(episode.resume.duration / 60) : minutes
    readonly property bool showStill: stillsShown && !extra && stillPath !== ""
    readonly property string synopsis: extra ? "" : String(episode.synopsis || "").trim()
    // A row with a still or a synopsis reads its title in the heavier cut
    readonly property bool rich: showStill || synopsis !== ""
    signal play()
    Accessible.role: Accessible.Button
    // "Episode 3, The title", without saying the number twice when the title is only that
    Accessible.name: {
        var n = episode.number !== undefined && episode.number !== null ? words.t("episode-number", { number: episode.number }) : ""
        return !title || title === n ? n : n ? n + ", " + title : title
    }
    Accessible.onPressAction: play()
    signal marker()
    // More than one file of this episode: [{ file, label }], the row's own file among them.
    // A chip beside the title says how many and opens a menu that plays any of them (#324).
    property var versions: []
    signal playVersion(real file)
    function openVersions(chip) {
        var p = chip.mapToItem(frame, 0, chip.height + theme.space(1))
        frame.openMenu(p.x, p.y, root.versions.map(function(v) {
            return { text: v.label, icon: v.file === root.episode.file ? "play" : "", action: function() { root.playVersion(v.file) } }
        }), { from: chip })
    }
    // Picking files to delete: a click picks this one instead of playing it.
    property bool picking: false
    property bool picked: false
    signal pick()
    // An absent episode that a click goes and gets (the Downloads show view)
    property bool gettable: false
    signal download()
    readonly property bool getting: gettable && absent && !picking
    // A Tab stop: Return plays (or picks, or gets), as a click does, and M marks it watched
    // or not, as a click on its cube does
    activeFocusOnTab: playable || getting || trackable
    function activate() {
        if (root.playable) { if (root.picking) root.pick(); else root.play() }
        else if (root.getting) root.download()
    }
    Keys.onReturnPressed: activate()
    Keys.onEnterPressed: activate()
    Keys.onPressed: function(e) {
        if (e.key !== Qt.Key_M || e.modifiers !== Qt.NoModifier || root.picking || !root.trackable) return
        e.accepted = true
        root.marker()
    }
    width: parent ? parent.width : implicitWidth
    // What the row needs; a LazyTile that holds it takes its own height from this
    readonly property real rowHeight: Math.max(theme.space(10), wordsCol.implicitHeight + theme.space(3), showStill ? still.height + theme.space(3) : 0)
    height: rowHeight
    radius: theme.radiusMd
    smoothing: theme.cornerSmoothing
    color: picked ? theme.redSoft
         : hover.pressed && (playable || getting) && !picking ? theme.surfacePressed
         : picking ? (hover.containsMouse && playable ? theme.tile : "transparent")
         : getting && hover.containsMouse ? theme.tile
         : nextUp ? (hover.containsMouse ? theme.raised : theme.tile) : hover.containsMouse && playable ? theme.tile : "transparent"
    opacity: picking && !playable ? theme.disabledOpacity : 1
    FocusRing {}

    property bool watched: !!episode.watched
    // Aired with no file: missing or not downloaded, nothing to play
    readonly property bool absent: !!episode.absent
    // Not aired yet: scheduled, or a predicted date
    readonly property bool upcoming: !!episode.upcoming
    readonly property bool predicted: upcoming && !!episode.predicted
    // The cube's code: the core's, unless a track or untrack is waiting on the core
    readonly property string cube: {
        if (downloading) return "t"
        var base = episode.cube || (episode.watched ? "l" : "d")
        if (watched === !!episode.watched) return base
        if (watched) return hasTracker ? "w" : "l"
        // An untrack on a tracker leaves a watch made here standing; local unmark clears it
        return absent || upcoming || (hasTracker && base === "l") ? base : "d"
    }
    readonly property var cubeState: theme.cubeState(cube)
    Component.onDestruction: frame.hoverEpisode(root, false)
    // A row only a host holds plays from there when the host streams it, and is picked to
    // delete only on a page whose changes that device carries out (#1979)
    property bool changedThere: false
    readonly property bool playable: !downloading && !absent && !upcoming
        && (!onlyThere || (episode.file > 0 && (!picking || changedThere)))
    // With a tracker, any aired episode marks there; without one, an episode on disk marks
    // as watched here. An extra (its record names a kind) and an episode 0 never mark.
    // A page of a show only a host holds marks only when that device takes changes from here
    property bool markable: true
    readonly property bool trackable: markable && !extra && episode.kind === undefined && episode.number >= 1 && !upcoming && (hasTracker || !absent)
    readonly property bool downloading: episode.downloading !== undefined && episode.downloading !== null
    // Where the episode lives (#1778): said only once a host holds it, so a row on this
    // device alone reads as it always has
    // Whether the row says where it lives; a page that says it once for every row turns it off
    property bool placeShown: true
    readonly property var places: episode.places || []
    readonly property bool onlyThere: places.length > 0 && !places.some(function(p) { return p.holder === "Here" })
    readonly property string placeText: {
        var hosts = places.filter(function(p) { return p.holder === "Host" })
        if (hosts.length === 0) return ""
        if (hosts.length === 1) return words.t(onlyThere ? "place-on-host" : "place-also-on-host", { device: hosts[0].device })
        return words.t(onlyThere ? "place-on-hosts" : "place-also-on-hosts", { count: hosts.length })
    }
    readonly property bool nextUp: !!episode.next_up && !downloading
    readonly property real downloadFraction: downloading ? Math.max(0, Math.min(1, episode.downloading)) : 0
    readonly property color downloadColor: theme.cubeState("t").fill
    readonly property real resumeFraction: episode.resume && episode.resume.duration > 0 ? episode.resume.position / episode.resume.duration : 0
    readonly property string dateText: !episode.air_date ? ""
        : upcoming && !predicted ? Qt.formatDateTime(new Date(episode.air_date * 1000), words.t("episode-row-date-time-format"))
        : upcoming ? Qt.formatDate(new Date(episode.air_date * 1000), words.t("episode-row-date-upcoming-format"))
        : Qt.formatDate(new Date(episode.air_date * 1000), words.t("episode-row-date-format"))

    // How far the row's pointer area reaches past its top and bottom into the gap to its
    // neighbours: half the list's spacing, so a click between two rows lands on one of them
    // and the list has no dead strips. The drawn row stays as it is.
    property real pointerReach: theme.space(2)
    MouseArea {
        id: hover
        anchors.fill: parent
        anchors.topMargin: -root.pointerReach; anchors.bottomMargin: -root.pointerReach
        hoverEnabled: true
        cursorShape: root.playable || root.getting ? Qt.PointingHandCursor : Qt.ArrowCursor
        // The frame's right-click menu reads the row under the pointer for its episode rows
        onContainsMouseChanged: frame.hoverEpisode(root, containsMouse || markHover.containsMouse)
        onClicked: root.activate()
    }

    Row {
        id: line
        x: theme.space(3)
        width: parent.width - theme.space(6)
        anchors.verticalCenter: parent.verticalCenter
        spacing: theme.space(3)
        // The state mark: semantic icons for watched (✓✓ synced / ✓ local), missing (⚠),
        // error (!) and downloading (↓); quiet geometric squares for on-disk, not-downloaded
        // and not-aired rows. Clicking toggles watched when trackable.
        Item {
            id: mark
            anchors.verticalCenter: parent.verticalCenter
            width: theme.space(5); height: width
            readonly property string stateIcon: root.cube === "w" ? "check-check"
                                              : root.cube === "l" ? "check"
                                              : root.cube === "m" ? "triangle-alert"
                                              : root.cube === "e" ? "circle-alert"
                                              : root.cube === "t" ? "download"
                                              : ""
            readonly property color stateIconColor: root.cube === "w" || root.cube === "l" ? theme.green
                                                  : root.cube === "m" ? theme.yellow
                                                  : root.cube === "e" ? theme.red
                                                  : root.cube === "t" ? theme.purple
                                                  : theme.textDim
            // While picking, the phone's circle: filled red once picked
            Rectangle {
                objectName: "episode-pick"
                visible: root.picking && root.playable
                anchors.centerIn: parent
                width: theme.space(4.5); height: width
                radius: width / 2
                color: root.picked ? theme.red : "transparent"
                border.width: root.picked ? 0 : 1
                border.color: markHover.containsMouse || hover.containsMouse ? theme.textDim : theme.lineStrong
                Icon { visible: root.picked; anchors.centerIn: parent; glyph: "check"; size: theme.space(3); color: theme.inkOn(theme.red) }
            }
            Item {
                objectName: "episode-cube"
                visible: !(root.picking && root.playable)
                anchors.fill: parent
                scale: theme.reducedMotion ? 1 : (markHover.containsMouse && root.trackable ? 1.18 : 1)
                Behavior on scale { enabled: !theme.reducedMotion; NumberAnimation { duration: theme.motionFast } }
                Icon {
                    visible: mark.stateIcon !== ""
                    anchors.centerIn: parent
                    glyph: mark.stateIcon
                    size: root.cube === "w" ? theme.space(4) : theme.space(3.75)
                    color: mark.stateIconColor
                }
                Rectangle {
                    visible: mark.stateIcon === ""
                    anchors.centerIn: parent
                    width: theme.space(3.5); height: width
                    radius: theme.radiusCube(width)
                    color: root.cubeState.fill
                    border.width: markHover.containsMouse && root.trackable ? 1 : root.cubeState.edge === "transparent" ? 0 : 1
                    border.color: markHover.containsMouse && root.trackable ? theme.accent : root.cubeState.edge
                    Behavior on color { enabled: !theme.reducedMotion; ColorAnimation { duration: theme.motionFast } }
                }
            }
            // The mark's hit area is the row's whole height and runs from the row's left edge
            // to halfway to the code, so a near miss marks rather than playing. Where the mark
            // does nothing it stands aside and the click plays the row. The row owns the keys
            // (M marks), so this takes no Tab stop of its own.
            PressArea {
                id: markHover
                readonly property bool live: root.trackable || (root.picking && root.playable)
                x: -line.x
                width: line.x + parent.width + line.spacing / 2
                height: root.height + root.pointerReach * 2
                anchors.verticalCenter: parent.verticalCenter
                enabled: live
                takesFocus: false; ring: false
                Accessible.name: markTip.text
                onActivated: {
                    if (root.picking) { if (root.playable) root.pick() }
                    else if (root.trackable) root.marker()
                }
                // Still this row for the frame's right-click menu
                onContainsMouseChanged: frame.hoverEpisode(root, containsMouse || hover.containsMouse)
                Tooltip { id: markTip; text: root.picking || !root.trackable ? "" : words.t(root.watched ? "episode-row-mark-unwatched-tip" : "episode-row-mark-watched-tip", { state: root.cubeState.label }) }
            }
            Tooltip { text: root.picking || root.trackable ? "" : root.cubeState.label }
        }
        // The still, 16:9, the code on it; a quiet tile until it decodes
        Corner {
            id: still
            objectName: "episode-still"
            visible: root.showStill
            anchors.verticalCenter: parent.verticalCenter
            width: theme.space(40)
            height: Math.round(width * 9 / 16)
            radius: theme.radiusSm
            smoothing: theme.cornerSmoothing
            color: theme.tileSunken
            fillItem: stillArt.status === Image.Ready ? stillArt : null
            opacity: root.absent || root.upcoming ? 0.6 : 1
            Picture {
                id: stillArt
                visible: false
                width: parent.width; height: parent.height
                from: root.showStill ? root.stillPath : ""
                box: Qt.size(Math.ceil(width * theme.devicePixelRatio), Math.ceil(height * theme.devicePixelRatio))
            }
            Rectangle {
                visible: stillCode.text !== ""
                x: theme.space(1.5); y: theme.space(1.5)
                width: stillCode.implicitWidth + theme.space(3)
                height: stillCode.implicitHeight + theme.space(1)
                radius: theme.radiusSm
                antialiasing: true
                color: theme.posterTag
                Label { id: stillCode; anchors.centerIn: parent; text: root.episode.code || ""; role: "ledger"; color: root.nextUp ? theme.accentOnPoster : theme.onPoster }
            }
            // Its length on the corner, as for a film
            Rectangle {
                visible: root.lengthMinutes > 0 && !root.upcoming
                anchors.right: parent.right; anchors.bottom: parent.bottom
                anchors.margins: theme.space(1.5)
                width: stillLength.implicitWidth + theme.space(3)
                height: stillLength.implicitHeight + theme.space(1)
                radius: theme.radiusSm
                antialiasing: true
                color: theme.posterTag
                Label { id: stillLength; anchors.centerIn: parent; text: words.runtime(root.lengthMinutes); role: "ledger"; color: theme.onPoster }
            }
        }
        Label {
            id: code
            visible: !root.showStill
            anchors.verticalCenter: parent.verticalCenter
            width: theme.textSpace(12)
            text: root.episode.code || ""
            role: "ledger"
            color: root.nextUp ? theme.accentInk : theme.textDim
            elide: Text.ElideRight
        }
        Column {
            id: wordsCol
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - mark.width - (root.showStill ? still.width : code.width) - (date.visible ? date.width + parent.spacing : 0) - parent.spacing * 2
            spacing: theme.space(1)
            Row {
                width: parent.width
                spacing: theme.space(2)
                Label {
                    id: name
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, parent.width - (tags.width > 0 ? tags.width + parent.spacing : 0))
                    text: root.title
                    role: "ui"
                    font.weight: theme.roleWeight(root.nextUp || root.rich ? "title" : "ui")
                    font.variableAxes: ({ "wdth": 100, "wght": theme.roleWeight(root.nextUp || root.rich ? "title" : "ui") })
                    color: root.absent || root.upcoming || root.downloading || (root.watched && !root.nextUp) ? theme.textDim : theme.text
                    elide: Text.ElideRight
                }
                Row {
                    id: tags
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(2)
                    Label { visible: root.nextUp; anchors.verticalCenter: parent.verticalCenter; msg: "episode-row-next-up"; role: "ledger"; color: theme.accentInk }
                    // Built only for the few rows that have one
                    Loader {
                        active: root.versions.length > 1
                        visible: active
                        anchors.verticalCenter: parent.verticalCenter
                        sourceComponent: Chip {
                            id: versionsChip
                            objectName: "episode-versions"
                            small: true
                            clickable: true
                            icon: "layers"
                            text: words.t("episode-row-versions", { count: root.versions.length })
                            onClicked: root.openVersions(versionsChip)
                            Tooltip { text: words.t("episode-row-versions-tip", { count: root.versions.length }) }
                        }
                    }
                    Loader {
                        active: root.placeShown && root.placeText !== ""
                        visible: active
                        anchors.verticalCenter: parent.verticalCenter
                        sourceComponent: Row {
                            objectName: "episode-place"
                            spacing: theme.space(1)
                            Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "monitor"; size: theme.space(3.25); color: placeLabel.color }
                            // A long device name is elided, so the title keeps its room
                            Label { id: placeLabel; anchors.verticalCenter: parent.verticalCenter; text: root.placeText; role: "ledger"; color: root.onlyThere ? theme.textDim : theme.textFaint
                                    width: Math.min(implicitWidth, theme.space(36)); elide: Text.ElideRight }
                        }
                    }
                    Label {
                        objectName: "episode-downloading"
                        visible: root.downloading
                        anchors.verticalCenter: parent.verticalCenter
                        text: words.t("episode-row-downloading", { percent: Math.floor(root.downloadFraction * 100) })
                        role: "ledger"
                        color: root.downloadColor
                    }
                    Label {
                        objectName: "episode-absent"
                        visible: root.absent && (!root.watched || (root.getting && hover.containsMouse))
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.getting && hover.containsMouse ? words.t("episode-row-get") : root.cubeState.label
                        role: "ledger"
                        color: root.getting && hover.containsMouse ? theme.accentInk : root.cube === "m" ? theme.yellow : root.cube === "e" ? theme.red : theme.textDim
                    }
                    Label {
                        objectName: "episode-predicted"
                        visible: root.predicted
                        anchors.verticalCenter: parent.verticalCenter
                        msg: "episode-row-predicted"
                        role: "ledger"
                        color: theme.textDim
                    }
                    Label { visible: root.extra; anchors.verticalCenter: parent.verticalCenter; msg: "episode-row-extra"; role: "ledger"; color: theme.textDim }
                    Label {
                        visible: root.resumeFraction > 0 && root.resumeFraction < 0.97 && !root.downloading
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.episode.resume ? words.t("episode-row-resume", { time: Fmt.clock(root.episode.resume.position) }) : ""
                        role: "ledger"
                        color: theme.textDim
                    }
                }
            }
            Label {
                objectName: "episode-synopsis"
                visible: root.synopsis !== ""
                width: parent.width
                text: root.synopsis
                textFormat: Text.PlainText
                role: "ui"
                font.pointSize: theme.typeSmall
                color: theme.textDim
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }
            Label {
                visible: root.detailText !== ""
                width: parent.width
                text: root.detailText
                role: "ledger"
                color: theme.textDim
                elide: Text.ElideMiddle
            }
        }
        Label {
            id: date
            visible: root.dateText !== ""
            anchors.verticalCenter: parent.verticalCenter
            text: root.dateText
            role: "ledger"
            color: theme.textDim
        }
    }
    // The download along the foot of the row, in the downloading purple over a faint track
    Rectangle {
        visible: root.downloading
        x: line.x + mark.width + line.spacing
        width: parent.width - x - theme.space(3)
        height: theme.space(0.5)
        anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(1)
        radius: height / 2
        color: theme.softOf(root.downloadColor)
        Rectangle {
            objectName: "episode-download-bar"
            width: parent.width * root.downloadFraction
            height: parent.height
            radius: height / 2
            color: root.downloadColor
        }
    }
    // The resume point along the foot of the row
    Rectangle {
        visible: root.resumeFraction > 0 && !root.downloading
        x: line.x + mark.width + line.spacing
        width: (parent.width - x - theme.space(3)) * Math.min(1, root.resumeFraction)
        height: theme.space(0.5)
        anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(1)
        radius: height / 2
        color: theme.accent
        opacity: 0.7
    }
}
