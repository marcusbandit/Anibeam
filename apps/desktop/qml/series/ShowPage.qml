// The page for one AniList show the library does not have (#779): everything the core holds
// for it, under the Series page's own head (#1745): the backdrop across the window, the
// poster, the logo or the title, the facts as pills and one row of actions. It says plainly that the library does not have it, and
// Get episodes opens Downloads' Get view with the title filled in; nothing downloads until
// a release is picked. The list status pill and the score work as on any series, through the
// tracker. The first opening reads AniList once for the relations, AniList's own
// recommendations and the trailer, then ani.zip, fanart.tv and TheTVDB for the logo and the
// backdrop; the page fills in when that read lands.
//
// Once files for the show land in the library, the page becomes its Series page in place.
//
// props: { anilist } - the AniList id.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: page
    objectName: "show-page"
    property var props: ({})
    property string title: show ? show.title : words.t("show-title")
    property alias scrollY: scroll.contentY
    function escapePressed() { return false }
    Keys.onPressed: function(event) { scroll.keyPressed(event) }

    readonly property int anilistId: props.anilist || 0
    property var show: null
    property var reading: null
    function load() {
        var r = Door.call("GetShowPage", { anilist_id: page.anilistId })
        if (r.error) { frame.fail(r.error, page.load); return }
        page.show = r.reply.page
        if (r.reply.reading !== undefined && r.reply.reading !== null) page.reading = r.reply.reading
        // In the library now: this is its series page
        if (page.show.owned) frame.nav.replace("series", { id: page.show.owned }, page.show.title)
    }
    Component.onCompleted: load()
    // Shown again: see Frame.qml, the pages. A read or a write that ended meanwhile is in the read
    function returned(changed) { if (changed) { page.reading = null; page.writing = null; page.load() } }
    Connections {
        target: Door
        enabled: page.visible
        function onEvent(envelope) {
            if (envelope.kind === "ShowPageRead" && envelope.body.anilist_id === page.anilistId) { page.reading = null; page.load() }
            if (envelope.kind === "RecommendedRefreshed") page.load()
        }
        // Only to see the show land in the library; the core never reads AniList twice in a row for it
        function onSeriesChanged() { seriesDebounce.restart() }
        function onJobFinished(job) { if (page.writing !== null && job === page.writing) { page.writing = null; page.load() } }
        function onJobFailed(job) { if (job === page.reading) page.reading = null; if (job === page.writing) page.writing = null }
        function onJobCancelled(job) { if (job === page.reading) page.reading = null; if (job === page.writing) page.writing = null }
    }
    property var writing: null
    Timer { id: seriesDebounce; interval: 500; onTriggered: page.load() }

    readonly property var s: show || ({})
    function formatLabel(f) { return words.formatLabel(f) }
    function statusLabel(st) { return words.releaseStatus(st) }
    readonly property var otherTitles: {
        var out = []
        var names = [s.title, s.english, s.romaji, s.native]
        for (var i = 0; i < names.length; i++) if (names[i] && out.indexOf(names[i]) < 0) out.push(names[i])
        return out
    }
    readonly property bool tracked: !!Door.trackers && ((!!Door.trackers.anilist && Door.trackers.anilist.connected === true)
                                                      || (!!Door.trackers.mal && Door.trackers.mal.connected === true))
    readonly property bool hasScore: s.score !== null && s.score !== undefined
    function listText(st) {
        var id = { Watching: "status-watching", Repeating: "status-rewatching", Completed: "status-completed", Paused: "status-on-hold",
                   Dropped: "status-dropped", Planning: "status-planning" }[st]
        return words.t(id || "show-add-to-list")
    }

    function setStatus(status, label) {
        var r = Door.call("SetShowListStatus", { anilist_id: page.anilistId, status: status })
        if (r.error) { frame.fail(r.error); return }
        if (r.reply && r.reply.job !== undefined) { page.writing = r.reply.job; frame.toast(words.t("show-moving-to", { list: label })) }
        else { frame.toast(words.t("show-moved-to", { list: label })); page.load() }
    }
    function statusItems() {
        var lists = [{ status: "Watching", msg: "status-watching", icon: "play" },
                     { status: "Repeating", msg: "status-rewatching", icon: "rotate-ccw" },
                     { status: "Planning", msg: "status-planning", icon: "bookmark" },
                     { status: "Completed", msg: "status-completed", icon: "circle-check" },
                     { status: "Paused", msg: "status-on-hold", icon: "pause" },
                     { status: "Dropped", msg: "status-dropped", icon: "ban" }]
        return lists.map(function(l) {
            var text = words.t(l.msg)
            return { text: text, icon: l.icon, enabled: l.status !== page.s.list_status,
                     action: function() { page.setStatus(l.status, text) } }
        })
    }
    function setScore(v) {
        var r = Door.call("SetShowScore", { anilist_id: page.anilistId, score: v })
        if (r.error) { frame.fail(r.error); return }
        if (r.reply && r.reply.job !== undefined) page.writing = r.reply.job
        else page.load()
    }
    function getEpisodes() {
        frame.go("downloads", { hit: { id: page.anilistId, title: s.title, romaji: s.romaji || "", english: s.english || "", native: s.native || "",
                                       cover_url: s.poster || "", episodes: s.episodes || 0, format: s.format || "", year: s.year || 0 } })
    }
    function open(x) {
        if (x.owned) frame.go("series", { id: x.owned }, x.title)
        else frame.go("show", { anilist: x.anilist_id }, x.title)
    }
    function relationLabel(k) { return words.relationLabel(k) || words.t("show-relation-related") }

    // ---- The band's colour, the way the Series page reads it off the poster
    PosterTone { id: toneOf; source: page.s.poster ? Fmt.fileUrl(page.s.poster) : "" }
    readonly property color bandBase: theme.bandBase(toneOf.tone, page.s.poster ? 0.5 : 0.25)
    readonly property color inkAccent: theme.bandAccent(toneOf.tone, bandBase)
    readonly property color ink: theme.onArt
    readonly property color inkDim: theme.onArtDim
    readonly property bool hasBackdrop: !!page.s.backdrop
    readonly property bool hasHeadArt: hasBackdrop || !!page.s.poster
    readonly property bool isAiring: page.s.status === "RELEASING"
    readonly property bool hasAverage: page.s.average_score !== null && page.s.average_score !== undefined
    readonly property bool hasForecast: page.s.forecast !== null && page.s.forecast !== undefined
    // Details folds out the facts that are not pills of their own, as on a series page
    property bool factsOpen: false
    property bool factsFolding: false
    readonly property var factList: {
        var f = []
        if (statusLabel(s.status)) f.push({ icon: "activity", text: statusLabel(s.status) })
        if (formatLabel(s.format)) f.push({ icon: "tv", text: formatLabel(s.format) })
        if (s.year) f.push({ icon: "calendar", text: String(s.year) })
        if (s.format === "MOVIE" && s.duration) f.push({ icon: "clock", text: words.runtime(s.duration) })
        else {
            if (s.episodes) f.push({ icon: "list", text: words.t("count-episodes", { count: s.episodes }) })
            if (s.duration) f.push({ icon: "clock", text: words.t("show-runtime-each", { runtime: words.runtime(s.duration) }) })
        }
        return f
    }

    component Heading: SectionHead { height: theme.space(10); inset: theme.space(1) }
    component Pill: HeadPill {}
    // A row of small posters that open their show
    component PosterRow: Flow {
        id: posterRow
        property var items: []
        property bool labelled: false
        width: parent ? parent.width : 0
        spacing: theme.space(3)
        Repeater {
            model: posterRow.items
            Column {
                required property var modelData
                spacing: theme.space(1)
                RecommendationCard {
                    objectName: "show-poster-" + modelData.anilist_id
                    rec: modelData
                    onOpened: page.open(modelData)
                }
                Label {
                    visible: posterRow.labelled
                    width: theme.space(32)
                    text: modelData.format ? words.t("show-relation-format", { relation: page.relationLabel(modelData.relation), format: page.formatLabel(modelData.format) }) : page.relationLabel(modelData.relation)
                    role: "ledger"; color: theme.textDim
                    elide: Text.ElideRight
                }
            }
        }
    }

    PageScroll {
        id: scroll
        anchors.fill: parent

        Button {
            objectName: "show-back"
            onArt: true
            small: true
            flat: true
            icon: "chevron-left"
            text: frame.nav.backLabel
            onClicked: frame.nav.back()
        }

        // ---- The head, as on a series page (#1452, #1745): the backdrop across the window's
        // width behind the poster and the words, fading into the page; over it one left edge
        // for the poster, the logo (or the title), the facts, the genres, the studio and one
        // row of actions
        Item {
            id: band
            objectName: "show-head"
            // Under Back in the column, so the art can run up behind it
            z: -1
            width: parent.width
            readonly property real posterH: theme.space(72)
            readonly property real topPad: page.hasHeadArt ? theme.space(52) : theme.space(10)
            readonly property real tail: theme.space(10)
            readonly property real contentH: Math.max(posterH, bandWords.implicitHeight)
            height: topPad + contentH + tail

            HeadArt {
                x: -scroll.gutter
                y: -(band.y + theme.space(7))
                width: scroll.width
                height: band.height - y
                base: page.bandBase
                backdrop: page.s.backdrop || ""
                backdropTop: !!page.s.backdrop && page.s.backdrop === page.s.banner
                poster: page.s.poster || ""
            }

            PosterImage {
                id: posterBox
                x: 0
                y: band.topPad + Math.max(0, band.contentH - band.posterH)
                height: band.posterH
                width: Math.round(height * 2 / 3)
                color: theme.artGlass
                source: page.s.poster ? Fmt.fileUrl(page.s.poster) : ""
                sourceSize: Qt.size(theme.posterDecodeSize.width * 2, theme.posterDecodeSize.height * 2)
                Label { visible: !page.s.poster; anchors.centerIn: parent; msg: "show-no-poster"; color: page.inkDim; role: "ui"; font.pointSize: theme.typeSmall }
            }

            // The words end on the poster's bottom edge, so the actions line up with it
            Column {
                id: bandWords
                x: posterBox.width + theme.space(8)
                y: band.topPad + band.contentH - implicitHeight
                width: band.width - x
                spacing: theme.space(3)

                // The logo, sized by area as on a series page (#1470); the title otherwise
                Item {
                    id: titleBlock
                    width: parent.width
                    readonly property bool logoShown: logo.status === Image.Ready && logo.implicitWidth > 0
                    readonly property real logoRatio: logoShown ? logo.implicitWidth / Math.max(1, logo.implicitHeight) : 1
                    readonly property real logoArea: theme.space(56) * theme.space(56)
                    readonly property real logoMaxH: theme.space(48)
                    readonly property real logoW: Math.round(Math.min(Math.sqrt(logoArea * logoRatio), width, logoMaxH * logoRatio))
                    height: logoShown ? Math.round(logoW / logoRatio) : titleLabel.height
                    Picture {
                        id: logo
                        objectName: "show-logo"
                        visible: titleBlock.logoShown
                        width: titleBlock.logoW
                        height: parent.height
                        from: page.s.logo && Door.preferences.series_logos !== false ? page.s.logo : ""
                        box: Qt.size(0, 0)
                        fillMode: Image.PreserveAspectFit
                        horizontalAlignment: Image.AlignLeft
                        verticalAlignment: Image.AlignBottom
                        mipmap: true
                        Accessible.role: Accessible.Heading
                        Accessible.name: page.title
                    }
                    Label {
                        id: titleLabel
                        visible: !titleBlock.logoShown
                        width: parent.width
                        text: page.s.title || (page.s.known === false ? words.t("show-reading-anilist") : "")
                        role: "display"
                        color: page.ink
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        lineHeight: theme.lineTight
                    }
                }

                // The facts as pills: AniList's average, airing, the forecast, then Details
                Flow {
                    objectName: "show-facts"
                    width: parent.width
                    spacing: theme.space(2)
                    Pill {
                        objectName: "show-average"
                        visible: page.hasAverage
                        logo: Qt.resolvedUrl("../../assets/icons/anilist-brand.svg")
                        text: page.hasAverage ? words.score(page.s.average_score / 10) : ""
                        ink: page.inkAccent
                        Accessible.name: page.hasAverage ? words.t("series-page-average-score", { score: words.score(page.s.average_score / 10) }) : ""
                        Tooltip { text: page.hasAverage ? words.t("series-page-average-score", { score: words.score(page.s.average_score / 10) }) : "" }
                    }
                    Pill {
                        visible: page.isAiring
                        icon: "radio"
                        ink: page.inkAccent
                        Accessible.name: page.statusLabel(page.s.status)
                        Tooltip { text: page.isAiring ? page.statusLabel(page.s.status) : "" }
                    }
                    Pill {
                        objectName: "show-forecast"
                        visible: page.hasForecast
                        icon: "sparkles"
                        text: page.hasForecast ? words.t("show-forecast", { percent: String(page.s.forecast) }) : ""
                    }
                    Pill {
                        objectName: "show-details"
                        visible: page.factList.length > 0
                        icon: page.factsOpen ? "chevron-left" : "ellipsis"
                        clickable: true
                        Accessible.name: words.t(page.factsOpen ? "series-facts-hide-details" : "series-facts-details")
                        Tooltip { msg: page.factsOpen ? "series-facts-hide-details" : "series-facts-details" }
                        onClicked: { page.factsFolding = true; foldSettle.restart(); page.factsOpen = !page.factsOpen }
                        Timer { id: foldSettle; interval: 250; onTriggered: page.factsFolding = false }
                    }
                    Repeater {
                        model: page.factsOpen ? page.factList.length : 0
                        Pill {
                            required property int index
                            readonly property var row: page.factList[index] || ({})
                            quiet: true; icon: row.icon || ""; text: row.text || ""
                        }
                    }
                    add: Transition {
                        enabled: !theme.reducedMotion && page.factsFolding
                        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: theme.motionNormal; easing.type: theme.easeOut }
                        NumberAnimation { property: "scale"; from: 0.85; to: 1; duration: theme.motionNormal; easing.type: theme.easeOut }
                    }
                    move: Transition {
                        enabled: !theme.reducedMotion
                        NumberAnimation { properties: "x,y"; duration: theme.motionNormal; easing.type: theme.easeOut }
                    }
                }
                // The genres, quieter than the facts
                Flow {
                    visible: (page.s.genres || []).length > 0
                    width: parent.width
                    spacing: theme.space(2)
                    Repeater {
                        model: page.s.genres || []
                        Pill { required property string modelData; text: modelData; quiet: true }
                    }
                }
                Row {
                    visible: (page.s.studios || []).length > 0
                    spacing: theme.space(1.5)
                    Label { msg: "series-studio"; role: "ui"; color: page.inkDim }
                    Label { text: (page.s.studios || [])[0] || ""; role: "ui"; font.weight: theme.roleWeight("title"); color: page.ink }
                }
                // Not in the library, said plainly where a series shows its progress
                Row {
                    objectName: "show-not-in-library"
                    spacing: theme.space(2)
                    Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "hard-drive"; color: page.inkDim; size: theme.space(3.5) }
                    Label { anchors.verticalCenter: parent.verticalCenter; msg: "show-not-in-library"; role: "ledger"; color: page.inkDim }
                }
                // One row of actions, every one the same height: get episodes, the list, your
                // score, the trailer and the trackers' own pages
                Flow {
                    objectName: "show-actions"
                    width: parent.width
                    spacing: theme.space(2.5)
                    Button {
                        objectName: "show-get"
                        onArt: true
                        primary: true
                        tint: page.inkAccent
                        icon: "download"
                        msg: "show-get-episodes"
                        onClicked: page.getEpisodes()
                    }
                    Button {
                        id: listButton
                        objectName: "show-list"
                        onArt: true
                        ghost: true
                        icon: page.s.list_status ? frame.listIcon(page.s.list_status) : "bookmark"
                        text: page.listText(page.s.list_status)
                        onClicked: {
                            if (!page.tracked) { frame.openConnect("Anilist"); return }
                            var p = listButton.mapToItem(null, 0, listButton.height + theme.space(1))
                            frame.openMenu(p.x, p.y, page.statusItems(), { from: listButton })
                        }
                    }
                    Button {
                        id: rateButton
                        objectName: "show-score"
                        onArt: true
                        ghost: true
                        icon: "star"
                        text: page.hasScore ? words.t("series-your-score", { score: words.score(page.s.score) }) : words.t("series-rate")
                        onClicked: {
                            if (!page.tracked) { frame.openConnect("Anilist"); return }
                            scorePicker.openAt(rateButton, page.hasScore ? page.s.score : -1)
                        }
                    }
                    Button {
                        objectName: "show-trailer"
                        onArt: true
                        visible: !!page.s.trailer
                        ghost: true
                        icon: "clapperboard"
                        msg: "show-trailer"
                        onClicked: frame.openLink(page.s.trailer)
                    }
                    Button {
                        objectName: "show-anilist"
                        onArt: true
                        round: true
                        ghost: true
                        icon: "anilist"
                        accessibleName: words.t("series-open-anilist")
                        onClicked: frame.openLink(page.s.site_url || ("https://anilist.co/anime/" + page.anilistId))
                        Tooltip { msg: "series-open-anilist" }
                    }
                    Button {
                        objectName: "show-mal"
                        onArt: true
                        visible: !!page.s.mal_id
                        round: true
                        ghost: true
                        icon: "myanimelist"
                        accessibleName: words.t("series-open-mal")
                        onClicked: frame.openLink("https://myanimelist.net/anime/" + page.s.mal_id)
                        Tooltip { msg: "series-open-mal" }
                    }
                }
            }
        }

        // ---- The sections under the head, one gap between each and a wider one above the first
        Column {
            width: parent.width
            topPadding: theme.space(8)
            spacing: theme.space(9)

            // ---- Because you watched: the user's own shows this one is most like
            Column {
                objectName: "show-because"
                width: parent.width
                spacing: theme.space(3)
                visible: (page.s.because || []).length > 0 || (page.s.hidden_loved || 0) > 0
                Heading { text: words.t("show-because-you-watched"); fact: (page.s.hidden_loved || 0) > 0 ? words.t("show-hidden-loved", { count: page.s.hidden_loved }) : "" }
                Flow {
                    width: parent.width
                    spacing: theme.space(4)
                    Repeater {
                        model: page.s.because || []
                        Column {
                            required property var modelData
                            spacing: theme.space(1.5)
                            RecommendationCard {
                                width: theme.space(40)
                                rec: { "anilist_id": modelData.anilist_id, "title": modelData.title, "poster": modelData.poster, "owned": modelData.owned, "list_status": "" }
                                onOpened: page.open(modelData)
                            }
                            Label {
                                text: modelData.score !== null && modelData.score !== undefined ? words.t("show-you-gave-it", { score: words.score(modelData.score) }) : ""
                                role: "ledger"; color: theme.textDim
                            }
                        }
                    }
                }
            }

            // ---- The story
            Column {
                width: parent.width
                spacing: theme.space(3)
                visible: !!page.s.synopsis
                Heading { text: words.t("show-story") }
                // The series page's reading measure, so the two heads read alike
                Label {
                    width: Math.min(parent.width, theme.space(140))
                    text: page.s.synopsis || ""
                    role: "ui"
                    color: theme.textDim
                    wrapMode: Text.Wrap
                }
            }

            // ---- The other titles, as on a series page: selectable, to copy into a search
            Column {
                objectName: "show-other-titles"
                width: parent.width
                spacing: theme.space(3)
                visible: page.otherTitles.length > 1
                Heading { text: words.t("series-other-titles") }
                Column {
                    width: Math.min(parent.width, theme.space(140))
                    spacing: theme.space(1.5)
                    Repeater {
                        model: page.otherTitles
                        TextEdit {
                            required property string modelData
                            width: parent.width
                            text: modelData
                            readOnly: true
                            selectByMouse: true
                            color: theme.textDim
                            selectionColor: theme.accentSoft
                            selectedTextColor: theme.text
                            wrapMode: TextEdit.Wrap
                            font.family: theme.roleFamily("ui"); font.pointSize: theme.roleSize("ui"); font.weight: theme.roleWeight("ui")
                            font.variableAxes: theme.roleAxes("ui")
                        }
                    }
                }
            }

            // ---- The tags; the genres sit in the head, and a spoiler tag is never among them
            Column {
                width: parent.width
                spacing: theme.space(3)
                visible: (page.s.tags || []).length > 0
                Heading { text: words.t("series-tags") }
                Flow {
                    width: parent.width
                    spacing: theme.space(1.5)
                    Repeater { model: (page.s.tags || []).slice(0, 16); Chip { required property var modelData; text: modelData.rank ? modelData.name + " " + modelData.rank + "%" : modelData.name; mono: false } }
                }
            }

            // ---- Related shows, prequels and sequels first
            Column {
                objectName: "show-relations"
                width: parent.width
                spacing: theme.space(3)
                visible: (page.s.relations || []).length > 0
                Heading { text: words.t("show-related") }
                PosterRow { items: page.s.relations || []; labelled: true }
            }

            // ---- AniList's own recommendations
            Column {
                objectName: "show-recommendations"
                width: parent.width
                spacing: theme.space(3)
                visible: (page.s.recommendations || []).length > 0
                Heading { text: words.t("show-recommendations"); fact: words.t("show-from-anilist") }
                PosterRow { items: page.s.recommendations || [] }
            }
        }

        Label {
            visible: page.reading !== null
            text: words.t("show-reading-rest")
            role: "ui"; color: theme.textDim
        }
    }

    ScorePicker { id: scorePicker; parent: frame.overlay
        onSaved: function(v) { page.setScore(v) }
        onCleared: page.setScore(0) }
}
