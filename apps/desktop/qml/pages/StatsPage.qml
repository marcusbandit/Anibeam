// Stats (#216, #1668): what a year of watching adds up to, from the history the core keeps.
// The shared Library header with the year's dropdown, four boxed figures (hours, episodes,
// series finished, the busiest month; two by two on a narrow window), the year's five most
// watched series as posters, a bar
// per month over hour gridlines, the top genres, studios and seasons as ranked cards with a
// full-width track per row, then two cards side by side: the recap (one card for the year
// with the shows watched most, which Save as image writes to a PNG) and how the year's series
// were scored, with the average in a pill. GetStats reads only; the page reads again when a
// series changes.
//
// The posters carry the colour (DESIGN.md). The charts stay grey with one accent: the busiest
// month, the most given score and each ranked card's leader, plus the average score's pill.
// Red and gilt say errors and warnings elsewhere, so no bar takes them. The bars and tracks
// grow in when a year opens.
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
    // A number in the app's language: a decimal comma where it takes one, a decimal only when
    // needed. Reading words.lang ties every binding that calls it to a language switch.
    function numLocale() { return words.lang ? Qt.locale(words.lang.replace("-", "_")) : Qt.locale() }
    function num(n) { return Number(n).toLocaleString(page.numLocale(), "f", Number.isInteger(n) ? 0 : 1) }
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

    // A season row is named by the core by its code, "Fall 2025": said in the app's language
    function seasonRowName(name) {
        var parts = String(name).split(" ")
        return parts.length === 2 ? words.t("airing-season", { season: parts[0], year: parts[1] }) : String(name)
    }

    // How far the bars and tracks have grown, 0 to 1: it runs once each time a year opens
    property real grown: 1
    property int grownYear: 0
    NumberAnimation { id: growIn; target: page; property: "grown"; from: 0; to: 1; duration: theme.motionAmbient; easing.type: theme.easeOut }
    function growFor(y) {
        if (y === grownYear) return
        grownYear = y
        if (theme.reducedMotion) grown = 1
        else growIn.restart()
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
        page.owed = false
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
        page.growFor(page.stats.year)
    }
    function pickYear(y) { page.year = y; frame.nav.current.props = { year: y }; page.reload() }
    // A finished episode changes the numbers, but a scan says SeriesChanged in bursts and
    // every read loads the library: read once the burst settles, and only while on screen
    property bool owed: false
    Timer { id: debounce; interval: 1500; onTriggered: if (page.visible) page.reload(); else page.owed = true }
    Connections { target: Door; enabled: page.visible; function onSeriesChanged() { debounce.restart() } }
    // Shown again: see Frame.qml, the pages
    function returned(changed) { if (changed || page.owed) page.reload() }
    Component.onCompleted: reload()

    // A figure: a dim word and its glyph over a big number, in its own box. `need` is the
    // width the number takes whole, which the row reads to decide four across or two by two.
    component Figure: Tile {
        id: figure
        property string value: ""
        property string label: ""
        property string glyph: ""
        readonly property real need: Math.max(figureValue.implicitWidth, captionSize.width + theme.space(2) + figureGlyph.width) + 2 * padding
        // Recap says the same words after a number, so the catalogs hold them in lowercase
        readonly property string caption: label.charAt(0).toLocaleUpperCase() + label.slice(1)
        TextMetrics { id: captionSize; font: figureLabel.font; text: figure.caption }
        height: theme.space(34)
        Icon { id: figureGlyph; anchors.right: parent.right; anchors.top: parent.top; glyph: figure.glyph; size: theme.space(5.5); color: theme.textFaint }
        Label {
            id: figureLabel
            anchors.left: parent.left; anchors.right: figureGlyph.left; anchors.rightMargin: theme.space(2); anchors.top: parent.top
            text: figure.caption; role: "ui"; color: theme.textDim; elide: Text.ElideRight
            Tooltip { text: figureLabel.truncated ? figure.caption : "" }
        }
        Label {
            id: figureValue
            anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
            text: figure.value; role: "display"; font.pointSize: theme.typePage; elide: Text.ElideRight
            Tooltip { text: figureValue.truncated ? figure.value : "" }
        }
    }

    // A bar chart over horizontal gridlines: a tick label at the left of each line, a bar per
    // value standing on the zero line, its label under it. `hueOf` colours a bar by its index:
    // the peak in the accent, the hovered bar a lighter grey than the rest. `tick` words a
    // gridline's value; `valueOf` words a bar's, drawn above the peak and the hovered bar, or
    // above every bar that has one. The bars rise with `page.grown`, left to right.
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
        property var hueOf: function(i) { return i === chart.peak ? theme.accent : i === chart.hovered ? theme.textDim : theme.textFaint }
        property int hovered: -1
        // A redrawn bar never reports the pointer leaving, so a new set of values starts unlit
        onValuesChanged: hovered = -1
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
        // The axis is as wide as its widest label, the top line's, in any language
        Label { id: widestTick; visible: false; text: chart.tick(chart.ceiling); role: "ledger" }
        readonly property real axis: Math.max(theme.space(11), widestTick.implicitWidth + theme.space(2))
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
                    role: "ledger"; color: theme.textDim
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
                // This bar's share of the rise: each starts a little after the one to its left
                readonly property real rise: Math.min(1, Math.max(0, page.grown * 1.5 - 0.5 * index / Math.max(1, chart.values.length - 1)))
                readonly property bool lit: index === chart.peak || index === chart.hovered
                x: chart.axis + index * (cell + gap)
                width: cell
                height: chart.height
                Rectangle {
                    id: chartBar
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(parent.width * 0.62, theme.space(10))
                    height: modelData > 0 ? Math.max(3, chart.plotHeight * modelData / chart.ceiling) * parent.rise : 0
                    y: chart.baseY - height
                    radius: Math.min(theme.radiusSm, width / 2)
                    color: chart.hueOf(index)
                    Behavior on color { ColorAnimation { duration: theme.motionFast } }
                }
                Label {
                    visible: modelData > 0 && (chart.everyValue || parent.lit)
                    opacity: parent.rise
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: chartBar.y - height - theme.space(1)
                    text: chart.valueOf(modelData)
                    role: "ledger"
                    color: parent.lit ? theme.text : theme.textDim
                }
                Label {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: chart.baseY + theme.space(2)
                    text: chart.labels[index] || ""
                    role: "ledger"
                    color: parent.lit ? theme.text : theme.textDim
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.NoButton
                    cursorShape: undefined
                    onContainsMouseChanged: chart.hovered = containsMouse ? index : (chart.hovered === index ? -1 : chart.hovered)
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
        // A row's track colour: the leader in the accent, the rest grey
        property var hueOf: function(row, i) { return i === 0 ? theme.accent : theme.textFaint }
        // A row's name as shown; seasons come as codes and are worded on the way
        property var nameOf: function(row) { return row.name }
        readonly property real rowHeight: theme.space(11)
        height: theme.space(20) + Math.max(1, slots) * rowHeight
        Label { id: rankedTitle; text: ranked.heading; role: "title" }
        Label { visible: ranked.rows.length === 0; anchors.top: rankedTitle.bottom; anchors.topMargin: theme.space(4); msg: "stats-nothing-yet"; role: "ui"; color: theme.textDim }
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
                    Label {
                        id: rankName
                        anchors.left: parent.left; anchors.right: rankCount.left; anchors.rightMargin: theme.space(3); anchors.top: parent.top
                        elide: Text.ElideRight; text: ranked.nameOf(modelData); role: "ui"
                        Tooltip { text: rankName.truncated ? rankName.text : "" }
                    }
                    Rectangle {
                        id: track
                        anchors.left: parent.left; anchors.right: parent.right
                        anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(2.5)
                        height: theme.space(1.5); radius: height / 2
                        color: theme.line
                        Rectangle {
                            height: parent.height; radius: parent.radius
                            width: Math.max(height, parent.width * modelData.episodes / Math.max(1, ranked.rows[0].episodes) * page.grown)
                            color: ranked.hueOf(modelData, index)
                        }
                    }
                }
            }
        }
    }

    // One of the year's most watched: the poster, its rank in a tag, the title and the
    // episodes watched on the scrim. Hover lifts it; a click, Return or Space opens the series.
    // Focus draws the hover outline at full strength and the one ring outside, as Card does,
    // and the page's arrow keys walk the row (GridKeys).
    component TopPoster: Item {
        id: top
        required property var modelData
        required property int index
        height: Math.round(width * 1.5)
        // A show the library no longer holds has no page
        readonly property bool opens: !top.modelData.gone
        function open() { if (top.opens) frame.go("series", { id: top.modelData.series }, top.modelData.title) }
        readonly property bool gridStop: true
        activeFocusOnTab: true
        Accessible.role: top.opens ? Accessible.Button : Accessible.Graphic
        Accessible.name: top.modelData.title || ""
        Accessible.focusable: true
        Accessible.onPressAction: top.open()
        Keys.onReturnPressed: top.open()
        Keys.onEnterPressed: top.open()
        Keys.onSpacePressed: function(e) { if (!e.isAutoRepeat) top.open() }
        FocusRing { targetRadius: theme.radiusTile }
        property real lift: 0
        readonly property real liftTarget: hit.containsMouse ? 1 : 0
        FrameAnimation {
            running: Math.abs(top.lift - top.liftTarget) > 0.002
            onTriggered: top.lift = theme.follow(top.lift, top.liftTarget, frameTime)
        }
        scale: theme.reducedMotion ? 1 : (hit.pressed ? 0.98 : 1 + 0.015 * lift)
        z: lift > 0.01 || activeFocus ? 1 : 0

        PosterImage {
            anchors.fill: parent
            smoothing: 0
            color: theme.raised
            borderColor: ready ? "transparent" : theme.line
            borderWidth: ready ? 0 : 1
            source: top.modelData.poster ? Fmt.fileUrl(top.modelData.poster) : ""
        }
        Rectangle {
            radius: theme.radiusTile; antialiasing: true
            anchors.bottom: parent.bottom
            width: parent.width
            height: Math.max(parent.height * theme.scrimReach, topLines.height + theme.space(10))
            gradient: Gradient {
                GradientStop { position: 0; color: "transparent" }
                GradientStop { position: 0.45; color: theme.scrimAt(theme.posterScrim.a * (hit.containsMouse ? 0.8 : 0.66)) }
                GradientStop { position: 1; color: theme.posterScrim }
            }
        }
        Rectangle {
            x: theme.space(2); y: theme.space(2)
            width: Math.max(height, rank.implicitWidth + theme.space(3)); height: rank.implicitHeight + theme.space(1.5)
            radius: theme.radiusSm; antialiasing: true
            color: theme.posterTag
            border.color: theme.artEdge; border.width: 1
            Label { id: rank; anchors.centerIn: parent; text: page.num(top.index + 1); role: "ledger"; color: top.index === 0 ? theme.accentOnPoster : theme.onPoster }
        }
        Column {
            id: topLines
            x: theme.space(3); width: parent.width - theme.space(6)
            y: parent.height - height - theme.space(3)
            spacing: theme.space(0.5)
            Label { width: parent.width; text: top.modelData.title; role: "title"; font.pointSize: theme.typeNormal; color: theme.onPoster; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; lineHeight: theme.lineTight }
            Label { width: parent.width; msg: "count-episodes"; msgArgs: ({ count: top.modelData.episodes }); role: "ledger"; color: theme.onPosterDim; elide: Text.ElideRight }
        }
        Rectangle {
            anchors.fill: parent
            visible: hit.containsMouse || top.activeFocus
            radius: theme.radiusTile; antialiasing: true
            color: "transparent"
            border.color: theme.accent; border.width: 1
        }
        MouseArea {
            id: hit
            anchors.fill: parent
            enabled: top.opens
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onPressed: top.forceActiveFocus()
            onClicked: top.open()
        }
    }

    PageScroll {
        id: scroll
        anchors.fill: parent

        // ---- The shared Library header: title, centred LibraryTabs, year picker. The year
        // stands beside the title only when there is no picker to show it
        LibraryHeader {
            here: "stats"
            title: words.t("stats-title")
            subtitle: page.hasYear && page.yearOptions.length <= 1 ? String(page.stats.year) : ""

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

        // ---- Nothing watched yet
        Item {
            visible: !!page.stats && page.stats.years.length === 0
            width: parent.width; height: visible ? theme.space(60) : 0
            EmptyState {
                icon: "chart-pie"
                title: words.t("stats-empty-title")
                Button { msg: "stats-open-library"; icon: "layers"; onClicked: frame.go("library") }
            }
        }

        Column {
            visible: page.hasYear
            width: parent.width
            spacing: theme.grout

            // ---- Four figures: in one row while every number and caption fits whole, else two by two
            Grid {
                id: figures
                width: parent.width
                spacing: theme.grout
                readonly property real need: Math.max(hoursFigure.need, episodesFigure.need, finishedFigure.need, monthFigure.need)
                columns: (width - 3 * spacing) / 4 >= need ? 4 : 2
                readonly property real cell: (width - (columns - 1) * spacing) / columns
                Figure { id: hoursFigure; width: parent.cell; objectName: "stats-hours"; glyph: "clock"; value: page.stats ? page.num(page.hours(page.stats.minutes)) : ""; label: words.t("stats-hours-watched") }
                Figure { id: episodesFigure; width: parent.cell; glyph: "play"; value: page.stats ? String(page.stats.episodes) : ""; label: words.t("stats-episodes-label", { count: page.stats ? page.stats.episodes : 0 }) }
                Figure { id: finishedFigure; width: parent.cell; glyph: "circle-check"; value: page.stats ? String(page.stats.series_completed) : ""; label: words.t("stats-series-finished") }
                Figure { id: monthFigure; width: parent.cell; glyph: "calendar"; value: page.busiest >= 0 ? words.t(page.monthIds[page.busiest]) : words.t("stats-none"); label: words.t("stats-busiest-month") }
            }

            // ---- The year's most watched series, as posters
            Tile {
                id: mostWatched
                objectName: "stats-most-watched"
                visible: !!page.stats && page.stats.top_series.length > 0
                width: parent.width
                readonly property real gap: theme.space(3)
                // Five slots whatever the count, so two shows keep a poster's size
                readonly property real posterWidth: (width - 2 * padding - 4 * gap) / 5
                height: visible ? 2 * padding + mostTitle.height + theme.space(4) + Math.round(posterWidth * 1.5) : 0
                Label { id: mostTitle; msg: "stats-most-watched"; role: "title" }
                Row {
                    anchors.top: mostTitle.bottom; anchors.topMargin: theme.space(4)
                    spacing: mostWatched.gap
                    Repeater {
                        model: page.stats ? page.stats.top_series : []
                        TopPoster { width: mostWatched.posterWidth }
                    }
                }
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
                Ranked { width: parent.cell; slots: rankedRow.slots; heading: words.t("stats-seasons-watched"); rows: page.stats ? page.stats.seasons : []; nameOf: function(row) { return page.seasonRowName(row.name) } }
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
                            Label { text: page.stats ? String(page.stats.year) : ""; role: "display"; font.pointSize: theme.typePage; color: theme.accentInk }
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
                        borderColor: theme.accentEdge
                        borderWidth: 1
                        Label {
                            id: averageText
                            anchors.centerIn: parent
                            msg: "stats-average-score"
                            msgArgs: ({ score: averagePill.visible ? Number(page.stats.average_score).toLocaleString(page.numLocale(), "f", 1) : "" })
                            role: "ui"
                            color: theme.accentInk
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
                        msg: "stats-nothing-yet"; role: "ui"; color: theme.textDim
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
