// Security and privacy: Privacy mode, which swaps names, paths and addresses across the app for
// made-up letters, shown as the same three lines with it off and on.
import QtQuick
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-security-title")

    Panel {
        objectName: "settings-privacy"
        title: words.t("settings-privacy-title")
        bare: true
        Choice {
            objectName: "privacy-mode"
            // Tiles the size of Appearance's
            width: theme.cellWidth(parent.width, 3, theme.grout) * 2 + theme.grout
            label: words.t("settings-privacy-mode")
            prefix: "privacy"
            options: [{ id: "off", msg: "settings-privacy-off" }, { id: "on", msg: "settings-privacy-on" }]
            current: frame.prefs.privacyMode ? "on" : "off"
            onPicked: function(id) { frame.prefs.privacyMode = id === "on" }
            picture: Component {
                Choice.Screen {
                    id: shown
                    readonly property bool hiding: parent ? parent.option === "on" : false
                    Repeater {
                        model: [["user", "Alex Example", "Hrwn Qpzkvte"], ["folder", "/media/Anime", "/tkbwq/Rfmzx"], ["house", "192.0.2.24", "517.4.9.60"]] // i18n: none
                        Item {
                            id: fact
                            required property int index
                            required property var modelData
                            readonly property real pitch: (shown.height - shown.u * 3) / 3
                            x: shown.u * 3.5; y: shown.u * 1.5 + pitch * index
                            width: shown.width - x * 2; height: pitch
                            Icon { anchors.verticalCenter: parent.verticalCenter; glyph: fact.modelData[0]; size: shown.u * 4; color: theme.accentInk }
                            Text {
                                x: shown.u * 6.5
                                anchors.verticalCenter: parent.verticalCenter
                                textFormat: Text.PlainText
                                text: fact.modelData[shown.hiding ? 2 : 1]
                                color: shown.hiding ? theme.textFaint : theme.text
                                font.family: theme.fontUi
                                font.pixelSize: Math.max(1, shown.u * 3)
                            }
                        }
                    }
                }
            }
        }
    }
}
