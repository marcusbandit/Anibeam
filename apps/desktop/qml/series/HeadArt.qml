// The art behind a series head (#1452, #1475), shared by SeriesPage and ShowPage (#1745):
// the backdrop over the band's tone, or without one the poster decoded tiny and drawn large,
// washed toward the dark under the words at the left and faded into the page at the bottom.
// The page places it and says where the fade starts and where it is the page's own colour,
// as fractions of its height.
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
    // A quiet scrim over the whole art, so it reads as a backdrop
    Rectangle {
        visible: hero.hasArt
        anchors.fill: parent
        color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.35)
    }
    // Darker at the left, where the words sit
    Rectangle {
        visible: hero.hasArt
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.7) }
            GradientStop { position: 0.5; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.3) }
            GradientStop { position: 0.85; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0) }
        }
    }
    // A long, even fade into the page: the page's own colour by the time the actions
    // sit on it, so the head's lower half rests on the dark
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0) }
            GradientStop { position: hero.fadeStart; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0) }
            GradientStop { position: hero.fadeStart + (hero.fadeSolid - hero.fadeStart) * 0.5; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, 0.6) }
            GradientStop { position: hero.fadeSolid; color: Qt.rgba(theme.bg.r, theme.bg.g, theme.bg.b, hero.hasArt ? 0.97 : 1) }
            GradientStop { position: 1; color: theme.bg }
        }
    }
}
