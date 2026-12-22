// Appearance: Mode (system, light and dark as three pictures), Theme (a card for each family
// with its light and dark versions side by side, every one a small window in its own
// colours), Size and motion (text size, density, poster size, reduced motion), the app
// icon, Language (the app's language, then which title a series shows: romaji, English or
// Japanese, the same preference the series pages read), then dates and times. Every knob
// writes through the Theme singleton's pick* invokables; the engine pushes the fresh
// resolution back, so nothing here polls.
import QtQuick
import QtQuick.Layouts
import QtCore
import com.marcusrosado.Anibeam

SettingsTab {
    // The text sizes, as theme.toml names them and as the row says them
    readonly property var textSizes: [{ id: "smaller", msg: "settings-appearance-text-smaller" }, { id: "normal", msg: "settings-appearance-text-normal" }, { id: "large", msg: "settings-appearance-text-large" },
                                      { id: "larger", msg: "settings-appearance-text-larger" }, { id: "largest", msg: "settings-appearance-text-largest" }]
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

    // The desktop's own colours, then every theme file, as families: one card each, holding
    // its light and dark versions side by side. "Nord Light" and "Nord" are one family by
    // name. A theme left without its other half joins the family its name starts with
    // ("Tokyo Night Moon"), or the ones it shares a first word with (Catppuccin's four).
    // Anibeam's own lead, the default first; the rest follow by name.
    readonly property var ownFamilies: ["Graphite Glass", "Anibeam", "Lobby", "Diablo"] // i18n: none
    readonly property var families: {
        var by = {}, list = []
        function family(name) { if (!by[name]) { by[name] = { name: name, items: [] }; list.push(by[name]) } return by[name] }
        Theme.themes.forEach(function(t) { family(t.name.replace(/ (Dark|Light)\b/, "")).items.push(t) })
        var alone = list.filter(function(f) { return f.items.length === 1 })
        alone.forEach(function(f) {
            var host = list.find(function(o) { return o !== f && o.items.length > 0 && f.name.indexOf(o.name + " ") === 0 })
            if (!host) {
                var first = f.name.split(" ")[0]
                if (alone.filter(function(o) { return o.name.split(" ")[0] === first }).length > 1) host = family(first)
            }
            if (host && host !== f) { host.items = host.items.concat(f.items); f.items = [] }
        })
        function rank(f) { var i = tab.ownFamilies.indexOf(f.name); return i < 0 ? tab.ownFamilies.length : i }
        list = list.filter(function(f) { return f.items.length > 0 })
                   .sort(function(a, b) { return rank(a) - rank(b) || a.name.localeCompare(b.name) })
        list.forEach(function(f) { f.items.sort(function(a, b) { return a.mode === b.mode ? a.name.localeCompare(b.name) : a.mode === "light" ? -1 : 1 }) })
        var desktop = words.t("settings-appearance-theme-desktop")
        return [{ name: desktop, items: [{ stem: "", name: desktop, mode: "light", colours: Theme.desktopLight }, { stem: "", name: desktop, mode: "dark", colours: Theme.desktopDark }] }].concat(list)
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
    // The pick: a ring just off what it marks, so it never covers its colours
    component PickRing: Rectangle {
        property bool on: false
        property real targetRadius: 0
        anchors.margins: -theme.space(1)
        radius: targetRadius + theme.space(1)
        color: "transparent"
        border.width: theme.space(0.5)
        border.color: theme.accent
        opacity: on ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
    }

    // The mode as three pictures, each in the themes it would wear; System is half of each.
    // One Tab stop, and Left and Right pick, the way Seg does.
    Panel {
        title: words.t("settings-appearance-mode")
        bare: true
        Row {
            id: modes
            readonly property var ids: ["system", "light", "dark"]
            function pick(i) { if (i >= 0 && i < ids.length) Theme.pickMode(ids[i]) }
            width: parent.width
            spacing: theme.grout
            activeFocusOnTab: true
            Accessible.role: Accessible.Grouping
            Accessible.name: words.t("settings-appearance-mode")
            Keys.onLeftPressed: pick(ids.indexOf(Theme.mode) - 1)
            Keys.onRightPressed: pick(ids.indexOf(Theme.mode) + 1)
            Repeater {
                model: [{ id: "system", msg: "settings-appearance-mode-system" }, { id: "light", msg: "settings-appearance-mode-light" }, { id: "dark", msg: "settings-appearance-mode-dark" }]
                Corner {
                    id: modeCard
                    required property int index
                    required property var modelData
                    readonly property bool on: Theme.mode === modelData.id
                    objectName: "mode-" + modelData.id   // a --drive target
                    width: theme.cellWidth(modes.width, 3, modes.spacing)
                    height: picture.y * 2 + picture.height + modeName.height + theme.space(2)
                    radius: theme.radiusTile
                    color: modeArea.containsMouse && !on ? theme.tileHover : theme.tile
                    borderColor: on ? theme.accent : "transparent"
                    borderWidth: theme.space(0.5)
                    MiniWindow {
                        id: picture
                        x: theme.space(3); y: x
                        width: parent.width - x * 2
                        c: modeCard.modelData.id === "dark" ? Theme.dark : Theme.light
                        Item {
                            visible: modeCard.modelData.id === "system"
                            x: Math.round(parent.width / 2)
                            width: parent.width - x; height: parent.height
                            clip: true
                            MiniWindow { x: -parent.x; width: picture.width; c: Theme.dark }
                        }
                    }
                    Label {
                        id: modeName
                        anchors.top: picture.bottom
                        anchors.topMargin: theme.space(2)
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: words.t(modeCard.modelData.msg)
                        color: modeCard.on || modeArea.containsMouse ? theme.text : theme.textDim
                    }
                    FocusRing { shown: modes.activeFocus && modeCard.on; targetRadius: modeCard.radius }
                    PressArea {
                        id: modeArea
                        anchors.fill: parent
                        takesFocus: false
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: modeName.text
                        Accessible.checkable: true
                        Accessible.checked: modeCard.on
                        onActivated: modes.pick(modeCard.index)
                    }
                }
            }
        }
    }

    // Every family as a card, packed into rows on one even set of columns, a window to each:
    // a card is as many columns wide as it has windows, up to the whole row. One Tab stop: the arrows walk the windows, and Space
    // or Return wears the one they are on.
    Panel {
        title: words.t("settings-appearance-theme")
        bare: true
        Item {
            id: grid
            readonly property real gap: theme.grout
            readonly property real pad: theme.space(2)
            readonly property int cols: 2 * theme.gridCols(width, theme.textSpace(64), gap)
            readonly property real slot: theme.cellWidth(width, cols, gap)
            readonly property real windowWidth: slot - pad * 2
            readonly property real cardHeight: Math.round(windowWidth / 40 * 25) + nameProbe.implicitHeight + theme.space(2.5)
            function spanOf(f) { return Math.min(cols, f.items.length) }
            // Each family's place: rows filled in order, a row's leftover columns taken by the
            // next family that fits them
            readonly property var places: {
                var left = tab.families.map(function(f, i) { return i }), out = [], y = 0
                while (left.length) {
                    var free = cols, tall = 0, x = 0
                    for (var k = 0; k < left.length && free > 0;) {
                        var f = tab.families[left[k]], span = spanOf(f)
                        if (span > free) { k++; continue }
                        var lines = Math.ceil(f.items.length / span)
                        var h = pad * 2 + cardHeight * lines + pad * (lines - 1)
                        out[left[k]] = { x: x * (slot + gap), y: y, w: span * slot + (span - 1) * gap, h: h, across: span }
                        tall = Math.max(tall, h)
                        x += span; free -= span
                        left.splice(k, 1)
                    }
                    y += tall + gap
                }
                return { at: out, height: Math.max(0, y - gap) }
            }
            function windows() {
                var out = []
                for (var i = 0; i < cards.count; i++) { var c = cards.itemAt(i); if (c) out = out.concat(c.windows()) }
                return out.map(function(w) { var p = w.mapToItem(grid, 0, 0); return { item: w, x: p.x, y: p.y } })
                          .sort(function(a, b) { return Math.round(a.y - b.y) || a.x - b.x })
            }
            // The window the arrow keys are on
            property Item lit: null
            function land(all, i) {
                if (i < 0 || i >= all.length) return
                lit = all[i].item
                var y = lit.mapToItem(tab.contentItem, 0, 0).y, room = theme.space(6)
                tab.contentY = Math.max(0, Math.max(Math.min(tab.contentY, y - room), y + lit.height + room - tab.height))
            }
            function step(key) {
                var all = windows(), at = all.findIndex(function(w) { return w.item === lit })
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
                var all = windows(), at = all.findIndex(function(w) { return w.item.on && w.item.modelData.mode === Theme.resolvedMode })
                land(all, Math.max(0, at))
            }
            Keys.onPressed: function(e) {
                if (e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { if (lit && !e.isAutoRepeat) tab.wear(lit.modelData) }
                else if ([Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down, Qt.Key_Home, Qt.Key_End].indexOf(e.key) >= 0) step(e.key)
                else return
                e.accepted = true
            }
            Label { id: nameProbe; visible: false; text: "X"; font.pointSize: theme.typeSmall } // i18n: none

            Repeater {
                id: cards
                model: tab.families
                Corner {
                    id: card
                    required property int index
                    required property var modelData
                    readonly property var place: grid.places.at[index] || ({ x: 0, y: 0, w: 0, h: 0, across: 1 })
                    // One light and one dark go by the family's name; other sets name each window
                    readonly property bool pair: modelData.items.length === 2 && modelData.items[0].mode !== modelData.items[1].mode
                    function windows() { var out = []; for (var i = 0; i < shots.count; i++) if (shots.itemAt(i)) out.push(shots.itemAt(i)); return out }
                    x: place.x; y: place.y
                    width: place.w; height: place.h
                    radius: theme.radiusTile
                    color: theme.tile
                    Repeater {
                        id: shots
                        model: card.modelData.items
                        Item {
                            id: shot
                            required property int index
                            required property var modelData
                            readonly property bool on: tab.wears(modelData)
                            readonly property int across: card.place.across
                            objectName: "theme-" + modelData.mode + "-" + (modelData.stem || "desktop")   // a --drive target
                            x: grid.pad + (index % across) * (grid.slot + grid.gap)
                            y: grid.pad + Math.floor(index / across) * (grid.cardHeight + grid.pad)
                            width: grid.windowWidth
                            height: grid.cardHeight
                            MiniWindow {
                                id: pane
                                width: parent.width
                                c: shot.modelData.colours
                                borderColor: area.containsMouse && !shot.on ? theme.accentEdge : theme.line
                            }
                            PickRing { anchors.fill: pane; on: shot.on; targetRadius: pane.radius }
                            FocusRing { anchors.fill: pane; shown: grid.activeFocus && grid.lit === shot; targetRadius: pane.radius; outset: theme.space(1) + theme.focusWidth }
                            Label {
                                id: name
                                visible: !card.pair || shot.index === 0
                                anchors.bottom: parent.bottom
                                width: card.pair ? card.width - grid.pad * 2 : parent.width
                                // The first carries the family's name, the ones after only their own
                                text: card.pair ? card.modelData.name
                                    : shot.index > 0 && shot.modelData.name.indexOf(card.modelData.name + " ") === 0 ? shot.modelData.name.slice(card.modelData.name.length + 1)
                                    : shot.modelData.name
                                elide: Text.ElideRight
                                font.pointSize: theme.typeSmall
                                color: (card.pair ? card.windows().some(function(w) { return w.on }) : shot.on) || area.containsMouse ? theme.text : theme.textDim
                            }
                            PressArea {
                                id: area
                                anchors.fill: parent
                                takesFocus: false
                                Accessible.role: Accessible.RadioButton
                                Accessible.name: card.pair ? card.modelData.name + ", " + words.t(shot.modelData.mode === "dark" ? "settings-appearance-mode-dark" : "settings-appearance-mode-light") : shot.modelData.name
                                Accessible.checkable: true
                                Accessible.checked: shot.on
                                onActivated: tab.wear(shot.modelData)
                            }
                        }
                    }
                }
            }
        }
    }
    Panel {
        title: words.t("settings-appearance-size-motion")
        SettingRow { label: words.t("settings-appearance-text-size")
            Seg { objectName: "text-size"; options: tab.textSizes.map(function(s) { return words.t(s.msg) })
                  index: Math.max(0, tab.textSizes.map(function(s) { return s.id }).indexOf(Theme.textSize))
                  onPicked: function(i) { Theme.pickTextSize(tab.textSizes[i].id) } } }
        SettingRow { label: words.t("settings-appearance-density")
            Seg { options: [words.t("settings-appearance-density-compact"), words.t("settings-appearance-density-normal"), words.t("settings-appearance-density-comfortable")]; index: ["compact", "normal", "comfortable"].indexOf(Theme.density); onPicked: function(i) { Theme.pickDensity(["compact", "normal", "comfortable"][i]) } } }
        SettingRow { label: words.t("settings-appearance-poster-size")
            Seg { options: [words.t("settings-appearance-poster-small"), words.t("settings-appearance-poster-medium"), words.t("settings-appearance-poster-large")]; index: ["s", "m", "l"].indexOf(Theme.poster); onPicked: function(i) { Theme.pickPoster(["s", "m", "l"][i]) } } }
        SettingRow { label: words.t("settings-appearance-grid-display")
            Seg { objectName: "grid-display"
                  options: [words.t("settings-appearance-grid-compact"), words.t("settings-appearance-grid-comfortable")]
                  index: Theme.gridStyle === "comfortable" ? 1 : 0
                  onPicked: function(i) { Theme.pickGridStyle(i === 1 ? "comfortable" : "compact") } } }
        SettingRow { label: words.t("settings-appearance-reduce-motion")
            Switch { objectName: "reduce-motion"; checked: Theme.reducedMotion; onToggled: function(on) { Theme.pickReducedMotion(on) } } }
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
