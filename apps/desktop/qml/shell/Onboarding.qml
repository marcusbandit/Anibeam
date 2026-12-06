// The first run: a fresh install opens here instead of on an empty library. Six steps, one
// idea each: what Anibeam is, the folder the anime lives in, the tracker, where Downloads
// searches (a source list, added right on that step, #1003) and how it gets its torrent
// client, watch together and the name a room shows (#846), and a closing screen that says what got set up and offers each skipped step again. It takes the whole window, the rail included, as two panes of the mosaic: the
// steps at the left, the step itself at the right.
//
// Every step can be skipped, and so can the whole thing. It shows once: `done` lives in
// shell.conf. Whether a start opens it is the core's rule (first_run): an install that ran
// before, has a library or a tracker, or kept a version of read notes is not a fresh one, so
// an update never lands here. Settings, About runs it again.
//
// The folder step adds the source and shows the scan's real result as it comes in, posters
// included. Someone with no folder yet gets one made: Anime in the platform's videos folder.
// The tracker step is the same TrackerRow the Accounts tab uses, so the sign-in is the
// frame's one flow and the connect sheet rises over this when the build has no credentials
// of its own. Each step that asks for something first shows what it gives.
//
// White is the theme's accent and the primary button's fill, so a done step or a chosen card
// is marked in the soft accent with an accent edge, never a solid white disc: the one solid
// white thing on a screen is the button that moves on.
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
        { key: "welcome", label: words.t("onboarding-step-welcome"), icon: "sparkles" },
        { key: "library", label: words.t("onboarding-step-library"), icon: "folder-open" },
        { key: "lists", label: words.t("onboarding-step-lists"), icon: "user-check" },
        { key: "downloads", label: words.t("onboarding-step-downloads"), icon: "download" },
        { key: "together", label: words.t("onboarding-step-together"), icon: "users" },
        { key: "ready", label: words.t("onboarding-step-ready"), icon: "circle-check" }
    ]
    property int step: 0
    // Steps left with Skip, by key
    property var skipped: ({})

    property var sources: []
    // The folder made for someone with none, so its empty scan reads as a new folder
    property string starterPath: ""
    // Search endpoints installed from a repo; Downloads finds nothing without one
    property int endpointCount: 0
    // The series found so far, a title and a poster path (empty until one is fetched) each
    property var shelfCards: []
    property int seriesCount: 0
    readonly property int posterCount: shelfCards.filter(function(c) { return c.poster !== "" }).length
    // "Auto" lets Anibeam pick (a qBittorrent that answers, else its own); "Existing" is the
    // user's own, finished in Settings, Downloads once this closes
    property string torrentMode: "Auto"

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

    // As the app starts. A capture or a drive never opens it on its own; a drive calls open().
    function start() {
        var s = Shell.firstRun(kept.done, notes.version, hasLibrary(), tracked)
        if (s === "settle") kept.done = true
        else if (s === "open" && Shell.shoot === "" && Shell.driveOut === "") open()
    }
    readonly property bool starterOnly: starterPath !== "" && sources.length === 1 && sources[0].path === starterPath
    function hasLibrary() { var r = Door.call("ListSources", {}); return !r.error && r.reply.sources.length > 0 }
    function open(at) {
        step = at || 0
        skipped = ({})
        reload()
        var d = Door.call("GetDownloads", {})
        if (!d.error) torrentMode = d.reply.status.settings.torrent_mode === "Existing" ? "Existing" : "Auto"
        visible = true
        frame.escapeStack.push("onboarding", root)
        body.forceActiveFocus()
    }
    // Escape asks for this through the escape stack. The steps are all skippable, but a stray
    // Escape must not throw away a first run, so it only steps back.
    function close() { if (step > 0) step-- }
    function finish() {
        kept.done = true
        frame.escapeStack.pop(root)
        visible = false
        if (torrentMode === "Existing") {
            frame.go("settings", { tab: "downloads" })
            frame.focusPage(root)
        } else {
            frame.go("home")
            frame.focusPage(root)
            if (frame.startTour) Qt.callLater(function() { frame.startTour(false) })
        }
    }
    function next() {
        // The name typed on the watch together step is kept as Continue leaves it
        if (step === 4 && typedName.trim() !== "" && typedName.trim() !== roomName && !frame.room.setName(typedName)) { frame.toast(frame.room.error); return }
        if (step < steps.length - 1) step++; else finish()
    }
    // Watch together: the name a room shows, as it stands and as typed on the step
    readonly property string roomName: String(Door.preferences.room_name || "").trim()
    property string typedName: ""
    onStepChanged: { stage.contentY = 0; if (step === 4) typedName = roomName !== "" ? roomName : frame.room.suggestedName }
    function skip() {
        // A skipped name stays unset: the room panel asks for it the first time
        if (steps[step].key === "together") typedName = ""
        var s = Object.assign({}, skipped)
        s[steps[step].key] = true
        skipped = s
        next()
    }

    function reload() {
        var r = Door.call("ListSources", {})
        if (!r.error) sources = r.reply.sources
        var e = Door.call("ListRepoEndpoints", {})
        if (e && e.kind === "EndpointCatalog") endpointCount = e.reply.catalog.installed.length
        var l = Door.call("ListLibrary", { tab: "All", query: "", sort: "Alpha", direction: "Asc", reveal_hidden: false })
        if (l.error) return
        seriesCount = l.reply.series.length
        // Those with a poster first, so the shelf fills with pictures as they arrive
        var cards = l.reply.series.slice()
        cards.sort(function(a, b) { return (b.poster ? 1 : 0) - (a.poster ? 1 : 0) })
        shelfCards = cards.slice(0, 40).map(function(c) { return { title: c.title, poster: c.poster || "" } })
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
    function saveTorrentMode() {
        if (torrentMode === "None") return
        var d = Door.call("GetDownloads", {})
        if (d.error) return
        // Written on every pick: the status read here is the last one the core sent, which
        // still holds the previous pick for a moment after a write, so comparing with it
        // would skip the write that takes that pick back. Managed stays Managed under Auto.
        var s = JSON.parse(JSON.stringify(d.reply.status.settings))
        s.torrent_mode = torrentMode === "Existing" ? "Existing" : s.torrent_mode === "Managed" ? "Managed" : "Auto"
        var r = Door.setDownloadSettings(s, {})
        if (r.error) frame.fail(r.error)
    }
    FolderDialog {
        id: folderDialog
        title: words.t("onboarding-choose-folder")
        currentFolder: StandardPaths.writableLocation(StandardPaths.MoviesLocation)
        onAccepted: root.addFolder(Fmt.localPath(String(selectedFolder)))
    }

    // A step's mark, the same everywhere: a disc that smoothly morphs its icon into a
    // checkmark (and back) while fading its fill and edge into the done tint.
    component Badge: Rectangle {
        id: bdg
        property string glyph: ""
        property bool on: false
        property bool checked: false
        property color accentColor: theme.accent
        property color doneColor: theme.green
        property real box: theme.space(12)
        // 0 = step icon, 1 = checkmark; drives icon morph, tint, and background fade together
        property real morph: checked ? 1 : 0
        Behavior on morph { NumberAnimation { duration: theme.reducedMotion ? 0 : 220; easing.type: Easing.OutCubic } }
        // 0 = idle/done, 1 = active current step; adds subtle weight to the glyph
        property real active: on && !checked ? 1 : 0
        Behavior on active { NumberAnimation { duration: theme.reducedMotion ? 0 : 180; easing.type: Easing.OutCubic } }
        width: box; height: box; radius: box / 2
        readonly property color idleFill: Qt.rgba(doneColor.r, doneColor.g, doneColor.b, 0)
        readonly property color onFill: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, theme.dark ? 0.18 : 0.14)
        readonly property color baseFill: active > 0.001 ? theme.tone(idleFill, onFill, active) : idleFill
        readonly property color doneFill: Qt.rgba(doneColor.r, doneColor.g, doneColor.b, theme.dark ? 0.18 : 0.14)
        readonly property color onEdge: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, 0.55)
        readonly property color baseEdge: active > 0.001 ? theme.tone(theme.lineStrong, onEdge, active) : theme.lineStrong
        readonly property color doneEdge: Qt.rgba(doneColor.r, doneColor.g, doneColor.b, 0.55)
        color: morph > 0.001 ? theme.tone(baseFill, doneFill, morph) : baseFill
        border.width: 1
        border.color: morph > 0.001 ? theme.tone(baseEdge, doneEdge, morph) : baseEdge
        Item {
            id: glyphLayer
            anchors.centerIn: parent
            width: bdg.box / 2; height: bdg.box / 2
            opacity: 1 - bdg.morph
            visible: opacity > 0.01
            scale: theme.reducedMotion ? 1 : (1 - bdg.morph * 0.45)
            rotation: theme.reducedMotion ? 0 : (bdg.morph * 32)
            // Very light symmetric pass adds a touch of stroke weight to the active icon
            Repeater {
                model: bdg.active > 0.01 ? [[-0.2, 0], [0.2, 0], [0, -0.2], [0, 0.2]] : []
                Icon {
                    required property var modelData
                    x: modelData[0]; y: modelData[1]
                    glyph: bdg.glyph
                    size: glyphLayer.width
                    color: bdg.accentColor
                    opacity: bdg.active * 0.16
                }
            }
            Icon {
                anchors.centerIn: parent
                glyph: bdg.glyph
                size: glyphLayer.width
                color: bdg.active > 0.001 ? theme.tone(theme.textDim, bdg.accentColor, bdg.active) : theme.textDim
            }
        }
        Icon {
            anchors.centerIn: parent
            glyph: "check"
            size: bdg.box / 2
            color: bdg.doneColor
            opacity: bdg.morph
            visible: opacity > 0.01
            scale: theme.reducedMotion ? 1 : (0.55 + bdg.morph * 0.45)
            rotation: theme.reducedMotion ? 0 : ((1 - bdg.morph) * -32)
        }
    }

    // The ground: the window's own colour, so nothing of the empty frame shows behind
    Rectangle { anchors.fill: parent; color: theme.bg }
    Blocker { anchors.fill: parent; scrim: false }

    // Responsive layout tiers: below 880px the step list moves to a compact top bar so the
    // step pane gets the full window width; `narrow` and `tight` scale padding, type, and
    // internal card layouts for slim or short windows.
    readonly property bool stacked: width < theme.space(220)
    readonly property bool narrow: main.width < theme.space(140)
    readonly property bool tight: main.width < theme.space(185) || height < theme.space(165)

    // ---- The steps: left rail on wide windows, compact top bar on narrow windows
    Tile {
        id: side
        objectName: "onboarding-steps"
        x: theme.grout; y: theme.grout
        width: root.stacked ? parent.width - theme.grout * 2 : Math.round(Math.max(theme.space(58), Math.min(parent.width * 0.23, theme.space(80))))
        height: root.stacked ? topBar.implicitHeight + padding * 2 : parent.height - theme.grout * 2
        padding: root.stacked ? theme.space(4) : theme.space(7)

        // Wide layout: 3-phase vertical sidebar: Intro (Welcome), 4 Setup actions with live
        // X/4 progress pill, and Finish (Ready)
        Item {
            visible: !root.stacked
            anchors.fill: parent
            readonly property var stepTints: [theme.accent, theme.green, theme.blue, theme.purple, theme.cyan, theme.green]
            readonly property int doneCount: 4 - root.laterCount

            component SideStepRow: Item {
                id: srow
                property int idx: 0
                readonly property var stepData: root.steps[idx]
                readonly property bool current: idx === root.step
                readonly property bool passed: idx < root.step
                readonly property bool wasSkipped: root.skipped[stepData.key] === true
                readonly property bool configured: idx === 0 ? true
                    : idx === 1 ? root.sources.length > 0
                    : idx === 2 ? root.tracked
                    : idx === 3 ? root.downloadsReady
                    : idx === 4 ? (root.roomName !== "" || root.typedName.trim() !== "")
                    : false
                readonly property color tint: sideWide.stepTints[idx] || theme.accent
                width: parent ? parent.width : 0
                height: side.height < theme.space(150) ? theme.space(10) : theme.space(11.5)
                Rectangle {
                    anchors.fill: parent
                    radius: theme.radiusMd
                    color: Qt.rgba(theme.raised.r, theme.raised.g, theme.raised.b, srow.current ? 1 : srowMouse.containsMouse ? 0.55 : 0)
                    border.width: 1
                    border.color: srow.current
                        ? Qt.rgba(srow.tint.r, srow.tint.g, srow.tint.b, srow.idx === 0 ? theme.lineStrong.a : 0.45)
                        : Qt.rgba(theme.lineStrong.r, theme.lineStrong.g, theme.lineStrong.b, 0)
                    Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                    Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                }
                Badge {
                    id: dot
                    x: theme.space(3)
                    anchors.verticalCenter: parent.verticalCenter
                    box: theme.space(7)
                    accentColor: srow.tint
                    on: srow.current
                    checked: srow.passed && !srow.wasSkipped && srow.configured
                    glyph: srow.stepData.icon
                }
                Label {
                    anchors.left: dot.right; anchors.leftMargin: theme.space(3)
                    anchors.right: laterTag.visible ? laterTag.left : parent.right
                    anchors.rightMargin: theme.space(2)
                    anchors.verticalCenter: parent.verticalCenter
                    text: srow.stepData.label
                    role: "ui"
                    font.weight: srow.current ? Font.DemiBold : Font.Normal
                    color: srow.current || srowMouse.containsMouse ? theme.text : theme.textDim
                    Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                    elide: Text.ElideRight
                }
                Label {
                    id: laterTag
                    anchors.right: parent.right; anchors.rightMargin: theme.space(3)
                    anchors.verticalCenter: parent.verticalCenter
                    visible: srow.wasSkipped
                    msg: "onboarding-step-later"
                    role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim
                }
                MouseArea {
                    id: srowMouse
                    Accessible.role: Accessible.Button
                    Accessible.name: srow.wasSkipped ? srow.stepData.label + ", " + words.t("onboarding-step-later") : srow.stepData.label
                    Accessible.onPressAction: srowMouse.clicked(null)
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: srow.current ? Qt.ArrowCursor : Qt.PointingHandCursor
                    onClicked: if (!srow.current) root.step = srow.idx
                }
            }

            id: sideWide
            Label { id: mark; text: "Anibeam"; role: "display"; font.pointSize: theme.typeHeading * 1.15 }
            Column {
                anchors.top: mark.bottom
                anchors.topMargin: theme.space(6)
                width: parent.width
                spacing: theme.space(3.5)

                // Group 1: Intro (Welcome)
                SideStepRow { idx: 0 }

                // Divider + Group 2: The 4 setup actions with live X/4 pill
                Column {
                    width: parent.width
                    spacing: theme.space(2)
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    Item {
                        width: parent.width
                        height: theme.space(6)
                        Label {
                            anchors.left: parent.left; anchors.leftMargin: theme.space(3)
                            anchors.verticalCenter: parent.verticalCenter
                            msg: "onboarding-group-setup"
                            role: "ui"
                            font.pointSize: theme.typeSmall
                            font.weight: Font.DemiBold
                            color: theme.textFaint
                        }
                        Row {
                            anchors.right: parent.right; anchors.rightMargin: theme.space(3)
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(2)
                            Row {
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: theme.space(1)
                                Repeater {
                                    model: 4
                                    Rectangle {
                                        required property int index
                                        readonly property bool filled: index < sideWide.doneCount
                                        width: theme.space(2.2); height: 3; radius: 1.5
                                        color: filled ? theme.green : theme.glassOf(0.14)
                                        Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                    }
                                }
                            }
                            Label {
                                anchors.verticalCenter: parent.verticalCenter
                                text: sideWide.doneCount + "/4" // i18n: none
                                role: "figure"
                                font.pointSize: theme.typeSmall * 0.92
                                color: sideWide.doneCount === 4 ? theme.green : theme.textFaint
                                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                            }
                        }
                    }
                    Column {
                        width: parent.width
                        spacing: theme.space(1)
                        Repeater {
                            model: [1, 2, 3, 4]
                            SideStepRow { required property int modelData; idx: modelData }
                        }
                    }
                }

                // Divider + Group 3: Finish (Ready)
                Column {
                    width: parent.width
                    spacing: theme.space(2.5)
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    SideStepRow { idx: 5 }
                }
            }
        }

        // Narrow layout: compact top bar with brand, active step label, and clickable step strip
        Column {
            id: topBar
            visible: root.stacked
            width: parent.width
            spacing: theme.space(3)
            Item {
                id: topBrandRow
                width: parent.width
                height: Math.max(topBrand.implicitHeight, skipAll.visible ? skipAll.height : 0)
                Row {
                    id: topBrand
                    anchors.left: parent.left
                    width: Math.max(0, parent.width - (skipAll.visible ? skipAll.width + theme.space(3) : 0))
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(3)
                    Label {
                        id: topMark
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Anibeam"
                        role: "display"
                        font.pointSize: theme.typeHeading * 0.95
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(0, topBrand.width - topMark.width - topBrand.spacing)
                        text: root.steps[root.step].label
                        role: "ui"
                        color: theme.textDim
                        elide: Text.ElideRight
                    }
                }
            }
            Row {
                id: stepStrip
                width: parent.width
                spacing: theme.space(1.5)
                readonly property real cellW: (width - spacing * (root.steps.length - 1)) / root.steps.length
                readonly property bool showLabels: cellW >= theme.space(28)
                Repeater {
                    model: root.steps
                    Item {
                        id: pill
                        required property var modelData
                        required property int index
                        readonly property bool current: index === root.step
                        readonly property bool passed: index < root.step
                        readonly property bool wasSkipped: root.skipped[modelData.key] === true
                        width: stepStrip.cellW
                        height: theme.space(9)
                        Rectangle {
                            anchors.fill: parent
                            radius: theme.radiusMd
                            color: Qt.rgba(theme.raised.r, theme.raised.g, theme.raised.b, pill.current ? 1 : pillMouse.containsMouse ? 0.55 : 0)
                            border.width: 1
                            border.color: Qt.rgba(theme.lineStrong.r, theme.lineStrong.g, theme.lineStrong.b, pill.current ? theme.lineStrong.a : 0)
                            Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                            Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                        }
                        Row {
                            anchors.centerIn: parent
                            spacing: theme.space(1.5)
                            Badge {
                                anchors.verticalCenter: parent.verticalCenter
                                box: theme.space(6)
                                on: pill.current
                                checked: pill.passed && !pill.wasSkipped
                                glyph: pill.modelData.icon
                            }
                            Label {
                                visible: stepStrip.showLabels
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.min(implicitWidth, Math.max(0, pill.width - theme.space(10)))
                                text: pill.modelData.label
                                role: "ui"
                                font.pointSize: theme.typeSmall
                                font.weight: pill.current ? Font.DemiBold : Font.Normal
                                color: pill.current || pillMouse.containsMouse ? theme.text : theme.textDim
                                elide: Text.ElideRight
                            }
                        }
                        MouseArea {
                            id: pillMouse
                            Accessible.role: Accessible.Button
                            Accessible.name: pill.wasSkipped ? pill.modelData.label + ", " + words.t("onboarding-step-later") : pill.modelData.label
                            Accessible.onPressAction: pillMouse.clicked(null)
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: pill.current ? Qt.ArrowCursor : Qt.PointingHandCursor
                            onClicked: if (!pill.current) root.step = pill.index
                        }
                        Tooltip { text: pill.modelData.label }
                    }
                }
            }
        }

        // One Skip setup control in both layouts so objectName stays unique; hidden on Welcome
        // where the hero carries Skip setup right beside Get started.
        Button {
            id: skipAll
            objectName: root.step > 0 ? "onboarding-skip-all" : ""
            x: root.stacked ? parent.width - width : 0
            y: root.stacked ? Math.round((topBrandRow.height - height) / 2) : parent.height - height
            visible: root.step > 0 && root.step < root.steps.length - 1
            msg: "onboarding-skip-setup"
            flat: true
            small: root.stacked
            onClicked: root.finish()
        }
    }

    // ---- The step
    Tile {
        id: main
        objectName: "onboarding-step"
        x: root.stacked ? theme.grout : side.x + side.width + theme.grout
        y: root.stacked ? side.y + side.height + theme.grout : theme.grout
        width: parent.width - x - theme.grout
        height: parent.height - y - theme.grout
        padding: main.width < theme.space(135) ? theme.space(5) : main.width < theme.space(185) ? theme.space(8) : theme.space(12)

        FocusScope {
            id: body
            anchors.fill: parent
            Keys.onReturnPressed: if (root.step === 0 || cont.enabled) root.next()
            Keys.onEnterPressed: if (root.step === 0 || cont.enabled) root.next()

            // Welcome owns its own editorial hero + CTA; every other step is centered head over pane.
            readonly property bool fills: false
            // Keep content in a centered editorial measure on 1440p/4K/ultrawide monitors so
            // rows, previews, and footer buttons never stretch across thousands of pixels.
            readonly property real maxW: theme.space(275)
            // A step taller than a small window scrolls rather than running under the buttons
            Flickable {
                id: stage
                width: parent.width
                anchors.top: parent.top
                anchors.bottom: foot.visible ? foot.top : parent.bottom
                anchors.bottomMargin: foot.visible ? (root.tight ? theme.space(4) : theme.space(8)) : 0
                clip: true
                contentWidth: width
                contentHeight: body.fills ? Math.max(height, head.height + block.spacing + theme.space(64)) : Math.max(height, block.height)
                interactive: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
                onContentHeightChanged: if (contentY > contentHeight - height) contentY = Math.max(0, contentHeight - height)
                WheelStep { flick: stage }

                Column {
                    id: block
                    width: Math.min(stage.width, body.maxW)
                    x: Math.round((stage.width - width) / 2)
                    y: body.fills ? 0 : Math.max(0, Math.round((stage.height - height) / 2))
                    spacing: root.narrow ? theme.space(5) : root.tight ? theme.space(7) : theme.space(10)
                    Column {
                        id: head
                        visible: root.step > 0
                        width: Math.min(parent.width, theme.space(160))
                        spacing: root.narrow ? theme.space(1.5) : theme.space(2)
                        Label {
                            objectName: root.step > 0 ? "onboarding-title" : ""
                            width: parent.width
                            text: [
                                words.t("onboarding-title-welcome"),
                                words.t("onboarding-title-library"),
                                words.t("onboarding-title-lists"),
                                words.t("onboarding-title-downloads"),
                                words.t("onboarding-title-together"),
                                words.t("onboarding-title-ready")
                            ][root.step]
                            role: "display"
                            font.pointSize: root.narrow ? theme.typeHeading * 1.2 : root.tight ? theme.typeHeading * 1.35 : theme.typeDisplay * 1.1
                            wrapMode: Text.WordWrap
                            lineHeight: 0.96
                        }
                        Label {
                            width: parent.width
                            visible: text !== ""
                            text: [
                                "",
                                "",
                                "",
                                "",
                                "",
                                words.t("onboarding-body-ready")
                            ][root.step]
                            role: "ui"
                            font.pointSize: root.narrow ? theme.typeSmall * 1.05 : theme.typeNormal * 1.05
                            color: theme.textDim
                            wrapMode: Text.WordWrap
                            lineHeight: 1.25
                        }
                    }
                    Loader {
                        id: pane
                        width: parent.width
                        height: body.fills ? Math.max(theme.space(64), stage.height - head.height - block.spacing) : (item ? item.implicitHeight : 0)
                        sourceComponent: [welcomePane, libraryPane, listsPane, downloadsPane, togetherPane, readyPane][root.step]
                    }
                }
            }

            // Back beside the button it undoes, Skip quieter than both; hidden on Welcome where
            // the hero carries its own large Get started + Skip setup actions.
            Item {
                id: foot
                visible: root.step > 0
                anchors.bottom: parent.bottom
                width: Math.min(parent.width, body.maxW)
                x: Math.round((parent.width - width) / 2)
                height: visible ? footFlow.implicitHeight : 0
                Flow {
                    id: footFlow
                    width: parent.width
                    layoutDirection: Qt.RightToLeft
                    spacing: root.narrow ? theme.space(2) : theme.space(3)
                    Button {
                        id: cont
                        objectName: root.step > 0 ? "onboarding-continue" : ""
                        primary: true
                        large: !root.narrow
                        icon: root.step === root.steps.length - 1 ? "circle-play" : "arrow-right"
                        text: root.step === 0 ? words.t("onboarding-get-started") : root.step === root.steps.length - 1 ? words.t("onboarding-open-app") : words.t("onboarding-continue")
                        enabled: root.step !== 1 || root.sources.length > 0
                        onClicked: root.next()
                    }
                    Button {
                        objectName: "onboarding-back"
                        visible: root.step > 0
                        large: !root.narrow
                        msg: "action-back"; icon: "arrow-left"
                        onClicked: root.step--
                    }
                    Button {
                        objectName: "onboarding-skip"
                        visible: root.skippable
                        large: !root.narrow
                        msg: "onboarding-skip-step"; flat: true
                        onClicked: root.skip()
                    }
                }
            }
        }
    }
    // Skip stands beside Continue only where the step asks for something not yet given
    readonly property bool skippable: (step === 1 && sources.length === 0) || (step === 2 && !tracked) || (step === 4 && roomName === "")
    readonly property bool downloadsReady: torrentMode === "None" || (torrentMode !== "Existing" && endpointCount > 0)
    readonly property int laterCount: (sources.length === 0 ? 1 : 0) + (tracked ? 0 : 1) + (downloadsReady ? 0 : 1) + ((roomName === "" && typedName.trim() === "") ? 1 : 0)
    // Leaves the walkthrough for a Settings section, for a thing it cannot finish itself
    function finishAt(tab) {
        kept.done = true
        frame.escapeStack.pop(root)
        visible = false
        frame.go("settings", { tab: tab })
        frame.focusPage(root)
    }

    // ---- Welcome: minimal copy, maximum visual signal. One crisp headline, one honest line,
    // real hero CTAs, and a large interactive showcase that reveals only the active scene's
    // one-line caption instead of dumping a wall of text up front.
    Component {
        id: welcomePane
        Column {
            id: welcome
            spacing: root.narrow ? theme.space(4) : theme.space(6)
            property int spotlight: 0
            property bool userPinned: false
            readonly property bool split: width >= theme.space(195)
            readonly property var features: [
                { icon: "layers", tint: theme.accent, title: words.t("onboarding-payoff-library"), line: words.t("onboarding-payoff-library-line") },
                { icon: "circle-play", tint: theme.cyan, title: words.t("onboarding-payoff-plays"), line: words.t("onboarding-payoff-plays-line") },
                { icon: "user-check", tint: theme.green, title: words.t("onboarding-payoff-list"), line: words.t("onboarding-payoff-list-line") },
                { icon: "download", tint: theme.purple, title: words.t("onboarding-payoff-episodes"), line: words.t("onboarding-payoff-episodes-line") }
            ]
            Timer {
                running: root.visible && root.step === 0 && !welcome.userPinned && !theme.reducedMotion
                interval: 5000
                repeat: true
                onTriggered: welcome.spotlight = (welcome.spotlight + 1) % 4
            }

            // Top banner header: prominent Anibeam emblem inside a subtle atmospheric band,
            // with the language selector tucked cleanly on the right
            Corner {
                id: welcomeBanner
                width: parent.width
                height: Math.max(bannerBrand.implicitHeight, langRow.height) + padding * 2
                readonly property real padding: root.narrow ? theme.space(4) : theme.space(5)
                radius: theme.radiusTile
                color: theme.tileSunken
                borderColor: theme.lineStrong
                borderWidth: 1
                clip: true

                // Subtle studio-grade atmospheric wash across the banner
                Rectangle {
                    anchors.fill: parent; anchors.margins: 1
                    radius: Math.max(0, parent.radius - 1)
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: Qt.rgba(theme.blue.r, theme.blue.g, theme.blue.b, theme.dark ? 0.22 : 0.14) }
                        GradientStop { position: 0.45; color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, theme.dark ? 0.08 : 0.05) }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                }

                Item {
                    anchors.fill: parent
                    anchors.margins: welcomeBanner.padding
                    Row {
                        id: bannerBrand
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: root.narrow ? theme.space(3) : theme.space(4)
                        // Prominent, high-DPI Anibeam emblem with soft ambient halo
                        Item {
                            width: root.narrow ? theme.space(13) : theme.space(17)
                            height: width
                            anchors.verticalCenter: parent.verticalCenter
                            Rectangle {
                                anchors.centerIn: parent
                                width: parent.width + theme.space(4)
                                height: width; radius: width / 2
                                color: Qt.rgba(theme.blue.r, theme.blue.g, theme.blue.b, theme.dark ? 0.22 : 0.14)
                            }
                            Image {
                                anchors.fill: parent
                                source: Qt.resolvedUrl("../../assets/" + (Theme.appIcon === "dark" ? "icon-dark.png" : Shell.defaultIcon))
                                sourceSize: Qt.size(256, 256)
                                asynchronous: true
                                smooth: true
                            }
                        }
                        Column {
                            visible: !root.narrow
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(0.5)
                            Label {
                                text: "Anibeam" // i18n: none
                                role: "display"
                                font.pointSize: theme.typeHeading * 1.35
                                lineHeight: 0.95
                            }
                            Label {
                                msg: "onboarding-step-welcome"
                                role: "ui"
                                font.pointSize: theme.typeSmall
                                color: theme.textDim
                            }
                        }
                    }
                    Row {
                        id: langRow
                        objectName: "onboarding-language"
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: theme.space(2)
                        Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "languages"; size: theme.space(4); color: theme.textDim }
                        Label { visible: !root.narrow; anchors.verticalCenter: parent.verticalCenter; msg: "onboarding-language"; font.pointSize: theme.typeSmall; color: theme.textDim }
                        Dropdown {
                            id: langDrop
                            anchors.verticalCenter: parent.verticalCenter
                            options: words.pickNames()
                            index: Math.max(0, words.pickCodes.indexOf(words.picked))
                            onPicked: function(i) { words.pick(words.pickCodes[i]) }
                        }
                    }
                }
            }

            // Asymmetric stage: uncluttered invitation on the left (38%), large visual showcase
            // on the right (62%). On narrow windows, stacks cleanly with the showcase above the fold.
            Item {
                width: parent.width
                height: welcome.split ? Math.max(heroCol.implicitHeight, showcaseCol.implicitHeight) : heroCol.implicitHeight + theme.space(5) + showcaseCol.implicitHeight

                Column {
                    id: heroCol
                    width: welcome.split ? Math.min(Math.round(parent.width * 0.39), theme.space(106)) : parent.width
                    y: welcome.split ? Math.max(0, Math.round((showcaseCol.implicitHeight - implicitHeight) / 2)) : 0
                    spacing: root.narrow ? theme.space(4) : theme.space(6)

                    Column {
                        width: parent.width
                        spacing: root.narrow ? theme.space(2) : theme.space(3)
                        Label {
                            objectName: "onboarding-title"
                            width: parent.width
                            text: words.t("onboarding-title-welcome")
                            role: "display"
                            font.pointSize: root.narrow ? theme.typeHeading * 1.35 : welcome.split ? theme.typeDisplay * 1.32 : theme.typeDisplay * 1.08
                            wrapMode: Text.WordWrap
                            lineHeight: 0.94
                        }
                        Label {
                            width: Math.min(parent.width, theme.space(105))
                            msg: "onboarding-about"
                            role: "ui"
                            font.pointSize: root.narrow ? theme.typeNormal : theme.typeLarge * 0.92
                            color: theme.textDim
                            wrapMode: Text.WordWrap
                            lineHeight: 1.25
                        }
                    }

                    // Hero CTA row: secondary on left, primary on right, consistent across every step
                    Flow {
                        width: parent.width
                        spacing: theme.space(3)
                        Button {
                            objectName: "onboarding-skip-all"
                            flat: true
                            large: true
                            msg: "onboarding-skip-setup"
                            onClicked: root.finish()
                        }
                        Button {
                            objectName: "onboarding-continue"
                            primary: true
                            large: true
                            icon: "arrow-right"
                            msg: "onboarding-get-started"
                            onClicked: root.next()
                        }
                    }
                }

                // Large visual showcase + compact interactive feature pills + single active caption
                Column {
                    id: showcaseCol
                    x: welcome.split ? heroCol.width + theme.space(8) : 0
                    y: welcome.split ? 0 : heroCol.implicitHeight + theme.space(5)
                    width: welcome.split ? parent.width - x : parent.width
                    spacing: theme.space(3)

                    Corner {
                        id: showcase
                        width: parent.width
                        height: welcome.split
                            ? Math.max(theme.space(86), Math.min(Math.round(width * 0.68), theme.space(116)))
                            : Math.min(theme.space(76), Math.max(theme.space(58), Math.round(width * 0.62)))
                        radius: theme.radiusTile
                        smoothing: theme.cornerSmoothing
                        color: theme.tileSunken
                        borderColor: theme.lineStrong
                        borderWidth: 1
                        clip: true

                        readonly property color mood: welcome.features[welcome.spotlight].tint

                        // Subtle atmospheric top wash tinted by the active feature's signature Anibeam hue
                        Rectangle {
                            anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                            anchors.margins: 1
                            height: parent.height * 0.72
                            radius: Math.max(0, parent.radius - 1)
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: Qt.rgba(showcase.mood.r, showcase.mood.g, showcase.mood.b, theme.dark ? 0.16 : 0.11) }
                                GradientStop { position: 1.0; color: "transparent" }
                            }
                        }

                        Item {
                            id: stageCanvas
                            anchors.fill: parent
                            anchors.margins: root.narrow ? theme.space(3.5) : theme.space(5)

                            // Scene 0: Library poster shelf in true 1:1.45 anime poster aspect ratio
                            // with real Anibeam EpisodeCubes
                            Item {
                                anchors.fill: parent
                                opacity: welcome.spotlight === 0 ? 1 : 0
                                visible: opacity > 0.01
                                Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                                readonly property real gap: root.narrow ? theme.space(2.5) : theme.space(4)
                                readonly property real liftPx: theme.space(2.5)
                                readonly property real cardW: Math.floor(Math.min((width - gap * 2) / 3, (height - liftPx) / 1.45))
                                readonly property real cardH: Math.round(cardW * 1.45)
                                Row {
                                    anchors.centerIn: parent
                                    spacing: parent.gap
                                    height: parent.cardH + parent.liftPx
                                    Repeater {
                                        model: [
                                            { ep: "08 / 12", cubes: "wwwwwwwwdddd", top: "#1c2d42", mid: "#152030", bot: "#0d131c", accent: theme.cyan, lift: false },
                                            { ep: "24 / 24", cubes: "wwwwwwwwwwww", top: "#332245", mid: "#211730", bot: "#110d1a", accent: theme.green, lift: true },
                                            { ep: "04 / 12", cubes: "wwwwddtggggg", top: "#3a291e", mid: "#241a14", bot: "#14100d", accent: theme.purple, lift: false }
                                        ]
                                        Corner {
                                            required property var modelData
                                            width: parent.parent.cardW
                                            height: parent.parent.cardH
                                            y: modelData.lift ? 0 : parent.parent.liftPx
                                            radius: theme.radiusMd
                                            color: modelData.bot
                                            borderColor: modelData.lift ? theme.lineStrong : theme.line
                                            borderWidth: 1
                                            clip: true
                                            Rectangle {
                                                anchors.fill: parent
                                                anchors.margins: 1
                                                radius: Math.max(0, parent.radius - 1)
                                                gradient: Gradient {
                                                    GradientStop { position: 0.0; color: modelData.top }
                                                    GradientStop { position: 0.55; color: modelData.mid }
                                                    GradientStop { position: 1.0; color: modelData.bot }
                                                }
                                            }
                                            // Soft poster artwork glow + horizon silhouette
                                            Rectangle {
                                                width: parent.width * 0.85; height: width; radius: width / 2
                                                x: parent.width * 0.2; y: -width * 0.28
                                                color: Qt.rgba(modelData.accent.r, modelData.accent.g, modelData.accent.b, 0.18)
                                            }
                                            Rectangle {
                                                width: parent.width * 0.55; height: width; radius: width / 2
                                                x: -width * 0.22; y: parent.height * 0.28
                                                color: Qt.rgba(1, 1, 1, 0.04)
                                            }
                                            // Top-right episode figure pill
                                            Rectangle {
                                                anchors.top: parent.top; anchors.right: parent.right; anchors.margins: theme.space(2)
                                                height: theme.space(5)
                                                width: epFig.implicitWidth + theme.space(2.5)
                                                radius: height / 2
                                                color: Qt.rgba(0, 0, 0, 0.52)
                                                Label { id: epFig; anchors.centerIn: parent; text: modelData.ep; role: "figure"; font.pointSize: theme.typeSmall * 0.82; color: theme.onPoster } // i18n: none
                                            }
                                            // Foot with EpisodeCubes
                                            Column {
                                                anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                                                anchors.margins: theme.space(2.5)
                                                spacing: theme.space(1.5)
                                                Rectangle { width: parent.width * 0.76; height: theme.space(2); radius: 2; color: Qt.rgba(1, 1, 1, 0.8) }
                                                Rectangle { width: parent.width * 0.48; height: theme.space(1.4); radius: 2; color: Qt.rgba(1, 1, 1, 0.34) }
                                                EpisodeCubes {
                                                    width: parent.width
                                                    height: theme.space(6)
                                                    codes: modelData.cubes
                                                    cubeSize: theme.space(1.8)
                                                    maxRows: 2
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // Scene 1: Built-in cinema player with atmospheric frame, subtitles & chapter scrub bar
                            Corner {
                                anchors.fill: parent
                                radius: theme.radiusMd
                                color: "#090c12"
                                borderColor: theme.line
                                borderWidth: 1
                                clip: true
                                opacity: welcome.spotlight === 1 ? 1 : 0
                                visible: opacity > 0.01
                                Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }

                                Rectangle {
                                    anchors.fill: parent; anchors.margins: 1; radius: Math.max(0, parent.radius - 1)
                                    gradient: Gradient {
                                        GradientStop { position: 0.0; color: "#152538" }
                                        GradientStop { position: 0.52; color: "#0e1624" }
                                        GradientStop { position: 1.0; color: "#07090e" }
                                    }
                                }
                                // Soft cinematic lens bokeh
                                Rectangle {
                                    width: parent.width * 0.55; height: width; radius: width / 2
                                    x: parent.width * 0.52; y: -width * 0.35
                                    color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.14)
                                }
                                // Center play emblem
                                Rectangle {
                                    anchors.centerIn: parent; anchors.verticalCenterOffset: -theme.space(6)
                                    width: theme.space(16); height: width; radius: width / 2
                                    color: Qt.rgba(1, 1, 1, 0.12)
                                    border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.24)
                                    Icon { anchors.centerIn: parent; glyph: "play"; size: theme.space(7); color: "#ffffff" }
                                }
                                // Subtitle lines + timeline controls
                                Column {
                                    anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                                    anchors.margins: theme.space(4)
                                    spacing: theme.space(3)
                                    Column {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        spacing: theme.space(1.5)
                                        Rectangle { anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(stageCanvas.width * 0.62, theme.space(62)); height: theme.space(2.2); radius: 2; color: Qt.rgba(1, 1, 1, 0.9) }
                                        Rectangle { anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(stageCanvas.width * 0.40, theme.space(40)); height: theme.space(2); radius: 2; color: Qt.rgba(1, 1, 1, 0.55) }
                                    }
                                    Item {
                                        width: parent.width; height: theme.space(2.5)
                                        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 4; radius: 2; color: Qt.rgba(1, 1, 1, 0.16) }
                                        Rectangle { x: parent.width * 0.08; anchors.verticalCenter: parent.verticalCenter; width: parent.width * 0.14; height: 4; radius: 2; color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.55) }
                                        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width * 0.38; height: 4; radius: 2; color: theme.cyan }
                                        Rectangle { x: parent.width * 0.38 - 5; anchors.verticalCenter: parent.verticalCenter; width: 10; height: 10; radius: 5; color: "#ffffff" }
                                    }
                                    Item {
                                        width: parent.width; height: theme.space(5)
                                        Label { anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; text: "08:42 / 23:40"; role: "figure"; font.pointSize: theme.typeSmall; color: theme.onPosterDim } // i18n: none
                                        Row {
                                            anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                            spacing: theme.space(2.5)
                                            Icon { glyph: "captions"; size: theme.space(4.5); color: theme.onPoster }
                                            Icon { glyph: "skip-forward"; size: theme.space(4.5); color: theme.cyan }
                                            Icon { glyph: "volume-2"; size: theme.space(4.5); color: theme.onPosterDim }
                                        }
                                    }
                                }
                            }

                            // Scene 2: AniList & MyAnimeList sync visual
                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                spacing: theme.space(4)
                                opacity: welcome.spotlight === 2 ? 1 : 0
                                visible: opacity > 0.01
                                Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }

                                Tile {
                                    width: parent.width
                                    padding: theme.space(4.5)
                                    height: syncRow.implicitHeight + padding * 2
                                    Column {
                                        id: syncRow
                                        width: parent.width
                                        spacing: theme.space(3.5)
                                        Item {
                                            width: parent.width
                                            height: Math.max(syncText.implicitHeight, syncBadge.height)
                                            Row {
                                                id: syncText
                                                anchors.left: parent.left; anchors.right: syncBadge.left; anchors.rightMargin: theme.space(3)
                                                anchors.verticalCenter: parent.verticalCenter
                                                spacing: theme.space(3)
                                                Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "circle-check"; size: theme.space(6); color: theme.green }
                                                Column {
                                                    width: Math.max(0, parent.width - theme.space(9))
                                                    spacing: theme.space(0.5)
                                                    Label { width: parent.width; msg: "onboarding-preview-on-list"; role: "title"; font.pointSize: theme.typeNormal * 1.05; wrapMode: Text.WordWrap }
                                                    Label { width: parent.width; msg: "onboarding-preview-set-by"; font.pointSize: theme.typeSmall; color: theme.textDim; wrapMode: Text.WordWrap; lineHeight: 1.15 }
                                                }
                                            }
                                            Rectangle {
                                                id: syncBadge
                                                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                                height: theme.space(7.5); width: syncFig.implicitWidth + theme.space(4); radius: height / 2
                                                color: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.16)
                                                Label { id: syncFig; anchors.centerIn: parent; text: "02 → 03"; role: "figure"; color: theme.green } // i18n: none
                                            }
                                        }
                                        EpisodeCubes {
                                            width: parent.width
                                            height: theme.space(5)
                                            codes: "wwwdddddgggg"
                                            cubeSize: theme.space(3.2)
                                            maxRows: 1
                                        }
                                    }
                                }
                                Row {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    spacing: theme.space(3)
                                    Repeater {
                                        model: [
                                            { name: "AniList", tracker: "Anilist", bg: "#0B1622", fg: "#02A9FF" }, // i18n: none
                                            { name: "MyAnimeList", tracker: "Mal", bg: "#2E51A2", fg: "#FFFFFF" } // i18n: none
                                        ]
                                        Rectangle {
                                            required property var modelData
                                            height: theme.space(9)
                                            width: trRow.implicitWidth + theme.space(5)
                                            radius: height / 2
                                            color: theme.raised
                                            border.width: 1; border.color: theme.lineStrong
                                            Row {
                                                id: trRow
                                                anchors.centerIn: parent
                                                spacing: theme.space(2)
                                                Corner {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    width: theme.space(5.5); height: theme.space(5.5); radius: theme.radiusSm
                                                    smoothing: theme.cornerSmoothing
                                                    color: modelData.bg
                                                    Image {
                                                        visible: modelData.tracker === "Anilist"
                                                        anchors.centerIn: parent
                                                        source: Qt.resolvedUrl("../../assets/icons/anilist-brand.svg")
                                                        width: theme.space(3.5); height: theme.space(3.5)
                                                        sourceSize: Qt.size(32, 32)
                                                        fillMode: Image.PreserveAspectFit
                                                        smooth: true
                                                    }
                                                    Icon {
                                                        visible: modelData.tracker !== "Anilist"
                                                        anchors.centerIn: parent
                                                        glyph: "myanimelist"
                                                        size: theme.space(4)
                                                        color: modelData.fg
                                                    }
                                                }
                                                Label { anchors.verticalCenter: parent.verticalCenter; text: modelData.name; role: "ui"; font.pointSize: theme.typeSmall; font.weight: Font.DemiBold; color: theme.text } // i18n: none
                                                Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "check"; size: theme.space(3.5); color: theme.green }
                                            }
                                        }
                                    }
                                }
                            }

                            // Scene 3: Automatic downloads with live purple downloading cube + completed show
                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                spacing: theme.space(3)
                                opacity: welcome.spotlight === 3 ? 1 : 0
                                visible: opacity > 0.01
                                Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }

                                Tile {
                                    width: parent.width
                                    padding: theme.space(4.5)
                                    height: dlCol.implicitHeight + padding * 2
                                    Column {
                                        id: dlCol
                                        width: parent.width
                                        spacing: theme.space(3)
                                        Item {
                                            width: parent.width
                                            height: dlHead.implicitHeight
                                            Row {
                                                id: dlHead
                                                anchors.left: parent.left; anchors.right: dlPct.left; anchors.rightMargin: theme.space(2)
                                                spacing: theme.space(2.5)
                                                Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "download"; size: theme.space(5); color: theme.purple }
                                                Label { anchors.verticalCenter: parent.verticalCenter; width: Math.max(0, parent.width - theme.space(7.5)); msg: "onboarding-preview-show"; role: "title"; font.pointSize: theme.typeNormal * 1.05; elide: Text.ElideRight }
                                            }
                                            Label { id: dlPct; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: "68%"; role: "figure"; color: theme.purple } // i18n: none
                                        }
                                        Rectangle {
                                            width: parent.width; height: 5; radius: 2.5
                                            color: theme.glassOf(0.1)
                                            Rectangle { width: parent.width * 0.68; height: parent.height; radius: 2.5; color: theme.purple }
                                        }
                                        EpisodeCubes {
                                            width: parent.width
                                            height: theme.space(5)
                                            codes: "wwwwwwdtffff"
                                            fills: ({ 7: 0.68 })
                                            cubeSize: theme.space(3.2)
                                            maxRows: 1
                                        }
                                    }
                                }
                                Tile {
                                    width: parent.width
                                    padding: theme.space(3.5)
                                    height: dlDoneRow.implicitHeight + padding * 2
                                    opacity: 0.78
                                    Item {
                                        id: dlDoneRow
                                        width: parent.width
                                        height: theme.space(6)
                                        Row {
                                            anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter
                                            spacing: theme.space(2.5)
                                            Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "circle-check"; size: theme.space(4.5); color: theme.green }
                                            EpisodeCubes { anchors.verticalCenter: parent.verticalCenter; width: theme.space(38); height: theme.space(3.5); codes: "wwwwwwwwwwww"; cubeSize: theme.space(2.5); maxRows: 1 }
                                        }
                                        Label { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: "12 / 12"; role: "figure"; color: theme.textDim } // i18n: none
                                    }
                                }
                            }
                        }
                    }

                    // Balanced feature switcher: 4-across edge-to-edge bar when wide, 2x2 grid when narrow
                    // (never a ragged 3+1 wrapped row), followed by the active scene's single-line caption.
                    Rectangle {
                        id: tabRail
                        width: parent.width
                        readonly property bool twoByTwo: width < theme.space(140)
                        readonly property real pad: theme.space(1)
                        height: (twoByTwo ? tabGrid.implicitHeight : theme.space(8)) + pad * 2
                        radius: twoByTwo ? theme.radiusMd : height / 2
                        color: theme.tileSunken
                        border.width: 1
                        border.color: theme.line

                        // Wide: single full-width segmented row (no orphan possible)
                        Row {
                            id: tabRow
                            visible: !tabRail.twoByTwo
                            anchors.fill: parent
                            anchors.margins: tabRail.pad
                            spacing: theme.space(0.5)
                            // Proportional weights matching label lengths so all 4 fit cleanly without elision
                            readonly property var weights: [0.21, 0.23, 0.25, 0.31]
                            readonly property real usableW: width - spacing * 3
                            Repeater {
                                model: welcome.features
                                Rectangle {
                                    id: seg
                                    required property var modelData
                                    required property int index
                                    readonly property bool active: welcome.spotlight === index
                                    width: Math.floor(tabRow.usableW * tabRow.weights[index])
                                    height: theme.space(8)
                                    radius: height / 2
                                    color: Qt.rgba(theme.raised.r, theme.raised.g, theme.raised.b, active ? 1 : segMouse.containsMouse ? 0.55 : 0)
                                    border.width: 1
                                    border.color: Qt.rgba(theme.lineStrong.r, theme.lineStrong.g, theme.lineStrong.b, active ? theme.lineStrong.a : 0)
                                    Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                    Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                    Row {
                                        anchors.centerIn: parent
                                        spacing: theme.space(1.5)
                                        Icon { anchors.verticalCenter: parent.verticalCenter; glyph: seg.modelData.icon; size: theme.space(3.5); color: seg.active ? seg.modelData.tint : theme.textDim }
                                        Label {
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: Math.min(implicitWidth, Math.max(0, seg.width - theme.space(7.5)))
                                            text: seg.modelData.title
                                            role: "ui"
                                            font.pointSize: theme.typeSmall
                                            font.weight: seg.active ? Font.DemiBold : Font.Normal
                                            color: seg.active ? theme.text : theme.textDim
                                            elide: Text.ElideRight
                                        }
                                    }
                                    MouseArea {
                                        id: segMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onEntered: { welcome.userPinned = true; welcome.spotlight = seg.index }
                                        onClicked: { welcome.userPinned = true; welcome.spotlight = seg.index }
                                        Accessible.role: Accessible.Button
                                        Accessible.name: seg.modelData.title
                                        Accessible.onPressAction: { welcome.userPinned = true; welcome.spotlight = seg.index }
                                    }
                                }
                            }
                        }

                        // Narrow: symmetrical 2x2 grid (2 over 2, never 3+1)
                        Grid {
                            id: tabGrid
                            visible: tabRail.twoByTwo
                            anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                            anchors.margins: tabRail.pad
                            columns: 2
                            spacing: theme.space(1)
                            readonly property real cellW: (width - spacing) / 2
                            Repeater {
                                model: welcome.features
                                Rectangle {
                                    id: cellSeg
                                    required property var modelData
                                    required property int index
                                    readonly property bool active: welcome.spotlight === index
                                    width: tabGrid.cellW
                                    height: theme.space(8)
                                    radius: theme.radiusSm
                                    color: Qt.rgba(theme.raised.r, theme.raised.g, theme.raised.b, active ? 1 : cellMouse.containsMouse ? 0.55 : 0)
                                    border.width: 1
                                    border.color: Qt.rgba(theme.lineStrong.r, theme.lineStrong.g, theme.lineStrong.b, active ? theme.lineStrong.a : 0)
                                    Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                    Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                    Row {
                                        anchors.centerIn: parent
                                        spacing: theme.space(1.5)
                                        Icon { anchors.verticalCenter: parent.verticalCenter; glyph: cellSeg.modelData.icon; size: theme.space(3.5); color: cellSeg.active ? cellSeg.modelData.tint : theme.textDim }
                                        Label {
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: Math.min(implicitWidth, Math.max(0, cellSeg.width - theme.space(7.5)))
                                            text: cellSeg.modelData.title
                                            role: "ui"
                                            font.pointSize: theme.typeSmall
                                            font.weight: cellSeg.active ? Font.DemiBold : Font.Normal
                                            color: cellSeg.active ? theme.text : theme.textDim
                                            elide: Text.ElideRight
                                        }
                                    }
                                    MouseArea {
                                        id: cellMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onEntered: { welcome.userPinned = true; welcome.spotlight = cellSeg.index }
                                        onClicked: { welcome.userPinned = true; welcome.spotlight = cellSeg.index }
                                        Accessible.role: Accessible.Button
                                        Accessible.name: cellSeg.modelData.title
                                        Accessible.onPressAction: { welcome.userPinned = true; welcome.spotlight = cellSeg.index }
                                    }
                                }
                            }
                        }
                    }
                    Label {
                        width: parent.width
                        text: welcome.features[welcome.spotlight].line
                        font.pointSize: theme.typeSmall
                        color: theme.textDim
                        wrapMode: Text.WordWrap
                        lineHeight: 1.2
                    }
                }
            }
        }
    }

    // ---- The library: action-first across all 3 states: (1) no folder yet: prominent green
    // Choose folder card over quiet folder-to-shelf diagram; (2) folder with shows: green-accented
    // folder control bar over live poster shelf; (3) empty folder: amber-tinted control bar when
    // scan finishes empty + quiet placeholder card with quick action.
    Component {
        id: libraryPane
        Item {
            implicitHeight: root.sources.length === 0 ? emptyLibCol.implicitHeight : libraryRoot.height

            // State 1: No folder chosen yet: prominent green CTA card first, quiet diagram below
            Column {
                id: emptyLibCol
                visible: root.sources.length === 0
                width: parent.width
                spacing: theme.grout

                Tile {
                    id: chooseTile
                    objectName: "onboarding-choose"
                    width: parent.width
                    padding: root.narrow ? theme.space(5) : theme.space(6.5)
                    height: chooseActionRow.implicitHeight + padding * 2
                    clip: true
                    raised: true
                    borderColor: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.5)
                    borderWidth: 1.5
                    Rectangle {
                        anchors.fill: parent; anchors.margins: -chooseTile.padding + 1
                        radius: Math.max(0, chooseTile.radius - 1)
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, theme.dark ? 0.16 : 0.10) }
                            GradientStop { position: 0.72; color: "transparent" }
                        }
                    }
                    Item {
                        id: chooseActionRow
                        width: parent.width
                        readonly property bool stackCta: width < theme.space(125)
                        implicitHeight: stackCta
                            ? chooseLeft.implicitHeight + theme.space(4) + chooseBtn.height
                            : Math.max(chooseLeft.implicitHeight, chooseBtn.height)
                        height: implicitHeight
                        Row {
                            id: chooseLeft
                            x: 0
                            y: chooseActionRow.stackCta ? 0 : Math.round((chooseActionRow.height - implicitHeight) / 2)
                            width: chooseActionRow.stackCta ? chooseActionRow.width : Math.max(0, chooseActionRow.width - chooseBtn.width - theme.space(4))
                            spacing: theme.space(4)
                            Item {
                                anchors.verticalCenter: parent.verticalCenter
                                width: chooseBadge.width; height: chooseBadge.height
                                Rectangle {
                                    anchors.centerIn: parent
                                    width: chooseBadge.width + theme.space(3.5); height: width; radius: width / 2
                                    color: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.18)
                                }
                                Badge { id: chooseBadge; box: theme.space(12); glyph: "folder-open"; accentColor: theme.green; on: true }
                            }
                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.max(0, parent.width - chooseBadge.width - parent.spacing)
                                spacing: theme.space(0.75)
                                Label { width: parent.width; msg: "onboarding-choose-folder"; role: "title"; font.pointSize: theme.typeLarge * (root.narrow ? 1.1 : 1.2); wrapMode: Text.WordWrap }
                                Label { width: parent.width; msg: "onboarding-ready-library-none"; font.pointSize: theme.typeSmall * 1.05; color: theme.textDim; wrapMode: Text.WordWrap }
                            }
                        }
                        Button {
                            id: chooseBtn
                            objectName: "onboarding-add-folder"
                            x: chooseActionRow.stackCta ? 0 : chooseActionRow.width - width
                            y: chooseActionRow.stackCta ? chooseLeft.implicitHeight + theme.space(4) : Math.round((chooseActionRow.height - height) / 2)
                            msg: "onboarding-choose-folder-button"
                            icon: "folder-open"
                            primary: true
                            large: !root.narrow
                            onClicked: folderDialog.open()
                        }
                    }
                }

                // Secondary quiet preview: local folder tree -> rich anime poster shelf
                Tile {
                    width: parent.width
                    padding: root.narrow ? theme.space(5) : theme.space(7)
                    height: transformDiagram.implicitHeight + padding * 2
                    clip: true
                    Row {
                        id: transformDiagram
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: root.narrow ? theme.space(3) : theme.space(6)
                        readonly property bool compactDiagram: parent.width < theme.space(135)

                        Corner {
                            visible: !transformDiagram.compactDiagram
                            anchors.verticalCenter: parent.verticalCenter
                            width: theme.space(56)
                            height: folderTreeCol.implicitHeight + theme.space(8)
                            radius: theme.radiusMd
                            color: theme.tileSunken
                            borderColor: theme.lineStrong; borderWidth: 1
                            Column {
                                id: folderTreeCol
                                anchors.fill: parent; anchors.margins: theme.space(4)
                                spacing: theme.space(2.5)
                                Row {
                                    spacing: theme.space(2)
                                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "folder-open"; size: theme.space(4.5); color: theme.green }
                                    Rectangle { anchors.verticalCenter: parent.verticalCenter; width: theme.space(18); height: theme.space(2.2); radius: 2; color: Qt.rgba(1, 1, 1, 0.78) }
                                }
                                Repeater {
                                    model: [
                                        { indent: theme.space(4), icon: "folder", barW: theme.space(24), tag: "" },
                                        { indent: theme.space(8), icon: "film", barW: theme.space(18), tag: "01.mkv" },
                                        { indent: theme.space(8), icon: "film", barW: theme.space(18), tag: "02.mkv" },
                                        { indent: theme.space(4), icon: "folder", barW: theme.space(20), tag: "" }
                                    ]
                                    Row {
                                        required property var modelData
                                        x: modelData.indent
                                        spacing: theme.space(2)
                                        Icon { anchors.verticalCenter: parent.verticalCenter; glyph: modelData.icon; size: theme.space(3.5); color: modelData.tag !== "" ? theme.textDim : theme.text }
                                        Rectangle { visible: modelData.tag === ""; anchors.verticalCenter: parent.verticalCenter; width: modelData.barW; height: theme.space(1.8); radius: 2; color: Qt.rgba(1, 1, 1, 0.45) }
                                        Label { visible: modelData.tag !== ""; anchors.verticalCenter: parent.verticalCenter; text: modelData.tag; role: "figure"; font.pointSize: theme.typeSmall * 0.85; color: theme.textDim } // i18n: none
                                    }
                                }
                            }
                        }

                        Icon {
                            visible: !transformDiagram.compactDiagram
                            anchors.verticalCenter: parent.verticalCenter
                            glyph: "arrow-right"
                            size: theme.space(5.5)
                            color: theme.green
                        }

                        Row {
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(3)
                            Repeater {
                                model: [
                                    { ep: "08 / 12", cubes: "wwwwwwwwdddd", top: "#1c2d42", bot: "#0d131c", accent: theme.cyan, lift: true },
                                    { ep: "24 / 24", cubes: "wwwwwwwwwwww", top: "#332245", bot: "#110d1a", accent: theme.green, lift: false }
                                ]
                                Corner {
                                    required property var modelData
                                    width: root.narrow ? theme.space(24) : theme.space(28)
                                    height: Math.round(width * 1.45)
                                    y: modelData.lift ? 0 : theme.space(2)
                                    radius: theme.radiusMd
                                    color: modelData.bot
                                    borderColor: modelData.lift ? theme.lineStrong : theme.line
                                    borderWidth: 1
                                    clip: true
                                    Rectangle {
                                        anchors.fill: parent; anchors.margins: 1; radius: Math.max(0, parent.radius - 1)
                                        gradient: Gradient {
                                            GradientStop { position: 0.0; color: modelData.top }
                                            GradientStop { position: 1.0; color: modelData.bot }
                                        }
                                    }
                                    Rectangle {
                                        width: parent.width * 0.85; height: width; radius: width / 2
                                        x: parent.width * 0.2; y: -width * 0.28
                                        color: Qt.rgba(modelData.accent.r, modelData.accent.g, modelData.accent.b, 0.2)
                                    }
                                    Rectangle {
                                        anchors.top: parent.top; anchors.right: parent.right; anchors.margins: theme.space(2)
                                        height: theme.space(4.5); width: lpEp.implicitWidth + theme.space(2.5); radius: height / 2
                                        color: Qt.rgba(0, 0, 0, 0.52)
                                        Label { id: lpEp; anchors.centerIn: parent; text: modelData.ep; role: "figure"; font.pointSize: theme.typeSmall * 0.78; color: theme.onPoster } // i18n: none
                                    }
                                    Column {
                                        anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                                        anchors.margins: theme.space(2.5)
                                        spacing: theme.space(1.5)
                                        Rectangle { width: parent.width * 0.74; height: theme.space(1.8); radius: 2; color: Qt.rgba(1, 1, 1, 0.8) }
                                        EpisodeCubes { width: parent.width; height: theme.space(5); codes: modelData.cubes; cubeSize: theme.space(1.6); maxRows: 2 }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // States 2 & 3: Folder(s) chosen: clean action card with folder rows (icon-only
            // remove), dedicated Add another folder row, scan status, and a single-row sample
            // strip of up to 6 unique posters (never a giant wall) or a calm empty placeholder.
            Column {
                id: libraryRoot
                visible: root.sources.length > 0
                width: parent.width
                spacing: theme.grout
                readonly property bool isBusy: root.scanJob !== null || settling.running
                readonly property bool isEmptyDone: root.shelfCards.length === 0 && !isBusy
                readonly property color stateTint: isEmptyDone ? theme.orange : theme.green
                readonly property var sampleCards: {
                    var seen = ({}), out = []
                    for (var i = 0; i < root.shelfCards.length && out.length < 6; i++) {
                        var c = root.shelfCards[i]
                        var key = c.poster !== "" ? c.poster : ("t:" + c.title)
                        if (!seen[key]) { seen[key] = true; out.push(c) }
                    }
                    return out
                }

                Tile {
                    id: folderTile
                    width: parent.width
                    padding: root.narrow ? theme.space(4) : theme.space(5.5)
                    height: folders.implicitHeight + padding * 2
                    clip: true
                    raised: true
                    borderColor: Qt.rgba(libraryRoot.stateTint.r, libraryRoot.stateTint.g, libraryRoot.stateTint.b, 0.5)
                    borderWidth: 1.5
                    Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                    Rectangle {
                        anchors.fill: parent; anchors.margins: -folderTile.padding + 1
                        radius: Math.max(0, folderTile.radius - 1)
                        gradient: Gradient {
                            GradientStop {
                                position: 0.0
                                color: Qt.rgba(libraryRoot.stateTint.r, libraryRoot.stateTint.g, libraryRoot.stateTint.b, theme.dark ? 0.14 : 0.09)
                                Behavior on color { ColorAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                            }
                            GradientStop { position: 0.72; color: "transparent" }
                        }
                    }
                    Column {
                        id: folders
                        width: parent.width
                        spacing: theme.space(3)
                        Repeater {
                            model: root.sources
                            Rectangle {
                                id: fRow
                                required property var modelData
                                width: parent.width
                                height: theme.space(12)
                                radius: theme.radiusMd
                                color: theme.tileSunken
                                border.width: 1; border.color: theme.line
                                Row {
                                    anchors.left: parent.left; anchors.leftMargin: theme.space(3.5)
                                    anchors.right: rmBtn.left; anchors.rightMargin: theme.space(2)
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: theme.space(3)
                                    Icon { id: fIcon; glyph: "folder"; color: libraryRoot.stateTint; anchors.verticalCenter: parent.verticalCenter }
                                    Label { width: Math.max(0, parent.width - fIcon.width - parent.spacing); text: fRow.modelData.path; font.weight: Font.Medium; elide: Text.ElideMiddle; anchors.verticalCenter: parent.verticalCenter }
                                }
                                Rectangle {
                                    id: rmBtn
                                    objectName: "onboarding-remove-folder-" + fRow.modelData.id
                                    anchors.right: parent.right; anchors.rightMargin: theme.space(2)
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: theme.space(8); height: width; radius: theme.radiusSm
                                    color: rmMouse.containsMouse ? Qt.rgba(theme.red.r, theme.red.g, theme.red.b, 0.14) : "transparent"
                                    Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                    Icon {
                                        anchors.centerIn: parent
                                        glyph: "trash-2"
                                        size: theme.space(4)
                                        color: rmMouse.containsMouse ? theme.red : theme.textFaint
                                        Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                    }
                                    MouseArea {
                                        id: rmMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        Accessible.role: Accessible.Button
                                        Accessible.name: words.t("action-remove")
                                        Accessible.onPressAction: root.removeFolder(fRow.modelData.id, fRow.modelData.path)
                                        onClicked: root.removeFolder(fRow.modelData.id, fRow.modelData.path)
                                    }
                                }
                            }
                        }

                        // Dedicated clean "Add another folder" row
                        Rectangle {
                            id: addAnotherRow
                            width: parent.width
                            height: theme.space(10.5)
                            radius: theme.radiusMd
                            color: addAnotherMouse.containsMouse
                                ? Qt.rgba(theme.raised.r, theme.raised.g, theme.raised.b, 0.85)
                                : Qt.rgba(theme.raised.r, theme.raised.g, theme.raised.b, 0.25)
                            Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                            border.width: 1
                            border.color: addAnotherMouse.containsMouse ? theme.lineStrong : theme.line
                            Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                            Row {
                                anchors.centerIn: parent
                                spacing: theme.space(2)
                                Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "folder-plus"; size: theme.space(4); color: addAnotherMouse.containsMouse ? theme.text : theme.textDim; Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } } }
                                Label { anchors.verticalCenter: parent.verticalCenter; msg: "onboarding-add-another"; font.pointSize: theme.typeSmall * 1.05; font.weight: Font.Medium; color: addAnotherMouse.containsMouse ? theme.text : theme.textDim; Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } } }
                            }
                            MouseArea {
                                id: addAnotherMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                Accessible.role: Accessible.Button
                                Accessible.name: words.t("onboarding-add-another")
                                Accessible.onPressAction: folderDialog.open()
                                onClicked: folderDialog.open()
                            }
                        }

                        // Scan status + eased background-scan note for larger libraries
                        Column {
                            width: parent.width
                            spacing: theme.space(1)
                            Row {
                                width: parent.width
                                spacing: theme.space(2.5)
                                Icon {
                                    id: spin
                                    readonly property bool busy: libraryRoot.isBusy
                                    glyph: busy ? "loader-circle" : libraryRoot.isEmptyDone ? "folder-open" : "circle-check"
                                    size: theme.space(4)
                                    color: busy ? theme.textDim : libraryRoot.stateTint
                                    anchors.verticalCenter: parent.verticalCenter
                                    RotationAnimator on rotation { running: spin.busy; from: 0; to: 360; duration: 1000; loops: Animation.Infinite }
                                }
                                Label {
                                    objectName: "onboarding-scan-line"
                                    width: Math.max(0, parent.width - spin.width - parent.spacing)
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: root.scanLine
                                    font.pointSize: theme.typeSmall * 1.05
                                    color: libraryRoot.isEmptyDone ? theme.orange : theme.textDim
                                    wrapMode: Text.WordWrap
                                }
                            }
                            Item {
                                id: scanBgNote
                                readonly property bool shown: libraryRoot.isBusy && root.seriesCount > 5
                                width: parent.width
                                height: shown ? scanBgLabel.implicitHeight : 0
                                opacity: shown ? 1 : 0
                                visible: height > 0.5 || opacity > 0.01
                                clip: true
                                Behavior on height { NumberAnimation { duration: theme.reducedMotion ? 0 : theme.motionNormal; easing.type: Easing.OutCubic } }
                                Behavior on opacity { NumberAnimation { duration: theme.reducedMotion ? 0 : theme.motionNormal; easing.type: Easing.OutCubic } }
                                Label {
                                    id: scanBgLabel
                                    x: spin.width + theme.space(2.5)
                                    width: Math.max(0, parent.width - x)
                                    msg: "onboarding-scan-background"
                                    role: "ui"
                                    font.pointSize: theme.typeSmall
                                    color: theme.textFaint
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }
                }

                // State 2 quiet preview: single horizontal strip of sample posters (never a giant wall)
                Tile {
                    id: sampleTile
                    visible: root.shelfCards.length > 0
                    width: parent.width
                    padding: root.narrow ? theme.space(4) : theme.space(5)
                    readonly property int maxSlots: root.narrow ? 4 : 6
                    readonly property bool hasMore: root.seriesCount > maxSlots
                    readonly property int posterSlots: hasMore ? maxSlots - 1 : Math.min(libraryRoot.sampleCards.length, maxSlots)
                    readonly property real gap: theme.space(3)
                    readonly property real slotW: Math.floor((width - padding * 2 - gap * (maxSlots - 1)) / maxSlots)
                    readonly property real slotH: Math.round(slotW * 1.45)
                    height: slotH + padding * 2
                    clip: true
                    Row {
                        width: parent.width
                        spacing: sampleTile.gap
                        Repeater {
                            model: libraryRoot.sampleCards.slice(0, sampleTile.posterSlots)
                            Corner {
                                id: sCard
                                required property var modelData
                                width: sampleTile.slotW
                                height: sampleTile.slotH
                                radius: theme.radiusMd
                                color: theme.tileSunken
                                borderColor: theme.lineStrong; borderWidth: 1
                                fillItem: sArt.status === Image.Ready ? sArt : null
                                Image {
                                    id: sArt
                                    visible: false
                                    anchors.fill: parent
                                    source: sCard.modelData.poster !== "" ? "file://" + sCard.modelData.poster : ""
                                    sourceSize: theme.posterDecodeSize
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }
                                Label {
                                    visible: sArt.status !== Image.Ready
                                    anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                                    anchors.margins: theme.space(2.5)
                                    text: sCard.modelData.title
                                    font.pointSize: theme.typeSmall * 0.9
                                    color: theme.textDim
                                    wrapMode: Text.Wrap
                                    maximumLineCount: 3
                                    elide: Text.ElideRight
                                }
                            }
                        }
                        Corner {
                            visible: sampleTile.hasMore
                            width: sampleTile.slotW
                            height: sampleTile.slotH
                            radius: theme.radiusMd
                            color: theme.tileSunken
                            borderColor: theme.line; borderWidth: 1
                            Column {
                                anchors.centerIn: parent
                                spacing: theme.space(0.5)
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: "+" + Math.max(1, root.seriesCount - sampleTile.posterSlots); role: "display"; font.pointSize: theme.typeHeading } // i18n: none
                                Label { anchors.horizontalCenter: parent.horizontalCenter; msg: "onboarding-shelf-more"; font.pointSize: theme.typeSmall; color: theme.textDim }
                            }
                        }
                    }
                }

                // State 3 quiet preview: calm empty-folder silhouette placeholder
                Tile {
                    visible: root.shelfCards.length === 0
                    width: parent.width
                    padding: root.narrow ? theme.space(5) : theme.space(6)
                    height: emptyPlaceCol.implicitHeight + padding * 2
                    clip: true
                    Column {
                        id: emptyPlaceCol
                        width: parent.width
                        spacing: theme.space(3.5)
                        Row {
                            anchors.horizontalCenter: parent.horizontalCenter
                            spacing: theme.space(3)
                            opacity: 0.4
                            Repeater {
                                model: [
                                    { c: "#1e3048", cubes: "wwwwwwwwdddd" },
                                    { c: "#322246", cubes: "wwwwwwwwwwww" },
                                    { c: "#3a291e", cubes: "wwwwddtggggg" }
                                ]
                                Corner {
                                    required property var modelData
                                    width: root.narrow ? theme.space(18) : theme.space(22)
                                    height: Math.round(width * 1.45)
                                    radius: theme.radiusMd
                                    color: modelData.c
                                    borderColor: theme.lineStrong; borderWidth: 1
                                    EpisodeCubes {
                                        anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                                        anchors.margins: theme.space(2)
                                        height: theme.space(3.5); codes: modelData.cubes; cubeSize: theme.space(1.4); maxRows: 1
                                    }
                                }
                            }
                        }
                        Label {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            text: libraryRoot.isBusy ? root.scanLine : words.t("onboarding-empty-hint")
                            font.pointSize: theme.typeSmall * 1.05
                            color: theme.textDim
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }
        }
    }

    // ---- The list: action first (AniList & MyAnimeList connect rows prominently on top),
    // with the calmer live sync preview underneath.
    Component {
        id: listsPane
        Column {
            spacing: root.tight ? theme.space(3) : theme.space(4)
            readonly property var show: {
                var cards = root.shelfCards
                for (var i = 0; i < cards.length; i++) if (cards[i].poster !== "") return cards[i]
                return cards.length ? cards[0] : null
            }
            // Primary action: prominent AniList & MyAnimeList link card
            Tile {
                id: trackersTile
                width: parent.width
                padding: root.narrow || root.tight ? theme.space(4) : theme.space(5)
                height: rows.implicitHeight + padding * 2
                clip: true
                raised: true
                borderColor: root.tracked
                    ? Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.55)
                    : Qt.rgba(theme.blue.r, theme.blue.g, theme.blue.b, 0.45)
                borderWidth: 1.5
                Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                Rectangle {
                    anchors.fill: parent; anchors.margins: -trackersTile.padding + 1
                    radius: Math.max(0, trackersTile.radius - 1)
                    gradient: Gradient {
                        GradientStop {
                            position: 0.0
                            color: root.tracked
                                ? Qt.rgba(theme.green.r, theme.green.g, theme.green.b, theme.dark ? 0.14 : 0.09)
                                : Qt.rgba(theme.blue.r, theme.blue.g, theme.blue.b, theme.dark ? 0.13 : 0.08)
                            Behavior on color { ColorAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                        }
                        GradientStop { position: 0.72; color: "transparent" }
                    }
                }
                Column {
                    id: rows
                    width: parent.width
                    spacing: theme.space(2)
                    TrackerRow { tracker: "Anilist"; account: root.anilist }
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    TrackerRow { tracker: "Mal"; account: root.mal }
                }
            }
            // Secondary quiet preview: shows automatic episode sync payoff
            Tile {
                id: listPreview
                objectName: "onboarding-list-preview"
                width: parent.width
                readonly property bool stackPreview: width < theme.space(135)
                padding: root.narrow ? theme.space(4) : (root.tight ? theme.space(4) : theme.space(5))
                height: stackPreview ? previewStacked.implicitHeight + padding * 2 : (root.tight ? theme.space(26) : theme.space(30))
                clip: true

                // Wide preview: poster, watched episode, arrow, synced status + EpisodeCubes
                Item {
                    visible: !listPreview.stackPreview
                    anchors.fill: parent
                    Corner {
                        id: thumb
                        width: Math.round(height / 1.45); height: parent.height
                        radius: theme.radiusInner(listPreview.padding)
                        color: "#1a2538"
                        borderColor: theme.lineStrong; borderWidth: 1
                        fillItem: thumbArt.status === Image.Ready ? thumbArt : null
                        Rectangle {
                            visible: thumbArt.status !== Image.Ready
                            anchors.fill: parent; anchors.margins: 1; radius: Math.max(0, parent.radius - 1)
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: "#273a56" }
                                GradientStop { position: 1.0; color: "#111824" }
                            }
                        }
                        Image {
                            id: thumbArt
                            visible: false
                            anchors.fill: parent
                            source: show && show.poster !== "" ? "file://" + show.poster : ""
                            sourceSize: theme.posterDecodeSize
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                        }
                        Icon { visible: thumbArt.status !== Image.Ready; anchors.centerIn: parent; glyph: "film"; color: theme.onPosterDim }
                    }
                    Column {
                        id: watched
                        anchors.left: thumb.right; anchors.leftMargin: theme.space(5)
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(0, (parent.width - thumb.width - arrow.width - theme.space(5) * 3) * 0.44)
                        spacing: theme.space(1.5)
                        Label { width: parent.width; text: show ? show.title : words.t("onboarding-preview-show"); role: "title"; font.pointSize: theme.typeLarge; elide: Text.ElideRight }
                        Label { width: parent.width; msg: "onboarding-preview-finished"; color: theme.textDim; elide: Text.ElideRight }
                    }
                    Icon { id: arrow; anchors.left: watched.right; anchors.leftMargin: theme.space(4); anchors.verticalCenter: parent.verticalCenter; glyph: "arrow-right"; color: theme.green }
                    Column {
                        anchors.left: arrow.right; anchors.leftMargin: theme.space(4)
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: theme.space(2)
                        Item {
                            width: parent.width
                            height: Math.max(listHeadRow.implicitHeight, listFigPill.height)
                            Row {
                                id: listHeadRow
                                anchors.left: parent.left; anchors.right: listFigPill.left; anchors.rightMargin: theme.space(2)
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: theme.space(2)
                                Icon { id: wideCheck; glyph: "circle-check"; color: theme.green; anchors.verticalCenter: parent.verticalCenter }
                                Label { width: Math.max(0, parent.width - wideCheck.width - parent.spacing); msg: "onboarding-preview-on-list"; role: "title"; font.pointSize: theme.typeLarge; elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter }
                            }
                            Rectangle {
                                id: listFigPill
                                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                height: theme.space(6.5); width: listFigLbl.implicitWidth + theme.space(3.5); radius: height / 2
                                color: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.16)
                                Label { id: listFigLbl; anchors.centerIn: parent; text: "02 → 03"; role: "figure"; font.pointSize: theme.typeSmall; color: theme.green } // i18n: none
                            }
                        }
                        EpisodeCubes {
                            width: parent.width
                            height: theme.space(4)
                            codes: "wwwdddddgggg"
                            cubeSize: theme.space(2.6)
                            maxRows: 1
                        }
                        Label { width: parent.width; msg: "onboarding-preview-set-by"; font.pointSize: theme.typeSmall; color: theme.textDim; elide: Text.ElideRight }
                    }
                }

                // Narrow preview: watched show over synced result + EpisodeCubes
                Column {
                    id: previewStacked
                    visible: listPreview.stackPreview
                    width: parent.width
                    spacing: theme.space(3)
                    Item {
                        width: parent.width
                        height: Math.max(thumbSm.height, watchedSm.implicitHeight)
                        Corner {
                            id: thumbSm
                            height: theme.space(16); width: Math.round(height / 1.45)
                            anchors.verticalCenter: parent.verticalCenter
                            radius: theme.radiusSm
                            color: "#1a2538"
                            borderColor: theme.lineStrong; borderWidth: 1
                            fillItem: thumbSmArt.status === Image.Ready ? thumbSmArt : null
                            Image {
                                id: thumbSmArt
                                visible: false
                                anchors.fill: parent
                                source: show && show.poster !== "" ? "file://" + show.poster : ""
                                sourceSize: theme.posterDecodeSize
                                fillMode: Image.PreserveAspectCrop
                                asynchronous: true
                            }
                            Icon { visible: thumbSmArt.status !== Image.Ready; anchors.centerIn: parent; glyph: "film"; color: theme.onPosterDim }
                        }
                        Column {
                            id: watchedSm
                            anchors.left: thumbSm.right; anchors.leftMargin: theme.space(4)
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(1)
                            Label { width: parent.width; text: show ? show.title : words.t("onboarding-preview-show"); role: "title"; font.pointSize: theme.typeLarge; elide: Text.ElideRight }
                            Label { width: parent.width; msg: "onboarding-preview-finished"; color: theme.textDim; wrapMode: Text.WordWrap }
                        }
                    }
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    Column {
                        width: parent.width
                        spacing: theme.space(2)
                        Row {
                            width: parent.width
                            spacing: theme.space(2)
                            Icon { id: smCheck; glyph: "circle-check"; color: theme.green; anchors.verticalCenter: parent.verticalCenter }
                            Label { width: Math.max(0, parent.width - smCheck.width - parent.spacing); msg: "onboarding-preview-on-list"; role: "title"; font.pointSize: theme.typeLarge; wrapMode: Text.WordWrap; anchors.verticalCenter: parent.verticalCenter }
                        }
                        EpisodeCubes { width: parent.width; height: theme.space(4); codes: "wwwdddddgggg"; cubeSize: theme.space(2.5); maxRows: 1 }
                        Label { width: parent.width; msg: "onboarding-preview-set-by"; font.pointSize: theme.typeSmall; color: theme.textDim; wrapMode: Text.WordWrap }
                    }
                }
            }
            Label {
                width: parent.width
                text: root.tracked ? words.t("onboarding-lists-connected")
                    : words.t("onboarding-lists-no-account")
                font.pointSize: theme.typeSmall
                color: root.tracked ? theme.accent : theme.textDim
                wrapMode: Text.WordWrap
            }
        }
    }

    // ---- Downloads: interactive pipeline preview, 3 clear client choices (including local-only),
    // and an optional sources card (RSS search feed or signed source list) that stays out of the way.
    Component {
        id: downloadsPane
        Column {
            id: dlCol
            spacing: root.narrow ? theme.space(3.5) : theme.space(5)
            readonly property bool wantsDownloads: root.torrentMode !== "None"
            readonly property color modeTint: root.torrentMode === "None" ? theme.green : root.torrentMode === "Existing" ? theme.blue : theme.purple
            // 0 = RSS search feed, 1 = Signed source list
            property int sourceTab: 0
            property bool rssBusy: false
            property string rssError: ""
            property string rssAdded: ""
            property var rssPending: ({})

            Connections {
                target: Door
                function onCallDone(token, reply) {
                    var name = dlCol.rssPending[token]
                    if (name === undefined) return
                    delete dlCol.rssPending[token]
                    dlCol.rssBusy = false
                    if (reply && reply.kind === "EndpointCatalog") {
                        rssField.text = ""
                        dlCol.rssError = ""
                        dlCol.rssAdded = name
                        root.reload()
                    } else if (reply && reply.error) {
                        dlCol.rssError = reply.error.plain || frame.errorText(reply.error)
                    }
                }
            }
            function addRssFeed() {
                var u = rssField.text.trim()
                if (u === "" || rssBusy) return
                var hostMatch = u.match(/^https?:\/\/([^\/:?#]+)/i)
                var name = hostMatch ? hostMatch[1].replace(/^www\./i, "") : "RSS" // i18n: none
                rssError = ""
                rssAdded = ""
                rssBusy = true
                var t = Door.callAsync("AddCustomEndpoint", { name: name, url: u, credentials: [] })
                if (t < 0) {
                    rssBusy = false
                    rssError = words.t("endpoint-repos-panel-could-not-start")
                    return
                }
                rssPending[t] = name
            }

            // 3 clear, honest options (including "I have my own files")
            Grid {
                id: choices
                width: parent.width
                columns: width >= theme.space(175) ? 3 : 1
                spacing: theme.grout
                readonly property real cell: (width - spacing * (columns - 1)) / columns
                property real tallest: 0
                onColumnsChanged: Qt.callLater(refit)
                onWidthChanged: Qt.callLater(refit)
                function refit() {
                    var t = 0
                    for (var i = 0; i < choiceTiles.count; i++) {
                        var tile = choiceTiles.itemAt(i)
                        if (tile) t = Math.max(t, tile.need)
                    }
                    tallest = t
                }
                Repeater {
                    id: choiceTiles
                    model: [
                        { mode: "Auto", icon: "sparkles", tint: theme.purple,
                          title: words.t("onboarding-fetch-auto"), tag: words.t("onboarding-fetch-recommended"),
                          line: words.t("onboarding-fetch-auto-line") },
                        { mode: "Existing", icon: "hard-drive", tint: theme.blue,
                          title: words.t("onboarding-fetch-existing"), tag: "",
                          line: words.t("onboarding-fetch-existing-line") },
                        { mode: "None", icon: "folder-open", tint: theme.green,
                          title: words.t("onboarding-fetch-none"), tag: "",
                          line: words.t("onboarding-fetch-none-line") }
                    ]
                    Tile {
                        id: choice
                        required property var modelData
                        readonly property bool on: root.torrentMode === modelData.mode
                        readonly property color tint: modelData.tint
                        objectName: "onboarding-mode-" + modelData.mode
                        width: choices.cell
                        readonly property real need: cw.y + cw.height + padding * 2
                        onNeedChanged: Qt.callLater(choices.refit)
                        height: choices.columns === 1 ? need : Math.max(need, choices.tallest)
                        raised: on || choiceMouse.containsMouse
                        clip: true
                        borderColor: on ? Qt.rgba(tint.r, tint.g, tint.b, 0.65) : choiceMouse.containsMouse ? theme.lineStrong : theme.line
                        Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                        borderWidth: on ? 1.5 : 1
                        padding: root.narrow ? theme.space(4.5) : theme.space(5.5)
                        // Signature colored atmospheric wash when selected
                        Rectangle {
                            anchors.fill: parent; anchors.margins: -choice.padding + 1
                            radius: Math.max(0, choice.radius - 1)
                            opacity: choice.on ? 1 : choiceMouse.containsMouse ? 0.35 : 0
                            Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: Qt.rgba(choice.tint.r, choice.tint.g, choice.tint.b, theme.dark ? 0.16 : 0.10) }
                                GradientStop { position: 0.72; color: "transparent" }
                            }
                        }
                        // Icon badge with subtle colored glow halo + eased pop when chosen
                        Item {
                            id: ciWrap
                            width: ci.width; height: ci.height
                            Rectangle {
                                anchors.centerIn: parent
                                width: ci.width + theme.space(3); height: width; radius: width / 2
                                color: Qt.rgba(choice.tint.r, choice.tint.g, choice.tint.b, 0.16)
                                opacity: choice.on ? 1 : 0
                                scale: choice.on ? 1.0 : 0.7
                                Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                                Behavior on scale { NumberAnimation { duration: theme.reducedMotion ? 0 : 240; easing.type: Easing.OutBack } }
                            }
                            Badge {
                                id: ci
                                glyph: modelData.icon
                                accentColor: choice.tint
                                on: choice.on
                                box: root.narrow ? theme.space(9) : theme.space(10)
                                scale: choice.on ? 1.06 : 1.0
                                Behavior on scale { NumberAnimation { duration: theme.reducedMotion ? 0 : 220; easing.type: Easing.OutBack } }
                            }
                        }
                        Row {
                            anchors.right: parent.right
                            anchors.verticalCenter: ciWrap.verticalCenter
                            spacing: theme.space(2)
                            Rectangle {
                                visible: modelData.tag !== ""
                                anchors.verticalCenter: parent.verticalCenter
                                height: theme.space(5.5)
                                width: tagLbl.implicitWidth + theme.space(2.5)
                                radius: height / 2
                                color: choice.on ? Qt.rgba(choice.tint.r, choice.tint.g, choice.tint.b, 0.18) : theme.tileSunken
                                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                border.width: 1; border.color: choice.on ? Qt.rgba(choice.tint.r, choice.tint.g, choice.tint.b, 0.5) : theme.line
                                Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                Label { id: tagLbl; anchors.centerIn: parent; text: modelData.tag; font.pointSize: theme.typeSmall; color: choice.on ? choice.tint : theme.textDim }
                            }
                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: theme.space(5.5); height: width; radius: width / 2
                                color: choice.on ? Qt.rgba(choice.tint.r, choice.tint.g, choice.tint.b, 0.2) : "transparent"
                                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                border.width: 1; border.color: choice.on ? Qt.rgba(choice.tint.r, choice.tint.g, choice.tint.b, 0.7) : theme.lineStrong
                                Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                Icon {
                                    anchors.centerIn: parent; glyph: "check"; size: theme.space(3.2); color: choice.tint
                                    opacity: choice.on ? 1 : 0
                                    scale: choice.on ? 1 : 0.6
                                    Behavior on opacity { NumberAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                    Behavior on scale { NumberAnimation { duration: theme.reducedMotion ? 0 : 180; easing.type: Easing.OutCubic } }
                                }
                            }
                        }
                        Column {
                            id: cw
                            anchors.top: ciWrap.bottom; anchors.topMargin: root.narrow ? theme.space(3) : theme.space(4)
                            width: parent.width
                            spacing: theme.space(1.5)
                            Label { id: ct; width: parent.width; text: modelData.title; role: "title"; font.pointSize: theme.typeLarge * (choices.columns === 3 ? 1.0 : 1.1); wrapMode: Text.WordWrap }
                            Label { width: parent.width; text: modelData.line; font.pointSize: theme.typeSmall * 1.05; color: theme.textDim; wrapMode: Text.WordWrap; lineHeight: 1.2 }
                        }
                        MouseArea { id: choiceMouse; anchors.fill: parent; anchors.margins: -choice.padding; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { root.torrentMode = modelData.mode; root.saveTorrentMode() }
                            Accessible.role: Accessible.RadioButton; Accessible.name: modelData.title; Accessible.checked: choice.on; Accessible.onPressAction: choiceMouse.clicked(null) }
                    }
                }
            }

            // Optional sources card: smoothly collapses away when "I have my own files" is picked
            Item {
                id: whereWrap
                width: parent.width
                height: dlCol.wantsDownloads ? where.height : 0
                opacity: dlCol.wantsDownloads ? 1 : 0
                visible: height > 0.5 || opacity > 0.01
                clip: true
                Behavior on height { NumberAnimation { duration: theme.reducedMotion ? 0 : theme.motionNormal; easing.type: Easing.OutCubic } }
                Behavior on opacity { NumberAnimation { duration: theme.reducedMotion ? 0 : theme.motionNormal; easing.type: Easing.OutCubic } }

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
                                Label { width: parent.width; msg: "onboarding-search-title"; role: "title"; font.pointSize: theme.typeLarge * 1.05; elide: Text.ElideRight }
                                Label { width: parent.width; text: root.endpointCount > 0 ? words.t("onboarding-search-ready", { count: root.endpointCount }) : words.t("onboarding-search-optional"); font.pointSize: theme.typeSmall; color: root.endpointCount > 0 ? theme.green : theme.textDim; wrapMode: Text.WordWrap }
                            }
                            Rectangle {
                                id: srcTabs
                                x: whereHead.stackHead ? 0 : whereHead.width - width
                                y: whereHead.stackHead ? whereTitles.implicitHeight + theme.space(2.5) : Math.round((whereHead.height - height) / 2)
                                width: srcTabRow.implicitWidth + theme.space(1.5)
                                height: theme.space(8.5)
                                radius: height / 2
                                color: theme.tileSunken
                                border.width: 1; border.color: theme.line
                                Row {
                                    id: srcTabRow
                                    anchors.centerIn: parent
                                    spacing: theme.space(0.5)
                                    Repeater {
                                        model: [words.t("onboarding-search-tab-rss"), words.t("onboarding-search-tab-list")]
                                        Rectangle {
                                            required property string modelData
                                            required property int index
                                            readonly property bool active: dlCol.sourceTab === index
                                            height: theme.space(7)
                                            width: stLbl.implicitWidth + theme.space(4)
                                            radius: height / 2
                                            color: Qt.rgba(theme.raised.r, theme.raised.g, theme.raised.b, active ? 1 : stMouse.containsMouse ? 0.55 : 0)
                                            Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                            border.width: 1
                                            border.color: Qt.rgba(theme.lineStrong.r, theme.lineStrong.g, theme.lineStrong.b, active ? theme.lineStrong.a : 0)
                                            Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                                            Label { id: stLbl; anchors.centerIn: parent; text: modelData; role: "ui"; font.pointSize: theme.typeSmall; font.weight: active ? Font.DemiBold : Font.Normal; color: active ? theme.text : theme.textDim }
                                            MouseArea { id: stMouse; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: dlCol.sourceTab = index }
                                        }
                                    }
                                }
                            }
                        }

                        // Tab 0: Direct RSS search feed (with neutral example.com placeholder from the wiki)
                        Column {
                            visible: dlCol.sourceTab === 0
                            width: parent.width
                            spacing: theme.space(2)
                            Flow {
                                id: rssFlow
                                width: parent.width
                                spacing: theme.space(2)
                                readonly property real beside: width - rssAddBtn.width - rssWikiBtn.width - spacing * 2
                                Field {
                                    id: rssField
                                    objectName: "onboarding-rss-url"
                                    width: rssFlow.beside >= theme.space(55) ? rssFlow.beside : Math.max(theme.space(30), rssFlow.width - rssAddBtn.width - rssFlow.spacing)
                                    mono: true
                                    placeholder: "https://example.com/rss?q={query}" // i18n: none
                                    accessibleName: words.t("onboarding-search-tab-rss")
                                    Keys.onReturnPressed: dlCol.addRssFeed()
                                    Keys.onEnterPressed: dlCol.addRssFeed()
                                }
                                Button {
                                    id: rssAddBtn
                                    objectName: "onboarding-rss-add"
                                    primary: true
                                    icon: "plus"
                                    text: dlCol.rssBusy ? words.t("endpoint-repos-panel-checking") : words.t("endpoint-repos-panel-add")
                                    busy: dlCol.rssBusy
                                    enabled: !dlCol.rssBusy && rssField.text.trim() !== ""
                                    onClicked: dlCol.addRssFeed()
                                }
                                Button {
                                    id: rssWikiBtn
                                    msg: "source-attach-what"
                                    icon: "book-open"
                                    flat: true
                                    onClicked: frame.openLink("https://anibeam.app/wiki/sources/") // i18n: none
                                }
                            }
                            Label {
                                visible: dlCol.rssAdded !== ""
                                width: parent.width
                                text: words.t("onboarding-search-rss-added", { name: dlCol.rssAdded })
                                font.pointSize: theme.typeSmall; color: theme.green; wrapMode: Text.WordWrap
                            }
                            Label {
                                visible: dlCol.rssError !== ""
                                width: parent.width
                                text: dlCol.rssError
                                font.pointSize: theme.typeSmall; color: theme.red; wrapMode: Text.WordWrap
                            }
                        }

                        // Tab 1: Signed source list
                        SourceAttach {
                            id: attach
                            objectName: "onboarding-attach"
                            visible: dlCol.sourceTab === 1
                            width: parent.width
                            onAttached: root.reload()
                            onSettingsAsked: root.finishAt("downloads")
                        }
                    }
                }
            }

            // Live 3-stage flow card: reacts smoothly to the selected mode
            Tile {
                id: dlPipe
                width: parent.width
                readonly property bool stackPipe: width < theme.space(135)
                padding: root.narrow ? theme.space(4) : theme.space(5)
                height: (stackPipe ? pipeStacked.implicitHeight : pipeRow.implicitHeight) + padding * 2
                clip: true
                Rectangle {
                    anchors.fill: parent; anchors.margins: -dlPipe.padding + 1
                    radius: Math.max(0, dlPipe.radius - 1)
                    gradient: Gradient {
                        GradientStop {
                            position: 0.0
                            color: Qt.rgba(dlCol.modeTint.r, dlCol.modeTint.g, dlCol.modeTint.b, theme.dark ? 0.14 : 0.09)
                            Behavior on color { ColorAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                        }
                        GradientStop { position: 0.78; color: "transparent" }
                    }
                }

                // Wide 3-node horizontal flow
                Row {
                    id: pipeRow
                    visible: !dlPipe.stackPipe
                    width: parent.width
                    spacing: theme.space(3)
                    readonly property real nodeW: Math.floor((width - theme.space(3) * 4 - theme.space(4) * 2) / 3)

                    // Node 1: Source feed
                    Rectangle {
                        width: pipeRow.nodeW; height: n1.implicitHeight + theme.space(4)
                        radius: theme.radiusMd
                        color: theme.tileSunken
                        border.width: 1
                        border.color: root.endpointCount > 0 && dlCol.wantsDownloads ? Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.45) : theme.line
                        opacity: dlCol.wantsDownloads ? 1.0 : 0.42
                        Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                        Behavior on border.color { ColorAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                        Row {
                            id: n1
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left; anchors.right: parent.right; anchors.margins: theme.space(3)
                            spacing: theme.space(2.5)
                            Badge { anchors.verticalCenter: parent.verticalCenter; box: theme.space(8); glyph: "rss"; accentColor: dlCol.modeTint; checked: root.endpointCount > 0 && dlCol.wantsDownloads; on: dlCol.wantsDownloads }
                            Column {
                                width: Math.max(0, parent.width - theme.space(10.5))
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: theme.space(0.5)
                                Label { width: parent.width; msg: "onboarding-pipe-source"; role: "title"; font.pointSize: theme.typeNormal; elide: Text.ElideRight }
                                Label { width: parent.width; text: root.endpointCount > 0 ? words.t("onboarding-search-ready", { count: root.endpointCount }) : words.t("onboarding-pipe-source-sub"); font.pointSize: theme.typeSmall; color: theme.textDim; elide: Text.ElideRight }
                            }
                        }
                    }

                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "arrow-right"; size: theme.space(4); color: dlCol.wantsDownloads ? dlCol.modeTint : theme.textFaint; opacity: dlCol.wantsDownloads ? 1 : 0.4; Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } } }

                    // Node 2: Torrent client (live mode + animated cubes)
                    Rectangle {
                        width: pipeRow.nodeW; height: n2.implicitHeight + theme.space(4)
                        radius: theme.radiusMd
                        color: theme.tileSunken
                        border.width: 1
                        border.color: Qt.rgba(dlCol.modeTint.r, dlCol.modeTint.g, dlCol.modeTint.b, 0.55)
                        Behavior on border.color { ColorAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                        Row {
                            id: n2
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left; anchors.right: parent.right; anchors.margins: theme.space(3)
                            spacing: theme.space(2.5)
                            Badge {
                                anchors.verticalCenter: parent.verticalCenter
                                box: theme.space(8)
                                glyph: root.torrentMode === "None" ? "folder-open" : root.torrentMode === "Existing" ? "hard-drive" : "sparkles"
                                accentColor: dlCol.modeTint
                                on: true
                            }
                            Column {
                                width: Math.max(0, parent.width - theme.space(10.5))
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: theme.space(1)
                                Label {
                                    width: parent.width
                                    text: root.torrentMode === "None" ? words.t("onboarding-pipe-client-none")
                                        : root.torrentMode === "Existing" ? words.t("onboarding-pipe-client-existing")
                                        : words.t("onboarding-pipe-client-auto")
                                    role: "title"; font.pointSize: theme.typeNormal; elide: Text.ElideRight
                                }
                                EpisodeCubes {
                                    width: parent.width; height: theme.space(3)
                                    codes: dlCol.wantsDownloads ? "wwwttggg" : "wwwwgggg"
                                    cubeSize: theme.space(2.2); maxRows: 1
                                    SequentialAnimation on opacity {
                                        running: dlCol.wantsDownloads && !theme.reducedMotion
                                        loops: Animation.Infinite
                                        NumberAnimation { from: 1.0; to: 0.6; duration: 1100; easing.type: Easing.InOutSine }
                                        NumberAnimation { from: 0.6; to: 1.0; duration: 1100; easing.type: Easing.InOutSine }
                                    }
                                }
                            }
                        }
                    }

                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "arrow-right"; size: theme.space(4); color: theme.green }

                    // Node 3: Your library
                    Rectangle {
                        width: pipeRow.nodeW; height: n3.implicitHeight + theme.space(4)
                        radius: theme.radiusMd
                        color: theme.tileSunken
                        border.width: 1; border.color: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.38)
                        Row {
                            id: n3
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left; anchors.right: parent.right; anchors.margins: theme.space(3)
                            spacing: theme.space(2.5)
                            Badge { anchors.verticalCenter: parent.verticalCenter; box: theme.space(8); glyph: "film"; checked: true }
                            Column {
                                width: Math.max(0, parent.width - theme.space(10.5))
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: theme.space(0.5)
                                Label { width: parent.width; msg: "onboarding-pipe-library"; role: "title"; font.pointSize: theme.typeNormal; elide: Text.ElideRight }
                                Label { width: parent.width; msg: "onboarding-pipe-library-sub"; font.pointSize: theme.typeSmall; color: theme.textDim; elide: Text.ElideRight }
                            }
                        }
                    }
                }

                // Compact narrow summary
                Row {
                    id: pipeStacked
                    visible: dlPipe.stackPipe
                    width: parent.width
                    spacing: theme.space(3)
                    Badge {
                        anchors.verticalCenter: parent.verticalCenter
                        box: theme.space(8)
                        glyph: root.torrentMode === "None" ? "folder-open" : root.torrentMode === "Existing" ? "hard-drive" : "sparkles"
                        on: true
                    }
                    Column {
                        width: Math.max(0, parent.width - theme.space(11))
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: theme.space(1)
                        Label {
                            width: parent.width
                            text: root.torrentMode === "None" ? words.t("onboarding-pipe-client-none")
                                : root.torrentMode === "Existing" ? words.t("onboarding-pipe-client-existing")
                                : words.t("onboarding-pipe-client-auto")
                            role: "title"; font.pointSize: theme.typeNormal; elide: Text.ElideRight
                        }
                        EpisodeCubes { width: parent.width; height: theme.space(3); codes: dlCol.wantsDownloads ? "wwwttggg" : "wwwwgggg"; cubeSize: theme.space(2.2); maxRows: 1 }
                    }
                }
            }

            // Subtle neutral legal/responsibility note + Terms link
            Row {
                width: parent.width
                spacing: theme.space(2)
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    msg: "onboarding-search-legal"
                    font.pointSize: theme.typeSmall
                    color: theme.textFaint
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    msg: "onboarding-search-terms"
                    font.pointSize: theme.typeSmall
                    font.underline: termsMouse.containsMouse
                    color: termsMouse.containsMouse ? theme.text : theme.textDim
                    Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                    MouseArea {
                        id: termsMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: frame.openLink("https://anibeam.app/terms/") // i18n: none
                    }
                }
            }
        }
    }

    // ---- Watch together (#846): primary focus on the display-name input card at the top
    // (cyan atmospheric hero + prominent auto-focused field), with a calmer live room preview
    // underneath that updates in real time as you type.
    Component {
        id: togetherPane
        Column {
            id: together
            spacing: theme.grout
            readonly property string shown: root.typedName.trim() !== "" ? root.typedName.trim() : words.t("onboarding-together-you")
            readonly property bool hasName: root.typedName.trim() !== ""
            Component.onCompleted: Qt.callLater(nameField.focusInput)

            // Primary action: prominent "What should we call you?" hero input card
            Tile {
                id: nameTile
                objectName: "onboarding-room-name"
                width: parent.width
                readonly property bool stackName: width < theme.space(115)
                padding: root.narrow ? theme.space(5) : theme.space(6.5)
                height: (stackName ? nameWords.implicitHeight : Math.max(nameMarkWrap.height, nameWords.implicitHeight)) + padding * 2
                clip: true
                raised: true
                borderColor: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, together.hasName ? 0.68 : 0.45)
                borderWidth: 1.5
                Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                Rectangle {
                    anchors.fill: parent; anchors.margins: -nameTile.padding + 1
                    radius: Math.max(0, nameTile.radius - 1)
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, theme.dark ? 0.16 : 0.10) }
                        GradientStop { position: 0.72; color: "transparent" }
                    }
                }
                Item {
                    id: nameMarkWrap
                    visible: !nameTile.stackName
                    anchors.verticalCenter: nameWords.verticalCenter
                    width: nameMark.width; height: nameMark.height
                    Rectangle {
                        anchors.centerIn: parent
                        width: nameMark.width + theme.space(3.5); height: width; radius: width / 2
                        color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.18)
                        scale: together.hasName ? 1.05 : 0.92
                        Behavior on scale { NumberAnimation { duration: theme.reducedMotion ? 0 : 220; easing.type: Easing.OutBack } }
                    }
                    Badge {
                        id: nameMark
                        box: theme.space(12)
                        glyph: "user-check"
                        accentColor: theme.cyan
                        on: true
                    }
                }
                Column {
                    id: nameWords
                    anchors.left: nameTile.stackName ? parent.left : nameMarkWrap.right
                    anchors.leftMargin: nameTile.stackName ? 0 : theme.space(5)
                    anchors.right: parent.right
                    spacing: theme.space(3)
                    Column {
                        width: parent.width
                        spacing: theme.space(0.75)
                        Label {
                            width: parent.width
                            msg: "onboarding-together-name"
                            role: "title"
                            font.pointSize: theme.typeLarge * (root.narrow ? 1.15 : 1.25)
                            wrapMode: Text.WordWrap
                        }
                        Label {
                            width: parent.width
                            msg: "onboarding-together-name-sub"
                            font.pointSize: theme.typeSmall * 1.05
                            color: theme.textDim
                            wrapMode: Text.WordWrap
                        }
                    }
                    Field {
                        id: nameField
                        objectName: "onboarding-room-name-field"
                        width: parent.width
                        text: root.typedName
                        placeholder: words.t("room-panel-name-placeholder")
                        accessibleName: words.t("onboarding-together-name")
                        onTextChanged: root.typedName = text
                        Keys.onReturnPressed: { root.typedName = text; root.next() }
                        Keys.onEnterPressed: { root.typedName = text; root.next() }
                    }
                }
            }

            // Secondary quiet live preview: reflects your typed name & downloads mode in real time
            Tile {
                id: roomPreview
                objectName: "onboarding-room-preview"
                width: parent.width
                padding: root.narrow ? theme.space(4) : theme.space(5)
                height: previewCol.implicitHeight + padding * 2
                clip: true

                Column {
                    id: previewCol
                    width: parent.width
                    spacing: theme.space(3)

                    Item {
                        width: parent.width
                        height: Math.max(epHead.implicitHeight, syncPill.height)
                        Column {
                            id: epHead
                            anchors.left: parent.left; anchors.right: syncPill.left; anchors.rightMargin: theme.space(3)
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(0.5)
                            Label { width: parent.width; msg: "onboarding-together-episode"; role: "title"; font.pointSize: theme.typeNormal * 1.05; elide: Text.ElideRight }
                            Label {
                                width: parent.width
                                text: root.torrentMode === "None" ? words.t("onboarding-together-hint-local") : words.t("onboarding-together-hint-app")
                                font.pointSize: theme.typeSmall
                                color: theme.textDim
                                wrapMode: Text.WordWrap
                            }
                        }
                        Rectangle {
                            id: syncPill
                            anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                            height: theme.space(6.5); width: syncPillRow.implicitWidth + theme.space(3.5); radius: height / 2
                            color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.12)
                            border.width: 1; border.color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.35)
                            Row {
                                id: syncPillRow
                                anchors.centerIn: parent
                                spacing: theme.space(1.5)
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: theme.space(1.6); height: width; radius: width / 2
                                    color: theme.cyan
                                    SequentialAnimation on opacity {
                                        running: !theme.reducedMotion
                                        loops: Animation.Infinite
                                        NumberAnimation { from: 1.0; to: 0.35; duration: 950; easing.type: Easing.InOutSine }
                                        NumberAnimation { from: 0.35; to: 1.0; duration: 950; easing.type: Easing.InOutSine }
                                    }
                                }
                                Label { anchors.verticalCenter: parent.verticalCenter; msg: "onboarding-together-in-sync"; font.pointSize: theme.typeSmall; color: theme.cyan }
                            }
                        }
                    }

                    Row {
                        width: parent.width
                        spacing: theme.space(2.5)
                        Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "play"; size: theme.space(3.2); color: theme.cyan }
                        Item {
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(0, parent.width - theme.space(22))
                            height: theme.space(2)
                            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 3; radius: 1.5; color: theme.glassOf(0.14) }
                            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width * 0.52; height: 3; radius: 1.5; color: theme.cyan }
                        }
                        Label { anchors.verticalCenter: parent.verticalCenter; text: "12:04"; role: "figure"; font.pointSize: theme.typeSmall; color: theme.textDim } // i18n: none
                    }

                    Column {
                        width: parent.width
                        spacing: theme.space(1.5)
                        Repeater {
                            model: [
                                { name: words.t("onboarding-together-friend-1"), host: true, me: false, ready: true },
                                { name: together.shown, host: false, me: true, ready: true },
                                { name: words.t("onboarding-together-friend-2"), host: false, me: false, ready: false }
                            ]
                            Rectangle {
                                id: person
                                required property var modelData
                                width: parent.width
                                height: theme.space(10)
                                radius: theme.radiusMd
                                color: person.modelData.me ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, theme.dark ? 0.09 : 0.06) : theme.tileSunken
                                border.width: 1
                                border.color: person.modelData.me ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.32) : theme.line
                                Row {
                                    anchors.left: parent.left; anchors.leftMargin: theme.space(3)
                                    anchors.right: statusChip.left; anchors.rightMargin: theme.space(2)
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: theme.space(2.5)
                                    clip: true
                                    Rectangle {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: theme.space(6); height: width; radius: width / 2
                                        color: person.modelData.me ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.20) : theme.glassOf(0.08)
                                        border.width: 1; border.color: person.modelData.me ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.45) : theme.line
                                        Label {
                                            anchors.centerIn: parent
                                            text: person.modelData.name.slice(0, 1).toUpperCase()
                                            font.pointSize: theme.typeSmall * 0.92
                                            font.weight: Font.DemiBold
                                            color: person.modelData.me ? theme.cyan : theme.textDim
                                        }
                                    }
                                    Label {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: Math.min(implicitWidth, Math.max(theme.space(10), parent.width - theme.space(9) - (hostChip.visible ? hostChip.width + parent.spacing : 0) - (youChip.visible ? youChip.width + parent.spacing : 0)))
                                        text: person.modelData.name
                                        font.weight: person.modelData.me ? Font.DemiBold : Font.Normal
                                        color: person.modelData.me ? theme.text : theme.textDim
                                        elide: Text.ElideRight
                                    }
                                    Chip { id: hostChip; anchors.verticalCenter: parent.verticalCenter; visible: person.modelData.host; small: true; mono: false; msg: "room-panel-host" }
                                    Chip { id: youChip; anchors.verticalCenter: parent.verticalCenter; visible: person.modelData.me; small: true; mono: false; msg: "room-panel-you" }
                                }
                                Chip {
                                    id: statusChip
                                    anchors.right: parent.right; anchors.rightMargin: theme.space(2.5)
                                    anchors.verticalCenter: parent.verticalCenter
                                    small: true; mono: false
                                    icon: person.modelData.ready ? "circle-check" : "loader-circle"
                                    textColor: person.modelData.ready ? theme.green : theme.textDim
                                    msg: person.modelData.ready ? "room-panel-ready" : "room-panel-opening"
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // ---- Ready: calm, celebratory launchpad summarizing your choices in one unified
    // visual ledger: deduplicated poster showcase on top, 4 crisp clickable rows below
    // with right-aligned status pills and zero scattered "Set up now" buttons.
    Component {
        id: readyPane
        Column {
            id: readyCol
            spacing: theme.grout
            readonly property var readyPosters: {
                var seen = ({}), out = []
                for (var i = 0; i < root.shelfCards.length && out.length < 5; i++) {
                    var c = root.shelfCards[i]
                    if (c.poster && !seen[c.poster]) { seen[c.poster] = true; out.push(c) }
                }
                return out
            }
            readonly property string effectiveRoomName: root.roomName !== "" ? root.roomName : root.typedName.trim()
            readonly property color dlTint: root.torrentMode === "None" ? theme.green : root.torrentMode === "Existing" ? theme.blue : theme.purple

            // Celebratory visual banner when library posters are ready
            Tile {
                id: readyHero
                visible: readyCol.readyPosters.length > 0
                width: parent.width
                padding: root.narrow ? theme.space(4) : theme.space(5)
                height: heroRow.implicitHeight + padding * 2
                clip: true
                borderColor: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.38)
                Rectangle {
                    anchors.fill: parent; anchors.margins: -readyHero.padding + 1
                    radius: Math.max(0, readyHero.radius - 1)
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, theme.dark ? 0.14 : 0.09) }
                        GradientStop { position: 0.78; color: "transparent" }
                    }
                }
                Item {
                    id: heroRow
                    width: parent.width
                    implicitHeight: Math.max(posterStrip.height, heroText.implicitHeight)
                    height: implicitHeight
                    Row {
                        id: posterStrip
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: theme.space(2)
                        Repeater {
                            model: readyCol.readyPosters.slice(0, root.narrow ? 3 : 5)
                            Corner {
                                required property var modelData
                                height: root.narrow ? theme.space(16) : theme.space(20)
                                width: Math.round(height / 1.45)
                                radius: theme.radiusSm
                                color: theme.tileSunken
                                borderColor: theme.lineStrong; borderWidth: 1
                                fillItem: hpImg.status === Image.Ready ? hpImg : null
                                Image { id: hpImg; visible: false; anchors.fill: parent; source: "file://" + modelData.poster; sourceSize: Qt.size(120, 174); fillMode: Image.PreserveAspectCrop; asynchronous: true }
                            }
                        }
                    }
                    Column {
                        id: heroText
                        anchors.left: posterStrip.right; anchors.leftMargin: theme.space(5)
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: theme.space(1)
                        Label {
                            width: parent.width
                            text: root.seriesCount > 0
                                ? words.t("onboarding-ready-library-series", { count: root.sources.length, series: root.seriesCount })
                                : words.t("onboarding-ready-library-scanning", { count: root.sources.length })
                            role: "title"
                            font.pointSize: theme.typeLarge * 1.15
                            wrapMode: Text.WordWrap
                        }
                        Label {
                            width: parent.width
                            text: root.sources.length > 0 ? root.sources[0].path : ""
                            font.pointSize: theme.typeSmall
                            color: theme.textDim
                            elide: Text.ElideMiddle
                        }
                    }
                }
            }

            // Unified 4-row summary ledger: every choice aligned cleanly, click any row to adjust
            Tile {
                width: parent.width
                padding: root.narrow ? theme.space(3) : theme.space(4)
                height: ledger.implicitHeight + padding * 2
                Column {
                    id: ledger
                    width: parent.width
                    spacing: theme.space(1)

                    component SummaryRow: Item {
                        id: sItem
                        property int targetStep: 1
                        property string iconGlyph: ""
                        property color tint: theme.accent
                        property bool configured: false
                        property string titleText: ""
                        property string detailText: ""
                        property string pillText: ""
                        property color pillTint: tint
                        width: parent ? parent.width : 0
                        height: Math.max(theme.space(14), sWords.implicitHeight + theme.space(4))
                        Rectangle {
                            anchors.fill: parent
                            radius: theme.radiusMd
                            color: Qt.rgba(theme.raised.r, theme.raised.g, theme.raised.b, sMouse.containsMouse ? 0.7 : 0)
                            Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                        }
                        Badge {
                            id: sBadge
                            x: theme.space(2.5)
                            anchors.verticalCenter: parent.verticalCenter
                            box: theme.space(9)
                            glyph: sItem.iconGlyph
                            accentColor: sItem.tint
                            checked: sItem.configured
                            on: sItem.configured
                        }
                        Column {
                            id: sWords
                            anchors.left: sBadge.right; anchors.leftMargin: theme.space(3.5)
                            anchors.right: sRight.left; anchors.rightMargin: theme.space(3)
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(0.5)
                            Label { width: parent.width; text: sItem.titleText; role: "title"; font.pointSize: theme.typeNormal * 1.05; elide: Text.ElideRight }
                            Label { width: parent.width; text: sItem.detailText; font.pointSize: theme.typeSmall; color: theme.textDim; elide: Text.ElideRight }
                        }
                        Row {
                            id: sRight
                            anchors.right: parent.right; anchors.rightMargin: theme.space(2.5)
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(2.5)
                            // Configured/active state: crisp tinted dot + subtle tinted badge;
                            // Unconfigured ("Later"): clean bare muted text, never a dead dark oval.
                            Rectangle {
                                visible: sItem.pillText !== "" && (sItem.configured || sItem.targetStep === 3)
                                anchors.verticalCenter: parent.verticalCenter
                                height: theme.space(6.5); width: sPillRow.implicitWidth + theme.space(4); radius: theme.radiusSm
                                color: Qt.rgba(sItem.pillTint.r, sItem.pillTint.g, sItem.pillTint.b, theme.dark ? 0.14 : 0.10)
                                Row {
                                    id: sPillRow
                                    anchors.centerIn: parent
                                    spacing: theme.space(1.5)
                                    Rectangle { anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; radius: 3; color: sItem.pillTint }
                                    Label { anchors.verticalCenter: parent.verticalCenter; text: sItem.pillText; font.pointSize: theme.typeSmall; font.weight: Font.DemiBold; color: sItem.pillTint }
                                }
                            }
                            Label {
                                visible: sItem.pillText !== "" && !sItem.configured && sItem.targetStep !== 3
                                anchors.verticalCenter: parent.verticalCenter
                                text: sItem.pillText
                                role: "ui"
                                font.pointSize: theme.typeSmall
                                color: sMouse.containsMouse ? theme.textDim : theme.textFaint
                                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                            }
                            Icon {
                                anchors.verticalCenter: parent.verticalCenter
                                glyph: "chevron-right"
                                size: theme.space(4)
                                color: sMouse.containsMouse ? theme.text : theme.textFaint
                                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                            }
                        }
                        MouseArea {
                            id: sMouse
                            objectName: "onboarding-later-" + sItem.targetStep
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.step = sItem.targetStep
                        }
                    }

                    SummaryRow {
                        readonly property bool libBusy: root.scanJob !== null || settling.running
                        targetStep: 1
                        iconGlyph: "folder-open"
                        tint: (root.sources.length > 0 && root.seriesCount === 0 && !libBusy && !root.starterOnly) ? theme.orange : theme.green
                        configured: root.sources.length > 0
                        titleText: words.t("onboarding-ready-library")
                        detailText: root.sources.length === 0 ? words.t("onboarding-ready-library-none")
                            : root.seriesCount > 0 ? words.t("onboarding-ready-library-series", { count: root.sources.length, series: root.seriesCount })
                            : libBusy ? words.t("onboarding-ready-library-scanning", { count: root.sources.length })
                            : words.t("onboarding-ready-library-empty", { count: root.sources.length })
                        pillText: root.sources.length === 0 ? words.t("onboarding-step-later")
                            : root.seriesCount > 0 ? root.seriesCount + ""
                            : libBusy ? "..." : "0" // i18n: none
                    }
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    SummaryRow {
                        targetStep: 2
                        iconGlyph: "user-check"
                        tint: root.anilist.connected === true ? "#02A9FF" : root.mal.connected === true ? "#2E51A2" : theme.blue
                        configured: root.tracked
                        titleText: words.t("onboarding-ready-lists")
                        detailText: root.anilist.connected === true ? words.t("onboarding-ready-lists-as", { tracker: "AniList", user: root.anilist.username || "?" })
                            : root.mal.connected === true ? words.t("onboarding-ready-lists-as", { tracker: "MyAnimeList", user: root.mal.username || "?" })
                            : words.t("onboarding-ready-lists-none")
                        pillText: root.anilist.connected === true ? "AniList" : root.mal.connected === true ? "MyAnimeList" : words.t("onboarding-step-later") // i18n: none
                    }
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    SummaryRow {
                        targetStep: 3
                        iconGlyph: root.torrentMode === "None" ? "folder-open" : root.torrentMode === "Existing" ? "hard-drive" : "download"
                        tint: readyCol.dlTint
                        configured: root.downloadsReady
                        titleText: words.t("onboarding-ready-downloads")
                        detailText: root.torrentMode === "None" ? words.t("onboarding-ready-downloads-none")
                            : words.t("onboarding-ready-downloads-state", { sources: root.endpointCount, client: root.torrentMode === "Existing" ? "own" : "bundled",
                                next: root.downloadsReady ? "ready" : root.torrentMode === "Existing" ? "opens" : "sources" })
                        pillText: root.torrentMode === "None" ? words.t("onboarding-pipe-client-none")
                            : root.torrentMode === "Existing" ? words.t("onboarding-pipe-client-existing")
                            : words.t("onboarding-pipe-client-auto")
                    }
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    SummaryRow {
                        targetStep: 4
                        iconGlyph: "users"
                        tint: theme.cyan
                        configured: readyCol.effectiveRoomName !== ""
                        titleText: words.t("onboarding-ready-together")
                        detailText: readyCol.effectiveRoomName !== "" ? words.t("onboarding-ready-together-as", { name: readyCol.effectiveRoomName }) : words.t("onboarding-ready-together-none")
                        pillText: readyCol.effectiveRoomName !== "" ? readyCol.effectiveRoomName : words.t("onboarding-step-later")
                    }
                }
            }
        }
    }
}
