// A stacked franchise card on the Library grid (#1665): represents two or more library
// releases that belong to the same franchise, with layered edges peeking above the lead
// poster and a "N releases" pill. Clicking opens a filtered franchise view showing every
// release in the stack. Respects both Comfortable Grid (clean poster, title and details
// below) and Compact Grid (title and details over the poster's foot scrim).
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property var stack: ({})
    property var lead: ({})
    // Exposed as `item` for GridKeys / drive evals that inspect activeFocusItem.item.id
    readonly property var item: lead
    property real posterWidth: theme.posterWidth
    property bool selecting: false
    signal opened()
    signal selectToggled()

    readonly property bool comfortable: theme.comfortableGrid === true
    readonly property real posterHeight: Math.round(posterWidth * 1.5)
    readonly property real plateH: comfortable ? (theme.cardPlateHeight || 0) : 0
    readonly property string displayTitle: (stack && stack.title) ? String(stack.title) : (lead && lead.title ? String(lead.title) : "")
    readonly property int releaseCount: stack && stack.count ? Number(stack.count) : 0
    readonly property bool gridStop: true

    width: posterWidth
    height: posterHeight + plateH
    implicitWidth: posterWidth
    implicitHeight: posterHeight + plateH

    Accessible.role: Accessible.Button
    Accessible.name: displayTitle + " (" + words.t("library-franchise-releases", { count: releaseCount }) + ")" // i18n: none
    Accessible.focusable: true
    Accessible.onPressAction: root.selecting ? root.selectToggled() : root.opened()
    activeFocusOnTab: true
    Keys.onReturnPressed: root.selecting ? root.selectToggled() : root.opened()
    Keys.onEnterPressed: root.selecting ? root.selectToggled() : root.opened()
    Keys.onSpacePressed: function(event) {
        if (root.selecting || (event.modifiers & Qt.ControlModifier)) root.selectToggled()
        else root.opened()
    }

    property real lift: 0
    readonly property real liftTarget: hoverer.hovered ? 1 : 0
    FrameAnimation {
        running: Math.abs(root.lift - root.liftTarget) > 0.002
        onTriggered: root.lift = theme.follow(root.lift, root.liftTarget, frameTime)
    }
    scale: theme.reducedMotion ? 1 : (press.pressed ? 0.98 : 1 + 0.015 * lift)
    z: lift > 0.01 || activeFocus ? 1 : 0

    HoverHandler {
        id: hoverer
        cursorShape: Qt.PointingHandCursor
    }
    MouseArea {
        id: press
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onPressed: root.forceActiveFocus()
        onClicked: function(mouse) {
            if (root.selecting || (mouse.modifiers & Qt.ControlModifier)) root.selectToggled()
            else root.opened()
        }
    }

    // ---- Stacked card edges peeking above the lead poster
    readonly property real stackDrop: 8
    Rectangle {
        x: theme.space(3)
        y: 0
        width: Math.max(0, root.posterWidth - theme.space(6))
        height: theme.radiusTile + root.stackDrop
        radius: theme.radiusMd
        antialiasing: true
        color: theme.surfaceRaised
        border.color: theme.lineStrong
        border.width: 1
        opacity: 0.65
    }
    Rectangle {
        x: theme.space(1.5)
        y: 4
        width: Math.max(0, root.posterWidth - theme.space(3))
        height: theme.radiusTile + root.stackDrop
        radius: theme.radiusMd
        antialiasing: true
        color: theme.raised
        border.color: theme.lineStrong
        border.width: 1
        opacity: 0.88
    }

    // ---- Lead poster card
    Corner {
        id: posterBox
        x: 0
        y: root.stackDrop
        width: root.posterWidth
        height: Math.max(1, root.posterHeight - root.stackDrop)
        radius: theme.radiusTile
        smoothing: theme.cornerSmoothing
        color: theme.tile
        borderColor: root.activeFocus ? theme.focusRing : root.lift > 0.01 ? theme.tone(theme.line, theme.accent, root.lift) : theme.line
        borderWidth: root.activeFocus ? 2 : 1
        fillItem: art.status === Image.Ready ? art : null

        Image {
            id: art
            visible: false
            width: posterBox.width
            height: posterBox.height
            source: root.lead && root.lead.poster ? Fmt.fileUrl(root.lead.poster) : ""
            sourceSize: theme.posterDecodeSize
            fillMode: Image.PreserveAspectCrop
            smooth: true
            asynchronous: true
            cache: true
        }
        Icon {
            visible: art.status !== Image.Ready
            anchors.centerIn: parent
            glyph: "layers"
            size: theme.space(7)
            color: theme.textDim
        }

        // Compact Grid overlay: scrim (only over a real poster) + title + "N releases · Franchise"
        Rectangle {
            visible: !root.comfortable && art.status === Image.Ready
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: Math.round(posterBox.height * theme.scrimReach)
            radius: posterBox.radius
            gradient: Gradient {
                GradientStop { position: 0.0; color: "transparent" }
                GradientStop { position: 0.45; color: Qt.rgba(theme.posterScrim.r, theme.posterScrim.g, theme.posterScrim.b, 0.62) }
                GradientStop { position: 1.0; color: theme.posterScrim }
            }
        }
        Column {
            visible: !root.comfortable
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: theme.space(3)
            spacing: theme.space(0.75)
            Label {
                width: parent.width
                text: root.displayTitle
                role: "title"
                font.pointSize: theme.typeNormal
                color: art.status === Image.Ready ? theme.onPoster : theme.text
                maximumLineCount: 2
                wrapMode: Text.Wrap
                elide: Text.ElideRight
            }
            Label {
                width: parent.width
                msg: "library-franchise-meta"
                msgArgs: ({ count: root.releaseCount })
                role: "ledger"
                color: art.status === Image.Ready ? theme.onPosterDim : theme.textDim
                maximumLineCount: 1
                elide: Text.ElideRight
            }
        }

        // "N releases" pill: bottom-right in Comfortable Grid (matches mockup), top-right in Compact Grid
        Rectangle {
            anchors.right: parent.right
            anchors.rightMargin: theme.space(2)
            anchors.bottom: root.comfortable ? parent.bottom : undefined
            anchors.bottomMargin: root.comfortable ? theme.space(2) : 0
            anchors.top: root.comfortable ? undefined : parent.top
            anchors.topMargin: root.comfortable ? 0 : theme.space(2)
            height: pillText.implicitHeight + theme.space(1.5)
            width: pillText.implicitWidth + theme.space(3)
            radius: theme.radiusSm
            color: Qt.rgba(8 / 255, 9 / 255, 11 / 255, 0.78)
            border.color: Qt.rgba(1, 1, 1, 0.16)
            border.width: 1
            Label {
                id: pillText
                anchors.centerIn: parent
                msg: "library-franchise-releases"
                msgArgs: ({ count: root.releaseCount })
                role: "ledger"
                font.pointSize: theme.typeSmall * 0.9
                color: theme.onPoster
            }
        }
    }

    // ---- Comfortable Grid caption below the poster
    Column {
        visible: root.comfortable
        x: 0
        y: root.posterHeight + theme.space(2)
        width: root.posterWidth
        spacing: theme.space(0.75)
        Label {
            width: parent.width
            text: root.displayTitle
            role: "title"
            font.pointSize: theme.typeNormal
            color: theme.tone(theme.text, theme.accent, root.lift)
            maximumLineCount: 1
            elide: Text.ElideRight
        }
        Label {
            width: parent.width
            msg: "library-franchise-meta"
            msgArgs: ({ count: root.releaseCount })
            role: "ledger"
            color: theme.textDim
            maximumLineCount: 1
            elide: Text.ElideRight
        }
    }
}
