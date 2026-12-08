// A fact on a series head (SeriesPage, ShowPage): a glass pill over the art, one height for
// all of them; `quiet` drops the fill for the genres
import QtQuick
import com.marcusrosado.Anibeam

Corner {
    id: pill
    property string icon: ""
    property string text: ""
    property bool quiet: false
    property color ink: "#f4f6f8"
    // A brand mark in front of the words: an SVG logo, or IMDb's yellow badge
    property url logo: ""
    property bool imdbBadge: false
    // A pill that opens something: a pointer and a hover on it
    property bool clickable: false
    signal clicked()
    implicitWidth: pillContent.implicitWidth + theme.space(3) * 2
    implicitHeight: theme.space(7)
    radius: height / 2
    smoothing: theme.cornerSmoothing
    color: quiet ? "transparent" : Qt.rgba(0, 0, 0, 0.32)
    // A clickable pill takes the keyboard like a button: Tab reaches it, Return or
    // Space presses it, and the focus ring shows where it is
    borderColor: activeFocus ? theme.focusRing : Qt.rgba(1, 1, 1, quiet ? 0.22 : 0.14)
    borderWidth: activeFocus ? 2 : 1
    activeFocusOnTab: clickable
    Keys.onReturnPressed: if (clickable) pill.clicked()
    Keys.onEnterPressed: if (clickable) pill.clicked()
    Keys.onSpacePressed: if (clickable) pill.clicked()
    Accessible.role: Accessible.StaticText
    Accessible.name: text
    Row {
        id: pillContent
        anchors.centerIn: parent
        spacing: theme.space(1.5)
        Icon { visible: pill.icon !== ""; anchors.verticalCenter: parent.verticalCenter; glyph: pill.icon; color: pill.ink; size: theme.space(3.5) }
        Image {
            visible: pill.logo != ""
            anchors.verticalCenter: parent.verticalCenter
            source: pill.logo
            width: theme.space(4); height: theme.space(4)
            sourceSize: Qt.size(64, 64)
            fillMode: Image.PreserveAspectFit
            smooth: true
        }
        Rectangle {
            visible: pill.imdbBadge
            anchors.verticalCenter: parent.verticalCenter
            height: theme.space(4)
            width: imdbWord.implicitWidth + theme.space(1.5) * 2
            radius: theme.space(0.75)
            color: "#F5C518"
            Text {
                id: imdbWord
                anchors.centerIn: parent
                text: "IMDb"   // i18n: none, the brand's own mark
                color: "#000000"
                font.pixelSize: Math.round(parent.height * 0.66)
                font.weight: Font.Black
                font.letterSpacing: -0.3
            }
        }
        Label { visible: pill.text !== ""; anchors.verticalCenter: parent.verticalCenter; text: pill.text; role: "ui"; font.pointSize: theme.typeSmall; color: pill.ink }
    }
    PressArea {
        id: pillMouse
        visible: pill.clickable
        anchors.fill: parent
        Accessible.name: pill.Accessible.name
        onActivated: pill.clicked()
    }
    states: State {
        when: pill.clickable && pillMouse.containsMouse
        PropertyChanges { pill.color: Qt.rgba(1, 1, 1, 0.12) }
    }
}
