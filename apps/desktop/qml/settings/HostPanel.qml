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
    // Once the page stands. A Timer goes with a page left at once; Qt.callLater would still run
    Timer { interval: 0; running: true; onTriggered: hosting.reload() }

    SettingGrid {
        SettingFlip {
            objectName: "settings-host-row"
            icon: "house"
            label: words.t("settings-host-switch")
            line: hosting.stateLine
            checked: hosting.on
            busy: !hosting.ready
            // The answer comes back later and may disagree: `checked` stays bound to it
            onToggled: function(want) { hosting.setHost(want) }
            Button {
                visible: (hosting.failed || hosting.stopped) && hosting.pending < 0
                msg: "action-try-again"; icon: "refresh-cw"; flat: true; small: true
                // A failed change is retried the way it went; a stopped unit is started
                onClicked: hosting.setHost(hosting.failed ? hosting.lastWant : true)
            }
        }
        SettingFlip {
            objectName: "settings-stream-switch"
            visible: hosting.on
            icon: "cast"
            label: words.t("settings-phone-stream")
            checked: Door.preferences.stream_over_tailscale !== false
            onToggled: function(on) {
                var r = frame.setPrefs({ stream_over_tailscale: on }, false)
                if (r.error) frame.toast(r.error.message)
            }
        }
        SettingAct {
            objectName: "settings-host-address"
            visible: hosting.on && hosting.address !== ""
            icon: "link"
            label: hosting.address
            path: true; redactLabel: true
            trailingIcon: "copy"
            onClicked: frame.copyText(hosting.address, words.t("settings-phone-address-copied"))
        }
        SettingAct {
            icon: "sliders-horizontal"
            label: words.t("settings-connections-tailnet-details")
            trailingIcon: "chevron-right"
            onClicked: page.open("advanced", words.t("settings-phone-host-service"))
        }
    }
    // The devices that can reach this computer, by name, online first
    Column {
        objectName: "settings-host-reach"
        visible: hosting.on && hosting.pending < 0
        width: parent ? parent.width : 0
        topPadding: theme.space(3); bottomPadding: theme.space(3.5)
        spacing: theme.space(2.5)
        Label { msg: "settings-host-reach"; role: "ui" }
        Label {
            visible: text !== ""
            width: parent.width
            text: hosting.waiting !== "" ? hosting.waiting : hosting.reach.length === 0 ? words.t("settings-host-reach-none") : ""
            role: "ui"; color: theme.textDim; wrapMode: Text.Wrap
        }
        Flow {
            id: chips
            visible: hosting.host.enabled && hosting.reach.length > 0
            width: parent.width
            spacing: theme.space(1.5)
            Repeater {
                model: hosting.reach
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
}
