// Supporters: ways to support Anibeam development (Patreon, Ko-fi) and get in touch on
// Discord, each as a clean branded clickable row.
import QtQuick
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-supporters-title")

    readonly property string patreonUrl: frame.patreonUrl
    // Set once the community Discord invite is live
    readonly property string discordUrl: "" // i18n: none

    Panel {
        title: words.t("settings-supporters-ways")
        SettingGrid {
            SettingAct {
                objectName: "supporters-patreon"
                icon: "patreon"
                label: "Patreon" // i18n: none
                line: live ? "" : words.t("settings-supporters-coming-soon")
                live: tab.patreonUrl !== ""
                trailingIcon: live ? "external-link" : ""
                onClicked: frame.openLink(tab.patreonUrl)
            }
            SettingAct {
                objectName: "supporters-kofi"
                icon: "kofi"
                label: "Ko-fi" // i18n: none
                trailingIcon: "external-link"
                onClicked: frame.openLink(frame.kofiUrl)
            }
        }
    }
    Panel {
        title: words.t("settings-supporters-contact")
        SettingGrid {
            SettingAct {
                objectName: "supporters-discord"
                icon: "discord"
                label: "Discord" // i18n: none
                line: live ? "" : words.t("settings-supporters-coming-soon")
                live: tab.discordUrl !== ""
                trailingIcon: live ? "external-link" : ""
                onClicked: frame.openLink(tab.discordUrl)
            }
        }
    }
}
