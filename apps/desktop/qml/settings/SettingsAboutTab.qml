// About: streamlined app information — Version & Updates, a clean clickable list
// (What's new, Help contribute, Help translate, Open source licenses, Privacy policy),
// quiet attribution credits, and 3 bottom brand icon links (Website, Discord, GitHub).
import QtQuick
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-about-title")
    readonly property var upd: frame.updatePanel
    readonly property bool offered: upd.pending && upd.phase === "offer"
    readonly property string offerLine: upd.phase === "failed" ? words.t("settings-about-update-failed")
        : upd.pending && (upd.phase === "downloading" || upd.phase === "ready") ? words.t("settings-about-update-progress", { headline: upd.headline, detail: upd.detail })
        : !offered ? ""
        : upd.how === "install" ? words.t("settings-about-update-ready", { version: upd.version })
        : upd.how === "command" ? words.t("settings-about-update-command", { version: upd.version, command: upd.command })
        : upd.how === "source" ? words.t("settings-about-update-source", { version: upd.version })
        : words.t("settings-about-update-elsewhere", { version: upd.version })

    readonly property string websiteUrl: "https://anibeam.app" // i18n: none
    readonly property string discordUrl: "" // i18n: none
    readonly property string githubUrl: "https://github.com/marcusbandit/Anibeam" // i18n: none

    Panel {
        title: words.t("settings-about-version")
        SettingAct {
            x: -theme.space(3.5); width: parent.width + theme.space(7)
            clickable: false; whole: true
            icon: "sparkles"
            label: words.t("settings-about-build", { build: Shell.build })
            line: tab.offerLine
            Button { objectName: "about-update-install"; visible: tab.offered && tab.upd.how === "install"; msg: "settings-about-install"; msgArgs: ({ version: tab.upd.version }); icon: "download"; primary: true; onClicked: tab.upd.install() }
            Button { objectName: "about-update-copy"; visible: tab.offered && tab.upd.how === "command"; text: tab.upd.copyText; icon: tab.upd.copied ? "check" : "copy"; primary: true; onClicked: tab.upd.copyCommand() }
            Button { objectName: "about-update-restart"; visible: tab.upd.phase === "ready"; text: tab.upd.restartText; icon: "refresh-cw"; primary: true; onClicked: tab.upd.restart() }
            Button { objectName: "about-update-retry"; visible: tab.upd.phase === "failed"; text: tab.upd.retryText; icon: "rotate-cw"; primary: true; onClicked: tab.upd.install() }
            Button { objectName: "about-update-cancel"; visible: tab.upd.phase === "downloading"; text: tab.upd.cancelText; icon: "x"; flat: true; onClicked: tab.upd.cancel() }
            Button { objectName: "about-update-page"; visible: (tab.upd.phase === "failed" || (tab.offered && (tab.upd.how === "page" || tab.upd.how === "source"))) && tab.upd.url !== ""
                     text: tab.upd.pageText; icon: "external-link"; primary: tab.upd.how === "page" && tab.upd.phase !== "failed"; flat: !primary; onClicked: frame.openLink(tab.upd.url) }
            Button { objectName: "data-check-updates"; visible: tab.upd.phase !== "downloading" && tab.upd.phase !== "ready"; msg: "settings-about-check-now"; icon: "refresh-cw"; flat: true; onClicked: tab.upd.checkNow() }
        }
    }
    Panel {
        title: words.t("settings-about-updates")
        bare: true
        Choice {
            objectName: "data-update-track"
            width: theme.cellWidth(parent.width, 3, theme.grout) * 2 + theme.grout
            spoken: words.t("settings-about-updates")
            prefix: "track"
            options: [{ id: "stable", msg: "settings-about-stable" }, { id: "nightly", msg: "settings-about-nightly" }]
            current: tab.upd.track === "nightly" ? "nightly" : "stable"
            onPicked: function(id) { tab.upd.setTrack(id) }
            // Three weeks of days: a build every night, or one finished version among them
            picture: Component {
                Choice.Screen {
                    id: weeks
                    readonly property bool nightly: parent ? parent.option === "nightly" : false
                    Grid {
                        anchors.centerIn: parent
                        columns: 7
                        spacing: weeks.u * 1.4
                        Repeater {
                            model: 21
                            Rectangle {
                                required property int index
                                readonly property bool out: weeks.nightly || index === 11
                                width: weeks.u * 3.6; height: width; radius: theme.radiusCube(width)
                                color: out ? theme.accent : Qt.tint(theme.bg, Qt.alpha(theme.text, 0.14))
                                Icon { visible: parent.out && !weeks.nightly; anchors.centerIn: parent; glyph: "check"; size: parent.width * 0.7; color: theme.bg }
                                Icon { visible: weeks.nightly; anchors.centerIn: parent; glyph: "moon"; size: parent.width * 0.62; color: theme.bg }
                            }
                        }
                    }
                }
            }
        }
    }
    Panel {
        SettingGrid {
            SettingAct { objectName: "data-whats-new"; icon: "sparkles"; label: words.t("settings-about-whats-new"); trailingIcon: "chevron-right"; onClicked: frame.openWhatsNew() }
            SettingAct { objectName: "about-contribute"; icon: "git-branch"; label: words.t("settings-about-help-contribute"); trailingIcon: "external-link"; onClicked: frame.openLink(tab.githubUrl + "/blob/main/CONTRIBUTING.md") }
            SettingAct { objectName: "about-translate"; icon: "languages"; label: words.t("settings-about-help-translate"); trailingIcon: "external-link"; onClicked: frame.openLink(tab.githubUrl + "/tree/main/i18n") }
            SettingAct { objectName: "about-licenses"; icon: "book-open"; label: words.t("settings-about-licenses"); trailingIcon: "external-link"; onClicked: frame.openLink(tab.githubUrl + "/blob/main/LICENSE") }
            SettingAct { objectName: "about-privacy-policy"; icon: "lock"; label: words.t("settings-about-privacy-policy"); trailingIcon: "external-link"; onClicked: frame.openLink(tab.websiteUrl + "/privacy/") }
        }
    }
    Panel {
        title: words.t("settings-about-credits")
        // IMDb's terms ask for this credit, word for word: the row opens its site
        SettingRow { objectName: "about-imdb"; label: words.t("settings-about-ratings-helper"); clickable: true; trailingIcon: "external-link"
                     onClicked: frame.openLink("https://www.imdb.com") } // i18n: none
        // Where series and episode data come from, credited as their terms ask
        SettingRow { label: words.t("settings-about-series-helper") }
        // fanart.tv's terms ask for this credit (#1576): the row opens its site
        SettingRow { objectName: "about-fanart"; label: words.t("settings-about-logos-credit"); clickable: true; trailingIcon: "external-link"
                     onClicked: frame.openLink("https://fanart.tv") } // i18n: none
        // TMDB's terms ask for this notice (#1625): the row opens its site
        SettingRow { objectName: "about-tmdb"; label: words.t("settings-about-tmdb-credit"); clickable: true; trailingIcon: "external-link"
                     onClicked: frame.openLink("https://www.themoviedb.org") } // i18n: none
    }
    Panel {
        bare: true
        stretch: Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: theme.space(4)
            Repeater {
                model: [
                    { id: "website", icon: "globe", tip: words.t("settings-about-link-website"), url: tab.websiteUrl },
                    { id: "discord", icon: "discord", tip: words.t("settings-about-link-discord"), url: tab.discordUrl },
                    { id: "github", icon: "github", tip: words.t("settings-about-link-github"), url: tab.githubUrl }
                ]
                // A link with no address yet is left out rather than shown dead
                Button {
                    id: socialBtn
                    required property var modelData
                    objectName: "about-link-" + modelData.id
                    visible: modelData.url !== ""
                    large: true
                    round: true
                    flat: true
                    icon: modelData.icon
                    accessibleName: modelData.tip
                    onClicked: frame.openLink(socialBtn.modelData.url)
                    Tooltip { text: socialBtn.modelData.tip }
                }
            }
        }
    }
}
