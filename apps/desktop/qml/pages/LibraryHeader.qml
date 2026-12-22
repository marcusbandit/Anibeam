// Shared top header across all four Library views (#1665): page title + optional filter
// clear pill + inline subtitle on the left, LibraryTabs centred, and a trailing slot on the
// right (search field, Sync button, year picker), separated from the page body by a hairline.
// Whether the tabs stand beside the title is the title's own doing, never the subtitle's: a
// subtitle the row has no room for goes under it, so the tabs stay put from view to view. On
// narrow windows the tabs drop onto a second row above the hairline and the title and subtitle
// cap and elide against the trailing controls so nothing ever overlaps.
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
    // Natural width of the left side when unclipped, used to decide single-line vs two-line
    readonly property real leftNaturalWidth: titleLabel.implicitWidth
        + (clearBtn.visible ? theme.space(3) + clearBtn.implicitWidth : 0)
    // Available width for the left side so it never collides with the tabs or rightRow
    readonly property real leftMaxWidth: singleLine ? (width - tabs.implicitWidth) / 2 - gap
        : Math.max(0, width - (rightRow.implicitWidth > 0 ? rightRow.implicitWidth + gap : 0))
    // The subtitle has no room between the title and the tabs
    readonly property bool under: singleLine && subtitle !== "" && leftNaturalWidth + leftRow.spacing + subtitleLabel.implicitWidth > leftMaxWidth
    // True when left, centred tabs, and right all fit on one line without colliding
    readonly property bool singleLine: {
        var halfCenter = tabs.implicitWidth / 2
        var mid = width / 2
        var leftEdge = leftNaturalWidth + gap
        var rightEdge = rightRow.implicitWidth + gap
        return leftEdge <= (mid - halfCenter) && (mid + halfCenter) <= (width - rightEdge)
    }

    width: parent ? parent.width : 0
    // Large text in a compact density fills the row: a subtitle under the title makes it taller
    height: (singleLine ? Math.max(rowHeight, under ? underLabel.y + underLabel.height : 0) : rowHeight + tabs.height + theme.space(3)) + theme.space(3)

    Item {
        id: topBand
        width: parent.width
        height: root.rowHeight

        Row {
            id: leftRow
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: theme.space(3)
            readonly property real clearSpace: clearBtn.visible ? clearBtn.implicitWidth + spacing : 0
            readonly property real subReserve: subtitleLabel.visible ? Math.min(subtitleLabel.implicitWidth + spacing, Math.max(theme.space(20), root.leftMaxWidth * 0.35)) : 0
            readonly property real maxTitleW: Math.max(theme.space(20), root.leftMaxWidth - clearSpace - subReserve)

            Label {
                id: titleLabel
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, leftRow.maxTitleW)
                text: root.title
                role: "display"
                font.pointSize: theme.typePage
                elide: Text.ElideRight
            }
            Button {
                id: clearBtn
                objectName: root.clearObjectName
                visible: root.showClear
                anchors.verticalCenter: titleLabel.verticalCenter
                small: true
                flat: true
                // The whole height of the title row clicks
                hitHeight: root.rowHeight
                icon: root.clearIcon
                text: root.clearText
                onClicked: root.cleared()
            }
            Label {
                id: subtitleLabel
                objectName: root.under ? "" : root.subtitleObjectName
                visible: root.subtitle !== "" && !root.under
                anchors.baseline: titleLabel.baseline
                width: Math.max(0, Math.min(implicitWidth, root.leftMaxWidth - titleLabel.width - leftRow.clearSpace - leftRow.spacing))
                text: root.subtitle
                role: "ui"
                color: theme.textDim
                elide: Text.ElideRight
            }
        }

        Label {
            id: underLabel
            objectName: root.under ? root.subtitleObjectName : ""
            visible: root.subtitle !== "" && root.under
            y: leftRow.y + leftRow.height - theme.space(1)
            width: Math.min(implicitWidth, root.leftMaxWidth)
            text: root.subtitle
            role: "ui"
            color: theme.textDim
            elide: Text.ElideRight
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
