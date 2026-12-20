// Settings, Connections: the Host switch (#1777, state and action in `Hosting.qml`), then,
// while it is on, the devices that can reach this computer, its address for a phone to type
// in, and whether episodes stream. Tailnet details stay in Advanced, one click away.
import QtQuick
import com.marcusrosado.Anibeam

Panel {
    id: hostPanel
    objectName: "settings-host"
    title: words.t("settings-host-title")

    Hosting { id: hosting }
    Component.onCompleted: Qt.callLater(hosting.reload)

    SettingRow {
        objectName: "settings-host-row"
        icon: "house"
        label: words.t("settings-host-switch")
        line: hosting.stateLine
        Row {
            spacing: theme.space(2)
            Button {
                visible: (hosting.failed || hosting.stopped) && hosting.pending < 0
                msg: "action-try-again"; icon: "refresh-cw"; flat: true; small: true
                // A failed change is retried the way it went; a stopped unit is started
                onClicked: hosting.setHost(hosting.failed ? hosting.lastWant : true)
            }
            Switch {
                objectName: "settings-host-switch"
                checked: hosting.on
                enabled: hosting.ready
                opacity: enabled ? 1 : theme.disabledOpacity
                // The answer comes back later and may disagree: keep showing it, not the click
                onToggled: function(want) { checked = Qt.binding(function() { return hosting.on }); hosting.setHost(want) }
            }
        }
    }
    SettingRow {
        objectName: "settings-host-reach"
        visible: hosting.on && hosting.pending < 0
        hairline: !chipsRow.visible
        label: words.t("settings-host-reach")
        line: hosting.waiting !== "" ? hosting.waiting
            : hosting.reach.length === 0 ? words.t("settings-host-reach-none") : ""
    }
    // The devices themselves, under their label across the pane's width, online first
    Item {
        id: chipsRow
        property bool hairline: true
        visible: hosting.on && hosting.pending < 0 && hosting.host.enabled && hosting.reach.length > 0
        width: parent ? parent.width : 0
        height: chips.height + theme.space(4)
        Flow {
            id: chips
            width: parent.width
            spacing: theme.space(1.5)
            Repeater {
                model: chipsRow.visible ? hosting.reach : []
                // Device names often carry a person's name, so Privacy mode hides them
                PrivacyBlur {
                    id: chipBlur
                    required property var modelData
                    readonly property string name: blurred ? mask(modelData.name) : modelData.name
                    Chip {
                        small: true
                        mono: false
                        icon: hosting.deviceIcon(chipBlur.modelData)
                        text: chipBlur.name
                        dimmed: !chipBlur.modelData.online
                        accessibleName: chipBlur.name + ", " + (chipBlur.modelData.online ? words.t("settings-phone-online") : words.t("settings-phone-offline"))
                    }
                }
            }
        }
    }
    SettingRow {
        objectName: "settings-host-address"
        visible: hosting.on && hosting.address !== ""
        label: hosting.address
        redactLabel: true
        Button {
            msg: "settings-phone-copy"; icon: "copy"; flat: true; small: true
            onClicked: frame.copyText(hosting.address, words.t("settings-phone-address-copied"))
        }
    }
    SettingRow {
        visible: hosting.on
        label: words.t("settings-phone-stream")
        Switch {
            objectName: "settings-stream-switch"
            checked: Door.preferences.stream_over_tailscale !== false
            onToggled: function(on) {
                var r = frame.setPrefs({ stream_over_tailscale: on }, false)
                if (r.error) frame.toast(r.error.message)
            }
        }
    }
    SettingRow {
        icon: "sliders-horizontal"
        label: words.t("settings-connections-tailnet-details")
        clickable: true
        trailingIcon: "chevron-right"
        onClicked: page.open("advanced", words.t("settings-phone-host-service"))
    }
}
