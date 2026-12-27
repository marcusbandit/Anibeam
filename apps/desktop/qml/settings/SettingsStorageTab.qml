// Data and storage: Backup and restore (library export/import), the image cache with its
// size and a clear action, and where Anibeam keeps its files on disk.
import QtQuick
import QtQuick.Dialogs
import com.marcusrosado.Anibeam

SettingsTab {
    id: tab
    title: words.t("settings-storage-title")
    readonly property var about: Door.about || ({})
    Component.onCompleted: loadStorage()

    property bool includePrivate: false
    property string lastExport: ""
    property var importSummary: null
    property var storage: ({ image_count: 0, image_bytes: 0 })
    property bool confirmingClear: false
    property bool storageFailed: false
    function loadStorage() { var r = Door.call("GetStorage", {}); storageFailed = !!r.error; if (!r.error) storage = r.reply }
    // The ready-made pixels (cpp/art.h) are made from these, and go with them
    function clearImages() { Art.clear(); var r = Door.call("ClearImages", {}); if (r.error) frame.fail(r.error, tab.clearImages) }
    function path(url) { return Fmt.localPath(String(url)) }
    function dir(p) { var i = Math.max(String(p || "").lastIndexOf("/"), String(p || "").lastIndexOf("\\")); return i > 0 ? p.slice(0, i) : p }
    Connections {
        target: Door
        function onExportFinished(p) { tab.lastExport = p; frame.toast(words.t("settings-data-backed-up", { path: p })) }
        function onImportFinished(summary) { tab.importSummary = summary; frame.toast(words.t("settings-data-restore-finished")) }
        function onImagesCleared(removed) { tab.loadStorage(); frame.toast(words.t("settings-data-images-removed", { count: removed })) }
        function onJobFailed(job, kind, error) {
            if (kind === "Export") frame.fail(error, exportDialog.open)
            else if (kind === "Import") frame.fail(error, importDialog.open)
            else if (kind === "ClearImages") frame.fail(error, tab.clearImages)
        }
    }
    function summaryLine(s) {
        if (!s) return ""
        var parts = [words.t("settings-data-summary-folders", { count: s.sources_added }),
                     words.t("settings-data-summary-series", { count: s.series_created }),
                     words.t("settings-data-summary-matches", { count: s.matches_applied }),
                     words.t("settings-data-summary-views", { views: s.views_merged, episodes: s.completed_merged }),
                     words.t("settings-data-summary-resume-points", { count: s.resume_points_merged }),
                     words.t("settings-data-summary-accounts", { count: s.accounts_imported })]
        var out = [words.t("settings-data-summary", { parts: parts.join(", ") })]
        if (s.fixes_applied > 0) out.push(words.t("settings-data-summary-fixes", { count: s.fixes_applied }))
        if (s.sources_unavailable > 0) out.push(words.t("settings-data-summary-unavailable", { count: s.sources_unavailable }))
        if (s.fields_ignored && s.fields_ignored.length) out.push(words.t("settings-data-summary-left-out", { fields: s.fields_ignored.join(", ") }))
        return out.join(" ")
    }

    Panel {
        title: words.t("settings-data-backup")
        SettingGrid {
            SettingAct {
                objectName: "data-export"
                icon: "file-up"; loud: true
                label: words.t("settings-data-back-up-library")
                line: tab.lastExport !== "" ? words.t("settings-data-last-written", { path: tab.lastExport }) : ""
                path: line !== ""; redactLine: true
                onClicked: exportDialog.open()
                Button { visible: tab.lastExport !== ""; icon: "folder-open"; round: true; bare: true; accessibleName: words.t("settings-data-open-folder"); onClicked: frame.openLink(Fmt.fileUrl(tab.dir(tab.lastExport))); Tooltip { msg: "settings-data-open-folder" } }
            }
            SettingFlip { objectName: "data-private"; icon: "log-in"; label: words.t("settings-data-private"); checked: tab.includePrivate; onToggled: function(on) { tab.includePrivate = on } }
            SettingAct { objectName: "data-import"; icon: "file-down"; label: words.t("settings-data-restore-from"); onClicked: importDialog.open() }
        }
        // What the last restore brought in
        Label {
            visible: tab.importSummary !== null
            width: parent.width
            topPadding: theme.space(1); bottomPadding: theme.space(3)
            text: tab.summaryLine(tab.importSummary)
            role: "ui"; color: theme.textDim
            wrapMode: Text.Wrap
        }
    }
    Panel {
        objectName: "data-images"
        title: words.t("settings-data-image-cache")
        SettingAct {
            id: imageRow
            x: -theme.space(3.5); width: parent.width + theme.space(7)
            clickable: false; whole: true
            icon: "image"
            label: tab.storageFailed ? words.t("settings-data-cache-unmeasured") : tab.storage.image_count ? words.t("settings-data-cache-size", { size: words.bytes(tab.storage.image_bytes || 0), count: tab.storage.image_count }) : words.t("settings-data-cache-empty")
            Button { objectName: "data-clear-images"; visible: !tab.confirmingClear && (tab.storageFailed || tab.storage.image_count > 0); text: tab.storageFailed ? words.t("action-try-again") : words.t("action-clear"); icon: tab.storageFailed ? "refresh-cw" : "trash-2"; flat: true; onClicked: tab.storageFailed ? tab.loadStorage() : tab.confirmingClear = true }
            InlineConfirm {
                visible: tab.confirmingClear
                maxWidth: imageRow.width - theme.space(14)
                question: words.t("settings-data-remove-images", { count: tab.storage.image_count })
                confirmText: words.t("action-clear")
                onAccepted: { tab.confirmingClear = false; tab.clearImages() }
                onKept: tab.confirmingClear = false
            }
        }
    }
    Panel {
        title: words.t("settings-data-files")
        SettingGrid {
            Repeater {
                model: [["settings-data-files-database", "db_path", true, "database"], ["settings-data-files-data", "data_dir", false, "folder"], ["settings-data-files-settings", "config_dir", false, "sliders-horizontal"], ["settings-data-files-cache", "cache_dir", false, "image"]]
                SettingAct {
                    required property var modelData
                    icon: modelData[3]
                    label: words.t(modelData[0])
                    line: tab.about[modelData[1]] || ""
                    path: line !== ""; redactLine: true
                    onClicked: frame.openLink(Fmt.fileUrl(modelData[2] ? tab.dir(tab.about[modelData[1]]) : tab.about[modelData[1]]))
                }
            }
        }
    }

    FileDialog {
        id: exportDialog
        title: words.t("settings-data-back-up-library")
        fileMode: FileDialog.SaveFile
        defaultSuffix: "json"
        currentFile: Fmt.fileUrl((tab.about.data_dir ? tab.dir(tab.about.data_dir) : "") + "/anibeam-export.json")
        nameFilters: [words.t("settings-data-backup-filter")]
        onAccepted: { var r = Door.call("Export", { path: tab.path(selectedFile), private: tab.includePrivate }); r.error ? frame.fail(r.error, exportDialog.open) : frame.toast(words.t("settings-data-backing-up")) }
    }
    FileDialog {
        id: importDialog
        title: words.t("settings-data-restore-from")
        nameFilters: [words.t("settings-data-backup-filter"), words.t("settings-data-all-files-filter")]
        onAccepted: { var r = Door.call("Import", { path: tab.path(selectedFile) }); r.error ? frame.fail(r.error, importDialog.open) : frame.toast(words.t("settings-data-restoring")) }
    }
}
