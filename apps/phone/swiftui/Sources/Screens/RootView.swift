import SwiftUI

/// The real app's tabs, in its order: Home, Calendar, Library, Downloads, More.
enum AppTab: String, Hashable { case home, calendar, library, downloads, more }

struct RootView: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var tab: AppTab
    @State private var libPath: [UInt64]

    init() {
        let d = UserDefaults.standard
        _tab = State(initialValue: AppTab(rawValue: d.string(forKey: "tab") ?? "home") ?? .home)
        let show = d.integer(forKey: "show")
        _libPath = State(initialValue: show > 0 ? [UInt64(show)] : [])
        if show > 0 { _tab = State(initialValue: .library) }
    }

    var body: some View {
        TabView(selection: $tab) {
            Tab("Home", systemImage: "house", value: AppTab.home) {
                NavigationStack { HomeScreen() }
            }
            Tab("Calendar", systemImage: "calendar", value: AppTab.calendar) {
                NavigationStack { CalendarScreen() }
            }
            Tab("Library", systemImage: "square.stack", value: AppTab.library) {
                NavigationStack(path: $libPath) {
                    LibraryScreen().navigationDestination(for: UInt64.self) { ShowScreen(id: $0) }
                }
            }
            Tab("Downloads", systemImage: "arrow.down.circle", value: AppTab.downloads) {
                NavigationStack { DownloadsScreen() }
            }
            Tab("More", systemImage: "ellipsis", value: AppTab.more) {
                NavigationStack { MoreScreen() }
            }
        }
        .tabBarMinimizeBehavior(.onScrollDown)
        .tint(pal.accent)
    }
}

enum Fmt {
    static func date(_ d: Date, _ f: String) -> String {
        let df = DateFormatter(); df.locale = Locale(identifier: "en_GB"); df.dateFormat = f; return df.string(from: d)
    }
    static func time(_ at: Int64) -> String { date(Date(timeIntervalSince1970: TimeInterval(at)), "HH:mm") }
    static func countdown(_ at: Int64) -> String {
        let s = max(0, Int(at) - Int(Date().timeIntervalSince1970))
        let d = s / 86_400, h = (s % 86_400) / 3_600, m = (s % 3_600) / 60
        return d > 0 ? "\(d)d \(h)h" : "\(h)h \(m)m"
    }
    static func episodes(_ n: Int) -> String { n == 1 ? "1 episode" : "\(n) episodes" }
}
