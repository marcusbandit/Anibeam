// One computer this one reads (#2353): its name, or its address until it answered, how its
// last read went and whether it is paired, then Test, Pair and Forget. A test's answer
// stands on the row under it until the next. Forget asks first, inline: the row sets
// `confirming` and answers back with `forgetAccepted` once the question is answered yes.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    property var computer: ({})
    // The last test's answer, in words, and whether one is under way
    property string tested: ""
    property bool testing: false
    property bool confirming: false
    // Panel draws a hairline under the row, except the group's last
    readonly property bool hairline: true
    signal test()
    signal pair()
    signal forgetAccepted()

    readonly property string address: computer.address || ""
    readonly property string title: computer.name ? computer.name : address
    readonly property bool online: computer.state === "Online"
    readonly property string stateLine: {
        var s = computer.state
        var said = s === "Online" ? words.t("settings-computers-state-online", { series: computer.series || 0, episodes: computer.episodes || 0 })
                 : s === "Offline" ? words.t("settings-computers-state-offline")
                 : s === "PairFirst" ? words.t("settings-computers-state-pair-first")
                 : words.t("settings-computers-state-unread")
        return words.join([said, computer.paired ? words.t("settings-computers-paired") : words.t("settings-computers-unpaired")])
    }
    readonly property real gutter: theme.space(6)
    readonly property real controlsWidth: confirming ? confirm.implicitWidth : buttons.implicitWidth

    width: parent ? parent.width : 0
    height: body.height + theme.space(3) * 2

    Column {
        id: body
        y: theme.space(3)
        width: parent.width
        spacing: theme.space(2)
        Item {
            width: parent.width
            height: Math.max(lead.height, buttons.height, confirm.visible ? confirm.height : 0)
            Row {
                id: lead
                anchors.verticalCenter: parent.verticalCenter
                spacing: theme.space(3)
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    glyph: "monitor"
                    color: root.online ? theme.text : theme.textDim
                }
                Column {
                    id: leadText
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: theme.space(0.5)
                    readonly property real room: Math.max(theme.space(20), root.width - root.controlsWidth - root.gutter - theme.space(11))
                    // Names and addresses come from other people's machines: Privacy mode hides them
                    PrivacyBlur {
                        id: nameBlur
                        width: nameText.width
                        height: nameText.implicitHeight
                        Label {
                            id: nameText
                            width: Math.min(implicitWidth, leadText.room)
                            elide: Text.ElideMiddle
                            text: nameBlur.blurred ? nameBlur.mask(root.title) : root.title
                        }
                    }
                    Label {
                        width: Math.min(implicitWidth, leadText.room)
                        elide: Text.ElideRight
                        text: root.stateLine
                        color: theme.textDim
                        font.pointSize: theme.typeSmall
                    }
                }
            }
            Row {
                id: buttons
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                visible: !root.confirming
                spacing: theme.space(1)
                Button {
                    objectName: "computer-test"
                    msg: "settings-computers-test"
                    icon: "scan-search"
                    flat: true
                    busy: root.testing
                    onClicked: root.test()
                }
                Button {
                    objectName: "computer-pair"
                    visible: !root.computer.paired
                    msg: "settings-computers-pair"
                    icon: "link"
                    flat: true
                    onClicked: root.pair()
                }
                Button {
                    objectName: "computer-forget"
                    msg: "settings-computers-forget"
                    icon: "trash-2"
                    flat: true
                    onClicked: root.confirming = true
                }
            }
            InlineConfirm {
                id: confirm
                objectName: "computer-forget-confirm"
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                maxWidth: root.width
                visible: root.confirming
                question: words.t("settings-computers-forget-question", { name: root.title })
                confirmText: words.t("settings-computers-forget")
                onAccepted: root.forgetAccepted()
                onKept: root.confirming = false
            }
        }
        Label {
            objectName: "computer-tested"
            visible: text !== ""
            x: theme.space(11)
            width: parent.width - x
            wrapMode: Text.Wrap
            text: root.testing ? words.t("settings-computers-testing") : root.tested
            color: theme.textDim
            font.pointSize: theme.typeSmall
        }
    }
}
