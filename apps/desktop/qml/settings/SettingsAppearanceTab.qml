// Appearance: Language (the app's language, then which title a series shows: romaji,
// English or Japanese, the same preference the series pages read), Colours (mode, where
// the colours come from, the theme pair, the accent), then
// the preview right under them (the same sample page drawn once per mode, so the pair being
// chosen is what is shown, in view of the knobs that change it), then Size and motion
// (density, poster size, reduced motion). Every knob writes through the Theme singleton's pick*
// invokables; the engine pushes the fresh resolution back and the panes re-tone through
// their own Tokens, so nothing here polls.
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
    readonly property var darkThemes: Theme.themes.filter(function(t) { return t.mode === "dark" })
    readonly property var lightThemes: Theme.themes.filter(function(t) { return t.mode === "light" })
    function indexOf(list, stem) { for (var i = 0; i < list.length; i++) if (list[i].stem === stem) return i; return 0 }
    readonly property bool fromTheme: Theme.source === "theme"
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

    // The preview's sample cards carry relative labels (last-viewed, countdowns); this
    // tick keeps them fresh. It only runs while this section exists.
    property real nowMs: Date.now()
    Timer { interval: 30000; running: true; repeat: true; onTriggered: tab.nowMs = Date.now() }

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
        title: words.t("settings-appearance-colours")
        SettingRow { label: words.t("settings-appearance-mode")
            Seg { options: [{ text: words.t("settings-appearance-mode-dark"), icon: "moon" }, { text: words.t("settings-appearance-mode-light"), icon: "sun" }, { text: words.t("settings-appearance-mode-system"), icon: "monitor" }]
                index: ["dark", "light", "system"].indexOf(Theme.mode); onPicked: function(i) { Theme.pickMode(["dark", "light", "system"][i]) } } }
        SettingRow { label: words.t("settings-appearance-colours-from")
            Seg { objectName: "colour-source"; options: [words.t("settings-appearance-from-desktop"), words.t("settings-appearance-from-theme")]; index: tab.fromTheme ? 1 : 0; onPicked: function(i) { Theme.pickSource(i === 1 ? "theme" : "system") } } }
        SettingRow { visible: tab.fromTheme; label: words.t("settings-appearance-dark-theme")
            Dropdown { objectName: "theme-dark"; options: tab.darkThemes.map(function(t) { return t.name }); index: tab.indexOf(tab.darkThemes, Theme.themeDark)
                onPicked: function(i) { Theme.pickTheme("dark", tab.darkThemes[i].stem) } } }
        SettingRow { visible: tab.fromTheme; label: words.t("settings-appearance-light-theme")
            Dropdown { objectName: "theme-light"; options: tab.lightThemes.map(function(t) { return t.name }); index: tab.indexOf(tab.lightThemes, Theme.themeLight)
                onPicked: function(i) { Theme.pickTheme("light", tab.lightThemes[i].stem) } } }
        SettingRow { label: words.t("settings-appearance-accent")
            Swatches { slot: Theme.accent; onPicked: function(s) { Theme.pickAccent(s) } } }
    }
    Panel {
        bare: true
        stretch: LookPreview { nowMs: tab.nowMs }
    }
    Panel {
        title: words.t("settings-appearance-icon")
        SettingRow { label: words.t("settings-appearance-app-icon")
            Row {
                spacing: theme.space(3)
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
