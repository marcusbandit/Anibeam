// Settings: the index at the left with the settings search on top of it, and the open
// section beside it. The index is a plain menu: each entry is a glyph and the section's
// name, with a red dot at its right when the section wants attention (a folder gone, an
// update waiting). A window too narrow for that folds the index to its glyphs and lays the
// search across the top of both (#1133). Typing in the search swaps the section for the
// settings whose names or words match; picking one opens its section, scrolls the row into
// view and lights it for a moment. The section and each one's scroll are session state
// kept on the frame, by section id. Section ids that have since moved into another
// section (subtitles, phone, storage, help) still open the section that took them.
// One page sits under a section without an entry of its own: `hidden`, the shows hidden from
// Airing now, which Library opens and which keeps Library lit; Escape goes back to Library.
import QtQuick
import com.marcusrosado.Anibeam

FocusScope {
    id: page
    objectName: "settings-page"
    property var props: ({})
    property string title: words.t("settings-title")
    property real scrollY: 0

    // ---- The sections, in index order, grouped visually by theme
    readonly property var sections: [
        { id: "appearance", name: words.t("settings-section-appearance"), icon: "palette" },
        { id: "library", name: words.t("settings-section-library"), icon: "folder" },
        { id: "browse", name: words.t("settings-section-browse"), icon: "globe" },
        { id: "player", name: words.t("settings-section-player"), icon: "play" },
        { id: "keys", name: words.t("settings-section-keys"), icon: "keyboard" },
        { id: "downloads", name: words.t("settings-section-downloads"), icon: "download", groupBreak: true },
        { id: "tracking", name: words.t("settings-section-tracking"), icon: "user-check" },
        { id: "connections", name: words.t("settings-section-connections"), icon: "link" },
        { id: "plugins", name: words.t("settings-section-plugins"), icon: "shapes" },
        { id: "storage", name: words.t("settings-section-storage"), icon: "hard-drive", groupBreak: true },
        { id: "security", name: words.t("settings-section-security"), icon: "lock" },
        { id: "advanced", name: words.t("settings-section-advanced"), icon: "sliders-horizontal" },
        { id: "about", name: words.t("settings-section-about"), icon: "info", groupBreak: true },
        { id: "supporters", name: words.t("settings-section-supporters"), icon: "heart" }
    ].concat(frame.experimentalKept.enabled ? [{ id: "experimental", name: words.t("settings-section-experimental"), icon: "flask-conical", groupBreak: true }] : [])
     .concat(frame.devOn ? [{ id: "developer", name: words.t("settings-section-developer"), icon: "bug", groupBreak: !frame.experimentalKept.enabled }] : [])
    // Old tab names still open the section that took their place
    readonly property var aliases: ({ playback: "player", subtitles: "player", accounts: "tracking", trackers: "tracking", phone: "connections", data: "storage", privacy: "security", tailnet: "advanced", help: "about" })
    function sectionIndex(id) { for (var i = 0; i < sections.length; i++) if (sections[i].id === id) return i; return -1 }
    property string current: sectionIndex(aliases[frame.settingsTab] || frame.settingsTab) >= 0 ? (aliases[frame.settingsTab] || frame.settingsTab) : "appearance"
    // The trail remembers the section, so the rail comes back to it; the hidden sub-page comes
    // back as Browse, the section that opens it
    onCurrentChanged: {
        frame.settingsTab = current
        frame.nav.current.props = Object.assign({}, frame.nav.current.props, { tab: current === "hidden" ? "browse" : current })
    }
    // Opens a section, and with `focus` the row or group of that name in it. The reveal waits
    // a beat in every case: a section just loaded, or one coming back from behind the search
    // results, has not laid out yet. Unsaved Downloads edits ride along on the frame
    // (settingsDrafts) and come back with the section.
    function open(id, focus) {
        clearSearch()
        pendingFocus = focus || ""
        if (current === id) { if (pendingFocus !== "") focusLater.restart(); return true }
        current = id
        return true
    }
    property string pendingFocus: ""
    // A row shown only in some states (a theme picker while colours come from the desktop)
    // falls back to the group that turns it on
    property string pendingFallback: ""
    function openResult(r) { if (open(r.section, r.label)) pendingFallback = r.fallback || "" }
    function clearSearch() { query = ""; search.text = "" }

    Component.onCompleted: {
        var want = String(props.tab || "").toLowerCase()
        want = aliases[want] || want
        // The focus first: when `tab` names the section already loaded, nothing reloads and
        // the reveal has to be started here
        // The shows hidden from Airing now are Library's own page, opened by name or by the old
        // focus Airing used to send
        if (props.focus === "not-interested") want = "hidden"
        else if (props.focus) pendingFocus = props.focus
        if (sectionIndex(want) >= 0 || want === "hidden") current = want
        if (pendingFocus !== "") focusLater.restart()
        forceActiveFocus()
    }
    function focusSearch() { search.focusInput() }
    // Moves the keyboard to the row at `i` of an index or results Repeater, when there is one
    function stepFocus(rows, i) {
        var row = i >= 0 && i < rows.count ? rows.itemAt(i) : null
        if (row) row.area.forceActiveFocus()
    }
    // Named escapePressed, not escape: QML's compiler reserves "escape" and refuses it as a
    // property, method or signal name on any object.
    function escapePressed() {
        if (query !== "") { clearSearch(); return true }
        if (current === "hidden") { open("browse"); return true }
        return false
    }

    // ---- Which index entries want attention, read live
    property var srcs: []
    function readSources() { var s = Door.call("ListSources", {}); if (!s.error) srcs = s.reply.sources }
    Timer { id: sourcesDebounce; interval: 300; onTriggered: page.readSources() }
    Connections {
        target: Door
        function onSourceChanged(s) { sourcesDebounce.restart() }
        function onSourceRemoved(s) { sourcesDebounce.restart() }
        function onScanFinished(s, a, c, r) { sourcesDebounce.restart() }
    }
    Timer { interval: 0; running: true; onTriggered: page.readSources() }
    // Downloads' state, for its dot: searches can run and there is nothing to search, no source
    // list added yet (#1003)
    property var downloads: null
    function readDownloads() { var d = Door.call("GetDownloads", {}); if (!d.error) downloads = d.reply.status }
    Timer { interval: 0; running: true; onTriggered: page.readDownloads() }
    Connections { target: Door; function onDownloadsStatusChanged(status) { page.downloads = status } }
    // An entry that wants attention: a folder gone, no source list to search, an update
    // waiting. A step the person skipped (no list connected) is not one: the dot would never clear
    function warns(id) {
        if (id === "library") return srcs.some(function(s) { return s.available === false })
        if (id === "downloads") return frame.wantsSourceList(downloads)
        if (id === "about") return frame.updatePanel.pending
        return false
    }

    // ---- The search: every row and group, by its name and the words a person might type
    // for it. `label` is the row's own label (or the group's title), so reveal finds it.
    // Built only when a query is typed: it is some 140 catalog lookups nobody else reads.
    function searchIndex() { return [
        ["appearance", words.t("settings-appearance-language"), words.t("settings-find-language.words")],
        ["appearance", words.t("settings-appearance-title-language"), words.t("settings-find-title-language.words")],
        ["appearance", words.t("settings-appearance-mode"), words.t("settings-find-mode.words")],
        ["appearance", words.t("settings-appearance-theme"), words.t("settings-find-theme.words")],
        ["appearance", words.t("settings-appearance-text-size"), words.t("settings-find-text-size.words")],
        ["appearance", words.t("settings-appearance-density"), words.t("settings-find-density.words")],
        ["appearance", words.t("settings-appearance-poster-size"), words.t("settings-find-poster-size.words")],
        ["appearance", words.t("settings-appearance-grid-display"), words.t("settings-find-grid-display.words")],
        ["appearance", words.t("settings-appearance-motion"), words.t("settings-find-reduce-motion.words")],
        ["appearance", words.t("settings-appearance-app-icon"), words.t("settings-find-app-icon.words")],
        ["appearance", words.t("settings-appearance-time-format"), words.t("settings-find-time-format.words")],
        ["appearance", words.t("settings-appearance-date-format"), words.t("settings-find-date-format.words")],
        ["library", words.t("settings-library-folders"), words.t("settings-find-folders.words")],
        ["library", words.t("settings-library-matching"), words.t("settings-find-matching.words")],
        ["library", words.t("settings-library-show-hidden"), words.t("settings-find-hidden-shows.words")],
        ["library", words.t("settings-library-calendar-feed"), words.t("settings-find-calendar.words")],
        ["player", words.t("settings-playback-skip-intros"), words.t("settings-find-skip-intros.words")],
        ["player", words.t("settings-playback-skip-outros"), words.t("settings-find-skip-outros.words")],
        ["player", words.t("settings-playback-my-mpv"), words.t("settings-find-mpv-settings.words")],
        ["player", words.t("settings-playback-name-next"), words.t("settings-find-next-episode.words")],
        ["player", words.t("settings-playback-subtitle-languages"), words.t("settings-find-subtitle-languages.words")],
        ["player", words.t("settings-playback-audio-languages"), words.t("settings-find-audio-languages.words")],
        ["player", words.t("settings-playback-room-name"), words.t("settings-find-room-name.words")],
        ["player", words.t("settings-subtitles-start-over"), words.t("settings-find-start-over.words")],
        ["player", words.t("settings-subtitles-size"), words.t("settings-find-size.words")],
        ["player", words.t("settings-subtitles-position"), words.t("settings-find-position.words")],
        ["player", words.t("settings-subtitles-styled"), words.t("settings-find-styled.words")],
        ["player", words.t("settings-subtitles-font"), words.t("settings-find-font.words")],
        ["player", words.t("settings-subtitles-text-colour"), words.t("settings-find-text-colour.words")],
        ["player", words.t("settings-subtitles-outline"), words.t("settings-find-outline.words")],
        ["player", words.t("settings-subtitles-shadow"), ""],
        ["player", words.t("settings-subtitles-box"), words.t("settings-find-background.words")],
        ["player", words.t("settings-subtitles-bold"), words.t("settings-find-bold.words")],
        ["keys", words.t("settings-keys-player"), words.t("settings-find-keys-player.words")],
        ["keys", words.t("settings-keys-player-around"), words.t("settings-find-keys-player-around.words")],
        ["keys", words.t("settings-keys-around"), words.t("settings-find-keys-around.words")],
        ["keys", words.t("settings-keys-anywhere"), words.t("settings-find-keys-anywhere.words")],
        ["downloads", words.t("settings-downloads-torrent-title"), words.t("settings-find-torrent-client.words")],
        ["downloads", words.t("settings-downloads-roll-title"), words.t("settings-find-next-few.words")],
        ["downloads", words.t("settings-downloads-seeding-title"), words.t("settings-find-seeding.words")],
        ["downloads", words.t("settings-downloads-prune"), words.t("settings-find-unsubscribe.words")],
        ["downloads", words.t("settings-downloads-watched-on-disk"), words.t("settings-find-delete-watched.words")],
        ["downloads", words.t("settings-downloads-last-search"), words.t("settings-find-last-search.words")],
        ["downloads", words.t("endpoint-repos-panel-title"), words.t("settings-find-source-lists.words") + " " + words.t("settings-find-search-sources.words")],
        ["tracking", words.t("settings-accounts-lists"), words.t("settings-find-anime-lists.words")],
        ["tracking", words.t("settings-tracking-update-after-watching"), words.t("settings-find-update-after-watching.words")],
        ["tracking", words.t("settings-tracking-open-menu-on-add"), words.t("settings-find-open-menu-on-add.words")],
        ["tracking", words.t("settings-tracking-show-airing-time"), words.t("settings-find-show-airing-time.words")],
        ["tracking", words.t("settings-accounts-main-list"), words.t("settings-find-main-list.words"), words.t("settings-accounts-lists")],
        ["tracking", words.t("settings-accounts-sync-now"), words.t("settings-find-sync-now.words"), words.t("settings-accounts-lists")],
        ["tracking", words.t("settings-accounts-move-on-hold"), words.t("settings-find-on-hold.words"), words.t("settings-accounts-lists")],
        ["connections", words.t("settings-playback-discord"), words.t("settings-find-discord.words")],
        ["connections", words.t("settings-host-switch"), words.t("settings-find-share-tailscale.words")],
        ["connections", words.t("settings-phone-stream"), words.t("settings-find-stream.words"), words.t("settings-host-switch")],
        ["browse", words.t("settings-browse-show-recommended"), words.t("settings-find-show-recommended.words")],
        ["browse", words.t("settings-appearance-out-now"), words.t("settings-find-out-now.words")],
        ["browse", words.t("settings-appearance-out-now-grid"), words.t("settings-find-out-now-cards.words"), words.t("settings-appearance-out-now")],
        ["browse", words.t("settings-library-hidden-from-airing"), words.t("settings-find-hidden-airing.words")],
        ["storage", words.t("settings-data-back-up-library"), words.t("settings-find-back-up.words")],
        ["storage", words.t("settings-data-restore-from"), words.t("settings-find-restore.words")],
        ["storage", words.t("settings-data-image-cache"), words.t("settings-find-image-cache.words")],
        ["storage", words.t("settings-data-files"), words.t("settings-find-files.words")],
        ["security", words.t("settings-privacy-mode"), words.t("settings-find-privacy.words")],
        ["advanced", words.t("settings-about-usage"), words.t("settings-find-usage.words")],
        ["advanced", words.t("settings-tailnet-owner"), words.t("settings-find-tailnet-owner.words"), words.t("settings-advanced-tailnet"), "tagged"],
        ["advanced", words.t("settings-phone-devices"), words.t("settings-find-devices.words")],
        ["advanced", words.t("settings-paired-title"), words.t("settings-find-paired.words")],
        ["advanced", words.t("settings-playback-room-relay"), words.t("settings-find-room-relay.words")],
        ["advanced", words.t("settings-about-developer"), words.t("settings-find-developer-options.words"), "", "unforced"],
        ["advanced", words.t("settings-about-experimental"), words.t("settings-find-experimental.words")],
        ["advanced", words.t("settings-about-setup"), words.t("settings-find-setup.words")],
        ["advanced", words.t("settings-help-folders"), words.t("settings-find-help-folders.words")],
        ["advanced", words.t("settings-help-more"), words.t("settings-find-help-else.words")],
        ["about", words.t("settings-about-version"), words.t("settings-find-version.words")],
        ["about", words.t("settings-about-updates"), words.t("settings-find-updates.words")],
        ["about", words.t("settings-about-licenses"), words.t("settings-find-licenses.words")],
        ["about", words.t("settings-about-privacy-policy"), words.t("settings-find-privacy-policy.words")],
        ["about", words.t("settings-about-ratings"), words.t("settings-find-ratings.words"), words.t("settings-about-credits")],
        ["about", words.t("settings-about-tmdb-credit"), words.t("settings-find-tmdb.words")],
        ["supporters", words.t("settings-supporters-ways"), words.t("settings-find-supporters.words")]
    ] }
    property string query: ""
    // Whether this computer is tagged in the tailnet, asked once a search starts: only then
    // does Advanced have the row that says whose it is
    property bool tagged: false
    readonly property bool searching: query.trim() !== ""
    onSearchingChanged: {
        if (!searching) return
        var r = Door.call("ListTailnetDevices", {})
        if (!r.error) tagged = !!r.reply.tagged
    }
    Connections {
        target: Door
        function onEvent(envelope) { if (envelope.kind === "TailnetDevicesChanged") page.tagged = !!envelope.body.tagged }
    }
    readonly property var results: {
        var q = query.trim().toLowerCase()
        if (q === "") return []
        var terms = q.split(/\s+/)
        var out = []
        searchIndex().forEach(function(e) {
            if (sectionIndex(e[0]) < 0) return
            // The switch ANIBEAM_DEV=1 hides
            if (e[4] === "unforced" && Dev.forced) return
            if (e[4] === "tagged" && !tagged) return
            var hay = (e[1] + " " + e[2] + " " + sections[sectionIndex(e[0])].name).toLowerCase()
            var named = e[1].toLowerCase().indexOf(q) >= 0
            if (terms.every(function(w) { return hay.indexOf(w) >= 0 })) out.push({ section: e[0], label: e[1], named: named, fallback: e[3] || "" })
        })
        out.sort(function(a, b) { return (b.named ? 1 : 0) - (a.named ? 1 : 0) })
        return out
    }

    // ---- Geometry: the index and the section side by side, the pair centred in the page (#1012)
    // with the same margin on both sides, the search on top of the index. The section's column
    // is the measure SettingsTab sets its rows to; the stage itself runs on to the window's right
    // edge, so the wheel scrolls the section from the margin and its scroll bar sits at the edge.
    // A page too narrow for the named index beside a readable column (#1133) folds the index to
    // its glyphs, each named by its tip, and lays the search across the top of both. It folds
    // where the named layout's own column would drop under its floor, so the column never sits
    // clamped at the floor in a window it does not fit.
    readonly property real topInset: theme.space(7)
    readonly property real namedIndexWidth: page.width < theme.space(270) ? theme.space(60) : theme.space(74)
    readonly property real namedSpare: page.width - namedIndexWidth - theme.space(14) - theme.space(22)
    readonly property bool compact: namedSpare < theme.space(100)
    readonly property real indexWidth: compact ? theme.space(11) : namedIndexWidth
    readonly property real columnGap: compact ? theme.space(6) : theme.space(14)
    readonly property real sectionWidth: compact
        ? Math.max(0, Math.min(theme.space(210), page.width - indexWidth - columnGap - theme.space(12)))
        : Math.min(theme.space(210), namedSpare)
    readonly property real sideInset: Math.max(compact ? theme.space(6) : theme.space(8), Math.round((page.width - indexWidth - columnGap - sectionWidth) / 2))
    // Where the index and the section start: under the search, which sits over the index alone
    // while it has its names, and over the pair once it folds
    readonly property real bodyTop: topInset + search.height + theme.space(4)

    SearchField {
        id: search
        objectName: "settings-search"
        x: page.sideInset
        y: page.topInset
        width: page.compact ? page.indexWidth + page.columnGap + page.sectionWidth : page.indexWidth
        placeholder: words.t("settings-search-placeholder")
        shortcut: "/"
        onTextChanged: page.query = text
        onAccepted: if (page.results.length) page.openResult(page.results[0])
    }

    // ---- The index
    Flickable {
        id: indexPane
        objectName: "settings-index"
        x: page.sideInset
        y: page.bodyTop
        width: page.indexWidth
        height: page.height - y
        contentHeight: indexCol.height + theme.space(10)
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        WheelStep { flick: indexPane }
        Column {
            id: indexCol
            width: indexPane.width
            Repeater {
                id: indexEntries
                model: page.sections
                Column {
                    id: entryWrap
                    required property var modelData
                    required property int index
                    readonly property Item area: hover
                    width: indexCol.width
                    Item {
                        visible: !!entryWrap.modelData.groupBreak
                        width: parent.width
                        height: theme.space(5)
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            x: page.compact ? theme.space(2) : theme.space(4)
                            width: parent.width - x * 2
                            height: 1
                            color: theme.line
                        }
                    }
                    Rectangle {
                        id: entry
                        property var modelData: entryWrap.modelData
                        // Browse stays lit on its own sub-page, the shows hidden from Airing now
                        readonly property bool active: page.query === "" && (page.current === modelData.id || (page.current === "hidden" && modelData.id === "browse"))
                        objectName: "settings-tabs-" + modelData.id
                        width: indexCol.width
                        height: theme.space(11)
                        radius: theme.radiusTile
                        color: entry.active ? theme.accentSoft : hover.containsMouse ? theme.tile : "transparent"
                        border.width: entry.active ? 1 : 0
                        border.color: theme.accentEdge
                        Icon {
                            id: glyph
                            x: page.compact ? (entry.width - width) / 2 : theme.space(4)
                            anchors.verticalCenter: parent.verticalCenter
                            glyph: entry.modelData.icon
                            size: theme.space(5)
                            color: entry.active ? theme.accentInk : theme.text
                        }
                        Label {
                            id: entryName
                            visible: !page.compact
                            anchors.left: glyph.right
                            anchors.leftMargin: theme.space(3.5)
                            anchors.right: dot.left
                            anchors.rightMargin: theme.space(2)
                            anchors.verticalCenter: parent.verticalCenter
                            text: entry.modelData.name
                            role: "title"
                            font.pointSize: theme.typeNormal
                            color: entry.active ? theme.accentInk : theme.text
                            elide: Text.ElideRight
                        }
                        // The section wants attention
                        Rectangle {
                            id: dot
                            objectName: "settings-tabs-" + entry.modelData.id + "-dot"
                            visible: page.warns(entry.modelData.id)
                            // Folded, it sits over the glyph's top right, as the rail's badges do
                            x: page.compact ? entry.width - width - theme.space(1.5) : entry.width - width - theme.space(4)
                            y: page.compact ? theme.space(1.5) : (entry.height - height) / 2
                            width: theme.space(2); height: width; radius: width / 2
                            color: theme.red
                        }
                        // A Tab stop; Up and Down walk the index, Return opens. The ring sits on
                        // the entry's edge, since the index clips at its sides.
                        PressArea {
                            Accessible.name: theme.nameNear(parent)
                            // The red dot, said aloud: the section wants attention
                            Accessible.description: page.warns(entry.modelData.id) ? words.t("settings-needs-attention") : ""
                            id: hover
                            anchors.fill: parent
                            ring: false
                            onActivated: page.open(entry.modelData.id)
                            Keys.onUpPressed: page.stepFocus(indexEntries, entryWrap.index - 1)
                            Keys.onDownPressed: page.stepFocus(indexEntries, entryWrap.index + 1)
                        }
                        FocusRing { shown: hover.activeFocus; outset: 0 }
                        // Folded to its glyph, or its name cut short by a large text size, the
                        // entry is named by its tip
                        Tooltip { text: page.compact || entryName.truncated ? entry.modelData.name : "" }
                    }
                }
            }
        }
    }
    // ---- The section, or the search's results while there is a query
    Item {
        id: stage
        x: indexPane.x + indexPane.width + page.columnGap
        y: page.compact ? page.bodyTop : page.topInset
        width: page.width - x
        height: page.height - y
        Loader {
            id: content
            anchors.fill: parent
            // Hidden by opacity, not visibility, so the section keeps its layout and its scroll
            // under the results
            opacity: page.query === "" ? 1 : 0
            enabled: page.query === ""
            source: "Settings" + ({ appearance: "Appearance", library: "Library", player: "Player", keys: "Keys",
                                     downloads: "Downloads", tracking: "Tracking", connections: "Connections", plugins: "Plugins", browse: "Browse",
                                     storage: "Storage", security: "Security", advanced: "Advanced", about: "About",
                                     supporters: "Supporters", experimental: "Experimental", developer: "Developer", hidden: "HiddenAiring" })[page.current] + "Tab.qml"
            onLoaded: {
                item.contentY = frame.settingsScroll[page.current] || 0
                if (page.pendingFocus !== "") focusLater.restart()
            }
            Timer {
                id: focusLater; interval: 150
                onTriggered: {
                    if (content.item && !content.item.reveal(page.pendingFocus) && page.pendingFallback !== "") content.item.reveal(page.pendingFallback)
                    page.pendingFocus = ""; page.pendingFallback = ""
                }
            }
            Connections {
                target: content.item
                function onContentYChanged() { var s = Object.assign({}, frame.settingsScroll); s[page.current] = content.item.contentY; frame.settingsScroll = s }
            }
        }
        // The results: one row per match, the section it lives in under its name
        Flickable {
            id: found
            anchors.fill: parent
            visible: page.query !== ""
            contentHeight: foundCol.height + theme.space(10)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            WheelStep { flick: found }
            Column {
                id: foundCol
                width: Math.min(found.width - theme.space(6), theme.space(210))
                spacing: theme.space(2)
                Label {
                    text: page.results.length ? words.t("settings-results", { count: page.results.length }) : words.t("settings-results-none")
                    role: "display"
                    font.pointSize: theme.typeHeading
                    bottomPadding: theme.space(6)
                }
                Rectangle {
                    visible: page.results.length > 0
                    width: parent.width
                    height: resultsCol.height + theme.space(3)
                    radius: theme.radiusTile
                    color: theme.tile
                    Column {
                        id: resultsCol
                        x: theme.space(1.5); y: theme.space(1.5)
                        width: parent.width - theme.space(3)
                        Repeater {
                            id: resultRows
                            model: page.results
                            Rectangle {
                                id: hit
                                required property var modelData
                                required property int index
                                readonly property Item area: hitMouse
                                objectName: "settings-result-" + index
                                width: resultsCol.width
                                height: theme.space(15)
                                radius: theme.radiusInner(theme.space(1.5))
                                color: hitMouse.containsMouse ? theme.raised : "transparent"
                                Icon {
                                    id: hitGlyph
                                    x: theme.space(3.5)
                                    anchors.verticalCenter: parent.verticalCenter
                                    glyph: page.sections[page.sectionIndex(hit.modelData.section)].icon
                                    color: theme.textDim
                                }
                                // Bounded by the chevron, so a long setting name is cut short
                                // before it and the row's tip carries the whole of it
                                Column {
                                    anchors.left: hitGlyph.right; anchors.leftMargin: theme.space(3.5)
                                    anchors.right: hitChevron.left; anchors.rightMargin: theme.space(3.5)
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: theme.space(0.5)
                                    Label { id: hitName; width: parent.width; text: hit.modelData.label; role: "ui"; elide: Text.ElideRight }
                                    Label { width: parent.width; text: page.sections[page.sectionIndex(hit.modelData.section)].name; role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim; elide: Text.ElideRight }
                                }
                                Icon {
                                    id: hitChevron
                                    anchors.right: parent.right; anchors.rightMargin: theme.space(4)
                                    anchors.verticalCenter: parent.verticalCenter
                                    glyph: "chevron-right"
                                    size: theme.space(4)
                                    color: theme.textFaint
                                }
                                PressArea { id: hitMouse; anchors.fill: parent; onActivated: page.openResult(hit.modelData); Accessible.name: theme.nameNear(parent)
                                            // A Tab stop; Up and Down walk the results
                                            Keys.onUpPressed: page.stepFocus(resultRows, hit.index - 1)
                                            Keys.onDownPressed: page.stepFocus(resultRows, hit.index + 1) }
                                Tooltip { text: hitName.truncated ? hit.modelData.label : "" }
                            }
                        }
                    }
                }
            }
        }
    }
}
