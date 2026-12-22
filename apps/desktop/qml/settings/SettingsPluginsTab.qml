// Plugins: a language a person adds to their translation folder is a plugin (#1590). Each
// folder there is a row: a new language says how much of the English it translates, one
// that changes a shipped language says how many words it changes, and a folder with a
// broken file says so. The list follows the folder live, through words.generation.
import QtQuick
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-plugins-title")
    readonly property var languages: (words.generation, Tr.plugins())

    function statusOf(l) {
        if (l.mistakes > 0) return words.t("settings-plugins-language-problems", { count: l.mistakes })
        if (l.shipped) return words.t("settings-plugins-language-changes", { count: l.changes })
        return words.t("settings-plugins-language-progress", { done: l.done, total: l.total })
    }

    Panel {
        title: words.t("settings-plugins-languages")
        SettingGrid {
            Repeater {
                model: tab.languages
                SettingAct {
                    required property var modelData
                    objectName: "plugin-language-" + modelData.code
                    icon: modelData.mistakes > 0 ? "triangle-alert" : "languages"
                    label: modelData.name
                    line: tab.statusOf(modelData)
                    onClicked: frame.openLink(Fmt.fileUrl(modelData.folder))
                }
            }
            SettingAct {
                visible: tab.languages.length === 0
                clickable: false
                icon: "languages"
                label: words.t("settings-plugins-empty")
            }
            SettingAct {
                objectName: "plugin-languages-folder"
                icon: "folder-open"; loud: true
                label: words.t("settings-plugins-open-folder")
                onClicked: frame.openLink(Fmt.fileUrl(Tr.languagesFolder()))
            }
        }
    }
}
