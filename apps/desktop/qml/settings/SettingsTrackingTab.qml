// Tracking: AniList and MyAnimeList each as a row that connects, waits on the browser or
// disconnects, which one the cards read progress from, Sync now, local lists waiting to move,
// and On hold (a Watching series left untouched moves there on its own, with the days
// it waits).
import QtQuick
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-tracking-title")
    readonly property bool anilist: !!(Door.trackers.anilist && Door.trackers.anilist.connected)
    readonly property bool mal: !!(Door.trackers.mal && Door.trackers.mal.connected)
    readonly property bool tracked: anilist || mal
    function setOnHold(on) {
        frame.setPrefs({ on_hold_auto: on }, true)
    }
    property int pendingDays: 60
    // Handed over, and not yet back in the preferences
    property bool savingDays: false
    // The days on the dial: the one just picked until it is saved, then what is saved
    readonly property int shownDays: daysDebounce.running || savingDays ? pendingDays : (Door.preferences.on_hold_days || 60)
    function pickDays(n) { pendingDays = n; daysDebounce.restart() }
    function saveDays() {
        savingDays = true
        if (frame.setPrefs({ on_hold_days: tab.pendingDays }, tab.saveDays).error) savingDays = false
    }
    function disconnect(t) { var r = Door.call("DisconnectTracker", { tracker: t }); if (r.error) frame.fail(r.error, function() { tab.disconnect(t) }) }
    function setMain(t) { var r = Door.call("SetMainTracker", { tracker: t }); if (r.error) frame.fail(r.error, function() { tab.setMain(t) }) }
    function sync() { var r = Door.call("RefreshProgress", { tracker: null }); r.error ? frame.fail(r.error, tab.sync) : frame.toast(words.t("settings-accounts-syncing")) }
    Timer { id: daysDebounce; interval: 400; onTriggered: tab.saveDays() }
    Component.onDestruction: if (daysDebounce.running) tab.saveDays()
    // The list kept on this computer that a connected tracker could take (#580)
    property var waiting: ({ Anilist: 0, Mal: 0 })
    function readWaiting() {
        var out = { Anilist: 0, Mal: 0 }
        var on = { Anilist: tab.anilist, Mal: tab.mal }
        for (var t in out) {
            if (!on[t]) continue
            var r = Door.call("PreviewListMove", { tracker: t })
            if (!r.error && r.reply && r.reply.rows) out[t] = r.reply.rows.length
        }
        tab.waiting = out
    }
    Component.onCompleted: readWaiting()
    onAnilistChanged: readWaiting()
    onMalChanged: readWaiting()
    Connections {
        target: Door
        function onPreferencesChanged() { tab.savingDays = false }
        function onProgressRefreshed() { frame.toast(words.t("settings-accounts-synced")); tab.readWaiting() }
        function onListsMoved() { tab.readWaiting() }
        function onJobFailed(job, kind, error) { if (kind === "RefreshProgress") frame.fail(error, tab.sync) }
    }

    Panel {
        title: words.t("settings-accounts-lists")
        bare: true
        Grid {
            id: accounts
            width: parent.width
            columns: width < theme.textSpace(140) ? 1 : 2
            spacing: theme.grout
            readonly property real cell: theme.cellWidth(width, columns, spacing)
            AccountCard { TrackerRow { id: anilistRow; tracker: "Anilist"; account: Door.trackers.anilist || ({}); onDisconnect: tab.disconnect("Anilist") } }
            AccountCard { TrackerRow { id: malRow; tracker: "Mal"; account: Door.trackers.mal || ({}); onDisconnect: tab.disconnect("Mal") } }
        }
    }
    Panel {
        visible: tab.anilist && tab.mal
        bare: true
        Choice {
            width: theme.cellWidth(parent.width, 3, theme.grout) * 2 + theme.grout
            label: words.t("settings-accounts-main-list")
            prefix: "main-list"
            options: [{ id: "Anilist", text: "AniList" }, { id: "Mal", text: "MyAnimeList" }] // i18n: none
            current: Door.trackers.main === "Mal" ? "Mal" : "Anilist"
            onPicked: function(id) { tab.setMain(id) }
            // The app's episode count, read off that list
            picture: Component {
                Choice.Screen {
                    id: shelf
                    readonly property bool mal: parent ? parent.option === "Mal" : false
                    Row {
                        anchors.centerIn: parent
                        spacing: shelf.u * 3
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: shelf.u * 9; height: width; radius: theme.radiusCube(width)
                            color: shelf.mal ? theme.brand.mal : theme.brand.anilistGround
                            Image { visible: !shelf.mal; anchors.centerIn: parent; width: parent.width * 0.62; height: width; sourceSize: Qt.size(96, 96); source: Qt.resolvedUrl("../../assets/icons/anilist-brand.svg") }
                            Icon { visible: shelf.mal; anchors.centerIn: parent; glyph: "myanimelist"; size: parent.width * 0.7; color: theme.brand.malInk }
                        }
                        Icon { anchors.verticalCenter: parent.verticalCenter; glyph: "arrow-right"; size: shelf.u * 4; color: theme.textDim }
                        Choice.Poster {
                            u: shelf.u; width: u * 11; height: width * 1.5
                            Rectangle { x: shelf.u; y: parent.height - shelf.u * 2.4; width: parent.width - x * 2; height: shelf.u * 1.4; radius: height / 2; color: Qt.alpha(theme.text, 0.3)
                                Rectangle { width: parent.width * 0.6; height: parent.height; radius: height / 2; color: theme.accent } }
                        }
                    }
                }
            }
        }
    }
    Panel {
        visible: tab.tracked
        title: words.t("settings-accounts-progress")
        SettingGrid {
            SettingAct { objectName: "settings-sync-trackers"; icon: "refresh-cw"; label: words.t("settings-accounts-sync-now"); onClicked: tab.sync() }
            SettingAct {
                id: moveRow
                objectName: "settings-move-lists"
                readonly property string to: tab.waiting.Anilist > 0 ? "Anilist" : "Mal"
                readonly property int count: tab.waiting[to]
                visible: count > 0
                icon: "upload"
                label: words.t("settings-accounts-local-lists")
                line: words.t("settings-accounts-local-lists-helper", { count: count, tracker: frame.trackerName(to) })
                trailingIcon: "chevron-right"
                onClicked: if (!frame.openMoveLists(moveRow.to)) frame.toast(words.t("settings-accounts-nothing-to-move"))
            }
        }
    }
    Panel {
        objectName: "settings-tracking-behavior"
        title: words.t("settings-tracking-behavior")
        SettingGrid {
            SettingFlip { objectName: "settings-track-update"; icon: "circle-check"; label: words.t("settings-tracking-update-after-watching"); checked: Door.preferences.track_update_after_watching !== false; onToggled: function(on) { frame.setPrefs({ track_update_after_watching: on }, true) } }
            SettingFlip { objectName: "settings-track-open-menu"; icon: "folder-plus"; label: words.t("settings-tracking-open-menu-on-add"); checked: Door.preferences.track_open_menu_on_add !== false; onToggled: function(on) { frame.setPrefs({ track_open_menu_on_add: on }, true) } }
            SettingFlip { objectName: "settings-track-airing-time"; icon: "calendar-clock"; label: words.t("settings-tracking-show-airing-time"); checked: Door.preferences.track_show_airing_time !== false; onToggled: function(on) { frame.setPrefs({ track_show_airing_time: on }, true) } }
        }
    }
    Panel {
        visible: tab.tracked
        title: words.t("status-on-hold")
        SettingGrid {
            id: holdGrid
            SettingFlip { objectName: "settings-on-hold"; icon: "pause"; label: words.t("settings-accounts-move-on-hold"); checked: Door.preferences.on_hold_auto !== false; onToggled: function(on) { tab.setOnHold(on) } }
            SettingCell {
                visible: Door.preferences.on_hold_auto !== false
                inset: holdGrid.reach
                icon: "timer"
                label: words.t("settings-accounts-after-line")
                value: words.t("slider-row-readout", { value: String(tab.shownDays), unit: words.t("settings-accounts-days-unit") })
                changed: tab.shownDays !== 60
                onUndo: tab.pickDays(60)
                SettingDial { objectName: "settings-on-hold-days"; name: words.t("settings-accounts-after-line"); from: 7; to: 365; stepSize: 1; home: 60; held: tab.shownDays; onPicked: function(v) { tab.pickDays(Math.round(v)) } }
            }
        }
    }

    // A list's own card
    component AccountCard: Rectangle {
        default property alias row: hold.data
        readonly property real own: hold.childrenRect.height + theme.space(2.5) * 2
        width: accounts.cell
        // Side by side they stand as tall as the taller one
        height: accounts.columns === 2 ? Math.max(anilistRow.implicitHeight, malRow.implicitHeight) + theme.space(2.5) * 2 : own
        radius: theme.radiusTile
        color: theme.tile
        Item { id: hold; x: theme.space(4); y: theme.space(2.5); width: parent.width - x * 2; height: parent.height - y * 2 }
    }
}
