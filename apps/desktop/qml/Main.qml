// The window. It opens on the theme's ground and the logo, and the frame and the first page
// are built into it once that frame is on its way to the screen (#1623), while the core opens
// on its own thread. Hyprland answers the first configure with 0x0 and sends the tile's size
// only after the window has mapped; that arrives as one resize and one relayout. `settled`
// still gates the --shoot and --drive captures.
import QtQuick
import QtQuick.Window
import QtCore
import com.marcusrosado.Anibeam

Window {
    id: window
    // A hint; a tiling compositor sizes the window itself. Elsewhere the window comes back
    // at the size and place it was left, and maximized if it was.
    width: Shell.shootWidth > 0 ? Shell.shootWidth : placement.width
    height: Shell.shootHeight > 0 ? Shell.shootHeight : placement.height
    visible: true
    readonly property bool capturing: Shell.shootWidth > 0 || Shell.shoot !== "" || Shell.driveOut !== ""
    Settings {
        id: placement
        location: Shell.settingsUrl
        category: "window"
        property int width: 1280
        property int height: 800
        property int x: -1
        property int y: -1
        property bool maximized: false
    }
    Component.onCompleted: {
        // A capture has no logo to wait for
        if (capturing) { window.logoShown = true; return }
        if (placement.x >= 0 && placement.y >= 0) { window.x = placement.x; window.y = placement.y }
        if (placement.maximized) window.visibility = Window.Maximized
    }
    // Kept a moment after the last change, and only the size of a plain window: a
    // maximized or fullscreen one comes back as that instead
    Timer {
        id: placementSave
        interval: 600
        onTriggered: {
            if (window.capturing) return
            placement.maximized = window.visibility === Window.Maximized
            if (window.visibility !== Window.Windowed) return
            placement.width = window.width
            placement.height = window.height
            placement.x = window.x
            placement.y = window.y
        }
    }
    onXChanged: placementSave.restart()
    onYChanged: placementSave.restart()
    onVisibilityChanged: placementSave.restart()

    // The tokens every component below reaches through the context chain. A plain Window
    // has no font property, so the face and the size are set per Text from these tokens.
    // Until the engine's first push every token is absent, so the ground is the neutral one
    // until Theme.ready rather than Tokens' missing-token magenta.
    Tokens { id: theme }
    // The words every component below shows, by message ID (#792)
    Words { id: words }
    // The tokens and catalog words the native poster cards draw with (CardFace, #289, #1276),
    // handed over at start and again whenever the theme or language moves
    QtObject {
        id: cardTokens
        readonly property var tokens: ({
            fontFamily: theme.fontFamily, typeSmall: theme.typeSmall, typeNormal: theme.typeNormal, typeLarge: theme.typeLarge, typeHero: theme.typeHero,
            space: 4 * theme.densityFactor, radiusTile: theme.radiusTile, radiusSm: theme.radiusSm, scrimReach: theme.scrimReach,
            text: theme.text, textDim: theme.textDim, textFaint: theme.textFaint, accent: theme.accent, focusRing: theme.focusRing,
            onPoster: theme.onPoster, onPosterDim: theme.onPosterDim, accentOnPoster: theme.accentOnPoster, posterScrim: theme.posterScrim,
            downloadInk: theme.tone(theme.cubeState("t").fill, theme.inkLight, 0.3),
            cubes: theme.cubeStates, star: theme.yellow,
            noPoster: words.t("card-no-poster"),
            tagFilm: words.t("series-film"),
            tagNew: words.t("card-tag-new"),
            tagDownloading: words.t("card-tag-downloading"),
            tagOnHold: words.t("status-on-hold"),
            tagDropped: words.t("status-dropped"),
            tagHidden: words.t("card-tag-hidden")
        })
        onTokensChanged: CardStyle.set(tokens)
        Component.onCompleted: CardStyle.set(tokens)
    }
    color: Theme.ready ? theme.bg : "#101216"

    // The posters a page is likely to show next, kept ready made at the size the cards draw
    // them (Art, cpp/art.h), so a page opened for the first time finds them too: airing
    // soonest, then recently viewed, then the shelf. It costs a stat a poster once they are
    // kept, and holds nothing in memory. Again (debounced) when a series changes.
    // One read for both lists: listLibrary carries the airing rail with the shelf, and
    // the Door keeps the answer until the library changes, so a page reading the same
    // thing in the same beat pays nothing.
    function warmPosters() {
        if (frame.item && frame.item.devOn && (!frame.item.devKept.posterPool || !frame.item.devKept.images)) return
        var r = Door.call("ListLibrary", { tab: "All", query: "", sort: "LastViewed", direction: "Desc", reveal_hidden: false })
        if (r.error) return
        var out = []
        function push(c) { if (c.poster) out.push(c.poster) }
        r.reply.airing.forEach(function(c) { if (c.next_airing) push(c) })
        r.reply.series.forEach(push)
        Art.warm(out.slice(0, 400), theme.posterDecodeSize.width, theme.posterDecodeSize.height, true)
    }
    Timer { id: warmDebounce; interval: 2000; onTriggered: window.warmPosters() }
    Connections { target: window.logoShown ? Door : null; function onSeriesChanged(cards) { warmDebounce.restart() } }
    // The first waits a beat after the library is ready, behind the first page's own posters
    Connections { target: window.logoShown ? Door : null; function onReadyChanged() { if (Door.ready) warmDebounce.start() } }

    // Touching the Player singleton here is what constructs it, and constructing it is what
    // registers the Qt thread an MPRIS command is queued on. Without this the first media
    // key before a file plays would have nowhere to go.
    readonly property real bootVolume: Player.volume

    // A second launch, or an MPRIS Raise, asks for this window; Quit closes it. The token
    // is the launcher's, and it goes into the environment before the activation request.
    Connections {
        target: Shell
        function onActivateRequested(token) { Shell.raiseWindow(window, token) }
        function onQuitRequested() { Qt.quit() }
        function onQmlChanged() { window.reloadQml() }
    }

    // Window.color is the clear colour the compositor paints with; grabToImage renders only
    // painted items, so without this the offscreen capture below comes back transparent.
    Rectangle { anchors.fill: parent; color: window.color }

    // The logo the window opens with (#1623). It waits for the theme, so the ground and the
    // icon are the user's own from the first frame they appear in, and stays until the frame
    // and its first page are built; then the two cross-fade, so nothing blinks in between.
    Image {
        id: bootLogo
        anchors.centerIn: parent
        width: 96; height: 96
        visible: opacity > 0.01
        // Gone for good once revealed: a live QML reload empties the frame for a moment and
        // the logo stays away then
        opacity: Theme.ready && !window.revealed && !startFailed.active ? 1 : 0
        // Fades out with the frame's fade in; never in, so it is whole on the first frame
        // An animator runs on the render thread, so the fade stays smooth while the Qt
        // thread is still busy with the rest of the launch
        // With no motion there is nothing to animate: an animator of 0 ms never writes its end (#1821)
        Behavior on opacity { enabled: window.logoShown && window.revealMs > 0; OpacityAnimator { duration: window.revealMs; easing.type: theme.easeOut } }
        source: Theme.ready ? Qt.resolvedUrl("../assets/" + (Theme.appIcon === "dark" ? "icon-dark.png" : Shell.defaultIcon)) : ""
        sourceSize: Qt.size(192, 192)
        smooth: true
    }

    // The library did not open (#2066): the window says why in place of the logo and stays,
    // with Try again and Quit. A capture or an offscreen run takes its picture of that and
    // ends with code 2, the reason already on stderr, so no script waits on a window.
    readonly property var startFailure: window.logoShown ? Door.failure : ({})
    readonly property bool failedToOpen: startFailure.cause !== undefined
    property bool retrying: false
    // Kept while Try again runs, so the screen stays as it was under the spinning button
    property var lastFailure: ({})
    readonly property bool headless: window.capturing || Qt.platform.pluginName === "offscreen" || Qt.platform.pluginName === "minimal" // i18n: none
    onFailedToOpenChanged: {
        if (!window.failedToOpen) return
        window.lastFailure = window.startFailure
        window.retrying = false
        if (window.headless) failedExit.start()
    }
    Connections { target: window.logoShown ? Door : null; function onReadyChanged() { if (Door.ready) window.retrying = false } }
    Loader {
        id: startFailed
        anchors.fill: parent
        active: window.failedToOpen || window.retrying
        sourceComponent: StartFailed {
            failure: window.lastFailure
            trying: window.retrying
            onRetry: { window.retrying = true; Door.tryOpenAgain() }
            onQuit: Qt.quit()
        }
    }
    // A link a second launch hands over has no frame to open it while this screen shows: it
    // becomes this launch's own link, which the frame opens once Try again works
    Connections {
        target: startFailed.active ? Shell : null
        function onRoomLinkOpened(code) { Shell.roomLink = code }
        function onMagnetLinkOpened(link) { Shell.magnetLink = link }
        function onRepoLinkOpened(url, host, refused) { Shell.repoLinkUrl = url; Shell.repoLinkHost = host; Shell.repoLinkRefused = refused }
    }
    // The picture waits for the theme, or for 3 s when the theme never comes
    Timer {
        id: failedExit
        interval: Theme.ready ? 400 : 3000
        onTriggered: {
            var why = window.startFailure.detail || window.startFailure.cause
            if (Shell.driveOut === "" && Shell.shoot === "") { Qt.exit(2); return }
            var file = Shell.shoot
            if (file === "") {
                var name = "start-failed" // i18n: none
                try {
                    var steps = JSON.parse(Shell.drive)
                    for (var i = 0; i < steps.length; i++)
                        if (steps[i] && typeof steps[i].shot === "string") { name = steps[i].shot; break }
                } catch (e) {}
                file = Shell.driveOut + "/" + name + ".png"
            }
            var end = function() {
                if (Shell.driveOut !== "") Shell.driveLog("DRIVE FAIL: the library did not open: " + why) // i18n: none
                Qt.exit(2)
            }
            // A window that never paints a frame never calls back, so the run still ends
            failedExitAnyway.end = end
            failedExitAnyway.start()
            var asked = window.contentItem.grabToImage(function(result) {
                failedExitAnyway.stop()
                if (result.saveToFile(file) && Shell.driveOut !== "") Shell.driveLog("DRIVE SHOT: " + file) // i18n: none
                end()
            })
            if (!asked) { failedExitAnyway.stop(); end() }
        }
    }
    Timer { id: failedExitAnyway; interval: 5000; property var end: null; onTriggered: end() }

    property bool firstFrame: false
    property bool settled: false
    onAfterAnimating: if (!firstFrame) { firstFrame = true; Dev.mark("first frame (empty window)"); settle.start() } // i18n: none
    onWidthChanged: { if (firstFrame && !settled) settled = true; placementSave.restart() }
    onHeightChanged: { if (firstFrame && !settled) settled = true; placementSave.restart() }
    // The compositor's size arrives as a resize right after the window maps, and the line
    // above settles on it at once; this is only the fallback for a window that is never
    // resized (a tiling WM that keeps the hint, a floating window, offscreen). It was 200 ms,
    // which was most of a launch (#289).
    Timer { id: settle; interval: 30; onTriggered: window.settled = true }

    // --page takes an optional ":<action>" suffix for a shoot capture that needs the frame
    // in a state a bare page name cannot reach, such as the activity drawer open over it;
    // pageName is the page nav opens, pageAction the part after the colon.
    readonly property string pageName: Shell.page.indexOf(":") >= 0 ? Shell.page.slice(0, Shell.page.indexOf(":")) : Shell.page
    readonly property string pageAction: Shell.page.indexOf(":") >= 0 ? Shell.page.slice(Shell.page.indexOf(":") + 1) : ""

    // Nothing names the Door before the logo is up: naming it starts the core, whose
    // catch-up scan would otherwise slow the GPU's first frame (#1623)
    readonly property bool frameReady: window.logoShown && Theme.ready && Door.ready
    property bool frameInitialized: false
    // The core's own work (the folder watcher, the catch-up scan, the refreshes) starts once
    // the first page is on screen, so none of it competes with the launch (#1914). A window
    // that never paints one starts it anyway. A core attached anew is started the same way.
    Timer {
        interval: frame.item && frame.item.firstPagePainted === true ? 250 : 2000
        running: window.frameReady
        onTriggered: Door.begin()
    }
    property bool reloadingQml: false
    property bool pendingReload: false
    property var reloadState: null
    property string reloadError: ""
    property int reloadErrorCount: 0
    readonly property var sadFaces: [
        "(×_×)", "(╯︵╰,)", "(｡•́︿•̀｡)", "(ಥ﹏ಥ)", // i18n: none
        "(T_T)", "(;_;)", "(×﹏×)", "(╥﹏╥)", // i18n: none
        "(>_<)", "(o_O;)", "(•_•;)", "(._.)", // i18n: none
        "(ó﹏ò)", "(;︵;)" // i18n: none
    ]
    property string sadFace: "(×_×)" // i18n: none
    function pickSadFace() {
        var next = sadFaces[Math.floor(Math.random() * sadFaces.length)]
        if (next === sadFace && sadFaces.length > 1)
            next = sadFaces[(sadFaces.indexOf(sadFace) + 1 + Math.floor(Math.random() * (sadFaces.length - 1))) % sadFaces.length]
        sadFace = next
    }
    function recordReloadError(msg) {
        window.reloadError = msg
        window.reloadErrorCount++
        window.pickSadFace()
        if (errorShake) errorShake.restart()
    }

    // Ephemeral session route kept in the OS runtime/temp dir (cleared automatically on
    // reboot) so live QML reloads and dev restarts land back on the exact page, Settings
    // sub-tab, series, or Onboarding step you were inspecting.
    readonly property string sessionFile: {
        var dir = Fmt.localPath(String(StandardPaths.writableLocation(StandardPaths.RuntimeLocation)
                || StandardPaths.writableLocation(StandardPaths.TempLocation)))
        // Scope per --root so sandboxes never stomp on each other's saved route
        var key = String(Shell.settingsUrl || "default").replace(/[^a-zA-Z0-9]+/g, "_").slice(-40)
        return "file://" + dir + "/anibeam-route-" + key + ".conf" // i18n: none
    }
    Settings {
        id: sessionRoute
        location: window.sessionFile
        category: "route"
        property string saved: ""
    }

    function snapshotRoute() {
        if (!frame.item || !frame.item.nav || !frame.item.nav.current) return null
        var cur = frame.item.nav.current
        var props = Object.assign({}, cur.props || {})
        if (cur.page === "settings" && frame.item.pageItem && typeof frame.item.pageItem.current === "string")
            props.tab = frame.item.pageItem.current
        var ob = frame.item.onboardingPanel
        return {
            page: cur.page,
            props: props,
            label: cur.own ? cur.label : "",
            scrollY: frame.item.leavingScroll ? frame.item.leavingScroll() : 0,
            onboarding: !!(ob && ob.visible),
            onboardingStep: ob ? ob.step : 0
        }
    }
    function persistRoute() {
        if (window.capturing || window.reloadingQml) return
        var snap = window.snapshotRoute()
        if (snap) sessionRoute.saved = JSON.stringify(snap)
    }
    function restoreRoute(saved, item) {
        if (!saved || !item || !item.nav) return false
        var restored = false
        if (saved.page && (saved.page !== "home" || (saved.props && Object.keys(saved.props).length > 0))) {
            item.nav.replace(saved.page, saved.props || {}, saved.label || undefined)
            if (saved.scrollY > 0) item.nav.pendingScroll = saved.scrollY
            restored = true
        }
        if (saved.onboarding && item.openOnboarding) {
            item.openOnboarding(saved.onboardingStep || 0)
            restored = true
        }
        return restored
    }
    // Keep the temp route file fresh during interactive sessions and on window close
    Timer {
        interval: 800
        repeat: true
        running: !window.capturing && window.frameReady && !window.reloadingQml && frame.status === Loader.Ready
        onTriggered: window.persistRoute()
    }
    onClosing: window.persistRoute()

    // The frame is built once the logo is on screen (#1623): building it takes the Qt thread
    // for a few hundred ms, and a window that waits for that shows nothing at all. The logo
    // is in the scene the render thread syncs right after afterAnimating, so the build starts
    // one event-loop beat later, while that frame renders. A window that never gets a frame
    // (opened on a hidden workspace, offscreen) builds it anyway after a short wait.
    property bool logoShown: false
    // The frame's types and Home's are read on the QML thread meanwhile, so the build that
    // follows only creates (#1914)
    property var ahead: window.pageName === "home" ? [Qt.createComponent(Qt.resolvedUrl("shell/Frame.qml"), Component.Asynchronous), Qt.createComponent(Qt.resolvedUrl("pages/HomePage.qml"), Component.Asynchronous)] : []
    // The frame stays hidden until its first page is built, then fades in over the logo
    property bool revealed: false
    readonly property int revealMs: theme.motionFast
    Connections {
        target: frame.item
        enabled: !window.revealed
        ignoreUnknownSignals: true
        function onFirstPageMarkedChanged() { if (frame.item.firstPageMarked) window.reveal() }
    }
    // A frame without a first page to wait for (the tokens page), or one whose page is slow,
    // shows anyway
    Timer { id: revealWait; interval: 1500; onTriggered: window.reveal() }
    function reveal() { if (!window.revealed) { window.revealed = true; Dev.mark("revealed") } } // i18n: none
    Connections {
        target: window
        enabled: !window.logoShown
        function onAfterAnimating() { if (Theme.ready && bootLogo.status !== Image.Loading) { window.logoShown = true; logoBeat.start() } }
    }

    Timer { id: logoBeat; interval: 1; onTriggered: { Dev.mark("logo up, frame starts"); window.maybeLoadFrame() } } // i18n: none
    onFrameReadyChanged: window.maybeLoadFrame()
    Connections { target: Theme; function onReadyChanged() { Dev.mark("theme ready") } } // i18n: none
    Timer { id: logoWait; interval: 250; running: !window.logoShown; onTriggered: { window.logoShown = true; window.maybeLoadFrame() } }
    function maybeLoadFrame() {
        if (!frameReady || frameInitialized || logoBeat.running) return
        frameInitialized = true
        window.loadFrame()
    }

    function loadFrame() {
        window.reloadError = ""
        if (window.pageName === "tokens")
            frame.setSource(Qt.resolvedUrl("dev/TokensPage.qml"))
        else
            frame.setSource(Qt.resolvedUrl("shell/Frame.qml"), { hostWindow: window })
    }

    // Dev live reload: snapshot the current route (including Settings sub-tab and
    // Onboarding step), unload Frame so its QML objects can be collected, clear the
    // engine's component cache on the next tick, and reload from disk.
    //
    // The frame goes through Qt.callLater, behind the calls already queued on it: unloading
    // it takes the engine from its contexts, and a Loader.setSource() run after that crashes
    // the process (#1585).
    function reloadQml() {
        if (!window.frameReady) return
        if (window.reloadingQml) { window.pendingReload = true; return }
        window.reloadingQml = true
        window.pendingReload = false
        Qt.callLater(window.unloadFrame)
    }
    function unloadFrame() {
        var snap = window.snapshotRoute()
        if (snap) {
            window.reloadState = snap
            if (!window.capturing) sessionRoute.saved = JSON.stringify(snap)
        }
        frame.source = ""
        reloadTimer.restart()
    }

    // One event-loop beat after clearing `frame.source` lets Qt flush deferred deletions
    // before `clearQmlCache()` evicts the old compilation units.
    Timer {
        id: reloadTimer
        interval: 50
        onTriggered: window.finishReloadQml()
    }

    function finishReloadQml() {
        Shell.clearQmlCache()
        window.loadFrame()
        if (frame.status === Loader.Error) {
            window.recordReloadError("QML reload failed. Check the terminal log, fix the syntax error, and save again.") // i18n: none
            window.reloadingQml = false
            if (window.pendingReload) { window.pendingReload = false; Qt.callLater(window.reloadQml) }
        }
    }

    Loader {
        id: frame
        anchors.fill: parent
        opacity: window.revealed || window.capturing ? 1 : 0
        Behavior on opacity { enabled: !window.capturing && window.revealMs > 0; OpacityAnimator { duration: window.revealMs; easing.type: theme.easeOut } }
        // Built once the logo's frame is synced (maybeLoadFrame), not after the window
        // settles: a compositor's late size is one relayout, where waiting for it was most
        // of a launch (#289)
        onStatusChanged: {
            if (status === Loader.Error) {
                window.recordReloadError("QML load failed. Check the terminal log, fix the syntax error, and save again.") // i18n: none
                window.reloadingQml = false
                if (window.pendingReload) { window.pendingReload = false; Qt.callLater(window.reloadQml) }
            }
        }
        onLoaded: {
            window.reloadError = ""
            if (window.reloadingQml) {
                window.reloadingQml = false
                var saved = window.reloadState
                window.reloadState = null
                window.restoreRoute(saved, item)
                if (window.pendingReload) { window.pendingReload = false; Qt.callLater(window.reloadQml) }
                return
            }
            if (item.firstPageMarked === undefined || item.firstPageMarked) window.reveal()
            else revealWait.start()
            Dev.mark("frame built") // i18n: none
            // Home is the default page, so its props ride only when a launch actually
            // handed some over; every other page always replaces.
            var homeWithProps = window.pageName === "home" && Shell.props !== ""
            var explicitRoute = window.pageName !== "tokens" && (homeWithProps || (window.pageName !== "home" && item.nav))
            if (explicitRoute) {
                var props = {}
                if (Shell.props !== "") { try { props = JSON.parse(Shell.props) } catch (e) { console.warn("--props is not valid JSON:", e.message); props = {} } }
                // A --shoot of the series page with no id in --props opens the first
                // series alphabetically, so the page has something real to draw.
                if (window.pageName === "series" && props.id === undefined) {
                    var r = Door.call("ListSeries", { tab: "All", query: "", sort: "Alpha", direction: "Asc", reveal_hidden: false })
                    if (!r.error && r.reply.series.length) props = { id: r.reply.series[0].id }
                }
                item.nav.replace(window.pageName, props, undefined)
            } else if (!window.capturing && window.pageAction === "" && sessionRoute.saved !== "") {
                // Restore the last in-session route from the runtime temp file (cleared on reboot)
                try { window.restoreRoute(JSON.parse(sessionRoute.saved), item) } catch (e) {}
            }
            // The suffix action runs once the page is up and before the grab, so the
            // drawer's rise has the whole shoot delay to settle at its open height.
            if (window.pageAction === "drawer" && item.toggleDrawer) item.toggleDrawer()
            if (window.pageAction === "connect" && item.openConnect) item.openConnect("Anilist")
            // "onboarding" or "onboarding<N>" opens the first run at step N (0 to 4)
            if (window.pageAction.indexOf("onboarding") === 0 && item.openOnboarding) item.openOnboarding(parseInt(window.pageAction.slice(10)) || 0)
            window.maybeShoot()
        }
    }
    // Dev live-reload error fallback: keeps the window usable when a saved edit has a syntax error.
    Rectangle {
        id: errorOverlay
        readonly property bool shown: window.reloadError !== ""
        visible: opacity > 0.01
        opacity: shown ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: theme.motionNormal; easing.type: theme.easeOut } }
        anchors.fill: parent
        color: window.color
        z: 100
        Column {
            id: errorColumn
            anchors.centerIn: parent
            spacing: 14
            width: Math.min(parent.width - 64, 520)
            property real shakeX: 0
            transform: Translate { x: errorColumn.shakeX }
            SequentialAnimation {
                id: errorShake
                NumberAnimation { target: errorColumn; property: "shakeX"; to: -8; duration: theme.motionFast / 2; easing.type: theme.easeOut }
                NumberAnimation { target: errorColumn; property: "shakeX"; to: 7; duration: theme.motionFast / 2; easing.type: theme.easeInOut }
                NumberAnimation { target: errorColumn; property: "shakeX"; to: -4; duration: theme.motionFast / 2; easing.type: theme.easeInOut }
                NumberAnimation { target: errorColumn; property: "shakeX"; to: 0; duration: theme.motionFast; easing.type: theme.easeOut }
            }
            Text {
                id: faceText
                width: parent.width
                text: window.sadFace
                color: faceMouse.containsMouse ? theme.text : theme.textDim
                Behavior on color { ColorAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                font.family: theme.fontFamily
                font.pointSize: theme.typeDisplay
                horizontalAlignment: Text.AlignHCenter
                scale: faceMouse.pressed ? 0.98 : 1.0
                Behavior on scale { NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                // A toy: another face on a click, not a stop for Tab or a screen reader
                PressArea {
                    id: faceMouse
                    anchors.fill: parent
                    takesFocus: false
                    Accessible.ignored: true
                    onActivated: window.pickSadFace()
                }
            }
            Text {
                width: parent.width
                text: "QML reload error" // i18n: none
                color: theme.text
                font.family: theme.fontFamily
                font.pointSize: theme.typeLarge
                font.weight: theme.roleWeight("title")
                horizontalAlignment: Text.AlignHCenter
            }
            Text {
                width: parent.width
                text: window.reloadError
                color: theme.textDim
                font.family: theme.fontFamily
                font.pointSize: theme.typeNormal
                wrapMode: Text.WordWrap
                horizontalAlignment: Text.AlignHCenter
            }
            // The one button: primary, a spinner while the reload runs
            Button {
                id: retryBtn
                anchors.horizontalCenter: parent.horizontalCenter
                primary: true
                busy: window.reloadingQml
                text: window.reloadingQml ? "Retrying..." : "Retry" // i18n: none
                onClicked: window.reloadQml()
            }
        }
    }
    title: frame.item && frame.item.windowTitle ? frame.item.windowTitle : "Anibeam"

    // --shoot <png>: one capture of the frame after settle, then quit. grabToImage renders
    // the scene into an image, so it works under QT_QPA_PLATFORM=offscreen. The colours are
    // the engine's first push, so the shot waits for Theme.ready and the frame's item as
    // well as for settle.
    // --drive <script.json> starts its steps at the same moment instead of grabbing; see
    // Driver.qml. driveOut is set only on a drive run, so it is the mode flag.
    function maybeShoot() {
        if (window.settled && Theme.ready && frame.item && (Shell.shoot !== "" || Shell.driveOut !== ""))
            shootTimer.start()
    }
    onSettledChanged: { if (window.settled) Dev.mark("window settled"); window.maybeShoot() } // i18n: none
    Connections { target: Theme; function onReadyChanged() { window.maybeShoot() } }
    Timer {
        id: shootTimer
        interval: 400
        onTriggered: {
            if (Shell.driveOut !== "") { if (driver.item) driver.item.start(); return }
            window.contentItem.grabToImage(function(result) {
                result.saveToFile(Shell.shoot)
                Qt.quit()
            })
        }
    }
    Loader {
        id: driver
        active: Shell.driveOut !== ""
        sourceComponent: Driver { hostWindow: window; hostFrame: frame; outDir: Shell.driveOut; evaluate: window.driveEval }
    }
    // `anibeam ctl` (#1205): steps from the control socket, run against this window as it is
    // on screen, through the same driver and the same eval scope as a drive script
    Control { id: control; hostWindow: window; hostFrame: frame; evaluate: window.driveEval }
    // A drive script's {"eval": ...}: direct eval here, so window, frame and theme resolve,
    // and `vars` holds what earlier evals stored with "as".
    function driveEval(src, vars) { return eval(src) }
}
