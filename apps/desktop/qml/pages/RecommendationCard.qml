// A recommended series as a small poster pane, written the way Card is: the poster
// full-bleed, the title on the rising scrim at its foot, an Available or AniList tag top
// left, the list-status square bottom right. Hover draws the 1 px accent inner outline.
import QtQuick
import com.marcusrosado.Anibeam
Item {
    id: root
    property var rec: ({})
    signal opened()
    // A Tab stop that opens on Return or Space
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: rec.title || ""
    Accessible.focusable: true
    Accessible.onPressAction: opened()
    Keys.onReturnPressed: opened()
    Keys.onEnterPressed: opened()
    Keys.onSpacePressed: opened()
    // Focus: the hover outline at full strength and the one ring outside the tile, as Card has
    FocusRing { shown: root.activeFocus; targetRadius: theme.radiusTile }
    width: theme.space(32)
    height: Math.round(width * 1.5)
    implicitWidth: width
    implicitHeight: height
    // Hover lifts the tile a touch, the way Card does; a press pulls it back under
    property real lift: 0
    readonly property real liftTarget: m.containsMouse ? 1 : 0
    FrameAnimation {
        running: Math.abs(root.lift - root.liftTarget) > 0.002
        onTriggered: root.lift = theme.follow(root.lift, root.liftTarget, frameTime)
    }
    scale: theme.reducedMotion ? 1 : (m.pressed ? 0.98 : 1 + 0.015 * lift)
    z: lift > 0.01 || activeFocus ? 1 : 0

    // Rounded like Card: the pane shows only until the poster decodes, then the poster is the
    // Corner's fill, so its corners are cut by the same shape
    Corner {
        anchors.fill: parent
        radius: theme.radiusTile; smoothing: 0
        color: theme.tile
        borderColor: art.status === Image.Ready ? "transparent" : theme.line
        borderWidth: art.status === Image.Ready ? 0 : 1
        fillItem: art.status === Image.Ready ? art : null
        Image {
            id: art
            visible: false
            width: parent.width; height: parent.height
            source: rec.poster ? Fmt.fileUrl(rec.poster) : ""
            fillMode: Image.PreserveAspectCrop; asynchronous: true; smooth: true
            // the shared poster decode, so a resize never decodes again; Corner scales it
            sourceSize: theme.posterDecodeSize
        }
    }
    Rectangle {
        radius: theme.radiusTile; antialiasing: true
        anchors.bottom: parent.bottom
        width: parent.width
        height: Math.max(parent.height * theme.scrimReach, title.height + theme.space(10))
        gradient: Gradient {
            GradientStop { position: 0; color: "transparent" }
            GradientStop { position: 0.45; color: Qt.rgba(theme.posterScrim.r, theme.posterScrim.g, theme.posterScrim.b, theme.posterScrim.a * (m.containsMouse ? 0.76 : 0.62)) }
            GradientStop { position: 1; color: theme.posterScrim }
        }
    }
    Rectangle {
        x: theme.space(1.5); y: theme.space(1.5)
        width: tag.implicitWidth + theme.space(4); height: tag.implicitHeight + theme.space(1.5)
        radius: theme.radiusSm; antialiasing: true
        // The poster scrim, lighter, with a faint edge in the poster ink: a tag that reads on
        // any poster
        color: Qt.rgba(theme.posterScrim.r, theme.posterScrim.g, theme.posterScrim.b, 0.62)
        border.color: Qt.rgba(theme.onPoster.r, theme.onPoster.g, theme.onPoster.b, 0.14); border.width: 1
        // AniList is a name and reads the same in every language
        Label { id: tag; anchors.centerIn: parent; role: "ledger"; text: rec.owned ? words.t("recommendation-card-available") : "AniList"; color: rec.owned ? theme.accentOnPoster : theme.onPosterDim } // i18n: none
    }
    Label {
        id: title
        x: theme.space(2.5)
        width: parent.width - theme.space(5) - (dot.visible ? dot.width + theme.space(2) : 0)
        anchors.bottom: parent.bottom; anchors.bottomMargin: theme.space(2.5)
        text: rec.title || ""
        role: "title"; font.pointSize: theme.typeNormal
        color: theme.onPoster
        wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
        lineHeight: 0.95
    }
    StatusDot { id: dot; anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: theme.space(2.5); status: rec.list_status || "" }
    Rectangle {
        anchors.fill: parent
        visible: m.containsMouse || root.activeFocus
        radius: theme.radiusTile; antialiasing: true
        color: "transparent"
        border.color: theme.accent; border.width: 1
    }
    // The tile itself is the Tab stop and draws the ring; this is its pointer
    PressArea { id: m; anchors.fill: parent; anchors.margins: 0; takesFocus: false; ring: false; onPressed: root.forceActiveFocus(); onActivated: root.opened(); Accessible.ignored: true }
    Tooltip { text: words.t(rec.owned ? "recommendation-card-open-library" : "recommendation-card-open-anilist", { title: rec.title }) }
}
