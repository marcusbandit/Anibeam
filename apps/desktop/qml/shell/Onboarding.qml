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
    readonly property int posterCount: shelfCards.filter(function(c) { return c.poster !== "" }).length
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
    FolderDialog {
        id: folderDialog
        title: words.t("onboarding-choose-folder")
        currentFolder: StandardPaths.writableLocation(StandardPaths.MoviesLocation)
        onAccepted: root.addFolder(Fmt.localPath(String(selectedFolder)))
    }

    // A step's mark, the same everywhere: a disc that smoothly morphs its icon into a
    // checkmark (and back) while fading its fill and edge into the accent.
    component Badge: Rectangle {
        id: bdg
        property string glyph: ""
        property bool on: false
        property bool checked: false
        // The current step and the done mark both take the accent
        readonly property color accentColor: theme.accentInk
        property real box: theme.space(12)
        // 0 = step icon, 1 = checkmark; drives icon morph, tint, and background fade together
        property real morph: checked ? 1 : 0
        Behavior on morph { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        // 0 = idle/done, 1 = active current step; adds subtle weight to the glyph
        property real active: on && !checked ? 1 : 0
        Behavior on active { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        width: box; height: box; radius: box / 2
        readonly property color idleFill: theme.alpha(accentColor, 0)
        readonly property color onFill: theme.accentSoft
        readonly property color baseFill: active > 0.001 ? theme.tone(idleFill, onFill, active) : idleFill
        readonly property color doneFill: theme.accentSoft
        readonly property color onEdge: theme.accentEdge
        readonly property color baseEdge: active > 0.001 ? theme.tone(theme.lineStrong, onEdge, active) : theme.lineStrong
        readonly property color doneEdge: theme.accentEdge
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
            color: bdg.accentColor
            opacity: bdg.morph
            visible: opacity > 0.01
            scale: theme.reducedMotion ? 1 : (0.55 + bdg.morph * 0.45)
            rotation: theme.reducedMotion ? 0 : ((1 - bdg.morph) * -32)
        }
    }
    // The face of one step or pick in a row of them: raised when on, half that under the
    // pointer, and an edge only when on
    component PillFace: Rectangle {
        property bool on: false
        property bool hovered: false
        property color edge: theme.lineStrong
        color: theme.alpha(theme.raised, on ? 1 : hovered ? 0.55 : 0)
        border.width: 1
        border.color: on ? edge : theme.alpha(theme.lineStrong, 0)
        Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
        Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
    }
    readonly property bool scanBusy: scanJob !== null || settling.running

    // The ground: the window's own colour, so nothing of the empty frame shows behind
    Rectangle { anchors.fill: parent; color: theme.bg }
    Blocker { anchors.fill: parent; scrim: false }

    // The steps go under the name where, centred, they would run into it or the language,
    // which depends on the words as well as the window. `narrow` and `tight` scale the
    // padding, the type and the cards for a slim or short window, `roomy` for a large one
    readonly property bool stacked: barBody.width / 2 < strip.need / 2 + Math.max(brand.width, tools.need) + theme.space(4)
    readonly property bool narrow: main.width < theme.space(140)
    readonly property bool tight: main.width < theme.space(185) || height < theme.space(165)
    readonly property bool roomy: main.width >= theme.space(320) && main.height >= theme.space(220)
    // How much bigger the folder's picture is drawn when there is room
    readonly property real grow: roomy ? 1.45 : 1

    // ---- The bar: the name, the three steps, the language and the way out
    Tile {
        id: bar
        objectName: "onboarding-steps"
        x: theme.grout; y: theme.grout
        width: parent.width - theme.grout * 2
        height: barBody.height + padding * 2
        padding: theme.space(4)
        Item {
            id: barBody
            width: parent.width
            height: root.stacked ? barTop + theme.space(3) + strip.height : barTop
            readonly property real barTop: Math.max(brand.height, tools.height, strip.height)
            Row {
                id: brand
                y: Math.round((barBody.barTop - height) / 2)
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
            Row {
                id: strip
                readonly property real cellW: (barBody.width - spacing * (root.steps.length - 1)) / root.steps.length
                x: root.stacked ? 0 : Math.round((barBody.width - width) / 2)
                y: root.stacked ? barBody.barTop + theme.space(3) : Math.round((barBody.barTop - height) / 2)
                spacing: theme.space(1.5)
                // The width the pills want with every word whole
                readonly property real need: {
                    var w = spacing * (pills.count - 1)
                    for (var i = 0; i < pills.count; i++) { var p = pills.itemAt(i); if (p) w += p.need }
                    return w
                }
                Repeater {
                    id: pills
                    model: root.steps
                    Item {
                        id: pill
                        required property var modelData
                        required property int index
                        readonly property bool current: index === root.step
                        readonly property real need: pillBadge.width + pillRow.spacing + pillName.implicitWidth + theme.space(6)
                        width: root.stacked ? strip.cellW : need
                        height: theme.space(10)
                        PillFace { anchors.fill: parent; radius: theme.radiusMd; on: pill.current; hovered: pillMouse.containsMouse; edge: theme.accentEdge }
                        Row {
                            id: pillRow
                            anchors.centerIn: parent
                            spacing: theme.space(2)
                            Badge {
                                id: pillBadge
                                anchors.verticalCenter: parent.verticalCenter
                                box: theme.space(6.5)
                                on: pill.current
                                checked: pill.index < root.step && root.given(pill.modelData.key)
                                glyph: pill.modelData.icon
                            }
                            Label {
                                id: pillName
                                anchors.verticalCenter: parent.verticalCenter
                                width: root.stacked ? Math.min(implicitWidth, Math.max(0, pill.width - pillBadge.width - theme.space(6))) : implicitWidth
                                text: pill.modelData.label
                                role: "ui"
                                font.weight: theme.roleWeight(pill.current ? "title" : "ui")
                                color: pill.current || pillMouse.containsMouse ? theme.text : theme.textDim
                                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                                elide: Text.ElideRight
                            }
                        }
                        PressArea {
                            id: pillMouse
                            objectName: "onboarding-go-" + pill.modelData.key
                            ringRadius: theme.radiusMd
                            Accessible.name: pill.modelData.label
                            anchors.fill: parent
                            cursorShape: pill.current ? Qt.ArrowCursor : Qt.PointingHandCursor
                            onActivated: if (!pill.current) root.step = pill.index
                        }
                    }
                }
            }
            Row {
                id: tools
                anchors.right: parent.right
                y: Math.round((barBody.barTop - height) / 2)
                spacing: theme.space(2)
                // Skip setup counts on the last step too, so the bar never changes shape there
                readonly property real need: language.width + spacing + skipAll.implicitWidth
                Dropdown {
                    id: language
                    objectName: "onboarding-language"
                    anchors.verticalCenter: parent.verticalCenter
                    options: words.pickNames()
                    index: Math.max(0, words.pickCodes.indexOf(words.picked))
                    onPicked: function(i) { words.pick(words.pickCodes[i]) }
                }
                Button {
                    id: skipAll
                    objectName: "onboarding-skip-all"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !root.last
                    msg: "onboarding-skip-setup"
                    flat: true
                    onClicked: root.finish()
                }
            }
        }
    }

    // ---- The step
    Tile {
        id: main
        objectName: "onboarding-step"
        x: theme.grout
        y: bar.y + bar.height + theme.grout
        width: parent.width - theme.grout * 2
        height: parent.height - y - theme.grout
        padding: main.width < theme.space(135) ? theme.space(5) : main.width < theme.space(185) ? theme.space(8) : theme.space(12)

        FocusScope {
            id: body
            width: parent.width
            // The buttons stay near what they follow on a tall window
            height: Math.min(parent.height, theme.space(250))
            anchors.verticalCenter: parent.verticalCenter
            Keys.onReturnPressed: root.advance()
            Keys.onEnterPressed: root.advance()

            // A centred column, so nothing stretches across a wide monitor
            readonly property real maxW: theme.space(root.roomy ? 300 : 220)
            // A step taller than a small window scrolls rather than running under the buttons
            Flickable {
                id: stage
                width: parent.width
                anchors.top: parent.top
                anchors.bottom: foot.top
                anchors.bottomMargin: root.tight ? theme.space(4) : theme.space(8)
                clip: true
                contentWidth: width
                contentHeight: Math.max(height, block.height)
                interactive: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
                onContentHeightChanged: if (contentY > contentHeight - height) contentY = Math.max(0, contentHeight - height)
                WheelStep { flick: stage }

                Column {
                    id: block
                    width: Math.min(stage.width, body.maxW)
                    x: Math.round((stage.width - width) / 2)
                    y: Math.max(0, Math.round((stage.height - height) / 2))
                    spacing: root.narrow ? theme.space(5) : root.tight ? theme.space(7) : theme.space(10)
                    Label {
                        objectName: "onboarding-title"
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: root.steps[root.step].title
                        role: "display"
                        font.pointSize: root.roomy ? theme.typePage : theme.typeDisplay
                        wrapMode: Text.WordWrap
                        lineHeight: theme.lineTight
                    }
                    Loader {
                        width: parent.width
                        height: item ? item.implicitHeight : 0
                        sourceComponent: [libraryPane, listsPane, episodesPane][root.step]
                    }
                }
            }

            // One button on: it passes over a step that was given nothing, and turns white once
            // the step has what it asks for
            Row {
                id: foot
                anchors.bottom: parent.bottom
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: root.narrow ? theme.space(2) : theme.space(3)
                Button {
                    objectName: "onboarding-back"
                    visible: root.step > 0
                    large: !root.narrow
                    msg: "action-back"; icon: "arrow-left"
                    onClicked: root.step--
                }
                Button {
                    objectName: "onboarding-continue"
                    readonly property bool ready: root.last || root.given(root.key)
                    primary: ready
                    flat: !ready
                    large: !root.narrow
                    icon: root.last ? "circle-play" : ready ? "arrow-right" : ""
                    msg: root.last ? "onboarding-open-app" : ready ? "onboarding-continue" : "onboarding-skip-step"
                    onClicked: root.next()
                }
            }
        }
    }

    // ---- The library: with no folder yet, the one button and what it turns a folder into;
    // with one, its row over the shows found in it, or the warning hue when it held none
    Component {
        id: libraryPane
        Item {
            implicitHeight: root.sources.length === 0 ? emptyLibCol.implicitHeight : libraryRoot.height

            // State 1: No folder chosen yet: prominent CTA card first, quiet diagram below
            Column {
                id: emptyLibCol
                visible: root.sources.length === 0
                width: parent.width
                spacing: root.tight ? theme.space(7) : theme.space(10)

                Button {
                    objectName: "onboarding-add-folder"
                    anchors.horizontalCenter: parent.horizontalCenter
                    msg: "onboarding-choose-folder-button"
                    icon: "folder-open"
                    primary: true
                    large: true
                    onClicked: folderDialog.open()
                }

                // What a folder turns into: its files, then its shows
                Row {
                    id: transformDiagram
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: theme.space(root.narrow ? 3 : 6) * root.grow
                    readonly property bool compactDiagram: parent.width < theme.space(122)

                    Corner {
                        visible: !transformDiagram.compactDiagram
                        anchors.verticalCenter: parent.verticalCenter
                        width: theme.space(56) * root.grow
                        height: folderTreeCol.implicitHeight + theme.space(8) * root.grow
                        radius: theme.radiusMd
                        color: theme.tileSunken
                        borderColor: theme.lineStrong; borderWidth: 1
                        Column {
                            id: folderTreeCol
                            anchors.fill: parent; anchors.margins: theme.space(4) * root.grow
                            spacing: theme.space(2.5) * root.grow
                            Row {
                                spacing: theme.space(2)
                                Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "folder-open"; size: theme.space(4.5) * root.grow; color: theme.text }
                                Rectangle { anchors.verticalCenter: parent.verticalCenter; width: theme.space(18) * root.grow; height: theme.space(2.2) * root.grow; radius: height / 2; color: theme.textDim }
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
                                    x: modelData.indent * root.grow
                                    spacing: theme.space(2)
                                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: modelData.icon; size: theme.space(3.5) * root.grow; color: modelData.tag !== "" ? theme.textDim : theme.text }
                                    Rectangle { visible: modelData.tag === ""; anchors.verticalCenter: parent.verticalCenter; width: modelData.barW * root.grow; height: theme.space(1.8) * root.grow; radius: height / 2; color: theme.textFaint }
                                    Label { visible: modelData.tag !== ""; anchors.verticalCenter: parent.verticalCenter; text: modelData.tag; role: "figure"; font.pointSize: root.roomy ? theme.typeNormal : theme.typeSmall; color: theme.textDim } // i18n: none
                                }
                            }
                        }
                    }

                    Icon {
                        visible: !transformDiagram.compactDiagram
                        anchors.verticalCenter: parent.verticalCenter
                        glyph: "arrow-right"
                        size: theme.space(5.5) * root.grow
                        color: theme.textDim
                    }

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: theme.space(3) * root.grow
                        Repeater {
                            model: [
                                { ep: "08 / 12", cubes: "wwwwwwwwdddd", art: root.mockArt(theme.blue, 1), lift: true },
                                { ep: "24 / 24", cubes: "wwwwwwwwwwww", art: root.mockArt(theme.purple, 1), lift: false }
                            ]
                            Corner {
                                required property var modelData
                                width: theme.space(emptyLibCol.width < theme.space(146) ? 24 : 33) * root.grow
                                height: Math.round(width * 1.45)
                                y: modelData.lift ? 0 : theme.space(2)
                                radius: theme.radiusMd
                                color: modelData.art
                                borderColor: modelData.lift ? theme.lineStrong : theme.line
                                borderWidth: 1
                                clip: true
                                Rectangle {
                                    anchors.top: parent.top; anchors.right: parent.right; anchors.margins: theme.space(2)
                                    height: theme.space(5) * root.grow; width: lpEp.implicitWidth + theme.space(2.5); radius: height / 2
                                    color: theme.posterTag
                                    Label { id: lpEp; anchors.centerIn: parent; text: modelData.ep; role: "figure"; font.pointSize: root.roomy ? theme.typeNormal : theme.typeSmall; color: theme.onPoster } // i18n: none
                                }
                                Column {
                                    anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                                    anchors.margins: theme.space(2.5)
                                    spacing: theme.space(1.5)
                                    Rectangle { width: parent.width * 0.74; height: theme.space(1.8) * root.grow; radius: height / 2; color: theme.onArtDim }
                                    EpisodeCubes { width: parent.width; height: theme.space(5) * root.grow; codes: modelData.cubes; cubeSize: theme.space(1.7) * root.grow; maxRows: 2 }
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
                readonly property bool isBusy: root.scanBusy
                readonly property bool isEmptyDone: root.shelfCards.length === 0 && !isBusy
                readonly property color stateTint: isEmptyDone ? theme.yellow : theme.accentInk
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
                    borderColor: theme.edgeOf(libraryRoot.stateTint)
                    borderWidth: 1
                    Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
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
                                    // Two long paths can elide alike, so the whole one shows on hover
                                    Label {
                                        id: fPath
                                        width: Math.max(0, parent.width - fIcon.width - parent.spacing)
                                        text: fRow.modelData.path
                                        font.weight: theme.roleWeight("ledger")
                                        elide: Text.ElideMiddle
                                        anchors.verticalCenter: parent.verticalCenter
                                        Tooltip { text: fPath.truncated ? fRow.modelData.path : "" }
                                    }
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
                                    glyphColor: rmBtn.hovered ? theme.red : theme.textFaint
                                    hitHeight: fRow.height
                                    accessibleName: words.t("action-remove")
                                    onClicked: root.removeFolder(fRow.modelData.id, fRow.modelData.path)
                                    Tooltip { msg: "action-remove" }
                                }
                            }
                        }

                        // Add another folder: the one button, across the tile
                        Button {
                            id: addAnotherRow
                            width: parent.width
                            flat: true
                            icon: "folder-plus"
                            msg: "onboarding-add-another"
                            onClicked: folderDialog.open()
                        }

                        // Scan status; its working lines say the scan carries on in the background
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
                                RotationAnimator on rotation { running: spin.busy; from: 0; to: 360; duration: theme.spinPeriod; loops: Animation.Infinite }
                            }
                            Label {
                                objectName: "onboarding-scan-line"
                                width: Math.max(0, parent.width - spin.width - parent.spacing)
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.scanLine
                                font.pointSize: theme.typeSmall
                                color: libraryRoot.isEmptyDone ? theme.yellow : theme.textDim
                                wrapMode: Text.WordWrap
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
                            PosterImage {
                                id: sCard
                                required property var modelData
                                width: sampleTile.slotW
                                height: sampleTile.slotH
                                radius: theme.radiusMd
                                borderColor: theme.lineStrong; borderWidth: 1
                                source: sCard.modelData.poster !== "" ? "file://" + sCard.modelData.poster : ""
                                Label {
                                    visible: !sCard.ready
                                    anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                                    anchors.margins: theme.space(2.5)
                                    text: sCard.modelData.title
                                    font.pointSize: theme.typeSmall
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

                // State 3 quiet preview: calm empty-folder silhouette placeholder; the scan line
                // above already says why it is empty
                Tile {
                    visible: root.shelfCards.length === 0
                    width: parent.width
                    padding: root.narrow ? theme.space(5) : theme.space(6)
                    height: emptyPlaceRow.implicitHeight + padding * 2
                    clip: true
                    Item {
                        width: parent.width
                        height: emptyPlaceRow.implicitHeight
                        Row {
                            id: emptyPlaceRow
                            anchors.horizontalCenter: parent.horizontalCenter
                            spacing: theme.space(3)
                            opacity: 0.4
                            Repeater {
                                model: [
                                    { c: root.mockArt(theme.blue, 2), cubes: "wwwwwwwwdddd" },
                                    { c: root.mockArt(theme.purple, 2), cubes: "wwwwwwwwwwww" },
                                    { c: root.mockArt(theme.brown, 2), cubes: "wwwwddtggggg" }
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
                borderColor: root.tracked ? theme.accentEdge : theme.lineStrong
                borderWidth: 1
                Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                Column {
                    id: rows
                    width: parent.width
                    spacing: theme.space(2)
                    TrackerRow { tracker: "Anilist"; account: root.anilist }
                    Rectangle { width: parent.width; height: 1; color: theme.line }
                    TrackerRow { tracker: "Mal"; account: root.mal }
                }
            }
            // Secondary quiet preview: shows automatic episode sync payoff. Wide: poster, watched
            // episode, arrow, synced status and EpisodeCubes in one row; narrow: the watched show
            // over a rule over the synced result, the words wrapping instead of eliding.
            Tile {
                id: listPreview
                objectName: "onboarding-list-preview"
                width: parent.width
                readonly property bool stackPreview: width < theme.space(160)
                padding: root.narrow ? theme.space(4) : (root.tight ? theme.space(4) : theme.space(5))
                height: stackPreview ? seen.height + theme.space(6) + 1 + synced.height + padding * 2 : (root.tight ? theme.space(26) : theme.space(30))
                clip: true
                readonly property int fit: stackPreview ? Text.WordWrap : Text.NoWrap
                readonly property int cut: stackPreview ? Text.ElideNone : Text.ElideRight

                Item {
                    id: seen
                    width: parent.width
                    height: listPreview.stackPreview ? Math.max(thumb.height, watched.implicitHeight) : parent.height
                    PosterImage {
                        id: thumb
                        height: listPreview.stackPreview ? theme.space(16) : parent.height
                        width: Math.round(height / 1.45)
                        anchors.verticalCenter: parent.verticalCenter
                        radius: listPreview.stackPreview ? theme.radiusSm : theme.radiusInner(listPreview.padding)
                        color: root.mockArt(theme.blue, 2)
                        borderColor: theme.lineStrong; borderWidth: 1
                        source: show && show.poster !== "" ? "file://" + show.poster : ""
                        Icon { visible: !thumb.ready; anchors.centerIn: parent; glyph: "film"; color: theme.onPosterDim }
                    }
                    Column {
                        id: watched
                        anchors.left: thumb.right; anchors.leftMargin: listPreview.stackPreview ? theme.space(4) : theme.space(5)
                        anchors.verticalCenter: parent.verticalCenter
                        width: listPreview.stackPreview ? parent.width - thumb.width - theme.space(4) : Math.max(0, (parent.width - thumb.width - arrow.width - theme.space(5) * 3) * 0.44)
                        spacing: listPreview.stackPreview ? theme.space(1) : theme.space(1.5)
                        Label { width: parent.width; text: show ? show.title : words.t("onboarding-preview-show"); role: "title"; font.pointSize: theme.typeLarge; elide: Text.ElideRight }
                        Label { width: parent.width; msg: "onboarding-preview-finished"; color: theme.textDim; elide: listPreview.cut; wrapMode: listPreview.fit }
                    }
                    Icon { id: arrow; visible: !listPreview.stackPreview; anchors.left: watched.right; anchors.leftMargin: theme.space(4); anchors.verticalCenter: parent.verticalCenter; glyph: "arrow-right"; color: theme.textDim }
                }
                Rectangle { visible: listPreview.stackPreview; y: seen.height + theme.space(3); width: parent.width; height: 1; color: theme.line }
                // Wide, the rest of the row with the result centred in it; narrow, under the rule
                Item {
                    x: listPreview.stackPreview ? 0 : arrow.x + arrow.width + theme.space(4)
                    y: listPreview.stackPreview ? seen.height + theme.space(6) + 1 : 0
                    width: parent.width - x
                    height: listPreview.stackPreview ? synced.height : parent.height
                    Column {
                        id: synced
                        width: parent.width
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: theme.space(2)
                        Item {
                            width: parent.width
                            height: Math.max(listHeadRow.implicitHeight, listFigPill.visible ? listFigPill.height : 0)
                            Row {
                                id: listHeadRow
                                anchors.left: parent.left; anchors.right: listPreview.stackPreview ? parent.right : listFigPill.left; anchors.rightMargin: listPreview.stackPreview ? 0 : theme.space(2)
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: theme.space(2)
                                Icon { id: listCheck; glyph: "circle-check"; color: theme.accentInk; anchors.verticalCenter: parent.verticalCenter }
                                Label { width: Math.max(0, parent.width - listCheck.width - parent.spacing); msg: "onboarding-preview-on-list"; role: "title"; font.pointSize: theme.typeLarge; elide: listPreview.cut; wrapMode: listPreview.fit; anchors.verticalCenter: parent.verticalCenter }
                            }
                            Rectangle {
                                id: listFigPill
                                visible: !listPreview.stackPreview
                                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                height: theme.space(6.5); width: listFigLbl.implicitWidth + theme.space(3.5); radius: height / 2
                                color: theme.accentSoft
                                Label { id: listFigLbl; anchors.centerIn: parent; text: "02 → 03"; role: "figure"; font.pointSize: theme.typeSmall; color: theme.accentInk } // i18n: none
                            }
                        }
                        EpisodeCubes { width: parent.width; height: theme.space(4); codes: "wwwdddddgggg"; cubeSize: listPreview.stackPreview ? theme.space(2.5) : theme.space(2.6); maxRows: 1 }
                    }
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
            spacing: root.narrow ? theme.space(3.5) : theme.space(5)
            // 0 = RSS search feed, 1 = Signed source list
            property int sourceTab: 0

            Grid {
                id: choices
                width: parent.width
                columns: width >= theme.space(120) ? 2 : 1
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
                        { download: false, icon: "folder-open",
                          title: words.t("onboarding-fetch-none"), tag: words.t("onboarding-fetch-recommended") },
                        { download: true, icon: "download",
                          title: words.t("onboarding-episodes-download"), tag: "" }
                    ]
                    Tile {
                        id: choice
                        required property var modelData
                        readonly property bool on: root.wantsDownloads === modelData.download
                        objectName: modelData.download ? "onboarding-pick-download" : "onboarding-pick-own"
                        width: choices.cell
                        readonly property real need: cw.y + cw.height + padding * 2
                        onNeedChanged: Qt.callLater(choices.refit)
                        height: choices.columns === 1 ? need : Math.max(need, choices.tallest)
                        raised: on || choiceMouse.containsMouse
                        clip: true
                        // The pick is a selection: the soft accent fill and its edge
                        color: on ? theme.accentSoft : fill
                        Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                        borderColor: on ? theme.accentEdge : theme.lineStrong
                        Behavior on borderColor { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                        borderWidth: 1
                        padding: root.narrow ? theme.space(4.5) : theme.space(5.5)
                        // Icon badge with an eased pop when chosen
                        Item {
                            id: ciWrap
                            width: ci.width; height: ci.height
                            Badge {
                                id: ci
                                glyph: modelData.icon
                                on: choice.on
                                box: root.narrow ? theme.space(9) : theme.space(10)
                                scale: choice.on ? 1.06 : 1.0
                                Behavior on scale { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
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
                                color: choice.on ? theme.accentSoft : theme.tileSunken
                                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                                border.width: 1; border.color: choice.on ? theme.accentEdge : theme.line
                                Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                                Label { id: tagLbl; anchors.centerIn: parent; text: modelData.tag; font.pointSize: theme.typeSmall; color: choice.on ? theme.accentInk : theme.textDim }
                            }
                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: theme.space(5.5); height: width; radius: width / 2
                                color: choice.on ? theme.accentSoft : "transparent"
                                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                                border.width: 1; border.color: choice.on ? theme.accent : theme.lineStrong
                                Behavior on border.color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                                Icon {
                                    anchors.centerIn: parent; glyph: "check"; size: theme.space(3.2); color: theme.accentInk
                                    opacity: choice.on ? 1 : 0
                                    scale: choice.on ? 1 : 0.6
                                    Behavior on opacity { NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                                    Behavior on scale { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
                                }
                            }
                        }
                        Label {
                            id: cw
                            anchors.top: ciWrap.bottom; anchors.topMargin: root.narrow ? theme.space(3) : theme.space(4)
                            width: parent.width
                            text: modelData.title; role: "title"; font.pointSize: theme.typeLarge; wrapMode: Text.WordWrap
                        }
                        PressArea { id: choiceMouse; anchors.fill: parent; anchors.margins: -choice.padding; onActivated: root.wantsDownloads = modelData.download
                            Accessible.role: Accessible.RadioButton; Accessible.name: modelData.title; Accessible.checked: choice.on
                            // A Tab stop; the tile clips, so its ring is drawn just inside the tile's edge
                            ring: false
                            FocusRing { shown: choiceMouse.activeFocus; outset: 0; targetRadius: theme.radiusTile }
                        }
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
