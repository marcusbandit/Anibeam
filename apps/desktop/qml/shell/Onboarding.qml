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
    function hasLibrary() { var r = Door.listSources(); return !r.error && r.reply.sources.length > 0 }
    function open(at) {
        step = at || 0
        skipped = ({})
        reload()
        var d = Door.getDownloads()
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
        if (torrentMode === "Existing") frame.go("settings", { tab: "downloads" })
        else if (sources.length > 0 && !starterOnly) frame.go("library")
        frame.focusPage(root)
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
        var r = Door.listSources()
        if (!r.error) sources = r.reply.sources
        var e = Door.call("ListRepoEndpoints", {})
        if (e && e.kind === "EndpointCatalog") endpointCount = e.reply.catalog.installed.length
        var l = Door.listLibrary("All", "", "Alpha", "Asc", false)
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
        function onScanFinished(s, a, c, r) { debounce.restart() }
        function onSeriesChanged(c) { debounce.restart() }
    }
    function addFolder(path) {
        var r = Door.addSource(path)
        if (r.error) { frame.fail(r.error); return false }
        settling.restart()
        reload()
        return true
    }
    function removeFolder(id, path) {
        var r = Door.removeSource(id)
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
        var d = Door.getDownloads()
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

        // Wide layout: 3-phase vertical sidebar — Intro (Welcome), 4 Setup actions with live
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
                    checked: srow.passed && !srow.wasSkipped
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
                        Rectangle {
                            anchors.right: parent.right; anchors.rightMargin: theme.space(2)
                            anchors.verticalCenter: parent.verticalCenter
                            height: theme.space(5); width: progLbl.implicitWidth + theme.space(2.5); radius: height / 2
                            color: sideWide.doneCount === 4 ? Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.16) : theme.tileSunken
                            Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                            border.width: 1; border.color: sideWide.doneCount === 4 ? Qt.rgba(theme.green.r, theme.green.g, theme.green.b, 0.45) : theme.line
                            Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                            Label {
                                id: progLbl
                                anchors.centerIn: parent
                                text: sideWide.doneCount + " / 4" // i18n: none
                                role: "figure"
                                font.pointSize: theme.typeSmall * 0.92
                                color: sideWide.doneCount === 4 ? theme.green : theme.textDim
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

            // The library step's poster shelf grows into the whole stage once folders are added;
            // Welcome owns its own editorial hero + CTA; every other step is head over pane.
            readonly property bool fills: root.step === 1 && root.sources.length > 0
            // Keep content in a centered editorial measure on 1440p/4K/ultrawide monitors so
            // rows, previews, and footer buttons never stretch across thousands of pixels.
            readonly property real maxW: body.fills ? theme.space(340) : theme.space(275)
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
                                root.laterCount === 0 ? words.t("onboarding-title-ready") : words.t("onboarding-title-later", { count: root.laterCount })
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
    readonly property int laterCount: (sources.length === 0 ? 1 : 0) + (tracked ? 0 : 1) + (downloadsReady ? 0 : 1) + (roomName === "" ? 1 : 0)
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
                                source: "qrc:/qt/qml/com/marcusrosado/Anibeam/assets/" + (Theme.appIcon === "dark" ? "icon-dark.png" : Shell.defaultIcon)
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

                    // Hero CTA row: secondary on left, primary on right — consistent across every step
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
                                                        source: "qrc:/qt/qml/com/marcusrosado/Anibeam/assets/icons/anilist-brand.svg"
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

    // ---- The library: the folder, then what the scan found, posters and all
    Component {
        id: libraryPane
        Item {
            implicitHeight: root.sources.length === 0 ? chooseTile.height : libraryRoot.height
            // Nothing chosen yet: visual Folder -> Poster Shelf transformation diagram + one
            // unmistakable Choose folder CTA (shows what picking a folder does with zero prose)
            Tile {
                id: chooseTile
                objectName: "onboarding-choose"
                visible: root.sources.length === 0
                dashed: 1
                borderColor: theme.lineStrong
                width: parent.width
                padding: root.narrow ? theme.space(5) : theme.space(8)
                height: Math.max(chooseCol.implicitHeight + padding * 2, Math.min(theme.space(104), Math.max(0, stage.height - head.height - block.spacing)))
                clip: true
                Rectangle {
                    anchors.fill: parent; anchors.margins: -chooseTile.padding + 1
                    radius: Math.max(0, chooseTile.radius - 1)
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, theme.dark ? 0.11 : 0.07) }
                        GradientStop { position: 0.72; color: "transparent" }
                    }
                }
                Column {
                    id: chooseCol
                    width: parent.width
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: root.tight ? theme.space(5) : theme.space(7)

                    // Visual transformation: local folder tree -> rich anime poster shelf
                    Row {
                        id: transformDiagram
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: root.narrow ? theme.space(3) : theme.space(6)
                        readonly property bool compactDiagram: chooseCol.width < theme.space(135)

                        // Left: mini folder tree card
                        Corner {
                            visible: !transformDiagram.compactDiagram
                            anchors.verticalCenter: parent.verticalCenter
                            width: theme.space(58)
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
                                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "folder-open"; size: theme.space(4.5); color: theme.cyan }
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

                        // Center arrow
                        Icon {
                            visible: !transformDiagram.compactDiagram
                            anchors.verticalCenter: parent.verticalCenter
                            glyph: "arrow-right"
                            size: theme.space(6)
                            color: theme.cyan
                        }

                        // Right: true 1:1.45 anime poster cards with EpisodeCubes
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
                                    width: root.narrow ? theme.space(26) : theme.space(32)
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
                                        EpisodeCubes { width: parent.width; height: theme.space(5); codes: modelData.cubes; cubeSize: theme.space(1.7); maxRows: 2 }
                                    }
                                }
                            }
                        }
                    }

                    Button {
                        anchors.horizontalCenter: parent.horizontalCenter
                        objectName: "onboarding-add-folder"
                        msg: "onboarding-choose-folder-button"
                        icon: "folder-open"
                        primary: true
                        large: !root.narrow
                        onClicked: folderDialog.open()
                    }
                }
            }
            // Chosen: the folders, the scan as it runs, and the posters it found
            Column {
                id: libraryRoot
                visible: root.sources.length > 0
                width: parent.width
                height: parent.height
                spacing: theme.grout
                Tile {
                    id: folderTile
                    width: parent.width
                    padding: root.narrow ? theme.space(4) : theme.space(5)
                    height: folders.implicitHeight + padding * 2
                    Column {
                        id: folders
                        width: parent.width
                        spacing: theme.space(3)
                        Repeater {
                            model: root.sources
                            Item {
                                required property var modelData
                                width: parent.width
                                height: Math.max(folderRowLeft.implicitHeight, removeFolderBtn.height)
                                Row {
                                    id: folderRowLeft
                                    anchors.left: parent.left
                                    anchors.right: removeFolderBtn.left
                                    anchors.rightMargin: theme.space(3)
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: theme.space(3)
                                    Icon { id: fIcon; glyph: "folder"; color: theme.textDim; anchors.verticalCenter: parent.verticalCenter }
                                    Label { width: Math.max(0, parent.width - fIcon.width - parent.spacing); text: modelData.path; elide: Text.ElideMiddle; anchors.verticalCenter: parent.verticalCenter }
                                }
                                Button {
                                    id: removeFolderBtn
                                    objectName: "onboarding-remove-folder-" + modelData.id
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    msg: "action-remove"
                                    icon: "trash-2"
                                    flat: true
                                    small: true
                                    onClicked: root.removeFolder(modelData.id, modelData.path)
                                }
                            }
                        }
                        Item {
                            id: scanBar
                            width: parent.width
                            readonly property bool stackAction: width < theme.space(115)
                            height: stackAction ? scanStatus.implicitHeight + theme.space(2.5) + addMore.height : Math.max(scanStatus.implicitHeight, addMore.height)
                            Row {
                                id: scanStatus
                                x: 0
                                y: scanBar.stackAction ? 0 : Math.round((scanBar.height - implicitHeight) / 2)
                                width: scanBar.stackAction ? scanBar.width : Math.max(0, scanBar.width - addMore.width - theme.space(3))
                                spacing: theme.space(3)
                                Icon {
                                    id: spin
                                    readonly property bool busy: root.scanJob !== null || settling.running
                                    glyph: busy ? "loader-circle" : "circle-check"
                                    color: busy ? theme.textDim : theme.green
                                    anchors.verticalCenter: parent.verticalCenter
                                    RotationAnimator on rotation { running: spin.busy; from: 0; to: 360; duration: 1000; loops: Animation.Infinite }
                                }
                                Label {
                                    objectName: "onboarding-scan-line"
                                    width: Math.max(0, parent.width - spin.width - parent.spacing)
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: root.scanLine
                                    color: theme.textDim
                                    wrapMode: scanBar.stackAction ? Text.WordWrap : Text.NoWrap
                                    elide: scanBar.stackAction ? Text.ElideNone : Text.ElideRight
                                }
                            }
                            Button {
                                id: addMore
                                x: scanBar.stackAction ? 0 : scanBar.width - width
                                y: scanBar.stackAction ? scanStatus.implicitHeight + theme.space(2.5) : Math.round((scanBar.height - height) / 2)
                                msg: "onboarding-add-another"; icon: "folder-plus"; small: true
                                onClicked: folderDialog.open()
                            }
                        }
                        Item {
                            id: scanBgNote
                            readonly property bool shown: spin.busy && root.seriesCount > 5
                            width: parent.width
                            height: shown ? scanBgLabel.implicitHeight : 0
                            opacity: shown ? 1 : 0
                            visible: height > 0.5 || opacity > 0.01
                            clip: true
                            Behavior on height { NumberAnimation { duration: theme.reducedMotion ? 0 : theme.motionNormal; easing.type: Easing.OutCubic } }
                            Behavior on opacity { NumberAnimation { duration: theme.reducedMotion ? 0 : theme.motionNormal; easing.type: Easing.OutCubic } }
                            Label {
                                id: scanBgLabel
                                x: spin.width + theme.space(3)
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
                // The payoff: the library as it starts to look. Whole rows only: when more
                // series came in than fit, the last tile counts the rest instead of one
                // orphan sitting on a row of its own.
                Item {
                    id: shelf
                    width: parent.width
                    height: Math.max(0, libraryRoot.height - folderTile.height - theme.grout)
                    readonly property int n: root.shelfCards.length
                    // The biggest tile that fits every series in whole rows, between a floor a
                    // title still reads at and a ceiling past which a poster is a hero, not a
                    // shelf. A library too big for the floor fills the rows it can and counts
                    // the rest on its last tile.
                    readonly property var fit: {
                        var g = theme.grout, minW = theme.space(30), maxW = theme.space(64), best = null
                        for (var r = 1; r <= 8 && n > 0; r++) {
                            var c = Math.ceil(n / r)
                            // As wide as the row allows and as tall as the rows allow, so a
                            // short library grows into the stage instead of one thin row
                            var w = Math.min(maxW, (width - g * (c - 1)) / c, ((height - (r - 1) * g) / r - 1) / 1.45)
                            if (w < minW) continue
                            if (!best || w > best.w) best = { c: c, w: w, shown: n }
                        }
                        if (best) return best
                        var cc = Math.max(1, Math.floor((width + g) / (minW + g)))
                        var ww = (width - g * (cc - 1)) / cc
                        var rr = Math.max(1, Math.floor((height + g) / (Math.round(ww * 1.45) + g)))
                        return { c: cc, w: ww, shown: Math.min(n, cc * rr) }
                    }
                    readonly property int count: fit.c
                    readonly property real cardW: fit.w
                    readonly property real cardH: Math.round(cardW * 1.45)
                    readonly property int shown: fit.shown
                    readonly property int rest: n - shown
                    clip: true
                    // Empty folder / starter folder placeholder so the stage never looks like a blank void
                    Tile {
                        visible: shelf.n === 0
                        width: parent.width
                        height: Math.min(parent.height, theme.space(84))
                        padding: root.narrow ? theme.space(5) : theme.space(7)
                        clip: true
                        Rectangle {
                            anchors.fill: parent; anchors.margins: -parent.padding + 1
                            radius: Math.max(0, parent.radius - 1)
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, theme.dark ? 0.08 : 0.05) }
                                GradientStop { position: 0.75; color: "transparent" }
                            }
                        }
                        Column {
                            anchors.centerIn: parent
                            width: Math.min(parent.width, theme.space(120))
                            spacing: theme.space(4)
                            Row {
                                anchors.horizontalCenter: parent.horizontalCenter
                                spacing: theme.space(3)
                                opacity: 0.45
                                Repeater {
                                    model: [
                                        { c: "#1e3048", cubes: "wwwwwwwwdddd" },
                                        { c: "#322246", cubes: "wwwwwwwwwwww" },
                                        { c: "#3a291e", cubes: "wwwwddtggggg" }
                                    ]
                                    Corner {
                                        required property var modelData
                                        width: root.narrow ? theme.space(18) : theme.space(24)
                                        height: Math.round(width * 1.38)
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
                                text: root.scanLine
                                color: theme.textDim
                                wrapMode: Text.WordWrap
                            }
                        }
                    }
                    Grid {
                        columns: shelf.count
                        spacing: theme.grout
                        Repeater {
                            model: root.shelfCards.slice(0, shelf.shown)
                            Corner {
                                id: card
                                required property var modelData
                                required property int index
                                readonly property string path: modelData.poster || ""
                                readonly property bool more: shelf.rest > 0 && index === shelf.shown - 1
                                readonly property bool waiting: !more && fillItem === null
                                width: shelf.cardW; height: shelf.cardH
                                radius: theme.radiusTile
                                smoothing: theme.cornerSmoothing
                                color: waiting ? theme.tile : theme.raised
                                borderColor: theme.line; borderWidth: 1
                                fillItem: !more && path !== "" && art.status === Image.Ready ? art : null
                                Image {
                                    id: art
                                    visible: false
                                    anchors.fill: parent
                                    source: card.path !== "" ? "file://" + card.path : ""
                                    sourceSize: theme.posterDecodeSize
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }
                                // A poster on its way: a slow breath, and the title where a
                                // poster's title sits, not in the middle like an error
                                SequentialAnimation on opacity {
                                    running: card.waiting
                                    loops: Animation.Infinite
                                    NumberAnimation { from: 1; to: 0.55; duration: 900; easing.type: Easing.InOutSine }
                                    NumberAnimation { from: 0.55; to: 1; duration: 900; easing.type: Easing.InOutSine }
                                    onRunningChanged: if (!running) card.opacity = 1
                                }
                                Label {
                                    visible: card.waiting
                                    anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                                    anchors.margins: theme.space(4)
                                    text: card.modelData.title
                                    color: theme.textDim
                                    wrapMode: Text.Wrap
                                    maximumLineCount: 3
                                    elide: Text.ElideRight
                                }
                                Column {
                                    visible: card.more
                                    anchors.centerIn: parent
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: "+" + (shelf.rest + 1); role: "display"; font.pointSize: theme.typeHeading }
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; msg: "onboarding-shelf-more"; color: theme.textDim }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // ---- The list: first what it does, with a show from their own folder when there is
    // one, then the Accounts tab's own rows, so the flow and its states are the frame's
    Component {
        id: listsPane
        Column {
            spacing: root.tight ? theme.space(3) : theme.space(4)
            readonly property var show: {
                var cards = root.shelfCards
                for (var i = 0; i < cards.length; i++) if (cards[i].poster !== "") return cards[i]
                return cards.length ? cards[0] : null
            }
            Tile {
                id: listPreview
                objectName: "onboarding-list-preview"
                width: parent.width
                readonly property bool stackPreview: width < theme.space(135)
                padding: root.narrow ? theme.space(4) : (root.tight ? theme.space(4.5) : theme.space(5.5))
                height: stackPreview ? previewStacked.implicitHeight + padding * 2 : (root.tight ? theme.space(28) : theme.space(34))
                clip: true
                Rectangle {
                    anchors.fill: parent; anchors.margins: -listPreview.padding + 1
                    radius: Math.max(0, listPreview.radius - 1)
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, theme.dark ? 0.10 : 0.07) }
                        GradientStop { position: 0.75; color: "transparent" }
                    }
                }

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
            Tile {
                width: parent.width
                padding: root.narrow || root.tight ? theme.space(3.5) : theme.space(4.5)
                height: rows.implicitHeight + padding * 2
                Column {
                    id: rows
                    width: parent.width
                    spacing: theme.space(2)
                    TrackerRow { tracker: "Anilist"; account: root.anilist }
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    TrackerRow { tracker: "Mal"; account: root.mal }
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

    // ---- Watch together (#846): synced room preview (adapts copy to local-only vs downloads)
    // plus the display name input. Skipping leaves it empty; the room panel asks the first time.
    Component {
        id: togetherPane
        Column {
            id: together
            spacing: theme.grout
            readonly property string shown: root.typedName.trim() !== "" ? root.typedName.trim() : words.t("onboarding-together-you")
            readonly property bool hasName: root.typedName.trim() !== ""

            Tile {
                id: roomPreview
                objectName: "onboarding-room-preview"
                width: parent.width
                padding: root.narrow ? theme.space(4.5) : theme.space(6)
                height: previewCol.implicitHeight + padding * 2
                clip: true
                borderColor: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.35)
                Rectangle {
                    anchors.fill: parent; anchors.margins: -roomPreview.padding + 1
                    radius: Math.max(0, roomPreview.radius - 1)
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, theme.dark ? 0.14 : 0.09) }
                        GradientStop { position: 0.72; color: "transparent" }
                    }
                }

                Column {
                    id: previewCol
                    width: parent.width
                    spacing: theme.space(3.5)

                    // Top bar: episode + adaptive context tagline + live "In sync" pill
                    Item {
                        width: parent.width
                        height: Math.max(epHead.implicitHeight, syncPill.height)
                        Column {
                            id: epHead
                            anchors.left: parent.left; anchors.right: syncPill.left; anchors.rightMargin: theme.space(3)
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(0.75)
                            Label { width: parent.width; msg: "onboarding-together-episode"; role: "title"; font.pointSize: theme.typeLarge * 1.05; elide: Text.ElideRight }
                            Label {
                                width: parent.width
                                text: root.torrentMode === "None" ? words.t("onboarding-together-hint-local") : words.t("onboarding-together-hint-app")
                                font.pointSize: theme.typeSmall * 1.05
                                color: theme.textDim
                                wrapMode: Text.WordWrap
                            }
                        }
                        Rectangle {
                            id: syncPill
                            anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                            height: theme.space(7); width: syncPillRow.implicitWidth + theme.space(4); radius: height / 2
                            color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.16)
                            border.width: 1; border.color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.45)
                            Row {
                                id: syncPillRow
                                anchors.centerIn: parent
                                spacing: theme.space(1.5)
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: theme.space(1.75); height: width; radius: width / 2
                                    color: theme.cyan
                                    SequentialAnimation on opacity {
                                        running: !theme.reducedMotion
                                        loops: Animation.Infinite
                                        NumberAnimation { from: 1.0; to: 0.35; duration: 950; easing.type: Easing.InOutSine }
                                        NumberAnimation { from: 0.35; to: 1.0; duration: 950; easing.type: Easing.InOutSine }
                                    }
                                }
                                Label { anchors.verticalCenter: parent.verticalCenter; msg: "onboarding-together-in-sync"; font.pointSize: theme.typeSmall; font.weight: Font.DemiBold; color: theme.cyan }
                            }
                        }
                    }

                    // Live synced playback timeline strip
                    Row {
                        width: parent.width
                        spacing: theme.space(2.5)
                        Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "play"; size: theme.space(3.5); color: theme.cyan }
                        Item {
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(0, parent.width - theme.space(22))
                            height: theme.space(2)
                            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 4; radius: 2; color: theme.glassOf(0.14) }
                            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width * 0.52; height: 4; radius: 2; color: theme.cyan }
                        }
                        Label { anchors.verticalCenter: parent.verticalCenter; text: "12:04"; role: "figure"; font.pointSize: theme.typeSmall; color: theme.textDim } // i18n: none
                    }

                    // Friends watching together (live updates with your name)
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
                                height: theme.space(11)
                                radius: theme.radiusMd
                                color: person.modelData.me ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, theme.dark ? 0.10 : 0.07) : theme.tileSunken
                                border.width: 1
                                border.color: person.modelData.me ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.35) : theme.line
                                Row {
                                    anchors.left: parent.left; anchors.leftMargin: theme.space(3)
                                    anchors.right: statusChip.left; anchors.rightMargin: theme.space(2)
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: theme.space(2.5)
                                    clip: true
                                    Rectangle {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: theme.space(6.5); height: width; radius: width / 2
                                        color: person.modelData.me ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.22) : theme.glassOf(0.08)
                                        border.width: 1; border.color: person.modelData.me ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.5) : theme.line
                                        Label {
                                            anchors.centerIn: parent
                                            text: person.modelData.name.slice(0, 1).toUpperCase()
                                            font.pointSize: theme.typeSmall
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

            // The ask: what should we call you?
            Tile {
                id: nameTile
                objectName: "onboarding-room-name"
                width: parent.width
                readonly property bool stackName: width < theme.space(115)
                padding: root.narrow ? theme.space(4.5) : theme.space(6)
                height: (stackName ? nameWords.implicitHeight : Math.max(nameMarkWrap.height, nameWords.implicitHeight)) + padding * 2
                borderColor: together.hasName ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.5) : theme.line
                Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                Item {
                    id: nameMarkWrap
                    visible: !nameTile.stackName
                    anchors.verticalCenter: nameWords.verticalCenter
                    width: nameMark.width; height: nameMark.height
                    Rectangle {
                        anchors.centerIn: parent
                        width: nameMark.width + theme.space(3); height: width; radius: width / 2
                        color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.16)
                        opacity: together.hasName ? 1 : 0
                        scale: together.hasName ? 1 : 0.7
                        Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                        Behavior on scale { NumberAnimation { duration: theme.reducedMotion ? 0 : 220; easing.type: Easing.OutBack } }
                    }
                    Badge {
                        id: nameMark
                        glyph: "user-check"
                        accentColor: theme.cyan
                        on: together.hasName
                    }
                }
                Column {
                    id: nameWords
                    anchors.left: nameTile.stackName ? parent.left : nameMarkWrap.right
                    anchors.leftMargin: nameTile.stackName ? 0 : theme.space(5)
                    anchors.right: parent.right
                    spacing: theme.space(2)
                    Column {
                        width: parent.width
                        spacing: theme.space(0.5)
                        Label {
                            width: parent.width
                            msg: "onboarding-together-name"
                            role: "title"
                            font.pointSize: theme.typeLarge * (root.narrow ? 1.1 : 1.15)
                            wrapMode: Text.WordWrap
                        }
                        Label {
                            width: parent.width
                            msg: "onboarding-together-name-sub"
                            font.pointSize: theme.typeSmall
                            color: theme.textDim
                            wrapMode: Text.WordWrap
                        }
                    }
                    Field {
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
        }
    }

    // ---- Ready: dynamic, personalized summary of everything chosen so far, with tailored
    // live previews per card (mini poster strip, colored tracker badge, download mode cubes,
    // and cyan room avatar) and one-click jump back to tweak any step.
    Component {
        id: readyPane
        Grid {
            id: summary
            spacing: theme.grout
            columns: width >= theme.space(125) ? 2 : 1
            readonly property real cell: (width - spacing * (columns - 1)) / columns
            readonly property real tallest: Math.max(libCard.need, listCard.need, dlCard.need, roomCard.need)
            readonly property var readyPosters: root.shelfCards.filter(function(c) { return c.poster !== "" }).slice(0, 4)
            readonly property string effectiveRoomName: root.roomName !== "" ? root.roomName : root.typedName.trim()
            readonly property color dlTint: root.torrentMode === "None" ? theme.green : root.torrentMode === "Existing" ? theme.blue : theme.purple

            // 1. Library card (green identity + live mini poster strip when populated)
            Tile {
                id: libCard
                readonly property bool ok: root.sources.length > 0
                readonly property real need: libCol.implicitHeight + padding * 2
                width: summary.cell
                height: summary.columns === 1 ? need : Math.max(need, summary.tallest)
                padding: root.narrow ? theme.space(4.5) : theme.space(5.5)
                clip: true
                raised: libMouse.containsMouse
                borderColor: ok ? Qt.rgba(theme.green.r, theme.green.g, theme.green.b, libMouse.containsMouse ? 0.65 : 0.4) : libMouse.containsMouse ? theme.lineStrong : theme.line
                Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                Rectangle {
                    anchors.fill: parent; anchors.margins: -libCard.padding + 1; radius: Math.max(0, libCard.radius - 1)
                    opacity: libCard.ok ? 1 : 0
                    Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(theme.green.r, theme.green.g, theme.green.b, theme.dark ? 0.14 : 0.09) }
                        GradientStop { position: 0.72; color: "transparent" }
                    }
                }
                Column {
                    id: libCol
                    width: parent.width
                    spacing: theme.space(3.5)
                    Row {
                        width: parent.width; spacing: theme.space(3)
                        Badge { anchors.verticalCenter: parent.verticalCenter; box: theme.space(9); glyph: "folder-open"; accentColor: theme.green; checked: libCard.ok; on: libCard.ok }
                        Column {
                            width: Math.max(0, parent.width - theme.space(12))
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(0.5)
                            Label { width: parent.width; msg: "onboarding-ready-library"; role: "title"; font.pointSize: theme.typeLarge * 1.08; elide: Text.ElideRight }
                            Label {
                                width: parent.width
                                text: root.sources.length === 0 ? words.t("onboarding-ready-library-none")
                                    : root.seriesCount > 0 ? words.t("onboarding-ready-library-series", { count: root.sources.length, series: root.seriesCount })
                                    : root.starterOnly ? words.t("onboarding-ready-library-empty", { count: root.sources.length })
                                    : words.t("onboarding-ready-library-scanning", { count: root.sources.length })
                                font.pointSize: theme.typeSmall * 1.05; color: theme.textDim; wrapMode: Text.WordWrap
                            }
                        }
                    }
                    // Dynamic mini poster strip from their actual library
                    Row {
                        visible: summary.readyPosters.length > 0
                        spacing: theme.space(2)
                        Repeater {
                            model: summary.readyPosters
                            Corner {
                                required property var modelData
                                height: theme.space(16); width: Math.round(height / 1.45)
                                radius: theme.radiusSm; color: theme.tileSunken
                                borderColor: theme.lineStrong; borderWidth: 1
                                fillItem: pImg.status === Image.Ready ? pImg : null
                                Image { id: pImg; visible: false; anchors.fill: parent; source: "file://" + modelData.poster; sourceSize: Qt.size(96, 140); fillMode: Image.PreserveAspectCrop; asynchronous: true }
                            }
                        }
                    }
                    // Folder path pill when added but posters not yet fetched
                    Rectangle {
                        visible: libCard.ok && summary.readyPosters.length === 0
                        width: parent.width; height: theme.space(8.5); radius: theme.radiusMd
                        color: theme.tileSunken; border.width: 1; border.color: theme.line
                        Row {
                            anchors.fill: parent; anchors.leftMargin: theme.space(3); anchors.rightMargin: theme.space(3); spacing: theme.space(2)
                            Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "folder"; size: theme.space(3.5); color: theme.green }
                            Label { anchors.verticalCenter: parent.verticalCenter; width: Math.max(0, parent.width - theme.space(6)); text: root.sources.length > 0 ? root.sources[0].path : ""; font.pointSize: theme.typeSmall; color: theme.textDim; elide: Text.ElideMiddle }
                        }
                    }
                    Button { visible: !libCard.ok; objectName: "onboarding-later-1"; msg: "onboarding-ready-set-up"; icon: "arrow-right"; small: true; onClicked: root.step = 1 }
                }
                MouseArea { id: libMouse; anchors.fill: parent; anchors.margins: -libCard.padding; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; z: -1; onClicked: root.step = 1 }
            }

            // 2. Your list card (AniList / MyAnimeList brand badge preview)
            Tile {
                id: listCard
                readonly property bool ok: root.tracked
                readonly property color brandTint: root.anilist.connected === true ? "#02A9FF" : root.mal.connected === true ? "#2E51A2" : theme.blue
                readonly property real need: listCol.implicitHeight + padding * 2
                width: summary.cell
                height: summary.columns === 1 ? need : Math.max(need, summary.tallest)
                padding: root.narrow ? theme.space(4.5) : theme.space(5.5)
                clip: true
                raised: listMouse.containsMouse
                borderColor: ok ? Qt.rgba(brandTint.r, brandTint.g, brandTint.b, listMouse.containsMouse ? 0.65 : 0.45) : listMouse.containsMouse ? theme.lineStrong : theme.line
                Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                Rectangle {
                    anchors.fill: parent; anchors.margins: -listCard.padding + 1; radius: Math.max(0, listCard.radius - 1)
                    opacity: listCard.ok ? 1 : 0
                    Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(listCard.brandTint.r, listCard.brandTint.g, listCard.brandTint.b, theme.dark ? 0.16 : 0.10) }
                        GradientStop { position: 0.72; color: "transparent" }
                    }
                }
                Column {
                    id: listCol
                    width: parent.width
                    spacing: theme.space(3.5)
                    Row {
                        width: parent.width; spacing: theme.space(3)
                        Badge { anchors.verticalCenter: parent.verticalCenter; box: theme.space(9); glyph: "user-check"; accentColor: listCard.brandTint; checked: listCard.ok; on: listCard.ok }
                        Column {
                            width: Math.max(0, parent.width - theme.space(12))
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(0.5)
                            Label { width: parent.width; msg: "onboarding-ready-lists"; role: "title"; font.pointSize: theme.typeLarge * 1.08; elide: Text.ElideRight }
                            Label {
                                width: parent.width
                                text: root.anilist.connected === true ? words.t("onboarding-ready-lists-as", { tracker: "AniList", user: root.anilist.username || "?" })
                                    : root.mal.connected === true ? words.t("onboarding-ready-lists-as", { tracker: "MyAnimeList", user: root.mal.username || "?" })
                                    : words.t("onboarding-ready-lists-none")
                                font.pointSize: theme.typeSmall * 1.05; color: theme.textDim; wrapMode: Text.WordWrap
                            }
                        }
                    }
                    // Branded tracker pill when connected, or dual quiet brand badges + Set up now
                    Row {
                        spacing: theme.space(2)
                        Corner {
                            visible: !listCard.ok || root.anilist.connected === true
                            width: theme.space(8); height: width; radius: theme.radiusSm; smoothing: theme.cornerSmoothing
                            color: "#0B1622"; opacity: root.anilist.connected === true ? 1 : 0.45
                            borderColor: root.anilist.connected === true ? "#02A9FF" : theme.line; borderWidth: 1
                            Image { anchors.centerIn: parent; source: "qrc:/qt/qml/com/marcusrosado/Anibeam/assets/icons/anilist-brand.svg"; width: theme.space(5); height: width; sourceSize: Qt.size(48, 48); fillMode: Image.PreserveAspectFit; smooth: true }
                        }
                        Corner {
                            visible: !listCard.ok || root.mal.connected === true
                            width: theme.space(8); height: width; radius: theme.radiusSm; smoothing: theme.cornerSmoothing
                            color: "#2E51A2"; opacity: root.mal.connected === true ? 1 : 0.45
                            borderColor: root.mal.connected === true ? theme.accent : theme.line; borderWidth: 1
                            Icon { anchors.centerIn: parent; glyph: "myanimelist"; size: theme.space(5.5); color: "#FFFFFF" }
                        }
                        Button { visible: !listCard.ok; anchors.verticalCenter: parent.verticalCenter; objectName: "onboarding-later-2"; msg: "onboarding-ready-set-up"; icon: "arrow-right"; small: true; onClicked: root.step = 2 }
                    }
                }
                MouseArea { id: listMouse; anchors.fill: parent; anchors.margins: -listCard.padding; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; z: -1; onClicked: root.step = 2 }
            }

            // 3. Downloads card (chromatic mode identity + live EpisodeCubes)
            Tile {
                id: dlCard
                readonly property bool ok: root.downloadsReady
                readonly property bool offers: !ok && root.torrentMode !== "Existing"
                readonly property real need: dlReadyCol.implicitHeight + padding * 2
                width: summary.cell
                height: summary.columns === 1 ? need : Math.max(need, summary.tallest)
                padding: root.narrow ? theme.space(4.5) : theme.space(5.5)
                clip: true
                raised: dlMouse.containsMouse
                borderColor: ok ? Qt.rgba(summary.dlTint.r, summary.dlTint.g, summary.dlTint.b, dlMouse.containsMouse ? 0.65 : 0.42) : dlMouse.containsMouse ? theme.lineStrong : theme.line
                Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                Rectangle {
                    anchors.fill: parent; anchors.margins: -dlCard.padding + 1; radius: Math.max(0, dlCard.radius - 1)
                    opacity: dlCard.ok ? 1 : 0.4
                    Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(summary.dlTint.r, summary.dlTint.g, summary.dlTint.b, theme.dark ? 0.14 : 0.09) }
                        GradientStop { position: 0.72; color: "transparent" }
                    }
                }
                Column {
                    id: dlReadyCol
                    width: parent.width
                    spacing: theme.space(3.5)
                    Row {
                        width: parent.width; spacing: theme.space(3)
                        Badge {
                            anchors.verticalCenter: parent.verticalCenter
                            box: theme.space(9)
                            glyph: root.torrentMode === "None" ? "folder-open" : root.torrentMode === "Existing" ? "hard-drive" : "download"
                            accentColor: summary.dlTint
                            checked: dlCard.ok
                            on: true
                        }
                        Column {
                            width: Math.max(0, parent.width - theme.space(12))
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(0.5)
                            Label { width: parent.width; msg: "onboarding-ready-downloads"; role: "title"; font.pointSize: theme.typeLarge * 1.08; elide: Text.ElideRight }
                            Label {
                                width: parent.width
                                text: root.torrentMode === "None" ? words.t("onboarding-ready-downloads-none")
                                    : words.t("onboarding-ready-downloads-state", { sources: root.endpointCount, client: root.torrentMode === "Existing" ? "own" : "bundled",
                                        next: root.downloadsReady ? "ready" : root.torrentMode === "Existing" ? "opens" : "sources" })
                                font.pointSize: theme.typeSmall * 1.05; color: theme.textDim; wrapMode: Text.WordWrap
                            }
                        }
                    }
                    Row {
                        spacing: theme.space(2.5)
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            height: theme.space(7); width: dlModeRow.implicitWidth + theme.space(3.5); radius: height / 2
                            color: Qt.rgba(summary.dlTint.r, summary.dlTint.g, summary.dlTint.b, 0.16)
                            border.width: 1; border.color: Qt.rgba(summary.dlTint.r, summary.dlTint.g, summary.dlTint.b, 0.4)
                            Row {
                                id: dlModeRow
                                anchors.centerIn: parent; spacing: theme.space(2)
                                Label {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: root.torrentMode === "None" ? words.t("onboarding-pipe-client-none")
                                        : root.torrentMode === "Existing" ? words.t("onboarding-pipe-client-existing")
                                        : words.t("onboarding-pipe-client-auto")
                                    font.pointSize: theme.typeSmall; font.weight: Font.DemiBold; color: summary.dlTint
                                }
                                EpisodeCubes { anchors.verticalCenter: parent.verticalCenter; width: theme.space(14); height: theme.space(2.5); codes: root.torrentMode === "None" ? "wwwwg" : "wwttg"; cubeSize: theme.space(2); maxRows: 1 }
                            }
                        }
                        Button { visible: dlCard.offers; anchors.verticalCenter: parent.verticalCenter; objectName: "onboarding-later-3"; msg: "onboarding-ready-set-up"; icon: "arrow-right"; small: true; onClicked: root.step = 3 }
                    }
                }
                MouseArea { id: dlMouse; anchors.fill: parent; anchors.margins: -dlCard.padding; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; z: -1; onClicked: root.step = 3 }
            }

            // 4. Watch together card (cyan avatar pill when display name is set)
            Tile {
                id: roomCard
                readonly property bool ok: summary.effectiveRoomName !== ""
                readonly property real need: roomReadyCol.implicitHeight + padding * 2
                width: summary.cell
                height: summary.columns === 1 ? need : Math.max(need, summary.tallest)
                padding: root.narrow ? theme.space(4.5) : theme.space(5.5)
                clip: true
                raised: roomMouse.containsMouse
                borderColor: ok ? Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, roomMouse.containsMouse ? 0.65 : 0.42) : roomMouse.containsMouse ? theme.lineStrong : theme.line
                Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: Easing.OutCubic } }
                Rectangle {
                    anchors.fill: parent; anchors.margins: -roomCard.padding + 1; radius: Math.max(0, roomCard.radius - 1)
                    opacity: roomCard.ok ? 1 : 0
                    Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.OutCubic } }
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, theme.dark ? 0.14 : 0.09) }
                        GradientStop { position: 0.72; color: "transparent" }
                    }
                }
                Column {
                    id: roomReadyCol
                    width: parent.width
                    spacing: theme.space(3.5)
                    Row {
                        width: parent.width; spacing: theme.space(3)
                        Badge { anchors.verticalCenter: parent.verticalCenter; box: theme.space(9); glyph: "users"; accentColor: theme.cyan; checked: roomCard.ok; on: roomCard.ok }
                        Column {
                            width: Math.max(0, parent.width - theme.space(12))
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(0.5)
                            Label { width: parent.width; msg: "onboarding-ready-together"; role: "title"; font.pointSize: theme.typeLarge * 1.08; elide: Text.ElideRight }
                            Label {
                                width: parent.width
                                text: roomCard.ok ? words.t("onboarding-ready-together-as", { name: summary.effectiveRoomName }) : words.t("onboarding-ready-together-none")
                                font.pointSize: theme.typeSmall * 1.05; color: theme.textDim; wrapMode: Text.WordWrap
                            }
                        }
                    }
                    // Cyan avatar identity pill when set, else Set up now
                    Rectangle {
                        visible: roomCard.ok
                        height: theme.space(8); width: Math.min(parent.width, avRow.implicitWidth + theme.space(4)); radius: height / 2
                        color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.16)
                        border.width: 1; border.color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.45)
                        Row {
                            id: avRow
                            anchors.centerIn: parent; spacing: theme.space(2)
                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: theme.space(5.5); height: width; radius: width / 2
                                color: Qt.rgba(theme.cyan.r, theme.cyan.g, theme.cyan.b, 0.25)
                                Label { anchors.centerIn: parent; text: summary.effectiveRoomName.slice(0, 1).toUpperCase(); font.pointSize: theme.typeSmall * 0.9; font.weight: Font.DemiBold; color: theme.cyan }
                            }
                            Label { anchors.verticalCenter: parent.verticalCenter; text: summary.effectiveRoomName; font.pointSize: theme.typeSmall; font.weight: Font.DemiBold; color: theme.text }
                        }
                    }
                    Button { visible: !roomCard.ok; objectName: "onboarding-later-4"; msg: "onboarding-ready-set-up"; icon: "arrow-right"; small: true; onClicked: root.step = 4 }
                }
                MouseArea { id: roomMouse; anchors.fill: parent; anchors.margins: -roomCard.padding; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; z: -1; onClicked: root.step = 4 }
            }
        }
    }
}
