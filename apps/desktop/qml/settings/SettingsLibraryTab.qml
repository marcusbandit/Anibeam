// Library: the folders Anibeam watches (each with its counts and its own Open, Rescan and
// Remove, then Add a folder and Scan all with the last scan), Matching (the providers as tiles in
// the order matching tries them, and the way to the Metadata page where each match is
// reviewed), then Shows: a desktop notification when a followed show's episode airs (#212),
// the session's Show hidden shows, and the iCal file of airing times the core keeps while its
// switch is on, with its path to copy. The figures and the per-series ledger the old tab
// carried are the Metadata page's job and live there.
import QtQuick
import QtQuick.Dialogs
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-library-title")
    property var sources: []
    property var lastScan: null              // the newest ScanFinished event
    function sourcePath(id) { for (var i = 0; i < sources.length; i++) if (sources[i].id === id) return sources[i].path; return "" }
    // A folder list that did not load says so, with Try again, rather than reading as none
    property bool loadFailed: false
    function reload() {
        var r = Door.call("ListSources", {})
        loadFailed = !!r.error
        if (r.error) frame.fail(r.error, tab.reload)
        else sources = r.reply.sources
        // Source carries no last-scan time of its own, so this reads it off the event
        // history: recentEvents serialises each body externally tagged, { ScanFinished: {...} }
        var ev = Door.call("RecentEvents", { limit: 2000 })
        var newest = null
        if (!ev.error) ev.reply.events.forEach(function(e) {
            if (e.body && e.body.ScanFinished !== undefined && (!newest || e.at > newest.at)) newest = { at: e.at, scan: e.body.ScanFinished }
        })
        lastScan = newest
    }
    readonly property string scanLine: {
        if (!lastScan) return words.t("settings-library-not-scanned")
        var s = lastScan.scan
        var what = s.added + s.changed + s.removed === 0 ? words.t("settings-library-scan-nothing-changed")
                 : [s.added ? words.t("settings-library-scan-added", { count: s.added }) : "", s.changed ? words.t("settings-library-scan-changed", { count: s.changed }) : "", s.removed ? words.t("settings-library-scan-removed", { count: s.removed }) : ""].filter(Boolean).join(", ")
        return s.source !== null && s.source !== undefined && sourcePath(s.source) !== "" ? words.t("settings-library-scan-in-folder", { folder: Fmt.baseName(sourcePath(s.source)), what: what }) : what
    }
    Component.onCompleted: reload()
    // The match providers, first tried first; the core keeps the order and says what it is
    readonly property var providerOrder: Door.settings && Door.settings.provider_order && Door.settings.provider_order.length ? Door.settings.provider_order : ["Anilist", "Tvmaze"]
    function ordinal(i) {
        var named = (["settings-library-tried-first", "settings-library-tried-second", "settings-library-tried-third", "settings-library-tried-fourth"])[i]
        return named ? words.t(named) : words.t("settings-library-tried-nth", { number: i + 1 })
    }
    function moveProvider(from, to) {
        if (to < 0 || to >= providerOrder.length) return
        var o = providerOrder.slice()
        var p = o.splice(from, 1)[0]
        o.splice(to, 0, p)
        var r = Door.call("SetProviderOrder", { order: o })
        if (r.error) frame.fail(r.error, function() { tab.moveProvider(from, to) })
    }
    Timer { id: debounce; interval: 250; onTriggered: tab.reload() }
    Connections {
        target: Door
        function onSourceChanged(s) { debounce.restart() }
        function onSourceRemoved(s) { debounce.restart() }
        function onScanFinished(s, a, c, r) { debounce.restart() }
    }

    Panel {
        objectName: "settings-folders"
        title: words.t("settings-library-folders")
        Repeater {
            model: tab.sources
            SourceRow {
                required property var modelData
                source: modelData
                onOpen: frame.openLink(Fmt.fileUrl(modelData.path))
                onRescan: { var id = modelData.id, again = function() { var r = Door.call("Scan", { source: id }); r.error ? frame.fail(r.error, again) : frame.toast(words.t("settings-library-rescan-started")) }; again() }
                onRemove: confirming = true
                onRemoveAccepted: { var r = Door.call("RemoveSource", { source: modelData.id }); if (r.error) frame.fail(r.error) }
            }
        }
        SettingRow {
            objectName: "settings-folders-failed"
            visible: tab.loadFailed
            label: words.t("settings-library-load-failed")
            Button { msg: "action-try-again"; icon: "refresh-cw"; onClicked: tab.reload() }
        }
        SettingGrid {
            SettingAct { objectName: "settings-add-folder"; icon: "folder-plus"; loud: tab.sources.length === 0; label: words.t("settings-library-add-a-folder"); onClicked: folderDialog.open() }
            SettingAct {
                objectName: "settings-scan-all"
                visible: tab.sources.length > 0
                icon: "refresh-cw"
                label: words.t("settings-library-scan-all")
                line: tab.lastScan ? words.join([words.t("settings-library-scanned", { when: words.relative(tab.lastScan.at, Date.now() / 1000) }), tab.scanLine]) : words.t("settings-library-not-scanned")
                onClicked: { var r = Door.call("Scan", { source: null }); r.error ? frame.fail(r.error, clicked) : frame.toast(words.t("settings-library-scan-started")) }
            }
        }
    }
    // Who is asked first, second and so on: one tile each in that order, and a click moves a
    // tile to the front
    Panel {
        objectName: "settings-providers"
        title: words.t("settings-library-matching")
        bare: true
        Column {
            width: parent.width
            spacing: theme.grout
            Row {
                id: order
                readonly property int n: tab.providerOrder.length
                readonly property real seam: theme.space(9)
                width: parent.width
                spacing: 0
                Repeater {
                    model: tab.providerOrder
                    Item {
                        id: asked
                        required property var modelData
                        required property int index
                        readonly property string key: String(modelData).toLowerCase()
                        objectName: "provider-row-" + key
                        width: tileOf.width + (index < order.n - 1 ? order.seam : 0)
                        height: tileOf.height
                        Corner {
                            id: tileOf
                            width: Math.min(theme.space(72), (order.width - order.seam * (order.n - 1)) / order.n)
                            height: theme.textSpace(19)
                            radius: theme.radiusTile
                            color: ask.containsMouse && ask.enabled ? theme.tileHover : theme.tile
                            borderColor: asked.index === 0 ? theme.accent : "transparent"
                            borderWidth: theme.space(0.5)
                            Column {
                                anchors.centerIn: parent
                                width: parent.width - theme.space(6)
                                spacing: theme.space(1)
                                Label { width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: frame.providerName(asked.modelData); role: "title"; font.pointSize: theme.typeNormal }
                                Label { width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: tab.ordinal(asked.index); role: "ui"; color: asked.index === 0 ? theme.accentInk : theme.textDim; font.pointSize: theme.typeSmall }
                            }
                            PressArea {
                                id: ask
                                objectName: asked.index > 0 ? "provider-up-" + asked.key : ""
                                anchors.fill: parent
                                enabled: asked.index > 0
                                Accessible.name: frame.providerName(asked.modelData) + ", " + tab.ordinal(asked.index)
                                Accessible.description: enabled ? words.t("settings-library-try-first") : ""
                                onActivated: tab.moveProvider(asked.index, 0)
                                Tooltip { msg: ask.enabled ? "settings-library-try-first" : "" }
                            }
                        }
                        Icon { visible: asked.index < order.n - 1; anchors.verticalCenter: parent.verticalCenter; x: tileOf.width + (order.seam - width) / 2; glyph: "arrow-right"; size: theme.space(5); color: theme.textFaint }
                    }
                }
            }
            Rectangle {
                width: parent.width
                height: matches.height + theme.space(1.5) * 2
                radius: theme.radiusTile
                color: theme.tile
                SettingAct { id: matches; x: theme.space(1.5); y: theme.space(1.5); width: parent.width - x * 2; icon: "database"; label: words.t("settings-library-check-matches"); trailingIcon: "chevron-right"; onClicked: frame.go("metadata") }
            }
        }
    }
    // The calendar feed (#217): the core keeps the file current while the switch is on
    readonly property string calendarPath: Door.about && Door.about.data_dir ? Door.about.data_dir + "/anibeam.ics" : ""
    function setCalendar(on) {
        frame.setPrefs({ calendar_feed: on }, true)
    }
    // Episode out (#212): a desktop notification when a followed show's episode airs
    function setEpisodeNotifications(on) {
        frame.setPrefs({ episode_notifications: on }, true)
    }
    Panel {
        objectName: "settings-library-shows"
        title: words.t("settings-library-shows")
        SettingGrid {
            SettingFlip { objectName: "settings-episode-notifications"; icon: "bell"; title: words.t("settings-library-notifications"); label: words.t("settings-library-notify-new"); checked: Door.preferences.episode_notifications !== false; onToggled: function(on) { tab.setEpisodeNotifications(on) } }
            SettingFlip { objectName: "settings-reveal-hidden"; icon: "eye"; label: words.t("settings-library-show-hidden"); checked: Door.revealHidden; onToggled: function(on) { Door.revealHidden = on } }
            SettingFlip { objectName: "settings-calendar-switch"; icon: "calendar"; label: words.t("settings-library-calendar-feed"); checked: !!Door.preferences.calendar_feed; onToggled: function(on) { tab.setCalendar(on) } }
            SettingAct {
                objectName: "settings-calendar-file"
                visible: !!Door.preferences.calendar_feed && tab.calendarPath !== ""
                icon: "copy"
                label: words.t("settings-library-calendar-file")
                line: tab.calendarPath
                path: true; redactLine: true
                onClicked: frame.copyText(tab.calendarPath, words.t("settings-library-path-copied"))
                Button { objectName: "settings-calendar-open"; icon: "folder-open"; round: true; bare: true; accessibleName: words.t("settings-library-open-folder"); onClicked: frame.openLink(Fmt.fileUrl(Door.about.data_dir)); Tooltip { msg: "settings-library-open-folder" } }
            }
        }
    }
    FolderDialog {
        id: folderDialog
        title: words.t("settings-library-add-a-folder")
        onAccepted: { var r = Door.call("AddSource", { path: Fmt.localPath(String(selectedFolder)) }); r.error ? frame.fail(r.error, folderDialog.open) : frame.toast(words.t("settings-library-folder-added")) }
    }
}
