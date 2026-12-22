// Appearance: Theme (the mode, then a grid of themes, each tile drawn in its own colours;
// System shows a dark and a light grid, one pick in each), Size and motion (text size,
// density, poster size, reduced motion), the app icon, Language (the app's language, then
// which title a series shows: romaji, English or Japanese, the same preference the series
// pages read), then dates and times. Every knob writes through the Theme singleton's pick*
// invokables; the engine pushes the fresh resolution back, so nothing here polls.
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

    // Anibeam's own themes lead the grid, the default first; the rest follow by name
    readonly property var ownThemes: ["tesserae", "anibeam", "lobby", "diablo"] // i18n: none
    function themesFor(mode) {
        function rank(t) { var i = tab.ownThemes.indexOf(t.stem.replace(/-(dark|light)$/, "")); return i < 0 ? tab.ownThemes.length : i }
        return Theme.themes.filter(function(t) { return t.mode === mode })
                           .sort(function(a, b) { return rank(a) - rank(b) || a.name.localeCompare(b.name) })
    }
    // Scrolls just enough to show all of `item`, for a pick the arrow keys moved out of view
    function show(item) {
        var y = item.mapToItem(tab.contentItem, 0, 0).y, room = theme.space(4)
        var top = Math.min(tab.contentY, y - room)
        tab.contentY = Math.max(0, Math.max(top, y + item.height + room - tab.height))
    }

    // One mode's themes as a radio group: the desktop's own colours, then every theme file.
    // One Tab stop; the arrows move the pick, the way Seg's do.
    component ThemeGrid: Item {
        id: grid
        property string mode: "dark"
        property var themes: []
        property string heading: ""
        signal picked(Item tile)
        readonly property var options: [{ stem: "", name: words.t("settings-appearance-theme-desktop"), colours: mode === "dark" ? Theme.desktopDark : Theme.desktopLight }].concat(themes)
        readonly property string stem: mode === "dark" ? Theme.themeDark : Theme.themeLight
        // A saved theme whose file is gone draws as Anibeam's own, which is what the app wears
        readonly property int current: {
            if (Theme.source === "system") return 0
            var stems = options.map(function(t) { return t.stem })
            var at = stems.indexOf(stem)
            return at > 0 ? at : Math.max(0, stems.indexOf("anibeam-" + mode))
        }
        readonly property real gap: theme.space(4)
        // Wider tiles, so fewer to a row, as the text grows: a name is never cut
        readonly property int cols: theme.gridCols(width, theme.textSpace(36), gap)
        readonly property real cell: theme.cellWidth(width, cols, gap)
        function pick(i) {
            if (i < 0 || i >= options.length) return
            var t = options[i]
            if (t.stem !== "") Theme.pickTheme(mode, t.stem)
            var source = t.stem === "" ? "system" : "theme"
            if (Theme.source !== source) Theme.pickSource(source)
            picked(tiles.itemAt(i))
        }

        width: parent ? parent.width : 0
        height: flow.y + flow.height + theme.space(4)
        activeFocusOnTab: true
        Accessible.role: Accessible.Grouping
        Accessible.name: heading || words.t("settings-appearance-theme")
        Keys.onPressed: function(e) {
            var step = { [Qt.Key_Left]: -1, [Qt.Key_Right]: 1, [Qt.Key_Up]: -cols, [Qt.Key_Down]: cols }[e.key]
            var to = e.key === Qt.Key_Home ? 0 : e.key === Qt.Key_End ? options.length - 1 : step === undefined ? -1 : current + step
            if (step === undefined && to < 0) return
            e.accepted = true
            pick(to)
        }

        Label {
            id: head
            visible: grid.heading !== ""
            y: theme.space(3)
            text: grid.heading
        }
        Grid {
            id: flow
            y: head.visible ? head.y + head.height + theme.space(3) : theme.space(4)
            columns: grid.cols
            columnSpacing: grid.gap
            rowSpacing: grid.gap
            Repeater {
                id: tiles
                model: grid.options
                // A theme as a small Anibeam window in its own colours: the rail with its
                // active page, a heading, the main button, a row of posters and the
                // episode cubes, so ground, surface, text, accent and hues all show
                Item {
                    id: tile
                    required property int index
                    required property var modelData
                    readonly property var c: modelData.colours
                    readonly property bool on: index === grid.current
                    readonly property real u: width / 40
                    objectName: "theme-" + grid.mode + "-" + (modelData.stem || "desktop")   // a --drive target
                    width: grid.cell
                    height: pane.height + theme.space(2) + name.height

                    Corner {
                        id: pane
                        width: parent.width
                        height: Math.round(tile.u * 25)
                        radius: theme.radiusMd
                        color: tile.c.bg
                        borderColor: area.containsMouse && !tile.on ? theme.lineStrong : theme.line
                        borderWidth: 1

                        Corner {
                            x: tile.u * 2; y: x
                            width: tile.u * 5; height: pane.height - y * 2
                            radius: tile.u
                            color: tile.c.surface
                            Column {
                                x: tile.u * 1.5; y: x
                                spacing: tile.u * 1.5
                                Repeater {
                                    model: [tile.c.accent, tile.c.text_faint, tile.c.text_faint]
                                    Rectangle { required property var modelData; width: tile.u * 2; height: width; radius: width / 2; color: modelData }
                                }
                            }
                        }
                        Rectangle { x: tile.u * 9; y: tile.u * 2.5; width: tile.u * 13; height: tile.u * 2; radius: height / 2; color: tile.c.text }
                        Rectangle { x: tile.u * 9; y: tile.u * 5.5; width: tile.u * 8; height: tile.u * 1.2; radius: height / 2; color: tile.c.text_dim }
                        Rectangle { x: tile.u * 31; y: tile.u * 2.5; width: tile.u * 7; height: tile.u * 4; radius: height / 2; color: tile.c.accent }
                        Row {
                            x: tile.u * 9; y: tile.u * 8.5
                            spacing: tile.u
                            Repeater {
                                model: 4
                                Rectangle { width: tile.u * 6.5; height: tile.u * 10; radius: tile.u; color: tile.c.surface_raised }
                            }
                        }
                        Row {
                            x: tile.u * 9; y: tile.u * 20.5
                            spacing: tile.u
                            Repeater {
                                model: [tile.c.red, tile.c.orange, tile.c.yellow, tile.c.green, tile.c.cyan, tile.c.blue, tile.c.purple]
                                Rectangle { required property var modelData; width: tile.u * 2.5; height: width; radius: theme.radiusCube(width); color: modelData }
                            }
                        }
                    }
                    // The pick: a ring set just off the tile, so it never covers its colours
                    Rectangle {
                        anchors.fill: pane
                        anchors.margins: -theme.space(1)
                        radius: pane.radius + theme.space(1)
                        color: "transparent"
                        border.width: theme.space(0.5)
                        border.color: theme.accent
                        opacity: tile.on ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: theme.motionFast; easing.type: theme.easeOut } }
                    }
                    FocusRing { anchors.fill: pane; shown: grid.activeFocus && tile.on; targetRadius: pane.radius; outset: theme.space(1) + theme.focusGap + theme.focusWidth }
                    Label {
                        id: name
                        anchors.top: pane.bottom
                        anchors.topMargin: theme.space(2)
                        width: parent.width
                        text: tile.modelData.name
                        elide: Text.ElideRight
                        font.pointSize: theme.typeSmall
                        color: tile.on || area.containsMouse ? theme.text : theme.textDim
                    }
                    PressArea {
                        id: area
                        anchors.fill: parent
                        takesFocus: false
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: tile.modelData.name
                        Accessible.checkable: true
                        Accessible.checked: tile.on
                        onActivated: grid.pick(tile.index)
                    }
                }
            }
        }
    }

    Panel {
        title: words.t("settings-appearance-theme")
        SettingRow { label: words.t("settings-appearance-mode")
            Seg { objectName: "mode"; options: [{ text: words.t("settings-appearance-mode-dark"), icon: "moon", name: "dark" }, { text: words.t("settings-appearance-mode-light"), icon: "sun", name: "light" }, { text: words.t("settings-appearance-mode-system"), icon: "monitor", name: "system" }]
                index: ["dark", "light", "system"].indexOf(Theme.mode); onPicked: function(i) { Theme.pickMode(["dark", "light", "system"][i]) } } }
        ThemeGrid {
            mode: "dark"; visible: Theme.mode !== "light"
            heading: Theme.mode === "system" ? words.t("settings-appearance-dark-theme") : ""
            themes: tab.themesFor("dark")
            onPicked: function(t) { tab.show(t) }
        }
        ThemeGrid {
            mode: "light"; visible: Theme.mode !== "dark"
            heading: Theme.mode === "system" ? words.t("settings-appearance-light-theme") : ""
            themes: tab.themesFor("light")
            onPicked: function(t) { tab.show(t) }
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
