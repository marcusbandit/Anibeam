// The window when the library did not open at launch (#2066): what is wrong and what to do
// in one sentence, the core's own line under it to copy into a report, Try again and Quit.
// There is no core behind it, so it reads nothing but Door.failure, the theme and the words.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Item {
    id: root
    // Door.failure: cause (a message ID) and detail
    property var failure: ({})
    property bool trying: false
    signal retry()
    signal quit()

    readonly property string glyph: ({
        "start-failed-locked": "folder-x",
        "start-failed-full": "hard-drive"
    })[failure.cause || ""] || "database"

    Column {
        anchors.centerIn: parent
        width: Math.min(parent.width - theme.space(16), theme.space(140))
        spacing: theme.space(4)

        Icon {
            id: glyphIcon
            glyph: root.glyph
            size: theme.space(12)
            color: theme.textFaint
            anchors.horizontalCenter: parent.horizontalCenter
        }
        Column {
            id: heading
            width: parent.width
            spacing: theme.space(2)
            Label {
                objectName: "start-failed-title"
                width: parent.width
                msg: "start-failed-title"
                role: "title"
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignHCenter
            }
            Label {
                objectName: "start-failed-cause"
                width: parent.width
                msg: root.failure.cause || ""
                color: theme.textDim
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignHCenter
            }
        }
        // The core's own words, word for word: selectable, and copied whole by the button. A
        // failed migration quotes its whole SQL, so the box scrolls within what the window
        // has left and the buttons stay on screen.
        Rectangle {
            visible: (root.failure.detail || "") !== ""
            width: parent.width
            readonly property real room: root.height - theme.space(16) - glyphIcon.height - heading.height - buttons.height - 3 * parent.spacing
            height: Math.min(detailText.implicitHeight + theme.space(6), Math.max(theme.space(20), room))
            radius: theme.radiusMd
            color: theme.surfaceSunken
            border.width: 1
            border.color: theme.line
            Flickable {
                id: detailFlick
                anchors.fill: parent
                anchors.margins: theme.space(3)
                anchors.rightMargin: copyButton.width + theme.space(4)
                contentWidth: width
                contentHeight: detailText.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                QC.ScrollBar.vertical: ThinScrollBar {}
                WheelStep { flick: detailFlick }
                TextEdit {
                    id: detailText
                    objectName: "start-failed-detail"
                    width: detailFlick.width
                    text: root.failure.detail || ""
                    readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.Wrap
                    color: theme.textDim
                    selectionColor: theme.accentSoftHover
                    selectedTextColor: theme.text
                    font.family: theme.fontFamily
                    font.pointSize: theme.typeSmall
                }
            }
            Button {
                id: copyButton
                objectName: "start-failed-copy"
                property bool copied: false
                // A second failure may have another line: the check mark is for the old one
                Connections { target: root; function onFailureChanged() { copyButton.copied = false } }
                anchors.right: parent.right
                anchors.rightMargin: theme.space(2)
                anchors.verticalCenter: parent.verticalCenter
                small: true
                flat: true
                icon: copied ? "check" : "copy"
                msg: "start-failed-copy"
                onClicked: {
                    detailText.selectAll()
                    detailText.copy()
                    detailText.deselect()
                    copied = true
                }
            }
        }
        Row {
            id: buttons
            spacing: theme.space(2)
            anchors.horizontalCenter: parent.horizontalCenter
            Button {
                objectName: "start-failed-retry"
                primary: true
                busy: root.trying
                icon: "rotate-cw"
                msg: "start-failed-retry"
                onClicked: root.retry()
            }
            Button {
                objectName: "start-failed-quit"
                msg: "start-failed-quit"
                onClicked: root.quit()
            }
        }
    }
}
