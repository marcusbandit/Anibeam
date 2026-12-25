// The episode on a linked TV (#1977), along the foot of every page but its control panel: the
// poster small, the show, where it plays, play and pause, and how far it is as a thin line
// along the top. A click anywhere else on it opens the panel. The frame ends the page
// and the status strip on its top edge, so it covers neither.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    objectName: "cast-bar"
    property var link: null
    property bool shown: false
    signal opened()
    readonly property var item: link ? link.item : null
    visible: shown
    height: shown ? theme.space(16) : 0

    Rectangle { anchors.fill: parent; color: theme.tile }
    Rectangle { anchors.top: parent.top; width: parent.width; height: 1; color: theme.line }
    // How far it is
    Rectangle {
        objectName: "cast-bar-progress"
        anchors.top: parent.top
        height: theme.space(0.5)
        width: root.link && root.link.duration > 0 ? parent.width * Math.min(1, root.link.position / root.link.duration) : 0
        color: theme.accent
    }
    PressArea {
        anchors.fill: parent
        ring: false
        Accessible.name: title.text
        onActivated: root.opened()
    }
    PosterImage {
        id: poster
        anchors.left: parent.left; anchors.leftMargin: theme.space(4)
        anchors.verticalCenter: parent.verticalCenter
        height: parent.height - theme.space(4)
        width: Math.round(height * 2 / 3)
        radius: theme.radiusSm
        source: root.item && root.item.artwork ? Fmt.fileUrl(root.item.artwork) : ""
        sourceSize: Qt.size(Math.ceil(width * theme.devicePixelRatio), Math.ceil(height * theme.devicePixelRatio))
        glyph: "tv"; glyphSize: theme.space(4)
    }
    Column {
        anchors.left: poster.right; anchors.leftMargin: theme.space(3)
        anchors.right: buttons.left; anchors.rightMargin: theme.space(3)
        anchors.verticalCenter: parent.verticalCenter
        spacing: theme.space(0.5)
        Row {
            width: parent.width
            spacing: theme.space(2)
            Label { id: title; role: "title"; font.pointSize: theme.typeNormal; elide: Text.ElideRight
                width: Math.min(implicitWidth, parent.width - (code.visible ? code.width + parent.spacing : 0))
                text: root.item ? root.item.series_title : root.link && root.link.linked ? root.link.device.name : "" }
            Label { id: code; visible: !!root.item && !root.item.is_film && text !== ""; role: "ledger"; color: theme.textDim; anchors.baseline: title.baseline
                text: root.item ? root.item.code : "" }
        }
        Row {
            width: parent.width
            spacing: theme.space(1.5)
            Icon { glyph: "cast"; size: theme.space(3.5); color: theme.accent; anchors.verticalCenter: parent.verticalCenter }
            Label { objectName: "cast-bar-line"; role: "ui"; font.pointSize: theme.typeSmall; color: theme.textDim; elide: Text.ElideRight
                width: parent.width - theme.space(5)
                text: !root.link || !root.link.linked ? ""
                    : root.link.playing || root.link.state === "Paused" ? words.t("player-chrome-playing-on", { device: root.link.device.name })
                    : root.link.failed && !root.item ? root.link.stateLine()
                    : root.link.failed || root.link.state === "Ended" || root.link.state === "Stopped" ? words.join([root.link.device.name, root.link.stateLine()])
                    : words.join([words.t("player-chrome-playing-on", { device: root.link.device.name }), root.link.stateLine()]) }
        }
    }
    Row {
        id: buttons
        anchors.right: parent.right; anchors.rightMargin: theme.space(4)
        anchors.verticalCenter: parent.verticalCenter
        spacing: theme.space(1)
        Button {
            objectName: "cast-bar-play"
            bare: true; round: true
            icon: root.link && root.link.playing ? "pause" : "play"
            accessibleName: root.link && root.link.playing ? words.t("player-chrome-pause") : words.t("player-chrome-play")
            onClicked: root.link.togglePause()
        }
    }
}
