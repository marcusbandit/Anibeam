// The art behind a series head (#1452, #1475), shared by SeriesPage and ShowPage (#1745):
// the backdrop over the band's tone, or without one the poster decoded tiny and drawn large,
// under one flat scrim. The page places it and says, as a fraction of its height, where the
// art ends and the page's own colour starts (fadeSolid; fadeStart is no longer used).
import QtQuick
import QtQuick.Window
import com.marcusrosado.Anibeam

Item {
    id: hero
    // Full paths, or empty
    property string backdrop: ""
    property string poster: ""
    // A banner strip keeps its top; a 16:9 background crops about its middle
    property bool backdropTop: false
    property color base: theme.bg
    property real fadeStart: 0.05
    property real fadeSolid: 0.98
    readonly property bool hasArt: art.visible || soft.visible
    clip: true

    // The art ends where the page's own colour used to take over (fadeSolid), on a hard
    // line: no gradient washes or fades, only one flat scrim
    Item {
        id: artArea
        width: parent.width
        height: Math.round(parent.height * hero.fadeSolid)
        clip: true
        Rectangle { anchors.fill: parent; color: hero.base }
        Image {
            id: art
            visible: hero.backdrop !== "" && status === Image.Ready
            anchors.fill: parent
            source: hero.backdrop !== "" ? Fmt.fileUrl(hero.backdrop) : ""
            // Decoded at the width it is drawn, not the picture's own (a 4K
            // background would otherwise be a 33 MB texture)
            sourceSize.width: Math.ceil(hero.width * Screen.devicePixelRatio)
            fillMode: Image.PreserveAspectCrop
            verticalAlignment: hero.backdropTop ? Image.AlignTop : Image.AlignVCenter
            asynchronous: true
        }
        // No backdrop: the poster, decoded tiny and drawn large, so it reads as its
        // colours and nothing sharp (HomePage's hero)
        Image {
            id: soft
            visible: hero.backdrop === "" && hero.poster !== "" && status === Image.Ready
            anchors.fill: parent
            source: hero.backdrop === "" && hero.poster !== "" ? Fmt.fileUrl(hero.poster) : ""
            sourceSize: Qt.size(12, 18)
            fillMode: Image.PreserveAspectCrop
            smooth: true
            opacity: 0.8
            asynchronous: true
        }
        // One flat scrim over the whole art, so it reads as a backdrop and the words on it
        // stay readable
        Rectangle {
            visible: hero.hasArt
            anchors.fill: parent
            color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.62)
        }
    }
}
