// Settings, Connections: the computers this one reads (#2353), added by hand by the address
// their Host settings show. An address field and Add, then a row each (`ComputerRow.qml`)
// with Test, Pair and Forget. Pair shows the code both computers show in a sheet, and Trust
// waits off the Qt thread for the person at the other computer. Under the rows, which
// libraries Library and Home show when the app opens, saved in the preferences.
import QtQuick
import com.marcusrosado.Anibeam

Panel {
    id: panel
    objectName: "settings-computers"
    title: words.t("settings-computers-title")

    property var listed: []
    readonly property var computers: listed.slice(1)
    // Each address's last test answer in words, and the addresses a test is out for
    property var tested: ({})
    property var testing: ({})
    // The pairing on screen: the address, the code and the other computer's name
    property var pairing: null
    property bool trusting: false
    property string pairLine: ""

    function reload() {
        var r = Door.call("ListComputers", {})
        if (!r.error) listed = r.reply.computers
    }
    function add() {
        var text = address.text.trim()
        if (text === "") return
        var r = Door.call("AddComputer", { address: text })
        if (r.error) { address.invalid = true; frame.fail(r.error); return }
        address.invalid = false
        address.text = ""
        listed = r.reply.computers
    }
    function withKey(map, key, value) {
        var m = {}
        for (var k in map) m[k] = map[k]
        if (value === undefined) delete m[key]; else m[key] = value
        return m
    }
    function testLine(result) {
        var kind = typeof result === "string" ? result : Object.keys(result)[0]
        var v = typeof result === "string" ? {} : result[kind]
        switch (kind) {
        case "Serving": return words.t("settings-computers-test-serving", { name: v.name, series: v.series, episodes: v.episodes })
        case "NotSharing": return words.t("settings-computers-test-not-sharing", { name: v.name, reason: v.reason })
        case "NeedsPairing": return words.t("settings-computers-test-needs-pairing")
        case "Refused": return words.t("settings-computers-test-refused", { reason: v.reason })
        case "Unreachable": return words.t("settings-computers-test-unreachable", { reason: v.reason })
        case "NotAnibeam": return words.t("settings-computers-test-not-anibeam", { reason: v.reason })
        }
        return ""
    }
    function test(at) {
        testing = withKey(testing, at, true)
        var t = frame.callAsync("TestComputer", { address: at }, function(reply) {
            panel.testing = panel.withKey(panel.testing, at, undefined)
            panel.tested = panel.withKey(panel.tested, at, reply.error ? frame.errorText(reply.error) : panel.testLine(reply.reply.result))
            panel.reload()
        }, panel)
        if (t < 0) testing = withKey(testing, at, undefined)
    }
    function pair(at) {
        var r = Door.call("PairComputer", { address: at, name: "" })
        // Pairing's own words, with why the computer did not pair, not the host's general line
        if (r.error) {
            var why = frame.errorText(r.error)
            frame.toast(words.t("settings-computers-pair-failed", { reason: why }), 8, "", null, String(r.error.message || "") !== why ? String(r.error.message || "") : "")
            return
        }
        pairing = { address: at, code: r.reply.offer.code, host: r.reply.offer.host }
        pairLine = ""
        pairSheet.present()
        reload()
    }
    // Trust waits for the other computer's answer; No answers at once and closes the sheet
    function answer(trust) {
        if (!pairing) return
        var host = pairing.host
        if (!trust) {
            pairing = null
            Door.callAsync("TrustComputer", { trust: false })
            pairSheet.shut()
            return
        }
        trusting = true
        var t = frame.callAsync("TrustComputer", { trust: true }, function(reply) {
            panel.trusting = false
            if (reply.error) { panel.pairLine = frame.errorText(reply.error); return }
            if (reply.reply.paired) {
                panel.pairing = null
                frame.toast(words.t("settings-computers-pair-done", { host: host }))
                pairSheet.shut()
            } else {
                panel.pairLine = words.t("settings-computers-pair-declined")
            }
            panel.reload()
        }, panel)
        if (t < 0) trusting = false
    }
    function setDefault(i, on) {
        var offHere = Door.preferences.library_off_here === true
        var off = (Door.preferences.library_off_computers || []).slice()
        if (i === 0) offHere = !on
        else {
            var at = listed[i].address, k = off.indexOf(at)
            if (on && k >= 0) off.splice(k, 1)
            if (!on && k < 0) off.push(at)
        }
        frame.setPrefs({ library_off_here: offHere, library_off_computers: off }, true)
    }

    Component.onCompleted: reload()
    Connections {
        target: Door
        function onEvent(envelope) { if (envelope.kind === "LibrariesChanged" || envelope.kind === "HostsRead") panel.reload() }
    }

    Label {
        width: parent ? parent.width : 0
        topPadding: theme.space(3); bottomPadding: theme.space(1)
        msg: "settings-computers-intro"
        color: theme.textDim
        wrapMode: Text.Wrap
    }
    Item {
        width: parent ? parent.width : 0
        height: addRow.height + theme.space(3) * 2
        Row {
            id: addRow
            y: theme.space(3)
            spacing: theme.space(2)
            Field {
                id: address
                objectName: "settings-computers-address"
                width: Math.min(theme.space(90), panel.width - addButton.width - addRow.spacing)
                placeholder: words.t("settings-computers-address")
                onEdited: panel.add()
            }
            Button {
                id: addButton
                objectName: "settings-computers-add"
                msg: "settings-computers-add"
                icon: "plus"
                onClicked: panel.add()
            }
        }
    }
    Label {
        objectName: "settings-computers-none"
        visible: panel.computers.length === 0
        width: parent ? parent.width : 0
        topPadding: theme.space(1); bottomPadding: theme.space(3)
        msg: "settings-computers-none"
        color: theme.textDim
        wrapMode: Text.Wrap
    }
    Repeater {
        model: panel.computers
        ComputerRow {
            required property var modelData
            objectName: "computer-row-" + modelData.address
            computer: modelData
            tested: panel.tested[modelData.address] || ""
            testing: panel.testing[modelData.address] === true
            onTest: panel.test(modelData.address)
            onPair: panel.pair(modelData.address)
            onForgetAccepted: {
                var r = Door.call("ForgetComputer", { address: modelData.address })
                if (r.error) { frame.fail(r.error); return }
                panel.listed = r.reply.computers
            }
        }
    }
    // Which libraries show when the app opens; the picker on Library and Home changes them for
    // the run
    SettingRow {
        objectName: "settings-computers-default"
        visible: panel.computers.length > 0
        icon: "library-big"
        label: words.t("settings-computers-default")
        line: words.t("settings-computers-default-line")
    }
    Flow {
        visible: panel.computers.length > 0
        width: parent ? parent.width : 0
        topPadding: theme.space(1); bottomPadding: theme.space(3.5)
        spacing: theme.space(1.5)
        Repeater {
            model: panel.listed
            ToggleChip {
                required property var modelData
                required property int index
                objectName: "settings-computers-default-" + index
                text: modelData.here ? words.t("library-picker-here") : (modelData.name || modelData.address)
                checked: modelData.by_default
                onToggled: function(on) { panel.setDefault(index, on) }
            }
        }
    }

    Sheet {
        id: pairSheet
        objectName: "computer-pair-sheet"
        parent: frame.overlay
        kind: "sheet"
        focusBack: "prev"
        panelWidth: fitWidth(theme.space(120))
        panelHeight: fitHeight(pairCol.implicitHeight + theme.space(16))
        padding: theme.space(8)
        // Closed by Escape or the shield before an answer: answered no, so the other computer
        // stops asking. One waiting on Trust goes on, and says how it went in a toast.
        onClosed: { if (panel.pairing && !panel.trusting) { panel.pairing = null; Door.callAsync("TrustComputer", { trust: false }) } }
        Column {
            id: pairCol
            width: parent.width
            spacing: theme.space(4)
            Label {
                width: parent.width
                role: "title"
                wrapMode: Text.Wrap
                text: panel.pairing ? words.t("settings-computers-pair-title", { host: panel.pairing.host }) : ""
            }
            Label {
                objectName: "computer-pair-code"
                role: "display"
                text: panel.pairing ? panel.pairing.code : ""
            }
            Label {
                width: parent.width
                wrapMode: Text.Wrap
                color: theme.textDim
                text: !panel.pairing ? ""
                    : panel.trusting ? words.t("settings-computers-pair-waiting", { host: panel.pairing.host })
                    : panel.pairLine !== "" ? panel.pairLine
                    : words.t("settings-computers-pair-code", { host: panel.pairing.host })
            }
            Row {
                spacing: theme.space(2)
                Button {
                    objectName: "computer-pair-trust"
                    msg: "settings-computers-pair-trust"
                    icon: "shield-check"
                    primary: true
                    busy: panel.trusting
                    interactive: !panel.trusting
                    onClicked: panel.answer(true)
                }
                Button {
                    objectName: "computer-pair-cancel"
                    msg: "action-cancel"
                    flat: true
                    onClicked: panel.answer(false)
                }
            }
        }
    }
}
