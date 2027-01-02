// The first run: a fresh install opens here instead of on an empty library. Three steps, one
// idea each: the folder the anime lives in, the anime list, and where new episodes come from
// (#2348). It leads with files the person already has: their own files are the pick on the
// last step, and only choosing downloads shows where to add a source. The torrent client is
// never asked about; the default one runs by itself and Settings, Downloads holds the rest.
// Watch together, Host and pairing a phone are not here: each is asked for where it is used.
//
// Every step can be passed over, and so can the whole thing. It shows once: `done` lives in
// shell.conf. Whether a start opens it is the core's rule (first_run): an install that ran
// before, has a library or a tracker, or kept a version of read notes is not a fresh one, so
// an update never lands here. Settings, About runs it again.
//
// The folder step adds the source and shows the scan's real result as it comes in, posters
// included. The list step is the same TrackerRow the Accounts tab uses, so the sign-in is the
// frame's one flow and the connect sheet rises over this when the build has no credentials
// of its own.
//
// The step is a panel at the side, its title and buttons in the same place on all three, and
// beside it one picture runs through the whole setup: folders turning into shows, then the
// person's own posters, then one of those shows followed through the list and its next
// episode. The names in the folders are plain ones: nothing here looks like a download.
//
// A done step or a chosen card is marked in the soft accent with an accent edge: the solid
// accent is the button that moves on.
import QtQuick
import QtQuick.Dialogs
import QtCore
import com.marcusrosado.Anibeam

Item {
    id: root
    objectName: "onboarding"
    anchors.fill: parent
    visible: false

    Settings {
        id: kept
        location: Shell.settingsUrl
        category: "onboarding"
        property bool done: false
    }
    // The What's new record, read only: a version kept there means this install has run before
    Settings {
        id: notes
        location: Shell.settingsUrl
        category: "whatsNew"
        property string version: ""
    }

    readonly property var steps: [
        { key: "library", label: words.t("onboarding-step-library"), title: words.t("onboarding-title-library"), icon: "folder-open" },
        { key: "lists", label: words.t("onboarding-step-lists"), title: words.t("onboarding-title-lists"), icon: "user-check" },
        { key: "episodes", label: words.t("onboarding-step-episodes"), title: words.t("onboarding-title-episodes"), icon: "clapperboard" }
    ]
    property int step: 0
    readonly property string key: steps[step].key
    readonly property bool last: step === steps.length - 1
    // What a step asks for is given
    function given(key) { return key === "library" ? sources.length > 0 : key === "lists" ? tracked : false }

    property var sources: []
    // The folder made for someone with none, so its empty scan reads as a new folder
    property string starterPath: ""
    // Search endpoints installed from a repo; Downloads finds nothing without one
    property int endpointCount: 0
    // The series found so far, a title and a poster path (empty until one is fetched) each
    property var shelfCards: []
    property int seriesCount: 0
    property int posterCount: 0
    // The last step's pick: new episodes come from the person's own files, or Anibeam gets
    // them. Nothing is written for either: downloads work from the Downloads page whenever
    // someone wants them, so the pick only decides whether the step asks for a source.
    property bool wantsDownloads: false

    readonly property var anilist: Door.trackers.anilist || ({})
    readonly property var mal: Door.trackers.mal || ({})
    readonly property bool tracked: anilist.connected === true || mal.connected === true
    readonly property var scanJob: {
        var jobs = Door.runningJobs
        for (var i = 0; i < jobs.length; i++) if (/^(Scan|AutoMatch|FillImages|Crawl)$/.test(String(jobs[i].kind))) return jobs[i]
        return null
    }
    // Between the scan and the lookup there is a beat with no job at all; "Found" there would
    // read as finished and then flip back to working, so the first seconds after a folder is
    // added still read as reading it.
    Timer { id: settling; interval: 8000 }
    readonly property string scanLine: {
        var j = scanJob
        // With series in, each working line counts the posters found so far
        var tally = seriesCount > 0, args = { posters: posterCount, count: seriesCount }
        if (!j && settling.running) return words.t("onboarding-scan-reading")
        if (!j) return seriesCount > 0 ? words.t("onboarding-scan-found", { count: seriesCount })
                     : starterOnly ? words.t("onboarding-scan-starter-empty")
                     : words.t("onboarding-scan-no-video")
        if (j.kind === "Scan") return words.t("onboarding-scan-reading")
        if (j.kind === "AutoMatch") {
            args.what = j.label || words.t("onboarding-scan-your-shows")
            return words.t(tally ? "onboarding-scan-looking-up-tally" : "onboarding-scan-looking-up", args)
        }
        if (j.kind === "FillImages") return words.t(tally ? "onboarding-scan-posters-tally" : "onboarding-scan-posters", args)
        return words.t(tally ? "onboarding-scan-seasons-tally" : "onboarding-scan-seasons", args)
    }

    // The previews' mock art (posters, the player's frame): a theme hue over the band's dark
    // base, from the foot of a poster (0) to its brightest top (3)
    function mockArt(hue, step) { return theme.tone(theme.bandDark, hue, [0.05, 0.11, 0.2, 0.3][step]) }

    // As the app starts. A capture or a drive never opens it on its own; a drive calls open().
    function start() {
        var s = Shell.firstRun(kept.done, notes.version, hasLibrary(), tracked)
        if (s === "settle") kept.done = true
        else if (s === "open" && Shell.shoot === "" && Shell.driveOut === "") open()
    }
    readonly property bool starterOnly: starterPath !== "" && sources.length === 1 && sources[0].path === starterPath
    function hasLibrary() { var r = Door.call("ListSources", {}); return !r.error && r.reply.sources.length > 0 }
    function open(at) {
        step = Math.max(0, Math.min(at || 0, steps.length - 1))
        reload()
        wantsDownloads = endpointCount > 0
        visible = true
        frame.escapeStack.push("onboarding", root)
        body.forceActiveFocus()
    }
    // Escape asks for this through the escape stack. The steps are all skippable, but a stray
    // Escape must not throw away a first run, so it only steps back.
    function close() { if (step > 0) step-- }
    // Leaves for Home, or for a Settings section that finishes what this cannot
    function finish(tab) {
        kept.done = true
        frame.escapeStack.pop(root)
        visible = false
        if (tab) frame.go("settings", { tab: tab }); else frame.go("home")
        frame.focusPage(root)
    }
    // A button that goes away with the keyboard on it hands it to the step
    function keepKeys(button) { if (button.focus) { button.focus = false; if (visible) body.forceActiveFocus() } }
    function next() { if (last) finish(); else step++ }
    // Return does what the step's own white button does
    function advance() { if (key === "library" && !given(key)) folderDialog.open(); else next() }
    onStepChanged: stage.contentY = 0

    function reload() {
        var r = Door.call("ListSources", {})
        if (!r.error) sources = r.reply.sources
        var e = Door.call("ListRepoEndpoints", {})
        if (e && e.kind === "EndpointCatalog") endpointCount = e.reply.catalog.installed.length
        var l = Door.call("ListLibrary", { tab: "All", query: "", sort: "Alpha", direction: "Asc", reveal_hidden: false })
        if (l.error) return
        seriesCount = l.reply.series.length
        posterCount = l.reply.series.filter(function(c) { return !!c.poster }).length
        // Those with a poster first, so the shelf fills with pictures as they arrive
        var cards = l.reply.series.slice()
        cards.sort(function(a, b) { return (b.poster ? 1 : 0) - (a.poster ? 1 : 0) })
        shelfCards = cards.slice(0, 40).map(function(c) { return { title: c.title, poster: c.poster || "", total: c.total_episodes || 0 } })
    }
    Timer { id: debounce; interval: 400; onTriggered: root.reload() }
    Connections {
        target: Door
        enabled: root.visible
        function onSourceChanged(s) { debounce.restart() }
        function onScanFinished(s, a, c, r) {
            if (a === 0 && root.seriesCount === 0) settling.stop()
            debounce.restart()
        }
        function onSeriesChanged(c) { debounce.restart() }
    }
    function addFolder(path) {
        var r = Door.call("AddSource", { path })
        if (r.error) { frame.fail(r.error); return false }
        settling.restart()
        reload()
        return true
    }
    // The core takes a path that is no folder as one that is away, which a dropped file is not
    function addDropped(path) {
        var had = sources.map(function(s) { return s.id })
        if (!addFolder(path)) return
        var dead = sources.filter(function(s) { return had.indexOf(s.id) < 0 && !s.available })[0]
        if (!dead) return
        removeFolder(dead.id, dead.path)
        frame.toast(words.t("onboarding-scan-no-video"))
    }
    function disconnect(tracker) {
        var r = Door.call("DisconnectTracker", { tracker: tracker })
        if (r.error) frame.fail(r.error)
    }
    function removeFolder(id, path) {
        var r = Door.call("RemoveSource", { source: id })
        if (r.error) { frame.fail(r.error); return }
        if (path === starterPath) starterPath = ""
        settling.stop()
        reload()
    }
    // "I don't have a folder yet": Anime in the videos folder, made if need be, and added
    // Not readonly, so a drive can point it at its sandbox
    property string videosDir: Fmt.localPath(String(StandardPaths.writableLocation(StandardPaths.MoviesLocation)))
    function makeStarter() {
        var r = Shell.makeStarterFolder(videosDir)
        if (r.error) { frame.toast(r.error); return }
        if (addFolder(r.path)) starterPath = r.path
    }
    FolderDialog {
        id: folderDialog
        title: words.t("onboarding-choose-folder")
        currentFolder: StandardPaths.writableLocation(StandardPaths.MoviesLocation)
        onAccepted: root.addFolder(Fmt.localPath(String(selectedFolder)))
    }

    readonly property bool scanBusy: scanJob !== null || settling.running

    // The show the picture follows from the list step on: the first with a poster and a
    // season's worth of episodes, else the first with a poster
    function seasonLong(c) { return c.total >= 10 && c.total <= 26 }
    readonly property var star: {
        var arted = shelfCards.filter(function(c) { return c.poster !== "" })
        return arted.filter(seasonLong)[0] || arted[0] || shelfCards[0] || null
    }
    readonly property int starTotal: star && seasonLong(star) ? star.total : 12
    // A show's cubes: `seen` watched, then files up to `have`, then what is not here
    function cubesOf(total, seen, have) { return "w".repeat(seen) + "d".repeat(Math.max(0, have - seen)) + "g".repeat(Math.max(0, total - Math.max(seen, have))) }

    // The ground: the window's own colour, so nothing of the empty frame shows behind
    Rectangle { anchors.fill: parent; color: theme.bg }
    Blocker { anchors.fill: parent; scrim: false }

    // The panel holds the step, the picture beside it stays through all three. Under
    // `beside` the picture sits over the panel, and a window too short for both drops it.
    readonly property bool beside: width >= theme.space(230)
    // What the panel needs around and for a step that fits its room
    readonly property real panelNeeds: panel.padding * 2 + brand.height + body.anchors.topMargin + body.rest + body.anchors.bottomMargin + tools.height
    readonly property bool pictured: beside || height - panelNeeds >= theme.space(60)
    readonly property bool narrow: panel.width < theme.space(110)
    readonly property bool roomy: panel.width >= theme.space(170) && height >= theme.space(220)

    // A folder dropped anywhere on the first step is that folder chosen
    DropArea {
        id: drop
        anchors.fill: parent
        enabled: root.visible && root.key === "library"
        keys: ["text/uri-list"]
        onDropped: function(d) {
            for (var i = 0; i < d.urls.length; i++) root.addDropped(Fmt.localPath(String(d.urls[i])))
            d.accept()
        }
    }

    // ---- The panel: the name, the step, and the quiet controls at its foot
    Tile {
        id: panel
        objectName: "onboarding-step"
        x: theme.grout
        y: root.beside || !root.pictured ? theme.grout : scene.y + scene.height + theme.grout
        width: root.beside ? Math.round(Math.max(theme.space(112), Math.min(theme.space(190), root.width * 0.36))) : root.width - theme.grout * 2
        height: root.height - y - theme.grout
        padding: root.roomy ? theme.space(12) : root.narrow ? theme.space(5) : theme.space(8)

        Row {
            id: brand
            spacing: theme.space(2.5)
            Image {
                anchors.verticalCenter: parent.verticalCenter
                width: theme.space(8); height: width
                source: Qt.resolvedUrl("../../assets/" + (Theme.appIcon === "dark" ? "icon-dark.png" : Shell.defaultIcon))
                sourceSize: Qt.size(128, 128)
                asynchronous: true
                smooth: true
            }
            Label { anchors.verticalCenter: parent.verticalCenter; text: "Anibeam"; role: "display"; font.pointSize: theme.typeHeading } // i18n: none
        }

        FocusScope {
            id: body
            width: parent.width
            anchors.top: brand.bottom; anchors.topMargin: theme.space(root.roomy ? 8 : 5)
            anchors.bottom: tools.top; anchors.bottomMargin: theme.space(root.roomy ? 8 : 5)
            Keys.onReturnPressed: root.advance()
            Keys.onEnterPressed: root.advance()

            // The title and the buttons hold their places from step to step: a step is given
            // `paneMin` of room, and only one that needs more moves them
            readonly property real paneMin: theme.space(root.roomy ? 54 : 46)
            readonly property real gap: theme.space(root.roomy ? 8 : 6)
            // All three titles at one size, the largest that keeps each on a line, and past
            // the smallest as tall as the tallest of them, in whatever language
            readonly property real titleFull: root.roomy ? theme.typePage : theme.typeDisplay
            readonly property real titleSize: {
                var w = 1
                for (var i = 0; i < titles.count; i++) { var t = titles.itemAt(i); if (t) w = Math.max(w, t.implicitWidth) }
                return Math.max(theme.typeHero, titleFull * Math.min(1, width * 0.97 / w))
            }
            readonly property real titleRoom: {
                var h = 0
                for (var i = 0; i < wraps.count; i++) { var t = wraps.itemAt(i); if (t) h = Math.max(h, t.implicitHeight) }
                return h
            }
            Repeater {
                id: titles
                model: root.steps
                Label { required property var modelData; visible: false; text: modelData.title; role: "display"; font.pointSize: body.titleFull }
            }
            Repeater {
                id: wraps
                model: root.steps
                Label { required property var modelData; visible: false; width: body.width; text: modelData.title; role: "display"; font.pointSize: body.titleSize; wrapMode: Text.WordWrap; lineHeight: theme.lineTight }
            }
            readonly property real rest: strip.height + titleRoom + paneMin + gap * 3 + foot.height
            readonly property real wants: stage.contentHeight + gap + foot.height
            property real topY: Math.max(0, Math.min((height - rest) / 2, height - wants))
            Behavior on topY { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }

            // A step taller than a small window scrolls rather than running under the buttons
            Flickable {
                id: stage
                y: Math.round(body.topY)
                width: parent.width
                height: Math.max(0, foot.y - body.gap - y)
                clip: interactive
                contentWidth: width
                contentHeight: block.height
                interactive: contentHeight > height + 1
                boundsBehavior: Flickable.StopAtBounds
                // Downloads picked in a small window: the card is scrolled into view as it opens
                property bool follow: false
                Timer { id: followed; interval: theme.motionNormal + 150; onTriggered: stage.follow = false }
                function followCard() { follow = true; followed.restart() }
                onContentHeightChanged: if (follow || contentY > contentHeight - height) contentY = Math.max(0, contentHeight - height)
                WheelStep { flick: stage }

                Column {
                    id: block
                    width: stage.width
                    spacing: body.gap

                    // The three steps: a line each, lit up to this one
                    Row {
                        id: strip
                        objectName: "onboarding-steps"
                        width: parent.width
                        spacing: theme.space(2)
                        Repeater {
                            model: root.steps
                            Item {
                                id: mark
                                required property var modelData
                                required property int index
                                readonly property bool current: index === root.step
                                width: (strip.width - strip.spacing * (root.steps.length - 1)) / root.steps.length
                                height: theme.space(1) + theme.space(2.5) + markName.implicitHeight
                                Rectangle {
                                    width: parent.width; height: theme.space(1); radius: height / 2
                                    color: theme.glassOf(0.14)
                                    Rectangle {
                                        width: mark.index <= root.step ? parent.width : 0
                                        opacity: mark.current ? 1 : 0.45
                                        Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                                        height: parent.height; radius: parent.radius
                                        color: theme.accentInk
                                        Behavior on width { NumberAnimation { duration: theme.motionSlow; easing.type: theme.easeOut } }
                                    }
                                }
                                Label {
                                    id: markName
                                    anchors.bottom: parent.bottom
                                    x: done.visible ? done.width + theme.space(1.5) : 0
                                    width: parent.width - x
                                    text: mark.modelData.label
                                    role: "ui"
                                    color: mark.current || markMouse.containsMouse ? theme.text : theme.textDim
                                    Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                                    elide: Text.ElideRight
                                }
                                Icon {
                                    id: done
                                    visible: !mark.current && root.given(mark.modelData.key)
                                    anchors.verticalCenter: markName.verticalCenter
                                    glyph: "check"; size: theme.space(4); color: theme.accentInk
                                }
                                PressArea {
                                    id: markMouse
                                    objectName: "onboarding-go-" + mark.modelData.key
                                    ringRadius: theme.radiusSm
                                    Accessible.name: mark.modelData.label
                                    anchors.fill: parent
                                    cursorShape: mark.current ? Qt.ArrowCursor : Qt.PointingHandCursor
                                    onActivated: if (!mark.current) root.step = mark.index
                                }
                            }
                        }
                    }
                    // A short title sits at the foot of the room a long one needs, on what it
                    // asks for, so what is under it never moves
                    Item {
                        width: parent.width
                        height: body.titleRoom
                        Label {
                            id: title
                            objectName: "onboarding-title"
                            anchors.bottom: parent.bottom
                            width: parent.width
                            text: root.steps[root.step].title
                            role: "display"
                            font.pointSize: body.titleSize
                            wrapMode: Text.WordWrap
                            lineHeight: theme.lineTight
                        }
                    }
                    Loader {
                        width: parent.width
                        height: item ? item.implicitHeight : 0
                        sourceComponent: [libraryPane, listsPane, episodesPane][root.step]
                    }
                }
            }

            // One button on: it passes over a step that was given nothing, and turns solid once
            // the step has what it asks for
            Row {
                id: foot
                y: Math.round(Math.min(body.height - height, body.topY + Math.max(body.rest, body.wants) - height))
                spacing: root.narrow ? theme.space(2) : theme.space(3)
                Button {
                    objectName: "onboarding-continue"
                    readonly property bool ready: root.last || root.given(root.key)
                    primary: ready
                    large: true
                    icon: root.last ? "circle-play" : ready ? "arrow-right" : ""
                    msg: root.last ? "onboarding-open-app" : ready ? "onboarding-continue" : "onboarding-skip-step"
                    onClicked: root.next()
                }
                Button {
                    objectName: "onboarding-back"
                    visible: root.step > 0
                    large: true
                    bare: true
                    msg: "action-back"; icon: "arrow-left"
                    // Hidden, it would keep the keyboard, and Return with it
                    onVisibleChanged: if (!visible) root.keepKeys(this)
                    onClicked: root.close()
                }
            }
        }

        Item {
            id: tools
            width: parent.width
            height: language.height
            anchors.bottom: parent.bottom
            Dropdown {
                id: language
                objectName: "onboarding-language"
                width: Math.min(implicitWidth, parent.width - (skipAll.visible ? skipAll.width + theme.space(3) : 0))
                options: words.pickNames()
                index: Math.max(0, words.pickCodes.indexOf(words.picked))
                onPicked: function(i) { words.pick(words.pickCodes[i]) }
            }
            Button {
                id: skipAll
                objectName: "onboarding-skip-all"
                anchors.right: parent.right
                visible: !root.last
                msg: "onboarding-skip-setup"
                bare: true
                onClicked: root.finish()
            }
        }
    }

    // ---- The picture: a few folders and the show each one is; then the posters of what was found; then one of those shows, followed through
    // the list and the next episode
    Tile {
        id: scene
        objectName: "onboarding-picture"
        visible: root.pictured
        x: root.beside ? panel.x + panel.width + theme.grout : theme.grout
        y: theme.grout
        width: root.width - x - theme.grout
        height: root.beside ? root.height - theme.grout * 2 : Math.round(Math.min(root.height * 0.42, root.height - root.panelNeeds - theme.grout * 3))
        padding: 0
        clip: true
        readonly property bool found: root.shelfCards.length > 0
        readonly property bool front: root.key !== "library"

        Item {
            id: back
            anchors.fill: parent
            opacity: scene.front ? 0.3 : 1
            Behavior on opacity { NumberAnimation { duration: theme.motionSlow; easing.type: theme.easeOut } }

            // A few folders and the shows they are. `read` runs down them as the setup opens,
            // and again while a folder is being read: the parts Anibeam knows light up, and
            // the show comes out beside them
            Item {
                id: files
                anchors.fill: parent
                anchors.margins: theme.space(root.roomy ? 14 : 7)
                // A folder with nothing in it must not sit beside names being read
                opacity: scene.found ? 0 : root.sources.length > 0 && !root.scanBusy ? 0.25 : 1
                visible: opacity > 0.01
                Behavior on opacity { NumberAnimation { duration: theme.motionSlow; easing.type: theme.easeOut } }
                readonly property real rowH: theme.space(root.roomy ? 13 : 9)
                // Whole groups only, spread over the height
                readonly property int groups: Math.max(1, Math.min(names.length, Math.floor((height + theme.space(6)) / (rowH * 4 + theme.space(6)))))
                readonly property real pitch: groups > 1 ? Math.min((height - rowH * 4) / (groups - 1), rowH * 4 + theme.space(root.roomy ? 18 : 10)) : 0
                readonly property real firstY: Math.round((height - pitch * (groups - 1) - rowH * 4) / 2)
                property real sweep: 1
                readonly property real read: sweep * (groups * 4 + 4)
                function play() { if (root.visible && visible && !theme.reducedMotion) reading.restart() }
                NumberAnimation {
                    id: reading
                    target: files; property: "sweep"; from: 0; to: 1
                    duration: 1800; easing.type: Easing.InOutSine
                    onFinished: if (root.scanBusy && root.key === "library") files.play()
                }
                Connections {
                    target: root
                    function onVisibleChanged() { files.play() }
                    function onScanBusyChanged() { if (root.scanBusy && !reading.running) files.play() }
                }
                // The folder; a file's name up to the episode, and the first of three episodes;
                // then the show as Anibeam writes it and how many episodes it has
                readonly property var names: [
                    ["Mushishi", "Mushishi ", 1, ".mkv", "Mushishi", 26], // i18n: none
                    ["cowboy_bebop", "cowboy_bebop_", 15, ".mkv", "Cowboy Bebop", 26], // i18n: none
                    ["Vinland Saga", "Episode ", 7, ".mp4", "Vinland Saga", 24], // i18n: none
                    ["barakamon", "barakamon - ", 2, ".mkv", "Barakamon", 12] // i18n: none
                ]
                readonly property real half: Math.round(width * 0.44)
                Repeater {
                    model: files.visible ? files.groups : 0
                    Item {
                        id: group
                        required property int index
                        readonly property var of: files.names[index]
                        readonly property real lit: Math.max(0, Math.min(1, (files.read - index * 4 - 2) / 3))
                        y: Math.round(files.firstY + index * files.pitch)
                        width: files.width
                        height: files.rowH * 4
                        Repeater {
                            model: 4
                            Row {
                                id: file
                                required property int index
                                readonly property bool folder: index === 0
                                readonly property real lit: Math.max(0, Math.min(1, (files.read - group.index * 4 - index) / 3))
                                x: folder ? 0 : theme.space(root.roomy ? 9 : 6)
                                y: index * files.rowH
                                height: files.rowH
                                spacing: theme.space(root.roomy ? 3.5 : 2.5)
                                Icon {
                                    anchors.verticalCenter: parent.verticalCenter
                                    glyph: file.folder ? "folder-open" : "film"
                                    size: theme.space(root.roomy ? 5.5 : 4)
                                    color: file.folder ? theme.tone(theme.textFaint, theme.text, file.lit) : theme.textFaint
                                }
                                Row {
                                    anchors.verticalCenter: parent.verticalCenter
                                    Repeater {
                                        model: file.folder ? [[group.of[0], 1]] : [[group.of[1], 0], [String(group.of[2] + file.index - 1).padStart(2, "0"), 2], [group.of[3], 0]]
                                        Label {
                                            required property var modelData
                                            text: modelData[0]
                                            role: "figure"
                                            font.pointSize: root.roomy ? theme.typeLarge : theme.typeNormal
                                            color: modelData[1] === 0 ? theme.textDim
                                                 : theme.tone(theme.textDim, modelData[1] === 1 ? theme.text : theme.accentInk, file.lit)
                                        }
                                    }
                                }
                            }
                        }
                        Icon {
                            x: files.half - width - theme.space(root.roomy ? 9 : 3)
                            anchors.verticalCenter: parent.verticalCenter
                            visible: root.beside
                            glyph: "arrow-right"
                            size: theme.space(root.roomy ? 7 : 5)
                            color: theme.textDim
                            opacity: group.lit
                        }
                        Corner {
                            x: files.half
                            width: parent.width - x
                            height: parent.height
                            radius: theme.radiusTile
                            color: theme.raised
                            borderColor: theme.line; borderWidth: 1
                            opacity: group.lit
                            transform: Translate { x: (1 - group.lit) * -theme.space(6) }
                            Column {
                                anchors.left: parent.left; anchors.right: parent.right
                                anchors.margins: theme.space(root.roomy ? 9 : 5)
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: theme.space(root.roomy ? 6 : 3.5)
                                Label { width: parent.width; text: group.of[4]; role: "display"; font.pointSize: root.roomy ? theme.typePage : theme.typeHeading; elide: Text.ElideRight }
                                EpisodeCubes {
                                    width: parent.width; height: cubeSize
                                    // One size for all: the longest show fills the row
                                    cubeSize: Math.floor(Math.min(theme.space(7), parent.width / 26 / 1.24))
                                    maxRows: 1; tipLimit: 0
                                    codes: root.cubesOf(group.of[5], group.of[2] - 1, group.of[2] + 2)
                                }
                            }
                        }
                    }
                }
            }

            // The shows found, as large as lets every one of them in; past the smallest
            // size the rest run off the foot
            Item {
                id: wall
                anchors.fill: parent
                anchors.margins: gap
                clip: true
                opacity: scene.found ? 1 : 0
                visible: opacity > 0.01
                Behavior on opacity { NumberAnimation { duration: theme.motionSlow; easing.type: theme.easeOut } }
                readonly property real gap: theme.space(3)
                readonly property int count: root.shelfCards.length
                readonly property var fit: {
                    var best = { cols: 1, w: 0 }
                    for (var c = 1; c <= Math.max(1, count); c++) {
                        var r = Math.ceil(count / c)
                        var w = Math.min((width - gap * (c - 1)) / c, (height - gap * (r - 1)) / r / 1.45)
                        if (w > best.w) best = { cols: c, w: w }
                    }
                    var least = theme.space(32)
                    if (best.w < least) { var n = theme.gridCols(width, least, gap); return { cols: n, w: Math.floor(theme.cellWidth(width, n, gap)) } }
                    return { cols: best.cols, w: Math.floor(Math.min(best.w, theme.space(110))) }
                }
                readonly property real cellH: Math.round(fit.w * 1.45)
                readonly property int lines: Math.ceil(count / fit.cols)
                readonly property real topY: Math.max(0, Math.round((height - lines * cellH - (lines - 1) * gap) / 2))
                Repeater {
                    model: root.shelfCards
                    PosterImage {
                        id: poster
                        required property var modelData
                        required property int index
                        readonly property int line: Math.floor(index / wall.fit.cols)
                        // A last line that is not full is centred like the rest
                        readonly property int inLine: line === wall.lines - 1 ? wall.count - line * wall.fit.cols : wall.fit.cols
                        x: Math.round((wall.width - inLine * wall.fit.w - (inLine - 1) * wall.gap) / 2) + (index % wall.fit.cols) * (wall.fit.w + wall.gap)
                        y: wall.topY + line * (wall.cellH + wall.gap)
                        width: wall.fit.w
                        height: wall.cellH
                        radius: theme.radiusMd
                        borderColor: theme.line; borderWidth: 1
                        sourceSize: Qt.size(Math.ceil(width * dpr), Math.ceil(height * dpr))
                        source: modelData.poster !== "" ? Fmt.fileUrl(modelData.poster) : ""
                        Label {
                            visible: !poster.ready
                            anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                            anchors.margins: theme.space(3)
                            text: poster.modelData.title
                            role: "title"
                            color: theme.textDim
                            wrapMode: Text.Wrap
                            maximumLineCount: 3
                            elide: Text.ElideRight
                        }
                    }
                }
            }
        }

        // One show: what finishing an episode does to the list, then how the next one arrives.
        // It plays once as its step opens and rests on the result.
        Corner {
            id: card
            objectName: "onboarding-show"
            visible: opacity > 0.01
            opacity: scene.front ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: theme.motionSlow; easing.type: theme.easeOut } }
            anchors.centerIn: parent
            readonly property bool big: scene.width >= theme.space(300) && scene.height >= theme.space(160)
            readonly property real pad: theme.space(big ? 9 : 4)
            width: Math.min(scene.width - theme.space(8), cardArt.width + pad * 3 + theme.space(big ? 140 : 84))
            readonly property real wordsW: width - cardArt.width - pad * 3
            height: cardArt.height + pad * 2
            radius: theme.radiusTile
            color: theme.glassFloat
            borderColor: theme.lineStrong; borderWidth: 1
            readonly property bool listing: root.key === "lists"
            readonly property real lineSize: big ? theme.typeLarge : theme.typeNormal
            // 0 as the step opens, 1 once what it shows has happened
            property real beat: 1
            function play() { if (theme.reducedMotion) beat = 1; else playing.restart() }
            NumberAnimation { id: playing; target: card; property: "beat"; from: 0; to: 1; duration: 1500; easing.type: Easing.InOutQuad }
            Connections {
                target: root
                function onStepChanged() { card.play() }
                function onWantsDownloadsChanged() { card.play() }
            }
            PosterImage {
                id: cardArt
                x: card.pad; y: card.pad
                width: theme.space(card.big ? 84 : scene.height < theme.space(70) ? 24 : 36)
                height: Math.round(width * 1.45)
                radius: theme.radiusMd
                color: root.mockArt(theme.blue, 2)
                borderColor: theme.line; borderWidth: 1
                sourceSize: Qt.size(Math.ceil(width * dpr), Math.ceil(height * dpr))
                source: root.star && root.star.poster !== "" ? Fmt.fileUrl(root.star.poster) : ""
                glyph: "film"; glyphSize: theme.space(8); glyphColor: theme.onPosterDim
            }
            Column {
                anchors.left: cardArt.right; anchors.leftMargin: card.pad
                anchors.right: parent.right; anchors.rightMargin: card.pad
                anchors.verticalCenter: parent.verticalCenter
                spacing: theme.space(card.big ? 8 : 3)
                Label {
                    width: parent.width
                    text: root.star ? root.star.title : words.t("onboarding-preview-show")
                    role: "display"
                    font.pointSize: card.big ? theme.typePage : theme.typeLarge
                    wrapMode: Text.WordWrap
                    maximumLineCount: card.big ? 2 : 1
                    elide: Text.ElideRight
                }
                EpisodeCubes {
                    width: card.wordsW
                    height: cubeSize
                    cubeSize: Math.floor(Math.min(theme.space(8), card.wordsW / root.starTotal / 1.24))
                    maxRows: 1
                    tipLimit: 0
                    numbered: cubeSize >= theme.space(6)
                    codes: {
                        if (card.listing) return root.cubesOf(root.starTotal, card.beat > 0.4 ? 3 : 2, 7)
                        var next = card.beat >= 1 ? "d" : root.wantsDownloads ? "t" : "g" // i18n: none
                        return root.cubesOf(7, 3, 7) + next + "g".repeat(root.starTotal - 8)
                    }
                    fills: [0, 0, 0, 0, 0, 0, 0, card.beat]
                }
                // The list step: the episode played here, then the count the list now holds
                Repeater {
                    model: card.listing ? ["onboarding-preview-finished", "onboarding-preview-on-list"] : []
                    Row {
                        id: fact
                        required property string modelData
                        required property int index
                        spacing: theme.space(3)
                        opacity: Math.max(0, Math.min(1, (card.beat - 0.3 - index * 0.4) * 4))
                        Icon { id: tick; anchors.verticalCenter: parent.verticalCenter; glyph: "circle-check"; size: theme.space(card.big ? 6 : 4.5); color: theme.green }
                        Label {
                            width: Math.min(implicitWidth, card.wordsW - tick.width - parent.spacing - (marks.visible ? marks.width + parent.spacing : 0))
                            anchors.verticalCenter: parent.verticalCenter
                            msg: fact.modelData
                            role: "title"; font.pointSize: card.lineSize
                            wrapMode: Text.WordWrap
                        }
                        // The service's mark: once one is linked, that one alone
                        Row {
                            id: marks
                            visible: fact.index === 1
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(1.5)
                            Repeater {
                                model: [{ name: "anilist", on: root.anilist.connected === true }, { name: "mal", on: root.mal.connected === true }] // i18n: none
                                Corner {
                                    required property var modelData
                                    visible: modelData.on || !root.tracked
                                    width: theme.space(card.big ? 8 : 6); height: width; radius: theme.radiusSm
                                    color: modelData.name === "mal" ? theme.brand.mal : theme.brand.anilistGround
                                    Image {
                                        visible: modelData.name === "anilist"
                                        anchors.centerIn: parent
                                        source: Qt.resolvedUrl("../../assets/icons/anilist-brand.svg")
                                        width: Math.round(parent.width * 0.62); height: width
                                        sourceSize: Qt.size(64, 64)
                                        fillMode: Image.PreserveAspectFit
                                    }
                                    Icon { visible: modelData.name === "mal"; anchors.centerIn: parent; glyph: "myanimelist"; size: Math.round(parent.width * 0.68); color: theme.brand.malInk }
                                }
                            }
                        }
                    }
                }
                // The episodes step: the next file, in the person's own folder or coming down
                Row {
                    visible: !card.listing
                    spacing: theme.space(3)
                    Icon { id: how; anchors.verticalCenter: parent.verticalCenter; glyph: root.wantsDownloads ? "download" : "folder-open"; size: theme.space(card.big ? 6 : 4.5); color: theme.accentInk }
                    Item {
                        width: card.wordsW - how.width - parent.spacing
                        height: Math.max(theme.space(6), place.implicitHeight)
                        Label {
                            id: place
                            visible: !root.wantsDownloads
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width
                            text: root.sources.length > 0 ? String(root.sources[0].path).split(/[\\/]/).filter(Boolean).pop() : words.t("onboarding-step-library")
                            role: "figure"
                            font.pointSize: card.lineSize
                            elide: Text.ElideMiddle
                        }
                        Rectangle {
                            visible: root.wantsDownloads
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width; height: theme.space(2); radius: height / 2
                            color: theme.glassOf(0.14)
                            Rectangle { width: parent.width * card.beat; height: parent.height; radius: parent.radius; color: theme.accentInk }
                        }
                    }
                }
                Row {
                    visible: !card.listing
                    x: root.wantsDownloads ? 0 : how.width + theme.space(3)
                    spacing: theme.space(3)
                    opacity: root.wantsDownloads ? 1 : Math.max(0, Math.min(1, (card.beat - 0.4) * 3))
                    Icon { id: reel; anchors.verticalCenter: parent.verticalCenter; glyph: "film"; size: theme.space(card.big ? 6 : 4.5); color: theme.textDim }
                    Label {
                        width: Math.max(0, card.wordsW - reel.width - parent.spacing - parent.x)
                        anchors.verticalCenter: parent.verticalCenter
                        text: (root.star ? root.star.title : words.t("onboarding-preview-show")) + " 08.mkv" // i18n: none
                        role: "figure"
                        font.pointSize: card.lineSize
                        elide: Text.ElideMiddle
                    }
                }
            }
        }
    }

    // ---- The library: with no folder yet, the place for one; with one, its row and what
    // the scan found
    Component {
        id: libraryPane
        Column {
            id: libraryRoot
            readonly property bool isEmptyDone: root.shelfCards.length === 0 && !root.scanBusy
            readonly property color stateTint: isEmptyDone ? theme.yellow : theme.accentInk
            spacing: theme.space(3)

            Corner {
                visible: root.sources.length === 0
                width: parent.width
                height: body.paneMin
                radius: theme.radiusTile
                dashed: drop.containsDrag ? 0 : 1
                color: drop.containsDrag ? theme.accentSoft : dropMouse.containsMouse ? theme.raised : theme.tileSunken
                borderColor: drop.containsDrag ? theme.accentInk : theme.lineStrong; borderWidth: 1
                MouseArea { id: dropMouse; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: folderDialog.open() }
                Button {
                    objectName: "onboarding-add-folder"
                    anchors.centerIn: parent
                    msg: "onboarding-choose-folder-button"
                    icon: "folder-open"
                    primary: true
                    large: true
                    hover: dropMouse.containsMouse
                    onVisibleChanged: if (!visible) root.keepKeys(this)
                    onClicked: folderDialog.open()
                }
            }

            Repeater {
                model: root.sources
                Corner {
                    id: fRow
                    required property var modelData
                    width: parent.width
                    height: theme.space(14)
                    radius: theme.radiusMd
                    color: theme.raised
                    borderColor: theme.line; borderWidth: 1
                    Icon { id: fIcon; x: theme.space(4); glyph: "folder"; color: libraryRoot.stateTint; anchors.verticalCenter: parent.verticalCenter }
                    // Two long paths can elide alike, so the whole one shows on hover
                    Label {
                        id: fPath
                        anchors.left: fIcon.right; anchors.leftMargin: theme.space(3)
                        anchors.right: rmBtn.left; anchors.rightMargin: theme.space(2)
                        anchors.verticalCenter: parent.verticalCenter
                        text: fRow.modelData.path
                        elide: Text.ElideMiddle
                        Tooltip { text: fPath.truncated ? fRow.modelData.path : "" }
                    }
                    // The glyph alone until the pointer comes, then red; the whole row's
                    // height clicks at its end
                    Button {
                        id: rmBtn
                        objectName: "onboarding-remove-folder-" + fRow.modelData.id
                        anchors.right: parent.right; anchors.rightMargin: theme.space(2)
                        anchors.verticalCenter: parent.verticalCenter
                        bare: true; round: true
                        icon: "trash-2"; glyphSize: theme.space(4)
                        glyphColor: rmBtn.hovered ? theme.red : theme.textDim
                        hitHeight: fRow.height
                        accessibleName: words.t("action-remove")
                        onClicked: root.removeFolder(fRow.modelData.id, fRow.modelData.path)
                        Tooltip { msg: "action-remove" }
                    }
                }
            }
            Button {
                visible: root.sources.length > 0
                flat: true
                icon: "folder-plus"
                msg: "onboarding-add-another"
                onClicked: folderDialog.open()
            }
            // Scan status; its working lines say the scan carries on in the background
            Row {
                visible: root.sources.length > 0
                width: parent.width
                topPadding: theme.space(2)
                spacing: theme.space(2.5)
                Icon {
                    id: spin
                    readonly property bool busy: root.scanBusy
                    glyph: busy ? "loader-circle" : libraryRoot.isEmptyDone ? "folder-open" : "circle-check"
                    size: theme.space(4.5)
                    color: busy ? theme.textDim : libraryRoot.stateTint
                    onBusyChanged: if (!busy) rotation = 0
                    RotationAnimator on rotation { running: spin.busy; from: 0; to: 360; duration: theme.spinPeriod; loops: Animation.Infinite }
                }
                Label {
                    objectName: "onboarding-scan-line"
                    width: Math.max(0, parent.width - spin.width - parent.spacing)
                    text: root.scanLine
                    color: libraryRoot.isEmptyDone ? theme.yellow : theme.textDim
                    wrapMode: Text.WordWrap
                }
            }
        }
    }

    // ---- The list: the same rows the Accounts tab links with
    Component {
        id: listsPane
        Column {
            Corner {
                width: parent.width
                height: Math.max(body.paneMin, rows.implicitHeight + theme.space(3) * 2)
                radius: theme.radiusTile
                color: theme.raised
                borderColor: theme.line; borderWidth: 1
                Column {
                    id: rows
                    anchors.left: parent.left; anchors.right: parent.right; anchors.margins: theme.space(5)
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(3)
                    TrackerRow { tracker: "Anilist"; account: root.anilist; onDisconnect: root.disconnect("Anilist") }
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    TrackerRow { tracker: "Mal"; account: root.mal; onDisconnect: root.disconnect("Mal") }
                }
            }
        }
    }

    // ---- New episodes: the person's own files, picked from the start, or downloads, which
    // open the card where a source is added
    Component {
        id: episodesPane
        Column {
            id: epsCol
            spacing: theme.space(3)
            // 0 = RSS search feed, 1 = Signed source list
            property int sourceTab: 0

            Repeater {
                model: [
                    { download: false, icon: "folder-open", title: words.t("onboarding-fetch-none"), tag: words.t("onboarding-fetch-recommended") },
                    { download: true, icon: "download", title: words.t("onboarding-episodes-download"), tag: "" }
                ]
                Corner {
                    id: choice
                    required property var modelData
                    readonly property bool on: root.wantsDownloads === modelData.download
                    objectName: modelData.download ? "onboarding-pick-download" : "onboarding-pick-own"
                    width: parent.width
                    height: Math.max(Math.round((body.paneMin - epsCol.spacing) / 2), choiceName.implicitHeight + theme.space(4) * 2)
                    radius: theme.radiusTile
                    // The pick is a selection: the soft accent fill and its edge
                    color: on ? theme.accentSoft : choiceMouse.containsMouse ? theme.raised : theme.tileSunken
                    Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                    borderColor: on ? theme.accentEdge : theme.lineStrong
                    Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                    borderWidth: 1
                    Rectangle {
                        id: dot
                        x: theme.space(5)
                        anchors.verticalCenter: parent.verticalCenter
                        width: theme.space(5); height: width; radius: width / 2
                        color: "transparent"
                        border.width: 2; border.color: choice.on ? theme.accentInk : theme.textFaint
                        Rectangle {
                            anchors.centerIn: parent
                            width: theme.space(2.5); height: width; radius: width / 2
                            color: theme.accentInk
                            scale: choice.on ? 1 : 0
                            Behavior on scale { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                        }
                    }
                    Label {
                        id: choiceName
                        anchors.left: dot.right; anchors.leftMargin: theme.space(4)
                        anchors.right: tag.visible ? tag.left : parent.right; anchors.rightMargin: theme.space(tag.visible ? 3 : 5)
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.title; role: "title"
                        font.pointSize: root.roomy ? theme.typeLarge : theme.typeNormal * 1.15
                        wrapMode: Text.WordWrap
                    }
                    Rectangle {
                        id: tag
                        visible: modelData.tag !== ""
                        anchors.right: parent.right; anchors.rightMargin: theme.space(5)
                        anchors.verticalCenter: parent.verticalCenter
                        height: theme.space(7)
                        width: tagLbl.implicitWidth + theme.space(5)
                        radius: height / 2
                        color: theme.accentSoft
                        Label { id: tagLbl; anchors.centerIn: parent; text: modelData.tag; role: "ui"; color: theme.accentInk }
                    }
                    PressArea {
                        id: choiceMouse
                        anchors.fill: parent
                        ringRadius: theme.radiusTile
                        onActivated: { if (modelData.download && !choice.on) stage.followCard(); root.wantsDownloads = modelData.download }
                        Accessible.role: Accessible.RadioButton; Accessible.name: modelData.title; Accessible.checked: choice.on
                    }
                }
            }

            // Where a source is added, shown once downloads are picked
            Item {
                id: whereWrap
                width: parent.width
                height: root.wantsDownloads ? where.height : 0
                opacity: root.wantsDownloads ? 1 : 0
                visible: height > 0.5 || opacity > 0.01
                clip: true
                Behavior on height { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }

                Tile {
                    id: where
                    objectName: "onboarding-sources"
                    width: parent.width
                    padding: root.narrow ? theme.space(4) : theme.space(5.5)
                    height: whereCol.implicitHeight + padding * 2
                    Column {
                        id: whereCol
                        width: parent.width
                        spacing: theme.space(3)

                        // Header + optional pill + RSS / Source list toggle
                        Item {
                            id: whereHead
                            width: parent.width
                            readonly property bool stackHead: width < theme.space(135)
                            height: stackHead ? whereTitles.implicitHeight + theme.space(2.5) + srcTabs.height : Math.max(whereTitles.implicitHeight, srcTabs.height)
                            Column {
                                id: whereTitles
                                x: 0; y: whereHead.stackHead ? 0 : Math.round((whereHead.height - implicitHeight) / 2)
                                width: whereHead.stackHead ? whereHead.width : Math.max(0, whereHead.width - srcTabs.width - theme.space(3))
                                spacing: theme.space(0.5)
                                Label { width: parent.width; msg: "onboarding-search-title"; role: "title"; font.pointSize: theme.typeLarge; elide: Text.ElideRight }
                                Label { visible: root.endpointCount > 0; width: parent.width; text: words.t("onboarding-search-ready", { count: root.endpointCount }); font.pointSize: theme.typeSmall; color: theme.accentInk; wrapMode: Text.WordWrap }
                            }
                            // RSS or a source list: the one segmented switch, arrow keys and all
                            Seg {
                                id: srcTabs
                                x: whereHead.stackHead ? 0 : whereHead.width - width
                                y: whereHead.stackHead ? whereTitles.implicitHeight + theme.space(2.5) : Math.round((whereHead.height - height) / 2)
                                small: true
                                accessibleName: words.t("onboarding-search-title")
                                options: [words.t("onboarding-search-tab-rss"), words.t("onboarding-search-tab-list")]
                                index: epsCol.sourceTab
                                onPicked: function(i) { epsCol.sourceTab = i }
                            }
                        }

                        // Tab 0: Direct RSS search feed, the address alone (the same add as Settings, Downloads)
                        EndpointReposPanel.CustomAdd {
                            visible: epsCol.sourceTab === 0
                            width: parent.width
                            fromHost: true
                            onAdded: root.reload()
                        }

                        // Tab 1: Signed source list
                        SourceAttach {
                            id: attach
                            objectName: "onboarding-attach"
                            visible: epsCol.sourceTab === 1
                            width: parent.width
                            onAttached: root.reload()
                            onSettingsAsked: root.finish("downloads")
                        }

                        // The no-sources disclaimer is the Terms link's own label, not a sentence beside it
                        Label {
                            width: Math.min(implicitWidth, parent.width)
                            msg: "onboarding-search-terms-note"
                            font.pointSize: theme.typeSmall
                            font.underline: termsMouse.containsMouse
                            color: termsMouse.containsMouse ? theme.text : theme.textDim
                            wrapMode: Text.WordWrap
                            Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                            // A link, so it keeps the look of words; PressArea grows its reach past the
                            // small type to the 32 px floor and makes it a Tab stop with the ring
                            PressArea {
                                id: termsMouse
                                anchors.fill: parent
                                ringRadius: theme.radiusSm
                                Accessible.role: Accessible.Link
                                Accessible.name: words.t("onboarding-search-terms-note")
                                onActivated: frame.openLink("https://anibeam.app/terms/") // i18n: none
                            }
                        }
                    }
                }
            }
        }
    }
}
