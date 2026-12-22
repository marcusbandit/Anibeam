// Appearance: Mode (system, light and dark as three pictures), Theme (the families
// under their names, every version a tile in its two main colours), Size and motion (text
// size, posters, titles, density and motion, each option drawn), the app icon, Language (the app's language, then which title a series shows: romaji, English or
// Japanese, the same preference the series pages read), then dates and times. Every knob
// writes through the Theme singleton's pick* invokables; the engine pushes the fresh
// resolution back, so nothing here polls.
import QtQuick
import QtQuick.Layouts
import QtCore
import com.marcusrosado.Anibeam

SettingsTab {
    // The text sizes, as theme.toml names them, as the tiles say them, and how far each scales
    // the type (TextSize::factor in theme/config.rs)
    readonly property var textSizes: [{ id: "smaller", msg: "settings-appearance-text-smaller", scale: 0.875 }, { id: "normal", msg: "settings-appearance-text-normal", scale: 1 },
                                      { id: "large", msg: "settings-appearance-text-large", scale: 1.15 }, { id: "larger", msg: "settings-appearance-text-larger", scale: 1.3 },
                                      { id: "largest", msg: "settings-appearance-text-largest", scale: 1.5 }]
    id: tab
    title: words.t("settings-appearance-title")
    // Which title a series shows, as the core names the choice; a stored value it does not
    // know reads as Romaji, the default
    readonly property var titleLanguages: ["Romaji", "English", "Native"] // i18n: none
    // Romaji and 日本語 name themselves in every language; English is a word
    readonly property var titleLanguageNames: ["Romaji", words.t("settings-appearance-title-language-english"), "日本語"] // i18n: none
    function setTitleLanguage(v) {
        frame.setPrefs({ title_language: v }, true)
    }
    // Logo or title (#1463): what a series page's head draws where the show has a logo; a
    // show's own choice in its More menu wins over this
    function setSeriesLogos(on) {
        frame.setPrefs({ series_logos: on }, true)
    }
    // Which language a logo is drawn in where the show has it in more than one (#1470), as
    // the core names the choice; a stored value it does not know reads as Titles, the default
    readonly property var logoLanguages: ["Titles", "English", "Japanese"] // i18n: none
    readonly property var logoLanguageNames: [words.t("settings-appearance-logo-language-titles"), words.t("settings-appearance-logo-language-english"),
                                              words.t("settings-appearance-logo-language-japanese")]
    function setLogoLanguage(v) {
        frame.setPrefs({ logo_language: v }, true)
    }

    // A personal fanart.tv key (#1576), sent beside the project's with every logo ask. The
    // key itself never comes back from the core, only whether one is saved. A build without
    // the project's key never asks fanart.tv, so the row is not shown there
    property bool fanartKeySaved: false
    property bool fanartEnabled: false
    function readFanartKey() {
        var r = Door.call("GetFanartKey", {})
        if (!r.error) { fanartKeySaved = r.reply.saved; fanartEnabled = r.reply.enabled }
    }
    function setFanartKey(key) {
        var r = Door.call("SetFanartKey", { key: key })
        if (r.error) { frame.fail(r.error, function() { tab.setFanartKey(key) }); return }
        fanartKeySaved = r.reply.saved
        frame.toast(words.t(fanartKeySaved ? "settings-appearance-fanart-key-saved" : "settings-appearance-fanart-key-removed"))
    }
    Component.onCompleted: readFanartKey()

    // The desktop's own colours and every theme file, as families: a heading each, over one
    // tile per version. A family is the words its themes start with alike ("Gruvbox",
    // "Tokyo Night"), and a tile is named by what is left ("Hard", "Moon"), or Light or Dark
    // where nothing is. Where every version comes light and dark (Gruvbox's three) the light
    // ones stand over the dark; otherwise the family is one row, light first. Anibeam
    // leads, then its other own themes and the desktop's colours, where the desktop has any
    // to give; the rest follow by name.
    readonly property string desktopName: words.t("settings-appearance-theme-desktop")
    readonly property var ownFamilies: ["Anibeam", "Graphite Glass", desktopName, "Lobby", "Diablo"] // i18n: none
    readonly property var pairedFamilies: ["Everforest", "Gruvbox"] // i18n: none
    readonly property var modeNames: ({ light: words.t("settings-appearance-mode-light"), dark: words.t("settings-appearance-mode-dark") })
    readonly property var families: {
        var groups = {}, list = []
        function bare(name) { return name.replace(/ (Dark|Light)\b/, "") }
        Theme.themes.forEach(function(t) {
            var first = t.name.split(" ")[0]
            if (!groups[first]) { groups[first] = []; list.push(groups[first]) }
            groups[first].push(t)
        })
        list = list.map(function(themes) {
            var shared = bare(themes[0].name).split(" ")
            themes.forEach(function(t) {
                var own = bare(t.name).split(" "), n = 0
                while (n < shared.length && n < own.length && shared[n] === own[n]) n++
                shared = shared.slice(0, n)
            })
            var name = shared.join(" "), versions = {}
            var items = themes.map(function(t) {
                var version = bare(t.name).slice(name.length).trim()
                if (!versions[version]) versions[version] = {}
                versions[version][t.mode] = true
                return { stem: t.stem, mode: t.mode, colours: t.colours, version: version }
            })
            var all = Object.values(versions)
            return tab.family(name, items, all.length > 1 && all.every(function(v) { return v.light && v.dark }))
        })
        function rank(f) { var i = tab.ownFamilies.indexOf(f.name); return i < 0 ? tab.ownFamilies.length : i }
        if (Theme.desktopKnown || Theme.source === "system")
            list.push(family(desktopName, [{ stem: "", mode: "light", colours: Theme.desktopLight, version: "" }, { stem: "", mode: "dark", colours: Theme.desktopDark, version: "" }], false))
        list.sort(function(a, b) { return rank(a) - rank(b) || a.name.localeCompare(b.name) })
        return list
    }
    function family(name, items, stacked) {
        items.sort(function(a, b) { return a.mode === b.mode ? a.version.localeCompare(b.version) : a.mode === "light" ? -1 : 1 })
        return { name: name, items: items, across: stacked ? items.length / 2 : items.length, stacked: stacked }
    }
    // What each mode wears now: a saved theme whose file is gone draws as Anibeam's own,
    // which is what the app falls back to
    function wornStem(mode) {
        if (Theme.source === "system") return ""
        var stem = mode === "dark" ? Theme.themeDark : Theme.themeLight
        return Theme.themes.some(function(t) { return t.stem === stem }) ? stem : "anibeam-" + mode
    }
    readonly property string wornDark: wornStem("dark")
    readonly property string wornLight: wornStem("light")
    // Picked and in use: on System both modes have one, on Dark or Light only that mode
    function wears(t) { return (Theme.mode === "system" || Theme.mode === t.mode) && t.stem === (t.mode === "dark" ? wornDark : wornLight) }
    // Picking a dark theme while the app is held light turns it dark, so a pick always shows
    function wear(t) {
        if (t.stem !== "") Theme.pickTheme(t.mode, t.stem)
        var source = t.stem === "" ? "system" : "theme"
        if (Theme.source !== source) Theme.pickSource(source)
        if (Theme.mode !== "system" && Theme.mode !== t.mode) Theme.pickMode(t.mode)
    }

    // A theme in its two main colours: its ground with the name on it, over a band of its
    // accent. The pick draws in a little, leaving a ring in the app's
    // accent on the tile's own edge, and is ticked in its band. The `round` four say which
    // edges close the family it stands in: those corners are round, the ones between
    // neighbours nearly square, so a family reads as one.
    component Swatch: Item {
        id: root
        property var c: ({})
        property string name: ""
        property string spoken: name   // for a screen reader
        property bool on: false
        property bool lit: false   // the keyboard is on it
        property bool roundLeft: true
        property bool roundRight: true
        property bool roundTop: true
        property bool roundBottom: true
        signal picked()
        readonly property real band: theme.space(5)
        property real pull: on || lit ? theme.space(1) : 0
        Behavior on pull { NumberAnimation { duration: theme.motionNormal; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1] } }
        function outer(left, top) { return (left ? roundLeft : roundRight) && (top ? roundTop : roundBottom) ? theme.radiusTile : theme.radiusSm }
        function corner(left, top) { return Math.max(theme.space(0.5), outer(left, top) - pull) }
        Item {
            anchors.fill: parent
            anchors.margins: root.pull
            // The accent runs up behind the ground, so its corners have the height to be as round
            Rectangle {
                y: parent.height - height
                width: parent.width; height: Math.max(root.band, theme.radiusTile * 2)
                bottomLeftRadius: root.corner(true, false)
                bottomRightRadius: root.corner(false, false)
                color: root.c.accent
                Icon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: (root.band - height) / 2
                    visible: root.on
                    glyph: "check"
                    size: theme.space(4)
                    color: theme.inkOn(root.c.accent)
                }
            }
            Rectangle {
                width: parent.width; height: parent.height - root.band
                topLeftRadius: root.corner(true, true)
                topRightRadius: root.corner(false, true)
                color: root.c.bg
                Label {
                    anchors.centerIn: parent
                    width: Math.min(implicitWidth, parent.width - theme.space(3))
                    elide: Text.ElideRight
                    text: root.name
                    color: theme.inkOn(root.c.bg)
                }
            }
            // A hairline, so a tile in the page's own colour still has an edge
            Rectangle {
                anchors.fill: parent
                topLeftRadius: root.corner(true, true); topRightRadius: root.corner(false, true)
                bottomLeftRadius: root.corner(true, false); bottomRightRadius: root.corner(false, false)
                color: "transparent"
                border.width: 1
                border.color: press.containsMouse && !root.on ? theme.accent : theme.line
            }
        }
        Rectangle {
            anchors.fill: parent
            topLeftRadius: root.outer(true, true); topRightRadius: root.outer(false, true)
            bottomLeftRadius: root.outer(true, false); bottomRightRadius: root.outer(false, false)
            color: "transparent"
            border.width: theme.space(0.5)
            border.color: root.lit ? theme.focusRing : theme.accent
            opacity: root.on || root.lit ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
        }
        PressArea {
            id: press
            anchors.fill: parent
            takesFocus: false
            Accessible.role: Accessible.RadioButton
            Accessible.name: root.spoken
            Accessible.checkable: true
            Accessible.checked: root.on
            onActivated: root.picked()
        }
    }

    // A small Anibeam window in one theme's colours: the rail with its active page, a
    // heading, the main button, a row of posters and the episode cubes, so ground, surface,
    // text, accent and hues all show. Everything is a share of its width.
    component MiniWindow: Corner {
        id: mini
        property var c: ({})
        readonly property real u: width / 40
        height: Math.round(u * 25)
        radius: theme.radiusMd
        color: c.bg
        borderColor: theme.line
        borderWidth: 1
        Corner {
            x: mini.u * 2; y: x
            width: mini.u * 5; height: mini.height - y * 2
            radius: mini.u
            color: mini.c.surface
            Column {
                x: mini.u * 1.5; y: x
                spacing: mini.u * 1.5
                Repeater {
                    model: [mini.c.accent, mini.c.text_faint, mini.c.text_faint]
                    Rectangle { required property var modelData; width: mini.u * 2; height: width; radius: width / 2; color: modelData }
                }
            }
        }
        Rectangle { x: mini.u * 9; y: mini.u * 2.5; width: mini.u * 13; height: mini.u * 2; radius: height / 2; color: mini.c.text }
        Rectangle { x: mini.u * 9; y: mini.u * 5.5; width: mini.u * 8; height: mini.u * 1.2; radius: height / 2; color: mini.c.text_dim }
        Rectangle { x: mini.u * 31; y: mini.u * 2.5; width: mini.u * 7; height: mini.u * 4; radius: height / 2; color: mini.c.accent }
        Row {
            x: mini.u * 9; y: mini.u * 8.5
            spacing: mini.u
            Repeater {
                model: 4
                Rectangle { width: mini.u * 6.5; height: mini.u * 10; radius: mini.u; color: mini.c.surface_raised }
            }
        }
        Row {
            x: mini.u * 9; y: mini.u * 20.5
            spacing: mini.u
            Repeater {
                model: [mini.c.red, mini.c.orange, mini.c.yellow, mini.c.green, mini.c.cyan, mini.c.blue, mini.c.purple]
                Rectangle { required property var modelData; width: mini.u * 2.5; height: width; radius: theme.radiusCube(width); color: modelData }
            }
        }
    }
    // One setting as a row of pictures, a picture and a name to an option. One Tab stop, and
    // Left and Right pick, the way Seg does. `picture` draws an option at the width it is
    // given and reads two things off its loader: `option`, its id, and `hovered`.
    component Choice: Column {
        id: choice
        property string label: ""   // the heading over it; "" when the group's own title is it
        property string spoken: label
        property string prefix: ""   // names the tiles for --drive
        property var options: []   // [{ id, msg }]
        property string current: ""
        property Component picture: null
        signal picked(string id)
        // What the settings search looks for and lights (SettingsTab.findTarget)
        readonly property bool settingTarget: label !== ""
        property real flash: 0
        function pulse() { flashAnim.restart() }
        SequentialAnimation {
            id: flashAnim
            NumberAnimation { target: choice; property: "flash"; to: 1; duration: theme.motionFast }
            PauseAnimation { duration: theme.motionHold }
            NumberAnimation { target: choice; property: "flash"; to: 0; duration: theme.reducedMotion ? 0 : theme.motionSlow }
        }
        function pick(i) { if (i >= 0 && i < options.length) picked(options[i].id) }
        spacing: theme.space(2.5)
        Label {
            visible: choice.label !== ""
            width: parent.width
            role: "title"
            font.pointSize: theme.typeNormal
            text: choice.label
            color: Qt.tint(theme.text, Qt.alpha(theme.accent, choice.flash))
            elide: Text.ElideRight
        }
        Row {
            id: tiles
            readonly property int at: choice.options.findIndex(function(o) { return o.id === choice.current })
            width: parent.width
            spacing: theme.grout
            activeFocusOnTab: true
            Accessible.role: Accessible.Grouping
            Accessible.name: choice.spoken
            Keys.onLeftPressed: choice.pick(at - 1)
            Keys.onRightPressed: choice.pick(at + 1)
            Repeater {
                model: choice.options
                Corner {
                    id: tile
                    required property int index
                    required property var modelData
                    readonly property bool on: index === tiles.at
                    objectName: choice.prefix + "-" + modelData.id   // a --drive target
                    width: theme.cellWidth(tiles.width, choice.options.length, tiles.spacing)
                    height: shown.y * 2 + shown.height + tileName.height + theme.space(2)
                    radius: theme.radiusTile
                    color: area.containsMouse && !on ? theme.tileHover : theme.tile
                    borderColor: on ? theme.accent : "transparent"
                    borderWidth: theme.space(0.5)
                    Loader {
                        id: shown
                        readonly property string option: tile.modelData.id
                        readonly property bool hovered: area.containsMouse
                        x: theme.space(3); y: x
                        width: parent.width - x * 2
                        sourceComponent: choice.picture
                    }
                    Label {
                        id: tileName
                        anchors.top: shown.bottom
                        anchors.topMargin: theme.space(2)
                        x: theme.space(1.5)
                        width: parent.width - x * 2
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                        text: words.t(tile.modelData.msg)
                        color: tile.on || area.containsMouse ? theme.text : theme.textDim
                    }
                    FocusRing { shown: tiles.activeFocus && tile.on; targetRadius: tile.radius }
                    PressArea {
                        id: area
                        anchors.fill: parent
                        takesFocus: false
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: tileName.text
                        Accessible.checkable: true
                        Accessible.checked: tile.on
                        onActivated: choice.pick(tile.index)
                    }
                }
            }
        }
    }
    // The small screen a size or motion picture is drawn on, in the app's own colours and cut
    // off at its edge the way a window cuts off a page. `u` is a fortieth of its width.
    component Screen: Corner {
        id: screen
        readonly property real u: width / 40
        default property alias drawn: glass.data
        implicitHeight: Math.round(u * 25)
        radius: theme.radiusMd
        color: theme.bg
        borderColor: theme.line
        borderWidth: 1
        Item { id: glass; anchors.fill: parent; anchors.margins: 1; clip: true }
    }
    // A poster in one of those pictures, and a line of text
    component Sheet: Rectangle { property real u: 1; radius: u; color: Qt.tint(theme.bg, Qt.alpha(theme.text, 0.24)) }
    component Line: Rectangle { property real u: 1; height: u * 1.4; radius: height / 2; color: theme.textDim }

    // The mode as three pictures, each in the themes it would wear; System is half of each
    Panel {
        title: words.t("settings-appearance-mode")
        bare: true
        Choice {
            width: parent.width
            prefix: "mode"
            spoken: words.t("settings-appearance-mode")
            options: [{ id: "system", msg: "settings-appearance-mode-system" }, { id: "light", msg: "settings-appearance-mode-light" }, { id: "dark", msg: "settings-appearance-mode-dark" }]
            current: Theme.mode
            onPicked: function(id) { Theme.pickMode(id) }
            picture: Component {
                MiniWindow {
                    id: whole
                    readonly property string option: parent ? parent.option : ""
                    c: option === "dark" ? Theme.dark : Theme.light
                    Item {
                        visible: whole.option === "system"
                        x: Math.round(parent.width / 2)
                        width: parent.width - x; height: parent.height
                        clip: true
                        MiniWindow { x: -parent.x; width: whole.width; c: Theme.dark }
                    }
                }
            }
        }
    }

    // Every family under its name, packed into rows on one even set of columns: a family is as
    // many columns wide as it has versions, two at the least and the whole row at the most.
    // One Tab stop: the arrows walk the tiles, and Space or Return wears the one they are on.
    Panel {
        title: words.t("settings-appearance-theme")
        bare: true
        Item {
            id: grid
            readonly property real gap: theme.space(5)
            readonly property real seam: theme.space(1.5)
            readonly property int cols: 2 * Math.min(3, theme.gridCols(width, theme.textSpace(56), gap))
            readonly property real slot: theme.cellWidth(width, cols, gap)
            readonly property real tileHeight: theme.textSpace(19)
            readonly property real head: headProbe.implicitHeight + theme.space(2.5)
            // Where tile `i` of `n` across `w` starts, on a whole pixel so no colour bleeds past
            // its neighbour's edge
            function edge(i, w, n) { return Math.round(i * (w + seam) / n) }
            // Which families share a row. Everforest and Gruvbox only ever share with each other.
            // The rest fill rows in order, and the families of one theme close the gaps they
            // leave, two to a gap when that saves a row. A row with a gap left goes last.
            readonly property var rows: {
                var half = cols / 2, rows = []
                function put(i, span, pair) {
                    var row = rows.find(function(r) { return r.pair === pair && r.free >= span })
                    if (!row) rows.push(row = { pair: pair, free: cols, cells: [] })
                    row.cells.push({ i: i, span: span })
                    row.free -= span
                }
                var singles = []
                tab.families.forEach(function(f, i) {
                    if (f.items.length === 1) singles.push(i)
                    else put(i, Math.min(cols, Math.max(2, f.across)), tab.pairedFamilies.indexOf(f.name) >= 0)
                })
                var gaps = 0
                rows.forEach(function(r) { if (!r.pair) gaps += Math.floor(r.free / 2) })
                var over = singles.length - gaps, doubled = over > 0 && over <= gaps && over % half ? 2 * over : 0
                singles.forEach(function(i, n) { put(i, n < doubled ? 1 : 2, false) })
                // A pair's row and a last odd column go to the family beside them
                rows.forEach(function(r) { if (r.pair || r.free === 1) { r.cells[r.cells.length - 1].span += r.free; r.free = 0 } })
                return rows.filter(function(r) { return !r.free }).concat(rows.filter(function(r) { return r.free }))
            }
            readonly property var places: {
                var out = [], y = theme.space(1.5)
                rows.forEach(function(row) {
                    var x = 0, tall = 0
                    row.cells.forEach(function(cell) {
                        var f = tab.families[cell.i], across = Math.min(f.across, cell.span), lines = Math.ceil(f.items.length / across)
                        var from = Math.round(x * (slot + gap)), to = Math.round((x + cell.span) * (slot + gap) - gap)
                        out[cell.i] = { x: from, y: y, w: to - from, across: across, lines: lines }
                        tall = Math.max(tall, head + tileHeight * lines + seam * (lines - 1))
                        x += cell.span
                    })
                    y += tall + theme.space(6)
                })
                return { at: out, height: Math.max(0, y - theme.space(6)) }
            }
            function tiles() {
                var out = []
                for (var i = 0; i < cards.count; i++) { var c = cards.itemAt(i); if (c) out = out.concat(c.tiles()) }
                return out.map(function(w) { var p = w.mapToItem(grid, 0, 0); return { item: w, x: p.x, y: p.y } })
                          .sort(function(a, b) { return Math.round(a.y - b.y) || a.x - b.x })
            }
            // The tile the arrow keys are on
            property Item lit: null
            function land(all, i) {
                if (i < 0 || i >= all.length) return
                lit = all[i].item
                var y = lit.mapToItem(tab.contentItem, 0, 0).y, room = theme.space(6)
                tab.contentY = Math.max(0, Math.max(Math.min(tab.contentY, y - head - room), y + lit.height + room - tab.height))
            }
            function step(key) {
                var all = tiles(), at = all.findIndex(function(w) { return w.item === lit })
                if (key === Qt.Key_Left || key === Qt.Key_Right) return land(all, at + (key === Qt.Key_Right ? 1 : -1))
                if (key === Qt.Key_Home || key === Qt.Key_End) return land(all, key === Qt.Key_Home ? 0 : all.length - 1)
                var me = all[at], best = -1
                all.forEach(function(w, i) {
                    var dy = (w.y - me.y) * (key === Qt.Key_Down ? 1 : -1)
                    if (dy < 1) return
                    var b = best < 0 ? null : all[best], bdy = b ? Math.abs(b.y - me.y) : 0
                    if (!b || dy < bdy - 1 || (dy < bdy + 1 && Math.abs(w.x - me.x) < Math.abs(b.x - me.x))) best = i
                })
                land(all, best)
            }
            width: parent.width
            height: places.height
            activeFocusOnTab: true
            Accessible.role: Accessible.Grouping
            Accessible.name: words.t("settings-appearance-theme")
            // The keys start from the theme the app wears
            onActiveFocusChanged: if (activeFocus) {
                var all = tiles(), at = all.findIndex(function(w) { return w.item.on && w.item.modelData.mode === Theme.resolvedMode })
                land(all, Math.max(0, at))
            }
            Keys.onPressed: function(e) {
                if (e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { if (lit && !e.isAutoRepeat) tab.wear(lit.modelData) }
                else if ([Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down, Qt.Key_Home, Qt.Key_End].indexOf(e.key) >= 0) step(e.key)
                else return
                e.accepted = true
            }
            Label { id: headProbe; visible: false; role: "title"; font.pointSize: theme.typeNormal; text: "X" } // i18n: none

            Repeater {
                id: cards
                model: tab.families
                Item {
                    id: card
                    required property int index
                    required property var modelData
                    readonly property var place: grid.places.at[index] || ({ x: 0, y: 0, w: 0, across: 1, lines: 1 })
                    function tiles() { var out = []; for (var i = 0; i < shots.count; i++) if (shots.itemAt(i)) out.push(shots.itemAt(i)); return out }
                    x: place.x; y: place.y
                    width: place.w
                    Label { width: parent.width; role: "title"; font.pointSize: theme.typeNormal; text: card.modelData.name; elide: Text.ElideRight }
                    Repeater {
                        id: shots
                        model: card.modelData.items
                        Swatch {
                            id: shot
                            required property int index
                            required property var modelData
                            readonly property int col: index % card.place.across
                            readonly property int line: Math.floor(index / card.place.across)
                            objectName: "theme-" + modelData.mode + "-" + (modelData.stem || "desktop")   // a --drive target
                            width: grid.edge(col + 1, card.width, card.place.across) - grid.seam - x
                            height: grid.tileHeight
                            x: grid.edge(col, card.width, card.place.across)
                            y: grid.head + line * (height + grid.seam)
                            c: modelData.colours
                            name: modelData.version || tab.modeNames[modelData.mode]
                            on: tab.wears(modelData)
                            lit: grid.activeFocus && grid.lit === shot
                            roundLeft: col === 0
                            roundRight: col === card.place.across - 1
                            roundTop: line === 0
                            roundBottom: line === card.place.lines - 1
                            spoken: card.modelData.name + ", " + name + (card.modelData.stacked ? ", " + tab.modeNames[modelData.mode] : "")
                            onPicked: tab.wear(modelData)
                        }
                    }
                }
            }
        }
    }
    // Every option drawn as what it does, on one set of five columns: the text sizes take a
    // row, then a group of three and a group of two share each of the next. Where five tiles
    // do not fit, every group has a row of its own, on columns of a third.
    Panel {
        title: words.t("settings-appearance-size-motion")
        bare: true
        Item {
            id: sizes
            readonly property real tileWidth: theme.cellWidth(width, 5, theme.grout)
            readonly property bool paired: tileWidth >= theme.textSpace(26)
            readonly property real three: paired ? tileWidth * 3 + theme.grout * 2 : width
            readonly property real two: (paired ? tileWidth : theme.cellWidth(width, 3, theme.grout)) * 2 + theme.grout
            readonly property real beside: paired ? three + theme.grout : 0
            readonly property real gap: theme.space(6)
            width: parent.width
            height: motionChoice.y + motionChoice.height
            Choice {
                id: textChoice
                y: theme.space(1.5)
                width: parent.width
                label: words.t("settings-appearance-text-size")
                prefix: "text-size"
                options: tab.textSizes
                current: Theme.textSize
                onPicked: function(id) { Theme.pickTextSize(id) }
                // The five side by side, whatever size the app is at now
                picture: Component {
                    Screen {
                        id: sample
                        readonly property string option: parent ? parent.option : ""
                        Text {
                            anchors.centerIn: parent
                            text: "Aa" // i18n: none
                            color: theme.text
                            font.family: theme.fontUi
                            font.pixelSize: sample.u * 9.5 * (tab.textSizes.find(function(s) { return s.id === sample.option }) || tab.textSizes[1]).scale
                        }
                    }
                }
            }
            Choice {
                id: posterChoice
                y: textChoice.y + textChoice.height + sizes.gap
                width: sizes.three
                label: words.t("settings-appearance-poster-size")
                prefix: "poster"
                options: [{ id: "s", msg: "settings-appearance-poster-small" }, { id: "m", msg: "settings-appearance-poster-medium" }, { id: "l", msg: "settings-appearance-poster-large" }]
                current: Theme.poster
                onPicked: function(id) { Theme.pickPoster(id) }
                // The same page of posters: the bigger they are, the fewer fit
                picture: Component {
                    Screen {
                        id: wall
                        readonly property int across: ({ s: 5, m: 4, l: 3 })[parent ? parent.option : "m"] || 4
                        Grid {
                            id: posters
                            x: wall.u * 2.5; y: x
                            columns: wall.across
                            spacing: wall.u * 1.2
                            readonly property real cell: (wall.width - x * 2 - spacing * (columns - 1)) / columns
                            Repeater {
                                model: wall.across * 3
                                Sheet { u: wall.u; width: posters.cell; height: width * 1.5 }
                            }
                        }
                    }
                }
            }
            Choice {
                id: titleChoice
                x: sizes.beside
                y: sizes.paired ? posterChoice.y : posterChoice.y + posterChoice.height + sizes.gap
                width: sizes.two
                label: words.t("settings-appearance-grid-display")
                prefix: "grid"
                options: [{ id: "compact", msg: "settings-appearance-grid-compact" }, { id: "comfortable", msg: "settings-appearance-grid-comfortable" }]
                current: Theme.gridStyle === "comfortable" ? "comfortable" : "compact"
                onPicked: function(id) { Theme.pickGridStyle(id) }
                picture: Component {
                    Screen {
                        id: shelf
                        readonly property bool below: parent ? parent.option === "comfortable" : false
                        Row {
                            anchors.centerIn: parent
                            spacing: shelf.u * 2.5
                            Repeater {
                                model: 3
                                Item {
                                    width: art.width; height: art.height + (shelf.below ? shelf.u * 4.6 : 0)
                                    Sheet { id: art; u: shelf.u; width: u * 9.6; height: width * 1.5 }
                                    Line { u: shelf.u; x: shelf.below ? 0 : u * 1.2; y: art.height + u * (shelf.below ? 1.2 : -4.8); width: u * 7; color: theme.text }
                                    Line { u: shelf.u; x: shelf.below ? 0 : u * 1.2; y: art.height + u * (shelf.below ? 3.2 : -2.8); width: u * 4 }
                                }
                            }
                        }
                    }
                }
            }
            Choice {
                id: densityChoice
                y: titleChoice.y + titleChoice.height + sizes.gap
                width: sizes.three
                label: words.t("settings-appearance-density")
                prefix: "density"
                options: [{ id: "compact", msg: "settings-appearance-density-compact" }, { id: "normal", msg: "settings-appearance-density-normal" }, { id: "comfortable", msg: "settings-appearance-density-comfortable" }]
                current: Theme.density
                onPicked: function(id) { Theme.pickDensity(id) }
                // The same rows, with less or more room around each
                picture: Component {
                    Screen {
                        id: list
                        readonly property int rows: ({ compact: 5, normal: 4, comfortable: 3 })[parent ? parent.option : "normal"] || 4
                        Repeater {
                            model: list.rows
                            Item {
                                required property int index
                                readonly property real pitch: (list.height - list.u * 2) / list.rows
                                x: list.u * 3; y: list.u + pitch * index
                                width: list.width - x * 2; height: pitch
                                Rectangle { anchors.verticalCenter: parent.verticalCenter; width: list.u * 3; height: width; radius: theme.radiusCube(width); color: theme.accent }
                                Line { u: list.u; x: u * 5; anchors.verticalCenter: parent.verticalCenter; width: u * [20, 15, 23, 17, 21][parent.index]; color: theme.text }
                            }
                        }
                    }
                }
            }
            Choice {
                id: motionChoice
                x: sizes.beside
                y: sizes.paired ? densityChoice.y : densityChoice.y + densityChoice.height + sizes.gap
                width: sizes.two
                label: words.t("settings-appearance-motion")
                prefix: "motion"
                options: [{ id: "full", msg: "settings-appearance-motion-full" }, { id: "reduced", msg: "settings-appearance-motion-reduced" }]
                current: Theme.reducedMotion ? "reduced" : "full"
                onPicked: function(id) { Theme.pickReducedMotion(id === "reduced") }
                // A tile caught gliding in, its way there still showing; under the pointer it
                // glides. Reduced, it is simply there.
                picture: Component {
                    Screen {
                        id: stage
                        readonly property bool full: parent ? parent.option === "full" : false
                        readonly property bool hovered: parent ? parent.hovered : false
                        readonly property real side: u * 9
                        property real way: 1
                        NumberAnimation on way {
                            running: stage.full && stage.hovered
                            from: 0; to: 1
                            duration: 900
                            easing.type: Easing.BezierSpline; easing.bezierCurve: [0.2, 0, 0, 1, 1, 1]
                            onStopped: stage.way = 1
                        }
                        Repeater {
                            model: stage.full ? 4 : 1
                            Rectangle {
                                required property int index
                                readonly property int behind: stage.full ? 3 - index : 0
                                width: stage.side; height: width
                                radius: stage.u * 2
                                y: (stage.height - height) / 2
                                x: stage.full ? stage.u * 26 - (stage.u * 22) * (1 - stage.way) - behind * stage.u * 6.5 * stage.way : (stage.width - width) / 2
                                color: Qt.tint(theme.bg, Qt.alpha(theme.accent, [1, 0.45, 0.24, 0.1][behind]))
                            }
                        }
                    }
                }
            }
        }
    }
    Panel {
        title: words.t("settings-appearance-app-icon")
        Item {
            width: parent.width
            height: iconRow.height + theme.space(4) * 2
            Row {
                id: iconRow
                y: theme.space(4)
                spacing: theme.space(4)
                Repeater {
                    model: [{ id: "default", msg: "settings-appearance-icon-default", nameMsg: "settings-appearance-icon-default-name", file: Shell.defaultIcon }, { id: "dark", msg: "settings-appearance-icon-dark", nameMsg: "settings-appearance-icon-dark-name", file: "icon-dark.png" }]
                    // The icon and its name are one target: a click on either picks it, and
                    // it is one Tab stop that Space or Return picks
                    Item {
                        id: pick
                        required property var modelData
                        readonly property bool on: Theme.appIcon === modelData.id
                        objectName: "app-icon-" + modelData.id   // a --drive target
                        width: pickCol.implicitWidth
                        height: pickCol.implicitHeight
                        Column {
                            id: pickCol
                            spacing: theme.space(1.5)
                            Item {
                                width: theme.space(16); height: width
                                Corner {
                                    anchors.fill: parent
                                    radius: theme.radiusTile
                                    smoothing: theme.cornerSmoothing
                                    borderColor: pick.on ? theme.accent : (m.containsMouse ? theme.lineStrong : "transparent")
                                    borderWidth: theme.space(0.5)
                                }
                                Image {
                                    anchors.fill: parent
                                    anchors.margins: theme.space(1.5)
                                    source: Qt.resolvedUrl("../../assets/" + pick.modelData.file)
                                    sourceSize: Qt.size(128, 128)
                                    smooth: true
                                }
                                FocusRing { shown: m.activeFocus; targetRadius: theme.radiusTile }
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: words.t(pick.modelData.msg)
                                color: pick.on || m.containsMouse ? theme.text : theme.textDim
                                font.family: theme.fontUi
                                font.pointSize: theme.typeSmall
                            }
                        }
                        PressArea {
                            id: m
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: words.t(pick.modelData.nameMsg)
                            Accessible.checkable: true
                            Accessible.checked: pick.on
                            anchors.fill: parent
                            // The ring sits on the icon above
                            ring: false
                            onActivated: Theme.pickAppIcon(pick.modelData.id)
                        }
                    }
                }
            }
        }
    }
    Panel {
        title: words.t("settings-appearance-language")
        SettingRow { label: words.t("settings-appearance-language")
            Dropdown {
                objectName: "language"
                options: words.pickNames()
                index: Math.max(0, words.pickCodes.indexOf(words.picked))
                onPicked: function(i) { words.pick(words.pickCodes[i]) }
            }
        }
        SettingRow { label: words.t("settings-appearance-title-language")
            Seg { objectName: "title-language"; options: tab.titleLanguageNames; index: Math.max(0, tab.titleLanguages.indexOf(Door.preferences.title_language))
                  onPicked: function(i) { tab.setTitleLanguage(tab.titleLanguages[i]) } } }
        SettingRow { label: words.t("settings-appearance-series-logos")
            Switch { objectName: "series-logos"; checked: Door.preferences.series_logos !== false; onToggled: function(on) { tab.setSeriesLogos(on) } } }
        SettingRow { label: words.t("settings-appearance-logo-language")
            Seg { objectName: "logo-language"; options: tab.logoLanguageNames; index: Math.max(0, tab.logoLanguages.indexOf(Door.preferences.logo_language))
                  onPicked: function(i) { tab.setLogoLanguage(tab.logoLanguages[i]) } } }
        SettingRow { label: words.t("settings-appearance-fanart-key"); visible: tab.fanartEnabled
            Row { spacing: theme.space(2)
                Field { id: fanartKey; objectName: "fanart-key"; visible: !tab.fanartKeySaved; width: theme.space(40)
                        placeholder: words.t("settings-appearance-fanart-key-placeholder"); mono: true; secret: true }
                Button { objectName: "fanart-key-save"; visible: !tab.fanartKeySaved; msg: "action-save"; small: true
                         enabled: fanartKey.text.trim() !== ""; opacity: enabled ? 1 : theme.disabledOpacity
                         onClicked: { tab.setFanartKey(fanartKey.text.trim()); fanartKey.text = "" } }
                Button { objectName: "fanart-key-remove"; visible: tab.fanartKeySaved; msg: "action-remove"; icon: "trash-2"; flat: true; small: true
                         onClicked: tab.setFanartKey("") } } }
    }
    Panel {
        objectName: "settings-datetime"
        title: words.t("settings-appearance-datetime")
        SettingRow { label: words.t("settings-appearance-time-format")
            Seg { objectName: "time-format"
                  options: [words.t("settings-appearance-format-system"), words.t("settings-appearance-time-24h"), words.t("settings-appearance-time-12h")]
                  index: Math.max(0, ["system", "24h", "12h"].indexOf(frame.prefs.timeFormat))
                  onPicked: function(i) { frame.prefs.timeFormat = ["system", "24h", "12h"][i] } } }
        SettingRow { label: words.t("settings-appearance-date-format")
            Seg { objectName: "date-format"
                  options: [words.t("settings-appearance-format-system"), "YYYY-MM-DD", "DD/MM/YYYY", "MM/DD/YYYY"] // i18n: none
                  index: Math.max(0, ["system", "ymd", "dmy", "mdy"].indexOf(frame.prefs.dateFormat))
                  onPicked: function(i) { frame.prefs.dateFormat = ["system", "ymd", "dmy", "mdy"][i] } } }
    }
}
