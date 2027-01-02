// Show libraries (#2353), on Library and Home: a round icon button, so it sits beside the
// search and the headings' actions without pushing them onto a row of their own, that opens
// a popover with this computer and each computer added in Settings, each a switch written as
// a chip. What is picked holds for the run; the default is in Settings, Connections. A
// computer away or waiting to be paired is dimmed, says so, and has Try again, and its cards
// are the ones it last held. The core filters, and falls back to this computer when nothing
// picked holds anything, so a page is never empty for a pick; this computer's row then says
// so. Hidden while no computer is added.
import QtQuick
import QtQuick.Controls.Basic as QC
import com.marcusrosado.Anibeam

Item {
    id: root
    objectName: "library-picker"
    property var rows: []
    readonly property bool any: rows.length > 1

    visible: any
    implicitWidth: any ? button.implicitWidth : 0
    implicitHeight: button.implicitHeight
    width: implicitWidth
    height: implicitHeight

    function reload() {
        var r = Door.call("ListComputers", {})
        if (!r.error) rows = r.reply.computers
    }
    function pick(i, on) {
        // This computer shown only for want of another was not picked: it stays unpicked
        var here = i === 0 ? on : rows[0].shown && !rows[0].fallback
        var list = []
        for (var k = 1; k < rows.length; k++) {
            var shown = k === i ? on : rows[k].shown
            if (shown) list.push(rows[k].address)
        }
        var r = Door.call("SetShownLibraries", { here: here, computers: list })
        if (r.error) { frame.fail(r.error); return }
        rows = r.reply.computers
    }
    function away(row) { return !row.here && (row.state === "Offline" || row.state === "PairFirst") }

    Component.onCompleted: reload()
    Connections {
        target: Door
        function onEvent(envelope) { if (envelope.kind === "LibrariesChanged" || envelope.kind === "HostsRead") root.reload() }
    }

    Button {
        id: button
        objectName: "library-picker-button"
        icon: "monitor"
        round: true
        accessibleName: words.t("library-picker-button")
        onClicked: pop.opened ? pop.close() : pop.open()
        Tooltip { msg: "library-picker-button" }

        QC.Popup {
            id: pop
            objectName: "library-picker-popover"
            // Right-aligned to the button
            x: Math.min(0, button.width - width)
            y: button.height + theme.space(1.5)
            margins: theme.space(2)
            width: Math.max(theme.space(80), list.implicitWidth + theme.space(8))
            padding: theme.space(4)
            closePolicy: QC.Popup.CloseOnEscape | QC.Popup.CloseOnPressOutsideParent
            onOpened: { root.reload(); if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.push("popover", pop) }
            onClosed: if (typeof frame !== "undefined" && frame.escapeStack) frame.escapeStack.pop(pop)
            background: Corner {
                radius: theme.radiusTile
                smoothing: theme.cornerSmoothing
                color: theme.glassFloat
                borderColor: theme.lineStrong
                borderWidth: 1
            }
            contentItem: Column {
                id: list
                spacing: theme.space(2.5)
                Label { msg: "library-picker-title"; role: "ledger"; color: theme.textDim }
                Repeater {
                    model: root.rows
                    Row {
                        id: line
                        required property var modelData
                        required property int index
                        readonly property bool away: root.away(modelData)
                        spacing: theme.space(2)
                        ToggleChip {
                            objectName: "library-picker-" + line.index
                            anchors.verticalCenter: parent.verticalCenter
                            text: line.modelData.here ? words.t("library-picker-here") : (line.modelData.name || line.modelData.address)
                            checked: line.modelData.shown
                            opacity: line.away ? theme.disabledOpacity : 1
                            onToggled: function(on) { root.pick(line.index, on) }
                        }
                        Label {
                            objectName: "library-picker-line-" + line.index
                            visible: line.away || line.modelData.fallback === true
                            anchors.verticalCenter: parent.verticalCenter
                            text: line.modelData.fallback === true ? words.t("library-picker-fallback")
                                : line.modelData.state === "PairFirst" ? words.t("settings-computers-state-pair-first")
                                : (line.modelData.answered_at || 0) > 0 ? words.t("library-picker-away")
                                : words.t("settings-computers-state-offline")
                            color: theme.textDim
                            font.pointSize: theme.typeSmall
                        }
                        Button {
                            objectName: "library-picker-retry-" + line.index
                            visible: line.away
                            anchors.verticalCenter: parent.verticalCenter
                            msg: "action-try-again"
                            icon: "refresh-cw"
                            flat: true
                            small: true
                            onClicked: { var r = Door.call("RetryComputers", {}); if (r.error) frame.fail(r.error) }
                        }
                    }
                }
            }
        }
    }
}
