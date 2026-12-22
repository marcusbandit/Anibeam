// A device asks to pair with this computer (#557). One island at the top centre, like a
// Discord ask: the device's name, the six digits it shows too, and Trust or Refuse. After
// Trust it waits for the device's own Trust; the core ends the pairing when either side
// refuses or two minutes pass, which takes the island with it. The x only puts the island
// away: unanswered is not a no, and the pairing still runs out on its own.
import QtQuick
import com.marcusrosado.Anibeam

Frost {
    id: root
    objectName: "pair-ask"
    visible: request !== null && !hidden && !covered
    radius: theme.radiusTile
    readonly property real pad: theme.space(4)
    width: Math.min(parent ? parent.width - theme.space(8) : theme.space(120),
                    Math.max(theme.space(96), who.implicitWidth + face.width + pad * 2 + theme.space(14)))
    height: body.implicitHeight + pad * 2

    // PairRequest: { id, name, code, expires_at, trusted_here }
    property var request: null
    property bool hidden: false
    // The onboarding's device step shows the request itself and asks this one to keep out
    property bool covered: false
    // The request answered here last: its end arrives after the reply cleared it
    property var answered: null
    readonly property string shownCode: request ? String(request.code).slice(0, 3) + " " + String(request.code).slice(3) : "" // i18n: none

    function load() {
        var r = Door.call("GetPairRequest", {})
        if (!r.error) { request = r.reply.request || null; hidden = false }
    }
    function answer(trust) {
        if (!request) return
        var asked = request
        var r = Door.call("AnswerPairRequest", { id: asked.id, trust: trust })
        if (r.error) { frame.fail(r.error); load(); return }
        answered = asked
        request = r.reply.request || null
    }
    Connections {
        target: Door
        function onEvent(envelope) {
            var b = envelope.body
            if (envelope.kind === "PairRequested") { root.request = b.request; root.hidden = false }
            else if (envelope.kind === "PairRequestEnded") {
                var ended = root.request && b.id === root.request.id ? root.request
                    : root.answered && b.id === root.answered.id ? root.answered : null
                if (!ended) return
                if (root.request && b.id === root.request.id) root.request = null
                root.answered = null
                if (b.paired) frame.toast(words.t("pair-ask-paired", { name: whoBlur.privacyOn ? whoBlur.mask(ended.name) : ended.name }))
            }
        }
    }
    Component.onCompleted: load()

    Column {
        id: body
        x: root.pad; y: root.pad
        width: root.width - root.pad * 2
        spacing: theme.space(3)
        Row {
            spacing: theme.space(3)
            Rectangle {
                id: face
                width: theme.space(10); height: width
                radius: width / 2
                color: theme.tone(theme.raised, theme.text, 0.12)
                Icon { anchors.centerIn: parent; glyph: "smartphone"; size: theme.space(5) }
            }
            PrivacyBlur {
                id: whoBlur
                anchors.verticalCenter: face.verticalCenter
                width: who.width
                height: who.implicitHeight
                Label {
                    id: who
                    objectName: "pair-ask-text"
                    width: Math.min(implicitWidth, body.width - face.width - theme.space(3))
                    text: root.request ? words.t("pair-ask-wants", { name: whoBlur.blurred ? whoBlur.mask(root.request.name) : root.request.name }) : ""
                    role: "ui"
                    wrapMode: Text.Wrap
                }
            }
        }
        Label {
            objectName: "pair-ask-code"
            text: root.shownCode
            role: "figure"
            font.pointSize: theme.typeDisplay
            font.letterSpacing: theme.space(1)
        }
        Flow {
            width: body.width
            spacing: theme.space(2)
            visible: root.request !== null && !root.request.trusted_here
            Button {
                objectName: "pair-ask-trust"
                msg: "pair-ask-trust"
                icon: "shield-check"
                primary: true
                onClicked: root.answer(true)
            }
            Button {
                objectName: "pair-ask-refuse"
                msg: "pair-ask-refuse"
                flat: true
                onClicked: root.answer(false)
            }
            Button {
                objectName: "pair-ask-later"
                flat: true
                icon: "x"
                onClicked: root.hidden = true
                Tooltip { msg: "action-close" }
            }
        }
        PrivacyBlur {
            id: waitingBlur
            visible: root.request !== null && root.request.trusted_here === true
            width: body.width
            height: waitingText.implicitHeight
            Label {
                id: waitingText
                objectName: "pair-ask-waiting"
                width: waitingBlur.width
                text: root.request ? words.t("pair-ask-waiting", { name: waitingBlur.blurred ? waitingBlur.mask(root.request.name) : root.request.name }) : ""
                role: "ui"
                color: theme.textDim
                wrapMode: Text.Wrap
            }
        }
    }
}
