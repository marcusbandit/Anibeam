// A track picker: Off (for subtitles) plus every track, the current one in the accent.
// Opens above its anchor (above the whole controls tile in the player), scrolling when
// the list is taller than the room there; a pick closes it; Escape closes it through the frame.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Sheet {
    id: root
    property string title: ""
    property var tracks: []
    property int selected: -1
    property bool offRow: false
    property alias open: root.shown
    signal picked(int id)
    // The row the keys are on: Up and Down move it, Return or Space picks it (PlayerKeys)
    property int cursor: 0
    readonly property var rows: (offRow ? [{ id: -1, label: words.t("track-picker-off") }] : []).concat(tracks)
    function move(d) { cursor = Math.max(0, Math.min(rows.length - 1, cursor + d)); revealRow(cursor) }
    function choose() { if (cursor >= 0 && cursor < rows.length) { picked(rows[cursor].id); close() } }
    z: 900
    scrim: false
    centred: false

    // The anchor is kept so the panel can be placed again on every size change while open:
    // the F key toggles fullscreen with a picker up, and a position computed once would
    // strand the panel away from its button. mapToItem is not a tracked binding, so the
    // explicit size handlers below are what keep it right.
    property var anchorItem: null
    // The tallest the panel may be; place() lowers it to the room above the anchor, so a
    // long list scrolls instead of running off the window's top.
    property real maxHeight: theme.space(80)
    // The tile the anchor sits in (the player's controls island), so the panel clears all
    // of it, the seek bar included, not only the button.
    function tileOf(item) {
        for (var p = item; p; p = p.parent) if (p.objectName === "player-controls") return p
        return null
    }
    function place() {
        if (!anchorItem) return
        var p = anchorItem.mapToItem(root, anchorItem.width / 2, 0)
        var tile = tileOf(anchorItem)
        var floor = (tile ? tile.mapToItem(root, 0, 0).y : p.y) - theme.space(2)
        maxHeight = Math.max(theme.space(20), Math.min(theme.space(80), floor - theme.space(2)))
        panel.x = Math.max(theme.space(2), Math.min(p.x - panel.width / 2, root.width - panel.width - theme.space(2)))
        panel.y = Math.max(theme.space(2), floor - panel.height)
    }
    readonly property real panelPadding: theme.space(2.5)
    readonly property real rowSpacing: theme.space(0.5)
    readonly property real headerHeight: theme.textSpace(6)
    // The current track, scrolled into the middle of the list when the list scrolls
    function revealSelected() {
        for (var i = 0; i < rows.length; i++) if (rows[i].id === selected) break
        if (i >= rows.length) return
        cursor = i
        revealRow(i)
    }
    function revealRow(i) {
        var y = headerHeight + rowSpacing + i * (theme.controlHeight + rowSpacing)
        trackList.contentY = Math.max(0, Math.min(trackList.contentHeight - trackList.height, y - (trackList.height - theme.controlHeight) / 2))
    }
    // Deferred a tick: the picker resizes with the window before the chrome lays its
    // buttons out again, so placing at once reads the anchor's old position.
    onWidthChanged: if (open) Qt.callLater(root.place)
    onHeightChanged: if (open) Qt.callLater(root.place)
    // Guarded the same way close() is: a second openAt on a picker already up would count
    // itself twice into page.openMenus and the chrome would never hide again.
    function openAt(anchor) {
        if (open) return
        anchorItem = anchor
        place()
        root.present()
        revealSelected()
        page.openMenus++
    }
    onClosed: { page.openMenus--; page.showChrome() }
    Component.onDestruction: root.close()

    panel.objectName: root.objectName !== "" ? root.objectName + "-panel" : "track-picker-panel"
    panelWidth: theme.space(70); panelHeight: Math.min(root.maxHeight, column.implicitHeight + root.panelPadding * 2)
    radius: theme.radiusTile
    // Translucent dark glass over video: always dark so the picture never washes the rows out
    color: theme.glassVideoPanel
    borderColor: theme.glassVideoEdge
    highlight: theme.glassHighlight
    // The list's length can change while open (tracks arrive late); keep the foot put
    onPanelHeightChanged: if (root.open) root.place()
    Flickable {
        id: trackList
        anchors.fill: parent; anchors.margins: root.panelPadding; clip: true
        contentWidth: width; contentHeight: column.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        QC.ScrollBar.vertical: ThinScrollBar {}
        WheelStep { flick: trackList }
        Column {
            id: column
            width: parent.width
            spacing: root.rowSpacing
            Text {
                textFormat: Text.PlainText
                text: root.title
                color: theme.videoInkDim
                font.family: theme.fontSans
                font.pointSize: theme.typeSmall
                font.weight: theme.roleWeight("title")
                width: column.width
                height: root.headerHeight
                verticalAlignment: Text.AlignVCenter
                leftPadding: theme.space(2)
                rightPadding: theme.space(2)
                elide: Text.ElideRight
            }
            Repeater {
                model: root.rows
                Corner {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property bool active: modelData.id === root.selected
                    readonly property bool lit: m.containsMouse || index === root.cursor
                    width: column.width; height: theme.controlHeight
                    radius: theme.radiusInner(root.panelPadding)
                    color: active
                         ? (m.pressed ? theme.videoFillPressed : lit ? theme.videoFillHover : theme.videoFill)
                         : (m.pressed ? theme.videoFillHover : lit ? theme.videoFill : "transparent")
                    // The panel is dark in every theme, so the ring and the dot take the
                    // accent lifted for dark ground, never a light theme's near-black accent
                    borderColor: index === root.cursor ? theme.accentOnPoster : "transparent"; borderWidth: index === root.cursor ? 1 : 0
                    Text {
                        anchors.left: parent.left
                        anchors.leftMargin: theme.space(2.25)
                        anchors.right: row.active ? dot.left : parent.right
                        anchors.rightMargin: theme.space(2.25)
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: row.modelData.label
                        color: theme.videoInk
                        font.family: theme.fontSans
                        font.pointSize: theme.typeNormal
                        font.weight: theme.roleWeight(row.active ? "title" : "ui")
                        elide: Text.ElideRight
                    }
                    Rectangle {
                        id: dot
                        visible: row.active
                        anchors.right: parent.right
                        anchors.rightMargin: theme.space(2.5)
                        anchors.verticalCenter: parent.verticalCenter
                        width: theme.space(1.75); height: width; radius: width / 2
                        color: theme.accentOnPoster
                        antialiasing: true
                    }
                    // The player owns the keys (Up, Down and Return walk the rows), so no Tab stop
                    PressArea { id: m; anchors.fill: parent; takesFocus: false; ring: false; Accessible.name: theme.nameNear(parent); onActivated: { root.picked(row.modelData.id); root.close() } }
                }
            }
        }
    }
}
