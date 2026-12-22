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
                // Where the widest press leaves the names less than half, they go under the keys
                readonly property bool under: tab.widest > cellWidth / 2
                readonly property real keysWidth: under ? cellWidth : tab.widest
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
                        // None for a press that is no key, such as holding the video
                        readonly property var caps: modelData[2] || String(modelData[0]).split(" / ")
                        readonly property Item drawn: caps.length ? keys : gesture
                        readonly property real band: Math.max(theme.textSpace(11), Math.max(what.implicitHeight, drawn.height) + theme.space(2) * 2)
                        height: map.under ? what.y + what.height + theme.space(2) : band
                        Row {
                            id: keys
                            y: map.under ? theme.space(2) : (press.band - height) / 2
                            spacing: theme.space(1.5)
                            Component.onCompleted: tab.widest = Math.max(tab.widest, implicitWidth)
                            onImplicitWidthChanged: tab.widest = Math.max(tab.widest, implicitWidth)
                            Repeater {
                                // "Left / Right" is two keys, so two caps
                                model: press.caps
                                KeyCap { required property var modelData; text: modelData }
                            }
                        }
                        Label {
                            id: gesture
                            visible: press.caps.length === 0
                            y: map.under ? theme.space(2) : (press.band - height) / 2
                            width: map.keysWidth
                            text: press.modelData[0]
                            role: "ui"
                            wrapMode: Text.Wrap
                        }
                        Label {
                            id: what
                            x: map.under ? 0 : map.keysWidth + theme.space(4)
                            y: map.under ? press.drawn.y + press.drawn.height + theme.space(1.5) : (press.band - height) / 2
                            width: parent.width - x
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
