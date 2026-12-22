import SwiftUI

struct RootView: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store

    var body: some View {
        @Bindable var store = store
        TabView(selection: $store.tab) {
            Tab("Home", systemImage: "house", value: AppTab.home) { stack(.home) { HomeScreen() } }
            Tab("Calendar", systemImage: "calendar", value: AppTab.calendar) { stack(.calendar) { CalendarScreen() } }
            Tab("Library", systemImage: "square.stack", value: AppTab.library) { stack(.library) { LibraryScreen() } }
            Tab("Downloads", systemImage: "arrow.down.circle", value: AppTab.downloads) { stack(.downloads) { DownloadsScreen() } }
            Tab("More", systemImage: "ellipsis", value: AppTab.more) { stack(.more) { MoreScreen() } }
        }
        .tabBarMinimizeBehavior(.onScrollDown)
        .overlay(alignment: .bottom) {
            if let n = store.notice { NoticeBar(notice: n).id(n.id).padding(.bottom, 56) }
        }
        // Downloads move on whichever page is open, and a paused one stays where it is.
        .task {
            while (try? await Task.sleep(for: .seconds(1))) != nil { store.tick() }
        }
    }

    private func stack<C: View>(_ tab: AppTab, @ViewBuilder root: () -> C) -> some View {
        NavigationStack(path: store.path(tab)) {
            root()
                .navigationDestination(for: ShowRoute.self) { ShowScreen(route: $0) }
                .navigationDestination(for: GetRoute.self) { GetScreen(route: $0) }
                .navigationDestination(for: SectionRoute.self) { SectionScreen(route: $0) }
        }
    }
}
