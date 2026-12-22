// Browse: how Out now on Airing looks, as pictures of it (cards or a list, then the cards' grid),
// and under them the Recommended row's switch and the way to the shows hidden from Airing now.
import QtQuick
import QtCore
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-browse-title")

    // Out now on Airing: cards or a list, and the cards' grid, columns by rows; AiringPage reads the same keys
    Settings { id: airingKept; location: Shell.settingsUrl; category: "airing"; property string outLayout: "4x2"; property string outStyle: "cards" }
    readonly property var outLayouts: ["3x2", "4x2", "5x2", "4x3"]

    // How many shows Airing now's not interested marks hide (#202); the list and the way back
    // for each are on their own page, SettingsHiddenAiringTab.qml
    property int notInterestedCount: 0
    function reloadNotInterested() { var r = Door.call("ListNotInterested", {}); if (!r.error) notInterestedCount = r.reply.shows.length }
    function setShowRecommended(on) {
        frame.setPrefs({ browse_show_recommended: on }, true)
    }
    Component.onCompleted: reloadNotInterested()

    Panel {
        objectName: "settings-browse-airing"
        title: words.t("settings-browse-airing")
        bare: true
        Item {
            id: airing
            // Both side by side on six even tiles, or two rows of four where six would be small
            readonly property real gap: theme.space(8)
            readonly property real tileWidth: (width - gap - theme.grout * 4) / 6
            readonly property bool paired: tileWidth >= theme.textSpace(26)
            readonly property real quarter: theme.cellWidth(width, 4, theme.grout)
            readonly property real two: paired ? tileWidth * 2 + theme.grout : quarter * 2 + theme.grout
            width: parent.width
            height: gridChoice.visible ? gridChoice.y + gridChoice.height : styleChoice.height
            Choice {
                id: styleChoice
                objectName: "out-now-style"
                width: airing.two
                label: words.t("settings-appearance-out-now")
                prefix: "out-now-style"
                options: [{ id: "cards", msg: "settings-appearance-out-now-cards" }, { id: "list", msg: "settings-appearance-out-now-list" }]
                current: airingKept.outStyle === "list" ? "list" : "cards"
                onPicked: function(id) { airingKept.outStyle = id }
                picture: Component {
                    Choice.Screen {
                        id: page
                        readonly property bool rows: parent ? parent.option === "list" : false
                        Repeater {
                            model: page.rows ? 4 : 0
                            Item {
                                required property int index
                                readonly property real pitch: (page.height - page.u * 3) / 4
                                x: page.u * 2.5; y: page.u * 1.5 + pitch * index
                                width: page.width - x * 2; height: pitch
                                Choice.Poster { u: page.u; anchors.verticalCenter: parent.verticalCenter; height: parent.height - u * 1.2; width: height / 1.5 }
                                Choice.Line { u: page.u; x: u * 5.5; y: parent.height / 2 - u * 1.7; width: u * [17, 13, 20, 15][parent.index]; color: theme.text }
                                Choice.Line { u: page.u; x: u * 5.5; y: parent.height / 2 + u * 0.4; width: u * 8 }
                                Choice.Line { u: page.u; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; width: u * 5; color: theme.accent }
                            }
                        }
                        Grid {
                            visible: !page.rows
                            anchors.centerIn: parent
                            columns: 2
                            spacing: page.u * 1.6
                            Repeater { model: page.rows ? 0 : 4; OutCard { u: page.u; width: page.u * 16.7; height: page.u * 9.6 } }
                        }
                    }
                }
            }
            Choice {
                id: gridChoice
                objectName: "out-now-layout"
                visible: airingKept.outStyle !== "list"
                x: airing.paired ? airing.two + airing.gap : 0
                y: airing.paired ? 0 : styleChoice.height + theme.space(7)
                width: airing.paired ? airing.width - x : airing.width
                label: words.t("settings-appearance-out-now-grid")
                prefix: "out-now-grid"
                options: tab.outLayouts.map(function(l) { var cr = l.split("x"); return { id: l, msg: "settings-appearance-grid", args: { columns: Number(cr[0]), rows: Number(cr[1]) } } })
                current: tab.outLayouts.indexOf(airingKept.outLayout) >= 0 ? airingKept.outLayout : "4x2"
                onPicked: function(id) { airingKept.outLayout = id }
                // As many cards as the page will show at once
                picture: Component {
                    Choice.Screen {
                        id: wall
                        readonly property var size: (parent ? parent.option : "4x2").split("x")
                        Grid {
                            id: cards
                            x: wall.u * 2.5; y: x
                            columns: Number(wall.size[0])
                            spacing: wall.u * 1.2
                            readonly property real cell: (wall.width - x * 2 - spacing * (columns - 1)) / columns
                            readonly property real tall: (wall.height - y * 2 - spacing * (Number(wall.size[1]) - 1)) / Number(wall.size[1])
                            Repeater { model: Number(wall.size[0]) * Number(wall.size[1]); Choice.Poster { u: wall.u; width: cards.cell; height: cards.tall } }
                        }
                    }
                }
            }
        }
    }

    Panel {
        objectName: "settings-browse-discovery"
        title: words.t("settings-browse-discovery")
        SettingGrid {
            SettingFlip { objectName: "settings-browse-recommended"; icon: "sparkles"; label: words.t("settings-browse-show-recommended"); checked: Door.preferences.browse_show_recommended !== false; onToggled: function(on) { tab.setShowRecommended(on) } }
            SettingAct {
                objectName: "settings-open-hidden-from-airing"
                icon: "eye-off"
                label: words.t("settings-library-hidden-from-airing")
                line: tab.notInterestedCount > 0 ? words.t("count-shows", { count: tab.notInterestedCount }) : words.t("settings-library-hidden-from-airing-empty")
                trailingIcon: clickable ? "chevron-right" : ""
                clickable: tab.notInterestedCount > 0
                onClicked: page.open("hidden")
            }
        }
    }

    // A card of Out now: its poster, then its title and what is out
    component OutCard: Rectangle {
        id: card
        property real u: 1
        radius: u * 1.2
        color: Qt.tint(theme.bg, Qt.alpha(theme.text, 0.1))
        Choice.Poster { u: card.u; x: u; y: u; height: parent.height - u * 2; width: height / 1.5 }
        Choice.Line { u: card.u; x: u * 7.4; y: u * 1.8; width: u * 7.6; color: theme.text }
        Choice.Line { u: card.u; x: u * 7.4; y: u * 4.2; width: u * 5 }
    }
}
