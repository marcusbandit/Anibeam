// What a batch is made of (`parts` of a torrent, sorted by the core): a row a part, each with
// its name and size on the left and its own cubes on the right, under the show's name when the
// batch holds more than one. A special, film or extra its file names by title has the title
// beside its cube. `compact` is the narrow column's form: the name over the cubes, and only
// the parts something is wanted from.
import QtQuick
import com.marcusrosado.Anibeam

Column {
    id: root
    property var parts: []
    property var files: []
    property bool compact: false
    property real cubeSize: theme.space(9)
    property real nameWidth: theme.textSpace(26)
    spacing: theme.space(compact ? 3 : 3.5)

    function fileOf(f) { return root.files[f.file] || ({}) }
    function codeOf(f) { return f.priority === 0 ? "o" : (f.progress || 0) >= 1 ? "d" : "t" }
    function percentOf(f) { return Math.floor((f.progress || 0) * 100) + "%" }
    function nameOf(p) {
        if (p.folder !== "") return p.folder
        if (p.kind === "Episodes") return p.season !== null && p.season !== undefined ? words.t("schedule-season", { number: p.season }) : words.t("series-episodes")
        if (p.kind === "Movie") return words.t(p.files.length > 1 ? "get-show-extra-movies" : "get-show-extra-movie")
        if (p.kind === "Ova") return words.t(p.files.length > 1 ? "get-show-extra-ovas" : "get-show-extra-ova")
        return words.t(p.kind === "Extras" ? "get-show-extra-extras" : "get-show-extra-specials")
    }
    // The parts as rows: { part, name, head (the show, on its first part), size, wanted }
    readonly property var rows: {
        var out = [], show = ""
        for (var i = 0; i < parts.length; i++) {
            var p = parts[i], size = 0, wanted = false
            for (var j = 0; j < p.files.length; j++) {
                var f = fileOf(p.files[j])
                size += f.size || 0
                if (f.priority !== 0) wanted = true
            }
            if (compact && !wanted) continue
            out.push({ part: p, name: nameOf(p), head: p.show !== show ? p.show : "", size: size, wanted: wanted })
            show = p.show
        }
        return out
    }
    // The one file furthest along that is not done, by its place in the torrent
    readonly property int furthest: {
        var best = -1, most = 0
        for (var i = 0; i < files.length; i++) {
            var p = files[i].progress || 0
            if (files[i].priority !== 0 && p < 1 && p > most) { most = p; best = i }
        }
        return best
    }

    Repeater {
        // By count, so a read that only moves the progress keeps every row and its hover
        model: root.rows.length
        Column {
            id: row
            required property int index
            readonly property var it: root.rows[index] || ({ part: { files: [], kind: "" }, name: "", head: "", size: 0, wanted: false })
            readonly property var held: it.part.files.map(function(f) { return root.fileOf(f) })
            readonly property bool titled: it.part.files.some(function(f) { return f.title !== "" })
            width: root.width
            spacing: theme.space(root.compact ? 2.5 : 4)
            Label {
                objectName: "batch-show"
                visible: row.it.head !== ""
                width: parent.width
                topPadding: row.index > 0 ? theme.space(2) : 0
                text: row.it.head
                role: "title"
                font.pointSize: root.compact ? theme.typeNormal : theme.typeLarge
                elide: Text.ElideRight
            }
            Item {
                width: parent.width
                height: root.compact ? body.y + body.height : Math.max(head.height, body.height)
                Column {
                    id: head
                    width: root.compact ? parent.width : root.nameWidth - theme.space(4)
                    // On the line of the first row of cubes
                    y: root.compact ? 0 : Math.max(0, (root.cubeSize - implicitHeight) / 2)
                    Label {
                        objectName: "batch-part"
                        width: parent.width
                        text: row.it.name
                        role: root.compact ? "ui" : "title"
                        font.pointSize: root.compact ? theme.typeSmall : theme.typeNormal
                        color: row.it.wanted ? theme.text : theme.textDim
                        elide: Text.ElideRight
                    }
                    Label { visible: !root.compact; text: words.bytes(row.it.size); role: "figure"; font.pointSize: theme.typeSmall; color: theme.textDim }
                }
                Item {
                    id: body
                    x: root.compact ? 0 : root.nameWidth
                    y: root.compact ? head.height + theme.space(1.5) : 0
                    width: parent.width - x
                    height: row.titled ? names.height : cubes.height - cubes.badgeRoom
                    EpisodeCubes {
                        id: cubes
                        visible: !row.titled
                        // Its tag hangs into the gap over the row, so the cubes stay put as it moves
                        y: -badgeRoom
                        width: parent.width
                        height: implicitHeight
                        codes: row.titled ? [] : row.held.map(root.codeOf)
                        fills: row.held.map(function(f) { return f.progress || 0 })
                        numbered: row.it.part.kind !== "Movie" || row.it.part.files.length > 1
                        numbers: row.it.part.files.map(function(f) { return f.number === null || f.number === undefined ? "" : f.number })
                        cubeSize: root.cubeSize
                        minSize: theme.space(root.compact ? 2 : 5)
                        maxRows: 4
                        badgeIndex: root.compact ? -1 : row.it.part.files.findIndex(function(f) { return f.file === root.furthest })
                        badgeText: badgeIndex >= 0 ? root.percentOf(row.held[badgeIndex]) : ""
                        tipFor: function(i, code) {
                            var n = numberAt(i)
                            if (n === "") return code === "t" ? root.percentOf(row.held[i]) : ""
                            return code === "o" ? words.t("get-show-cube-skipped", { number: n }) : code === "d" ? words.t("get-show-cube-done", { number: n })
                                : words.t("get-show-cube-percent", { number: n, percent: Math.floor((row.held[i].progress || 0) * 100) })
                        }
                    }
                    // A film alone has no number to show
                    Icon {
                        visible: !row.titled && !cubes.numbered
                        x: (root.cubeSize - width) / 2
                        y: (root.cubeSize - height) / 2
                        glyph: "film"
                        size: Math.round(root.cubeSize * (root.compact ? 0.65 : 0.45))
                        color: row.held.length ? cubes.numberColor(root.codeOf(row.held[0]), root.codeOf(row.held[0]) === "t") : theme.textDim
                    }
                    Grid {
                        id: names
                        visible: row.titled
                        width: parent.width
                        // As many columns as hold the longest title whole
                        property real widest: 0
                        columns: Math.max(1, Math.floor((width + columnSpacing) / (root.cubeSize + theme.space(14) + widest + columnSpacing)))
                        columnSpacing: theme.space(5)
                        rowSpacing: theme.space(2)
                        Repeater {
                            model: row.titled ? row.it.part.files.length : 0
                            Item {
                                id: named
                                required property int index
                                readonly property var of: row.it.part.files[index] || ({ title: "", number: null })
                                readonly property var file: row.held[index] || ({})
                                readonly property string code: root.codeOf(file)
                                width: (names.width - (names.columns - 1) * names.columnSpacing) / names.columns
                                height: Math.max(cube.height, titleLabel.implicitHeight)
                                EpisodeCubes {
                                    id: cube
                                    width: root.cubeSize
                                    height: implicitHeight
                                    anchors.verticalCenter: parent.verticalCenter
                                    codes: [named.code]
                                    fills: [named.file.progress || 0]
                                    numbered: named.of.number !== null && named.of.number !== undefined
                                    numbers: [numbered ? named.of.number : 0]
                                    cubeSize: root.cubeSize
                                    minSize: root.cubeSize
                                    maxRows: 1
                                    tipLimit: 0
                                }
                                Label {
                                    id: titleLabel
                                    objectName: "batch-title"
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: cube.width + theme.space(3)
                                    width: Math.min(implicitWidth, parent.width - x - (percent.visible ? percent.implicitWidth + theme.space(2) : 0))
                                    text: named.of.title
                                    onImplicitWidthChanged: names.widest = Math.max(names.widest, implicitWidth)
                                    Component.onCompleted: names.widest = Math.max(names.widest, implicitWidth)
                                    role: "ui"
                                    font.pointSize: root.compact ? theme.typeSmall : theme.typeNormal
                                    color: named.code === "o" ? theme.textDim : theme.text
                                    elide: Text.ElideRight
                                    Tooltip { text: titleLabel.truncated ? named.of.title : "" }
                                }
                                Label {
                                    id: percent
                                    visible: named.code === "t" && (named.file.progress || 0) > 0
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: titleLabel.x + titleLabel.width + theme.space(2)
                                    text: root.percentOf(named.file)
                                    role: "figure"
                                    color: theme.textDim
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
