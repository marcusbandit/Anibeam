// Stats (#216, #1668): what a year of watching adds up to, from the history the core keeps.
// The shared Library header with the year's dropdown, four boxed figures (hours, episodes,
// series finished, the busiest month), a bar per month over hour gridlines with the peak in
// the accent, the top genres, studios and seasons as ranked cards with a full-width track per
// row, then two cards side by side: the recap (one card for the year with the shows watched
// most, which Save as image writes to a PNG) and how the year's series were scored, with the
// average in a pill. GetStats reads only; the page reads again when a series changes.
import QtCore
import QtQuick
import QtQuick.Dialogs
import com.marcusrosado.Anibeam

Item {
    id: page
    objectName: "stats-page"
    property var props: ({})
    property string title: words.t("stats-title")
    property alias scrollY: scroll.contentY
    function escapePressed() { return false }

    property int year: props.year || 0
    property var stats: null
    readonly property var monthIds: ["stats-month-jan", "stats-month-feb", "stats-month-mar", "stats-month-apr", "stats-month-may", "stats-month-jun",
                                     "stats-month-jul", "stats-month-aug", "stats-month-sep", "stats-month-oct", "stats-month-nov", "stats-month-dec"]
    // A number in the app's language: a decimal comma where it takes one, a decimal only when needed
    function num(n) { return Number(n).toLocaleString(Qt.locale(), "f", Number.isInteger(n) ? 0 : 1) }
    function hours(minutes) { var h = minutes / 60; return h >= 10 ? Math.round(h) : Math.round(h * 10) / 10 }
    readonly property int busiest: {
        if (!stats) return -1
        var best = -1, n = 0
        for (var i = 0; i < 12; i++) if (stats.months[i].minutes > n) { n = stats.months[i].minutes; best = i }
        return best
    }
    readonly property bool hasYear: !!stats && stats.years.length > 0
    readonly property var monthHours: stats ? stats.months.map(function(m) { return m.minutes / 60 }) : []
    readonly property var scoreCounts: stats && stats.scores ? stats.scores.map(function(b) { return b.series }) : []
    // The score most series got, -1 when none was scored
    readonly property int topScore: {
        var best = -1, n = 0
        for (var i = 0; i < scoreCounts.length; i++) if (scoreCounts[i] > n) { n = scoreCounts[i]; best = i }
        return best
    }

    // The years to pick from: this one, and every year with any watching, newest first
    readonly property var yearOptions: {
        if (!stats) return []
        var ys = stats.years.slice()
        var now = new Date().getFullYear()
        if (ys.indexOf(now) < 0) ys.push(now)
        if (ys.indexOf(stats.year) < 0) ys.push(stats.year)
        return ys.sort(function(a, b) { return b - a })
    }

    function reload() {
        stale = false
        var y = page.year > 0 ? page.year : new Date().getFullYear()
        // The local midnights opening each month and the next January, so a month keeps its
        // edges across a clock change; the offset places the other years
        var starts = []
        for (var m = 0; m <= 12; m++) starts.push(Math.floor(new Date(y, m, 1).getTime() / 1000))
        var offset = -new Date(y, 0, 1).getTimezoneOffset() * 60
        var r = Door.call("GetStats", { year: y, utc_offset: offset, month_starts: starts })
        if (r.error) { frame.toast(frame.errorText(r.error)); return }
        page.stats = r.reply.stats
        if (page.year === 0) page.year = page.stats.year
    }
    function pickYear(y) { page.year = y; frame.nav.current.props = { year: y }; page.reload() }
    // A finished episode changes the numbers, but a scan says SeriesChanged in bursts and
    // every read loads the library: read once the burst settles, and only while on screen
    property bool stale: false
    Timer { id: debounce; interval: 1500; onTriggered: page.visible ? page.reload() : (page.stale = true) }
    Connections { target: Door; function onSeriesChanged() { debounce.restart() } }
    onVisibleChanged: if (visible && stale) reload()
    Component.onCompleted: reload()

    // A figure: a dim word over a big number, in its own box
    component Figure: Tile {
        id: figure
        property string value: ""
        property string label: ""
        height: theme.space(34)
        Label { anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; text: figure.label; role: "ui"; color: theme.textDim; elide: Text.ElideRight }
        Label { anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom; text: figure.value; role: "display"; font.pointSize: theme.typePage; elide: Text.ElideRight }
    }

    // A bar chart over horizontal gridlines: a tick label at the left of each line, a bar per
    // value standing on the zero line, its label under it, and the peak bar in the accent.
    // `tick` words a gridline's value; `valueOf` words a bar's, drawn above the peak bar alone
    // or above every bar that has one.
    component BarChart: Item {
        id: chart
        property var values: []
        property var labels: []
        property int peak: -1
        property bool everyValue: false
        property bool whole: false
        property real minStep: 0
        property var tick: function(v) { return String(v) }
        property var valueOf: function(v) { return String(v) }
        readonly property real maxValue: values.reduce(function(m, v) { return Math.max(m, v) }, 0)
        // A round step that gives at most four lines over the zero line
        readonly property real step: {
            if (maxValue <= 0) return 1
            var raw = maxValue / 4
            var mag = Math.pow(10, Math.floor(Math.log(raw) / Math.LN10))
            var n = raw / mag
            var s = (n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10) * mag
            return Math.max(minStep, whole ? Math.max(1, Math.ceil(s)) : s)
        }
        readonly property real ceiling: Math.max(step, Math.ceil(maxValue / step - 1e-9) * step)
        readonly property var ticks: {
            var out = []
            for (var i = 0; i * step <= ceiling + step / 2; i++) out.push(i * step)
            return out
        }
        readonly property real axis: theme.space(11)
        readonly property real head: theme.space(6)
        readonly property real foot: theme.space(7)
        readonly property real plotHeight: Math.max(1, height - head - foot)
        readonly property real plotWidth: Math.max(1, width - axis)
        readonly property real baseY: head + plotHeight

        Repeater {
            model: chart.ticks
            Item {
                required property var modelData
                required property int index
                readonly property real lineY: Math.round(chart.baseY - chart.plotHeight * modelData / chart.ceiling)
                Rectangle { x: chart.axis; y: parent.lineY; width: chart.plotWidth; height: 1; color: index === 0 ? theme.lineStrong : theme.line }
                Label {
                    x: 0; width: chart.axis - theme.space(2)
                    y: parent.lineY - height / 2
                    horizontalAlignment: Text.AlignRight
                    text: chart.tick(modelData)
                    role: "ledger"; color: theme.textFaint
                }
            }
        }
        Repeater {
            id: barRepeater
            model: chart.values
            Item {
                required property var modelData
                required property int index
                readonly property real gap: theme.space(2)
                readonly property real cell: (chart.plotWidth - (chart.values.length - 1) * gap) / Math.max(1, chart.values.length)
                x: chart.axis + index * (cell + gap)
                width: cell
                height: chart.height
                Rectangle {
                    id: chartBar
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(parent.width * 0.62, theme.space(10))
                    height: modelData > 0 ? Math.max(3, chart.plotHeight * modelData / chart.ceiling) : 0
                    y: chart.baseY - height
                    radius: Math.min(theme.radiusSm, width / 2)
                    color: index === chart.peak ? theme.accent : theme.textFaint
                    opacity: index === chart.peak ? 1 : 0.55
                }
                Label {
                    visible: modelData > 0 && (chart.everyValue || index === chart.peak)
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: chartBar.y - height - theme.space(1)
                    text: chart.valueOf(modelData)
                    role: "ledger"
                    color: index === chart.peak ? theme.text : theme.textDim
                }
                Label {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: chart.baseY + theme.space(2)
                    text: chart.labels[index] || ""
                    role: "ledger"
                    color: index === chart.peak ? theme.text : theme.textDim
                }
            }
        }
    }

    // A ranked card: a name and its episodes on one line, a full-width track under it filled
    // to its share of the leader. `slots` keeps the three cards in a row the same height.
    component Ranked: Tile {
        id: ranked
        property string heading: ""
        property var rows: []
        property int slots: rows.length
        readonly property real rowHeight: theme.space(11)
        height: theme.space(20) + Math.max(1, slots) * rowHeight
        Label { id: rankedTitle; text: ranked.heading; role: "title" }
        Label { visible: ranked.rows.length === 0; anchors.top: rankedTitle.bottom; anchors.topMargin: theme.space(4); msg: "stats-nothing-yet"; role: "ui"; color: theme.textFaint }
        Column {
            anchors.top: rankedTitle.bottom; anchors.topMargin: theme.space(4)
            width: parent.width
            Repeater {
                model: ranked.rows
                Item {
                    required property var modelData
                    required property int index
                    width: parent.width
                    height: ranked.rowHeight
                    Label { id: rankCount; anchors.right: parent.right; anchors.top: parent.top; msg: "stats-ranked-episodes"; msgArgs: ({ count: modelData.episodes }); role: "ledger"; color: theme.textDim }
                    Label { anchors.left: parent.left; anchors.right: rankCount.left; anchors.rightMargin: theme.space(3); anchors.top: parent.top; elide: Text.ElideRight; text: modelData.name; role: "ui" }
                    Rectangle {
                        id: track
                        anchors.left: parent.left; anchors.right: parent.right
                        anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(2.5)
                        height: theme.space(1.5); radius: height / 2
                        color: theme.line
                        Rectangle {
                            height: parent.height; radius: parent.radius
                            width: Math.max(height, parent.width * modelData.episodes / Math.max(1, ranked.rows[0].episodes))
                            color: index === 0 ? theme.accent : theme.textFaint
                        }
                    }
                }
            }
        }
    }

    PageScroll {
        id: scroll
        anchors.fill: parent

        // ---- The shared Library header: title, year summary, centred LibraryTabs, year picker
        LibraryHeader {
            here: "stats"
            title: words.t("stats-title")
            subtitle: page.stats ? words.t("stats-year-summary", { year: String(page.stats.year) }) : ""

            Dropdown {
                objectName: "stats-year"
                visible: page.yearOptions.length > 1
                anchors.verticalCenter: parent.verticalCenter
                minWidth: theme.space(26)
                options: page.yearOptions.map(function(y) { return String(y) })
                index: Math.max(0, page.yearOptions.indexOf(page.stats ? page.stats.year : page.year))
                onPicked: function(i) { page.pickYear(page.yearOptions[i]) }
            }
        }

        Item { width: parent.width; height: theme.grout }

        // ---- Nothing watched yet
        Item {
            visible: !!page.stats && page.stats.years.length === 0
            width: parent.width; height: visible ? theme.space(60) : 0
            EmptyState {
                icon: "chart-pie"
                title: words.t("stats-empty-title")
                body: words.t("stats-empty-body")
                Button { msg: "stats-open-library"; icon: "layers"; onClicked: frame.go("library") }
            }
        }

        Column {
            visible: page.hasYear
            width: parent.width
            spacing: theme.grout

            // ---- Four figures
            Row {
                width: parent.width
                spacing: theme.grout
                readonly property real cell: (width - 3 * spacing) / 4
                Figure { width: parent.cell; objectName: "stats-hours"; value: page.stats ? page.num(page.hours(page.stats.minutes)) : ""; label: words.t("stats-hours-watched") }
                Figure { width: parent.cell; value: page.stats ? String(page.stats.episodes) : ""; label: words.t("stats-episodes-label", { count: page.stats ? page.stats.episodes : 0 }) }
                Figure { width: parent.cell; value: page.stats ? String(page.stats.series_completed) : ""; label: words.t("stats-series-finished") }
                Figure { width: parent.cell; value: page.busiest >= 0 ? words.t(page.monthIds[page.busiest]) : words.t("stats-none"); label: words.t("stats-busiest-month") }
            }

            // ---- A bar per month over hour gridlines
            Tile {
                objectName: "stats-by-month"
                width: parent.width
                height: theme.space(70)
                Label { id: monthsTitle; msg: "stats-by-month"; role: "title" }
                BarChart {
                    anchors.top: monthsTitle.bottom; anchors.topMargin: theme.space(3)
                    anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                    values: page.monthHours
                    labels: page.monthIds.map(function(id) { return words.t(id) })
                    peak: page.busiest
                    minStep: 0.5
                    tick: function(v) { return words.t("stats-month-hours", { hours: page.num(v) }) }
                    valueOf: function(v) { return words.t("stats-month-hours", { hours: page.num(page.hours(v * 60)) }) }
                }
            }

            // ---- Genres, studios, seasons
            Row {
                id: rankedRow
                width: parent.width
                spacing: theme.grout
                readonly property real cell: (width - 2 * spacing) / 3
                readonly property int slots: page.stats ? Math.max(page.stats.genres.length, page.stats.studios.length, page.stats.seasons.length) : 0
                Ranked { width: parent.cell; slots: rankedRow.slots; heading: words.t("stats-top-genres"); rows: page.stats ? page.stats.genres : [] }
                Ranked { width: parent.cell; slots: rankedRow.slots; heading: words.t("stats-top-studios"); rows: page.stats ? page.stats.studios : [] }
                Ranked { width: parent.cell; slots: rankedRow.slots; heading: words.t("stats-seasons-watched"); rows: page.stats ? page.stats.seasons : [] }
            }

            // ---- The recap beside how the year's series were scored
            Row {
                id: bottomRow
                width: parent.width
                spacing: theme.grout
                readonly property real cell: (width - spacing) / 2
                readonly property real cardHeight: Math.max(theme.space(102), Math.round(cell * 0.6))

                // The recap card alone is what Save as image writes; the button sits over it
                // as a sibling, so the PNG never shows it
                Item {
                    width: bottomRow.cell
                    height: bottomRow.cardHeight
                    Tile {
                        id: recap
                        objectName: "stats-recap"
                        anchors.fill: parent
                        padding: theme.space(7)
                        Column {
                            id: recapHead
                            spacing: theme.space(1)
                            Label { text: page.stats ? String(page.stats.year) : ""; role: "display"; font.pointSize: theme.typePage * 1.5; color: theme.accent }
                            Label { msg: "stats-recap-title"; role: "title" }
                        }
                        Grid {
                            id: recapFigures
                            anchors.left: parent.left
                            anchors.bottom: recapMark.top; anchors.bottomMargin: theme.space(5)
                            width: parent.width - posterRow.width - theme.space(6)
                            columns: 2; columnSpacing: theme.space(6); rowSpacing: theme.space(4)
                            readonly property real cellWidth: (width - columnSpacing) / 2
                            Repeater {
                                model: page.stats ? [[page.num(page.hours(page.stats.minutes)), words.t("stats-recap-hours")], [String(page.stats.episodes), words.t("stats-recap-episodes")],
                                                     [String(page.stats.series_completed), words.t("stats-series-finished")],
                                                     [page.stats.genres.length ? page.stats.genres[0].name : words.t("stats-none"), words.t("stats-recap-top-genre")]] : []
                                Column {
                                    required property var modelData
                                    width: recapFigures.cellWidth
                                    Label { width: parent.width; text: modelData[0]; role: "display"; font.pointSize: theme.typeHeading; elide: Text.ElideRight }
                                    Label { width: parent.width; text: modelData[1]; role: "ui"; color: theme.textDim; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight }
                                }
                            }
                        }
                        Row {
                            id: posterRow
                            anchors.right: parent.right; anchors.bottom: parent.bottom
                            spacing: theme.space(3)
                            readonly property real posterWidth: Math.min(theme.space(26), (recap.width - 2 * recap.padding) * 0.14)
                            // Three posters where the card has the room, two on a narrow window
                            readonly property int shown: recap.width - 2 * recap.padding >= theme.space(120) ? 3 : 2
                            Repeater {
                                model: page.stats ? page.stats.top_series.slice(0, posterRow.shown) : []
                                Column {
                                    required property var modelData
                                    spacing: theme.space(1)
                                    Rectangle {
                                        width: posterRow.posterWidth; height: posterRow.posterWidth * 1.5
                                        radius: theme.radiusSm; color: theme.raised; clip: true
                                        Image {
                                            anchors.fill: parent
                                            source: modelData.poster ? Fmt.fileUrl(modelData.poster) : ""
                                            fillMode: Image.PreserveAspectCrop
                                            asynchronous: false
                                            smooth: true
                                        }
                                    }
                                    Label { width: posterRow.posterWidth; text: modelData.title; role: "ui"; elide: Text.ElideRight }
                                    Label { width: posterRow.posterWidth; msg: "count-episodes"; msgArgs: ({ count: modelData.episodes }); role: "ledger"; color: theme.textDim; elide: Text.ElideRight }
                                }
                            }
                        }
                        Label { id: recapMark; anchors.left: parent.left; anchors.bottom: parent.bottom; text: "Anibeam"; role: "ledger"; color: theme.textFaint }
                    }
                    Button {
                        id: saveRecapButton
                        objectName: "stats-save-recap"
                        anchors.right: parent.right; anchors.rightMargin: recap.padding
                        anchors.top: parent.top; anchors.topMargin: recap.padding
                        small: true
                        msg: "stats-save-image"; icon: "image"
                        onClicked: saveDialog.open()
                    }
                }

                // ---- How the year's series were scored, 1 to 10, the average in a pill
                Tile {
                    objectName: "stats-scores"
                    width: bottomRow.cell
                    height: bottomRow.cardHeight
                    padding: theme.space(7)
                    Label { id: scoresTitle; anchors.left: parent.left; anchors.right: averagePill.visible ? averagePill.left : parent.right; anchors.rightMargin: averagePill.visible ? theme.space(3) : 0; anchors.verticalCenter: averagePill.verticalCenter; elide: Text.ElideRight; msg: "stats-score-distribution"; role: "title" }
                    Corner {
                        id: averagePill
                        objectName: "stats-average-score"
                        visible: !!page.stats && page.stats.average_score != null
                        anchors.right: parent.right; anchors.top: parent.top
                        height: theme.controlHeight
                        width: averageText.implicitWidth + theme.space(4) * 2
                        radius: height / 2
                        smoothing: theme.cornerSmoothing
                        color: theme.accentSoft
                        borderColor: theme.accent
                        borderWidth: 1
                        Label {
                            id: averageText
                            anchors.centerIn: parent
                            msg: "stats-average-score"
                            msgArgs: ({ score: averagePill.visible ? Number(page.stats.average_score).toLocaleString(Qt.locale(), "f", 1) : "" })
                            role: "ui"
                            color: theme.accent
                        }
                    }
                    BarChart {
                        id: scoreChart
                        visible: page.topScore >= 0
                        anchors.top: averagePill.bottom; anchors.topMargin: theme.space(3)
                        anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                        values: page.scoreCounts
                        labels: page.stats && page.stats.scores ? page.stats.scores.map(function(b) { return String(b.score) }) : []
                        peak: page.topScore
                        everyValue: true
                        whole: true
                    }
                    Label {
                        visible: page.topScore < 0
                        anchors.centerIn: scoreChart
                        msg: "stats-nothing-yet"; role: "ui"; color: theme.textFaint
                    }
                }
            }
        }
    }
    FileDialog {
        id: saveDialog
        title: words.t("stats-save-dialog-title")
        fileMode: FileDialog.SaveFile
        defaultSuffix: "png"
        nameFilters: [words.t("stats-save-filter-png")]
        currentFolder: StandardPaths.writableLocation(StandardPaths.PicturesLocation)
        currentFile: currentFolder + "/Anibeam " + (page.stats ? page.stats.year : "") + ".png"
        onAccepted: page.saveRecap(Fmt.localPath(String(selectedFile)))
    }
    // The card at twice its size on screen, so the PNG holds up when shared
    function saveRecap(path) {
        recap.grabToImage(function(result) {
            frame.toast(result.saveToFile(path) ? words.t("stats-recap-saved") : words.t("stats-recap-save-failed"))
        }, Qt.size(recap.width * 2, recap.height * 2))
    }
}
