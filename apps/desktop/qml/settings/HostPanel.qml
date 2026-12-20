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
                visible: hosting.failed && hosting.pending < 0
                msg: "action-try-again"; icon: "refresh-cw"; flat: true; small: true
                onClicked: hosting.setHost(true)
            }
            Switch {
                objectName: "settings-host-switch"
                checked: hosting.on
                enabled: hosting.pending < 0
                onToggled: function(want) { hosting.setHost(want) }
            }
        }
    }
    SettingRow {
        objectName: "settings-host-reach"
        visible: hosting.on && hosting.pending < 0
        label: words.t("settings-host-reach")
        line: !hosting.host.enabled ? hosting.host.message
            : hosting.reach.length === 0 ? words.t("settings-host-reach-none") : ""
        Flow {
            width: Math.min(theme.space(110), implicitWidth)
            spacing: theme.space(1.5)
            layoutDirection: Qt.RightToLeft
            Repeater {
                model: hosting.host.enabled ? hosting.reach : []
                Chip {
                    required property var modelData
                    small: true
                    mono: false
                    icon: hosting.deviceIcon(modelData)
                    text: modelData.name
                    dimmed: !modelData.online
                    accessibleName: modelData.name + ", " + (modelData.online ? words.t("settings-phone-online") : words.t("settings-phone-offline"))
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
