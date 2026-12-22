// Keyboard: every key Anibeam answers to, read off KeyHelp (never shown here) so the list
// is the one ? shows: the player's two groups, then the frame's two, two to a line, each
// drawn as the keys to press and what they do beside them.
import QtQuick
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-keys-title")
    property Item keyMap: KeyHelp { visible: false; open: false }
    // The player's own keys first, then the ones that work on every page
    readonly property var groups: [
        { title: words.t("settings-keys-player"), keys: keyMap.playerGroups[0].keys },
        { title: words.t("settings-keys-player-around"), keys: keyMap.playerGroups[1].keys },
        { title: words.t("settings-keys-around"), keys: keyMap.appGroups[0].keys },
        { title: words.t("settings-keys-anywhere"), keys: keyMap.appGroups[1].keys }
    ]

    // The widest press of all, so every name on the page starts on the same line
    property real widest: theme.textSpace(16)

    Repeater {
        model: tab.groups
        Panel {
            id: group
            required property var modelData
            title: modelData.title
            Grid {
                id: map
                readonly property real gap: theme.space(8)
                readonly property real keysWidth: Math.min(cellWidth * 0.5, tab.widest)
                readonly property real cellWidth: (width - gap * (columns - 1)) / columns
                width: parent.width
                // One column where the widest press would take half of two
                columns: width < theme.textSpace(120) || tab.widest > (width - gap) / 4 ? 1 : 2
                verticalItemAlignment: Grid.AlignVCenter
                columnSpacing: gap
                Repeater {
                    model: group.modelData.keys
                    Item {
                        id: press
                        required property var modelData
                        width: map.cellWidth
                        height: Math.max(theme.textSpace(11), what.implicitHeight + theme.space(2) * 2)
                        Row {
                            id: caps
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: theme.space(1.5)
                            Component.onCompleted: tab.widest = Math.max(tab.widest, implicitWidth)
                            onImplicitWidthChanged: tab.widest = Math.max(tab.widest, implicitWidth)
                            Repeater {
                                // "Left / Right" is two keys, so two caps
                                model: String(press.modelData[0]).split(" / ")
                                KeyCap { required property var modelData; text: modelData }
                            }
                        }
                        Label {
                            id: what
                            x: map.keysWidth + theme.space(4)
                            width: parent.width - x
                            anchors.verticalCenter: parent.verticalCenter
                            text: press.modelData[1]
                            role: "ui"
                            wrapMode: Text.Wrap
                        }
                    }
                }
            }
        }
    }

    // A key as it stands on the desk: a cap on the darker edge under it
    component KeyCap: Rectangle {
        id: cap
        property string text: ""
        width: Math.max(theme.textSpace(7), legend.implicitWidth + theme.space(2.5) * 2)
        height: theme.textSpace(7) + theme.space(0.75)
        radius: theme.radiusSm
        color: theme.lineStrong
        Rectangle {
            width: parent.width
            height: parent.height - theme.space(0.75)
            radius: parent.radius
            color: Qt.tint(theme.bg, Qt.alpha(theme.text, 0.1))
            border.width: 1
            border.color: theme.lineStrong
            Label { id: legend; anchors.centerIn: parent; text: cap.text; role: "ledger" }
        }
    }
}
