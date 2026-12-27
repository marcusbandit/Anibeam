// Recommended for you, whole (#779): Home's row opened out into a grid, best first, with the
// same switch over it and the same hover card. The scope is Home's preference, so a pick
// here holds there too.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: page
    objectName: "recommended-page"
    property var props: ({})
    property string title: words.t("recommended-title")
    property alias scrollY: scroll.contentY
    function escapePressed() { return false }
    Keys.onPressed: function(event) { scroll.keyPressed(event) }

    readonly property real gap: theme.space(4)
    readonly property var scopes: ["All", "InLibrary", "OnList"]
    readonly property string scope: Door.preferences.home_recommended || "All"
    property var recommended: null
    property var refreshing: null
    readonly property var list: recommended ? recommended.shows : []
    readonly property var counts: recommended ? recommended.counts : ({ all: 0, in_library: 0, on_list: 0 })
    // Read off the Qt thread: the read parses the whole ranking
    property int token: -1
    function load() {
        var t = page.token = frame.callAsync("ListRecommended", { scope: page.scope }, function(reply) {
            if (t !== page.token) return
            page.token = -1
            if (reply.error) { frame.fail(reply.error, page.load); return }
            page.recommended = reply.reply.recommended
            page.refreshing = reply.reply.refreshing === undefined ? null : reply.reply.refreshing
        }, page)
    }
    Timer { id: debounce; interval: 500; onTriggered: page.load() }
    function setScope(s) {
        frame.setPrefs({ home_recommended: s })
    }
    function refresh() {
        var r = Door.call("RefreshRecommended", { force: true })
        if (r.error) { frame.fail(r.error); return }
        page.refreshing = r.reply.job !== undefined ? r.reply.job : null
    }
    function openShow(s) {
        if (s.owned) frame.go("series", { id: s.owned }, s.title)
        else frame.go("show", { anilist: s.anilist_id }, s.title)
    }
    onScopeChanged: load()
    Component.onCompleted: load()
    // Shown again: see Frame.qml, the pages
    function returned(changed) { if (changed) page.load() }
    Connections {
        target: Door
        enabled: page.visible
        function onEvent(envelope) { if (envelope.kind === "RecommendedRefreshed") { page.refreshing = null; page.load() } }
        function onSeriesChanged() { debounce.restart() }
        function onTrackersChanged() { debounce.restart() }
        // A fit that failed or was stopped says nothing else; Rank again comes back
        function onJobFailed(job) { if (job === page.refreshing) page.refreshing = null }
        function onJobCancelled(job) { if (job === page.refreshing) page.refreshing = null }
    }
    readonly property string fittedFact: {
        if (!recommended || !recommended.fitted_at) return ""
        var mins = Math.max(0, Math.floor((Date.now() / 1000 - recommended.fitted_at) / 60))
        return mins < 60 ? words.t("recommended-ranked-minutes", { minutes: Math.max(1, mins) })
            : mins < 1440 ? words.t("recommended-ranked-hours", { hours: Math.floor(mins / 60) })
            : words.t("recommended-ranked-days", { days: Math.floor(mins / 1440) })
    }

    RecommendedHover {
        id: hover
        onOpened: function(s) { page.openShow(s) }
    }
    Connections { target: scroll; function onContentYChanged() { hover.close() } }

    PageScroll {
        id: scroll
        anchors.fill: parent

        // ---- The head: back, the title, when it was ranked, the scope and Rank again
        PageHead {
            text: words.t("recommended-title")
            summary: page.fittedFact
            summaryName: "recommended-ranked"
            leading: Button {
                objectName: "recommended-back"
                anchors.verticalCenter: parent.verticalCenter
                small: true
                flat: true
                icon: "chevron-left"
                text: frame.nav.backLabel
                onClicked: frame.nav.back()
            }
            Seg {
                objectName: "recommended-scope"
                anchors.verticalCenter: parent.verticalCenter
                accessibleName: words.t("recommended-scope-name")
                options: [{ text: words.t("recommended-scope-all"), name: "all", count: page.counts.all },
                          { text: words.t("recommended-scope-library"), name: "library", count: page.counts.in_library },
                          { text: words.t("recommended-scope-list"), name: "list", count: page.counts.on_list }]
                index: Math.max(0, page.scopes.indexOf(page.scope))
                onPicked: function(i) { page.setScope(page.scopes[i]) }
            }
            Button {
                objectName: "recommended-refresh"
                anchors.verticalCenter: parent.verticalCenter
                // The control height, as the Seg beside it
                icon: "refresh-cw"
                text: page.refreshing !== null ? words.t("recommended-ranking") : words.t("recommended-rank-again")
                enabled: page.refreshing === null
                onClicked: page.refresh()
            }
        }

        // ---- Nothing to show: why, in a box of its own under the head, as Feed and Watching do
        Item {
            visible: page.recommended !== null && page.list.length === 0
            width: parent.width
            height: visible ? theme.space(60) : 0
            EmptyState {
                id: recEmpty
                icon: "sparkles"
                title: page.recommended && page.recommended.state === "NoScores" ? words.t("recommended-no-scores-title")
                    : page.recommended && page.recommended.state === "NoList" ? words.t("recommended-no-list-title")
                    : page.recommended && page.recommended.state === "NeverFitted" ? words.t("recommended-never-fitted-title")
                    : words.t("recommended-nothing-left-title")
                readonly property string recState: page.recommended ? page.recommended.state : ""
                // Scores live on AniList, so that is where to rate
                Button {
                    objectName: "recommended-open-anilist"
                    visible: recEmpty.recState === "NoScores"
                    msg: "watching-open-anilist"; icon: "external-link"; primary: true
                    onClicked: frame.openLink("https://anilist.co/home") // i18n: none
                }
                ConnectButton {
                    objectName: "recommended-connect"
                    visible: recEmpty.recState === "NoList"
                    tracker: "Anilist"
                    text: frame.connecting.Anilist !== undefined ? words.t("watching-connect-waiting") : words.t("watching-connect-anilist")
                    icon: frame.connecting["Anilist"] !== undefined ? "clock" : "log-in"
                    primary: true
                    onClicked: frame.openConnect("Anilist")
                }
                // A scope with nothing left: back to every show
                Button {
                    objectName: "recommended-show-all"
                    visible: recEmpty.recState !== "NoScores" && recEmpty.recState !== "NoList" && recEmpty.recState !== "NeverFitted" && page.scope !== "All"
                    msg: "recommended-scope-all"; icon: "layout-grid"
                    onClicked: page.setScope("All")
                }
            }
        }

        Flow {
            id: grid
            // Half a pixel wider than the column so a row of exactly-fitting fractional
            // cards never wraps its last card on rounding
            width: parent.width + 0.5
            spacing: page.gap
            readonly property int cols: theme.gridCols(width - 0.5, theme.posterWidth, page.gap)
            readonly property real cardWidth: theme.cellWidth(width - 0.5, cols, page.gap)
            Repeater {
                model: page.list
                RecommendedCard {
                    id: tile
                    required property var modelData
                    objectName: "rec-" + modelData.anilist_id
                    rec: modelData
                    posterWidth: grid.cardWidth
                    onOpened: { hover.close(); page.openShow(modelData) }
                    onRested: function(on) { on ? hover.enter(tile, modelData) : hover.leave(tile) }
                }
            }
        }
    }
}
