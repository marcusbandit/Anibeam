// The delays panel: subtitle delay and audio delay, each a step down, the value mpv reports, a
// step up and a reset to 0. It opens above its button the way TrackPicker does and stays up
// while the steps are clicked; a press outside or Escape closes it. The buttons never take
// the keyboard, and the page takes it back when the panel closes, so the keys work at once.
import QtQuick
import com.marcusrosado.Anibeam

Sheet {
    id: root
    property alias open: root.shown
    z: 900
    scrim: false
    centred: false

    // Kept and placed again on every size change while open, as TrackPicker's anchor is.
    property var anchorItem: null
    function tileOf(item) {
        for (var p = item; p; p = p.parent) if (p.objectName === "player-controls") return p
        return null
    }
    function place() {
        if (!anchorItem) return
        var p = anchorItem.mapToItem(root, anchorItem.width / 2, 0)
        var tile = tileOf(anchorItem)
        var floor = (tile ? tile.mapToItem(root, 0, 0).y : p.y) - theme.space(2)
        panel.x = Math.max(theme.space(2), Math.min(p.x - panel.width / 2, root.width - panel.width - theme.space(2)))
        panel.y = Math.max(theme.space(2), floor - panel.height)
    }
    onWidthChanged: if (open) Qt.callLater(root.place)
    onHeightChanged: if (open) Qt.callLater(root.place)
    function openAt(anchor) {
        if (open) return
        anchorItem = anchor
        place()
        root.present()
        page.openMenus++
    }
    onClosed: { page.openMenus--; page.showChrome() }
    Component.onDestruction: root.close()

    panel.objectName: "player-delays-panel"
    panelWidth: column.implicitWidth + theme.space(4) * 2; panelHeight: column.implicitHeight + theme.space(2) * 2
    Column {
        id: column
        anchors.centerIn: parent
        Text { text: words.t("player-delays-title"); color: theme.textDim; font.family: theme.fontSans; font.pointSize: theme.typeSmall; font.weight: theme.roleWeight("title"); height: theme.textSpace(6); verticalAlignment: Text.AlignVCenter }
        Repeater {
            model: [{ prop: "sub-delay", key: "sub", label: "player-delays-subtitles", earlier: "player-delays-subtitles-earlier", later: "player-delays-subtitles-later" },
                    { prop: "audio-delay", key: "audio", label: "player-delays-audio", earlier: "player-delays-audio-earlier", later: "player-delays-audio-later" }]
            Row {
                id: delayRow
                required property var modelData
                readonly property real value: modelData.prop === "audio-delay" ? page.audioDelay : page.subDelay
                spacing: theme.space(1)
                Label { anchors.verticalCenter: parent.verticalCenter; width: theme.textSpace(20); role: "ui"; text: words.t(delayRow.modelData.label) }
                PlayerButton { objectName: "player-" + delayRow.modelData.key + "-delay-down"; glyph: "minus"; tip: words.t(delayRow.modelData.earlier)
                    onClicked: page.nudgeDelay(delayRow.modelData.prop, -0.1) }
                Label { anchors.verticalCenter: parent.verticalCenter; width: theme.space(16); horizontalAlignment: Text.AlignHCenter; role: "ledger"; text: page.delayText(delayRow.value) }
                PlayerButton { objectName: "player-" + delayRow.modelData.key + "-delay-up"; glyph: "plus"; tip: words.t(delayRow.modelData.later)
                    onClicked: page.nudgeDelay(delayRow.modelData.prop, 0.1) }
                PlayerButton { objectName: "player-" + delayRow.modelData.key + "-delay-reset"; glyph: "rotate-ccw"; interactive: delayRow.value !== 0
                    tip: interactive ? words.t("player-delays-reset") : words.t("player-delays-none"); onClicked: page.resetDelay(delayRow.modelData.prop) }
            }
        }
    }
}
