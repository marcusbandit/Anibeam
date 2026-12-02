// Library's four top-level tabs (#1012, #1665): Library, On my list, Library health (with
// a live amber badge for items needing attention), and Stats. Sits centred inside
// LibraryHeader on all four pages. Every move between them is sideways, so Back leaves
// Library rather than stepping through its tabs.
import QtQuick
import com.marcusrosado.Anibeam

Seg {
    id: root
    objectName: "library-tabs"
    // The page this row sits on: "library", "watching", "metadata" or "stats"
    property string here: "library"

    // The rail lights Library on these through Rail.qml's `holders`: a page added here goes
    // there too
    readonly property var pages: [
        { page: "library", text: words.t("rail-library"), icon: "library-big", name: "library" },
        { page: "watching", text: words.t("library-tab-on-my-list"), icon: "list", name: "on-my-list" },
        { page: "metadata", text: words.t("library-tab-health"), icon: "heart", name: "fix-matches",
          badge: frame.libraryHealthCount > 0 ? frame.libraryHealthCount : 0, badgeColor: theme.orange },
        { page: "stats", text: words.t("library-tab-stats"), icon: "chart-pie", name: "stats" }
    ]
    options: pages
    // Arrow keys stay off the cross-page switcher so Left/Right never unload the page
    keyLast: -1
    index: Math.max(0, pages.findIndex(function(p) { return p.page === root.here }))
    accessibleName: words.t("rail-library")
    Component.onCompleted: frame.ensureLibraryHealth()
    onPicked: function(i) {
        var to = pages[i].page
        if (to !== here) frame.nav.sideways(to, frame.leavingScroll())
    }
}
