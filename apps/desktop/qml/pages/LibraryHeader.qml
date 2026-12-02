// Shared top header across all four Library views (#1665): page title + optional filter
// clear pill + inline subtitle on the left, LibraryTabs centred, and a trailing slot on the
// right (search field, Sync button, year picker), separated from the page body by a hairline.
// On narrow windows the tabs drop neatly onto a second row above the hairline so nothing
// ever overlaps.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property string here: "library"
    property string title: ""
    property string subtitle: ""
    property string subtitleObjectName: ""
    property bool showClear: false
    property string clearText: ""
    property string clearIcon: "x"
    property string clearObjectName: ""
    signal cleared()
    default property alias trailing: rightRow.data

    readonly property real gap: theme.space(4)
    readonly property real rowHeight: theme.space(20)
    // True when left, centred tabs, and right all fit on one line without colliding
    readonly property bool singleLine: {
        var halfCenter = tabs.implicitWidth / 2
        var mid = width / 2
        var leftEdge = leftRow.implicitWidth + gap
        var rightEdge = rightRow.implicitWidth + gap
        return leftEdge <= (mid - halfCenter) && (mid + halfCenter) <= (width - rightEdge)
    }

    width: parent ? parent.width : 0
    height: (singleLine ? rowHeight : rowHeight + tabs.height + theme.space(3)) + theme.space(3)

    Item {
        id: topBand
        width: parent.width
        height: root.rowHeight

        Row {
            id: leftRow
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: theme.space(3)

            Label {
                id: titleLabel
                anchors.verticalCenter: parent.verticalCenter
                text: root.title
                role: "display"
                font.pointSize: theme.typePage
            }
            Button {
                id: clearBtn
                objectName: root.clearObjectName
                visible: root.showClear
                anchors.verticalCenter: titleLabel.verticalCenter
                small: true
                flat: true
                icon: root.clearIcon
                text: root.clearText
                onClicked: root.cleared()
            }
            Label {
                objectName: root.subtitleObjectName
                visible: root.subtitle !== ""
                anchors.baseline: titleLabel.baseline
                text: root.subtitle
                role: "ui"
                color: theme.textDim
            }
        }

        Row {
            id: rightRow
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: theme.space(2.5)
        }
    }

    LibraryTabs {
        id: tabs
        here: root.here
        x: root.singleLine ? Math.round((root.width - width) / 2) : 0
        y: root.singleLine ? Math.round((root.rowHeight - height) / 2) : root.rowHeight
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 1
        color: theme.line
    }
}
