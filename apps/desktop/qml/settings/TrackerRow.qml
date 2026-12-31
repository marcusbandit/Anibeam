// One tracker: a pill naming the service in full (no logo is bundled, and a caps monogram
// is a killed idiom), lit in the accent while connected, the connection line, and one
// control on the right. Not connected,
// that control is Connect, which hands the tracker to frame.openConnect: with credentials
// the browser opens on that click, without them the sheet walks the set-up. While the
// browser is out it is Cancel and the sign-in page again; connected, Disconnect behind an
// inline confirm. The flow's state is the frame's, so the row only reads it. A MAL app
// that turned out to want its client secret gets a field for it right here.
import QtQuick
import com.marcusrosado.Anibeam

Item {
    id: root
    objectName: tracker !== "" ? "tracker-" + tracker : ""
    property string tracker: ""
    // Panel draws a hairline under the row, except the group's last
    readonly property bool hairline: true
    property var account: ({})
    property bool confirming: false
    property bool addingSecret: false
    signal disconnect()

    readonly property string name: frame.trackerName(tracker)
    readonly property string brandIcon: tracker === "Anilist" ? "anilist" : "myanimelist" // i18n: none
    readonly property color brandBg: tracker === "Anilist" ? theme.brand.anilistGround : theme.brand.mal
    readonly property color brandFg: tracker === "Anilist" ? theme.brand.anilist : theme.brand.malInk
    readonly property bool connected: account.connected === true
    // A confirm left up must not greet the next connection: any way the row stops being
    // connected (the confirm's own Disconnect, a revoked token) puts the question away
    onConnectedChanged: if (!connected) confirming = false
    readonly property bool waiting: frame.connecting[tracker] !== undefined
    readonly property string error: frame.connectErrors[tracker] || ""
    readonly property bool needsSecret: tracker === "Mal" && !connected && !waiting && /client secret/i.test(error)
    readonly property string line: connected
        ? words.t("tracker-row-connected", { user: account.username || words.t("tracker-row-unknown-user"),
                                             when: account.last_sync ? words.relative(account.last_sync, Date.now() / 1000) : words.t("tracker-row-never") })
        : waiting ? words.t("tracker-row-waiting")
        : error !== "" ? frame.connectWords(tracker)
        : words.t("tracker-row-not-connected")

    width: parent ? parent.width : theme.space(100)
    // A secret is saved and nothing is asking for one: offered for removal, for the app
    // that turned out to be "other", where MAL refuses a secret it never issued.
    readonly property bool canRemoveSecret: tracker === "Mal" && !connected && !waiting && !needsSecret
        && account.has_client_secret === true
    implicitHeight: top.height + (secretForm.visible ? theme.space(1) + secretForm.implicitHeight : 0)
        + (savedSecret.visible ? theme.space(1) + savedSecret.height : 0)
    onNeedsSecretChanged: if (!needsSecret) addingSecret = false

    Item {
        id: top
        width: parent.width
        readonly property bool narrow: width < avatar.width + slot.width + theme.space(32)
        height: narrow
            ? Math.max(avatar.height, slot.height) + theme.space(2) + lineColumn.implicitHeight + theme.space(2) * 2
            : Math.max(theme.space(12), Math.max(avatar.height, lineColumn.implicitHeight, slot.height) + theme.space(2) * 2)

        Corner {
            id: avatar
            x: 0
            y: top.narrow ? theme.space(2) + Math.round((Math.max(height, slot.height) - height) / 2) : Math.round((top.height - height) / 2)
            width: theme.space(11)
            height: theme.space(11)
            radius: theme.radiusTile
            smoothing: theme.cornerSmoothing
            color: root.brandBg
            borderColor: root.connected ? theme.accent : theme.line
            borderWidth: 1
            Image {
                visible: root.tracker === "Anilist"
                anchors.centerIn: parent
                source: Qt.resolvedUrl("../../assets/icons/anilist-brand.svg")
                width: theme.space(7)
                height: theme.space(7)
                sourceSize: Qt.size(64, 64)
                fillMode: Image.PreserveAspectFit
                smooth: true
            }
            Icon {
                visible: root.tracker !== "Anilist"
                anchors.centerIn: parent
                glyph: root.brandIcon
                size: theme.space(7.5)
                color: root.brandFg
            }
        }
        Column {
            id: lineColumn
            x: top.narrow ? 0 : avatar.width + theme.space(3.5)
            y: top.narrow ? theme.space(2) + Math.max(avatar.height, slot.height) + theme.space(2) : Math.round((top.height - implicitHeight) / 2)
            width: top.narrow ? top.width : Math.max(0, top.width - avatar.width - slot.width - theme.space(9.5))
            spacing: theme.space(0.5)
            Text {
                width: lineColumn.width
                textFormat: Text.PlainText
                text: root.name
                color: theme.text
                font.family: theme.fontSans
                font.pointSize: theme.typeNormal
                elide: Text.ElideRight
            }
            PrivacyBlur {
                id: trackerBlur
                active: root.connected
                width: Math.min(trackerLine.implicitWidth, parent.width)
                height: trackerLine.implicitHeight
                Label {
                    id: trackerLine
                    width: lineColumn.width
                    text: trackerBlur.blurred ? trackerBlur.mask(root.line) : root.line
                    role: "ui"
                    font.pointSize: theme.typeSmall
                    color: !root.connected && !root.waiting && root.error !== "" ? theme.red : theme.textDim
                    wrapMode: Text.WordWrap
                }
            }
        }
        // Loaders, not plain children behind `visible`: an inactive branch (the wide
        // confirm, the waiting buttons) would still take room it is not using and crush the
        // name column beside it. An inactive Loader holds no item and measures zero, and the
        // slot is the widest of the four rather than `childrenRect`, which was seen keeping
        // a branch's old width after the branch shrank.
        Item {
            id: slot
            x: top.width - width
            y: top.narrow ? theme.space(2) + Math.round((Math.max(avatar.height, height) - height) / 2) : Math.round((top.height - height) / 2)
            width: Math.max(waitingSlot.width, disconnectSlot.width, confirmSlot.width, connectSlot.width)
            height: Math.max(waitingSlot.height, disconnectSlot.height, confirmSlot.height, connectSlot.height)

            Loader { id: waitingSlot; anchors.right: parent.right; active: root.waiting; visible: active; sourceComponent: waitingButtons }
            Loader { id: disconnectSlot; anchors.right: parent.right; active: !root.waiting && root.connected && !root.confirming; visible: active; sourceComponent: disconnectButton }
            Loader { id: confirmSlot; anchors.right: parent.right; active: !root.waiting && root.connected && root.confirming; visible: active; sourceComponent: disconnectConfirm }
            Loader { id: connectSlot; anchors.right: parent.right; active: !root.waiting && !root.connected; visible: active; sourceComponent: connectButton }
        }
    }
    Component {
        id: waitingButtons
        Row {
            spacing: theme.space(2)
            Button {
                msg: "tracker-row-open-again"; icon: "external-link"; flat: true
                enabled: (frame.signInUrls[root.tracker] || "") !== ""
                onClicked: frame.reopenSignIn(root.tracker)
                Tooltip { msg: "tracker-row-open-again-tip" }
            }
            Button { msg: "action-cancel"; flat: true; onClicked: frame.cancelConnect(root.tracker) }
        }
    }
    Component {
        id: disconnectButton
        Button { objectName: root.tracker + "-disconnect"; msg: "tracker-row-disconnect"; icon: "log-out"; onClicked: root.confirming = true }
    }
    Component {
        id: disconnectConfirm
        InlineConfirm {
            question: words.t("tracker-row-disconnect-question", { name: root.name })
            confirmText: words.t("tracker-row-disconnect")
            confirmIcon: "log-out"
            // In half a row the question wraps above its buttons, clear of the logo
            maxWidth: root.width - avatar.width - theme.space(3.5)
            onAccepted: { root.confirming = false; root.disconnect() }
            onKept: root.confirming = false
        }
    }
    Component {
        id: connectButton
        ConnectButton { objectName: "tracker-" + root.tracker + "-connect"; tracker: root.tracker; text: words.t("tracker-row-link"); icon: "link"; primary: !root.needsSecret; onClicked: frame.openConnect(root.tracker) }
    }

    Row {
        id: savedSecret
        visible: root.canRemoveSecret
        anchors.top: top.bottom
        anchors.topMargin: theme.space(1)
        anchors.left: parent.left
        anchors.leftMargin: avatar.width + theme.space(3)
        spacing: theme.space(2)
        Label {
            anchors.verticalCenter: parent.verticalCenter
            msg: "tracker-row-secret-saved"
            role: "ui"
            color: theme.textDim
            font.pointSize: theme.typeSmall
        }
        // An empty secret is the contract's "remove"; an absent one would keep it.
        Button {
            msg: "tracker-row-remove-secret"; icon: "trash-2"; flat: true; small: true
            onClicked: {
                var r = Door.call("SetTrackerCredentials", { tracker: root.tracker, client_id: root.account.client_id || "", client_secret: "" })
                r.error ? frame.fail(r.error, clicked) : frame.toast(words.t("tracker-row-secret-removed"))
            }
        }
    }

    // MAL answered that this app is a "web" one: its secret, saved, and the flow again.
    // Under the row rather than beside Connect, where it would squeeze the line that says
    // why it is needed.
    Column {
        id: secretForm
        visible: root.needsSecret
        anchors.top: top.bottom
        anchors.topMargin: theme.space(1)
        anchors.left: parent.left
        anchors.leftMargin: avatar.width + theme.space(3)
        anchors.right: parent.right
        spacing: theme.space(2)
        Button {
            objectName: "tracker-" + root.tracker + "-add-secret"
            visible: !root.addingSecret
            msg: "tracker-row-add-secret"; icon: "plus"; primary: true
            onClicked: { root.addingSecret = true; Qt.callLater(secret.focusInput) }
        }
        // The secret sits on the app's page, so the way there is one click
        Button { visible: root.addingSecret; msg: "connect-open-developer-page"; icon: "external-link"; small: true; flat: true
                 onClicked: frame.openLink(root.tracker === "Anilist" ? "https://anilist.co/settings/developer" : "https://myanimelist.net/apiconfig") } // i18n: none
        Field { id: secret; visible: root.addingSecret; width: parent.width; placeholder: words.t("tracker-row-secret-placeholder"); mono: true }
        Row {
            visible: root.addingSecret
            spacing: theme.space(2)
            ConnectButton {
                tracker: root.tracker
                text: words.t("tracker-row-save-connect"); icon: "link"; primary: true
                enabled: secret.text.trim() !== ""
                onClicked: {
                    var r = Door.call("SetTrackerCredentials", { tracker: root.tracker, client_id: root.account.client_id || "", client_secret: (secret.text.trim()) || null })
                    if (r.error) { frame.fail(r.error, clicked); return }
                    secret.text = ""
                    frame.connectTracker(root.tracker)
                }
            }
            Button { msg: "action-cancel"; flat: true; onClicked: root.addingSecret = false }
        }
    }
}
