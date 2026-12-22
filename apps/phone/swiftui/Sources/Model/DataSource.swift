import SwiftUI

/// What the views read. Wiring to the core replaces the implementation, not the views.
protocol LibrarySource {
    func series(on device: LibraryDevice) -> [Series]
    var computerName: String { get }
    var freeOnPhone: String { get }
    var phoneGB: Int { get }
    var bytesPerEpisode: UInt64 { get }
    var lists: [UInt64: ListEntry] { get }
    var torrents: [Torrent] { get }
    var subscriptions: [Subscription] { get }
    var people: [Person] { get }
    var airing: [AiringShow] { get }
    var activity: [LogLine] { get }
    var stats: [YearStats] { get }
    var sourceLists: [SourceList] { get }
    var endpoints: [Endpoint] { get }
    var checks: [Check] { get }
}

/// The app's tabs, in its order.
enum AppTab: String, Hashable, CaseIterable { case home, calendar, library, downloads, more }

struct ShowRoute: Hashable {
    var id: UInt64
    var device: LibraryDevice
    var deleting = false
}

/// A show to get episodes of: one in the library, or only its name.
struct GetRoute: Hashable {
    var id: UInt64?
    var title: String
    var hue: Double
    var total: UInt32
}

struct SectionRoute: Hashable {
    var section: MoreSection
    /// The setting a search landed on; it glows when its section opens.
    var lit: String?
}

/// A line said over the page for a moment, with a way back when there is one.
struct Notice: Identifiable {
    let id = UUID()
    var text: String
    var undo: (() -> Void)?
}

/// Every setting under More, with the defaults the app ships.
struct Prefs {
    var anilist = true
    var mal = false
    var unsent = 3
    var limitOn = false
    var limitGB = 18.0
    var wifiOnly = true
    var notifications = false
    var rollBig = false
    var rollAhead = 12.0
    var rollOver = 26.0
    var rollDelete = true
    var rollKeep = 1.0
    var streamQuality = 0
    var subs = Subs()
    var appIcon = 0
    /// -1 is the phone's own.
    var language = -1
    var nightly = false
    var backupPrivate = false
    var cachedImages = 318
}

struct Subs: Equatable {
    var scale = 1.0
    var position = 100.0
    var styled = 1
    var font = "Noto Sans"
    var bold = false
    var colour = "#ffffff"
    var outline = "1.65"
    var outlineColour = "#000000"
    var shadow = "0"
    var box = 0.0
}

@Observable
final class Store {
    let source: any LibrarySource

    // Where the app is.
    var tab: AppTab = .home
    var paths: [AppTab: NavigationPath] = [:]
    var notice: Notice?

    // The two libraries, and which one each page reads.
    private(set) var libraries: [LibraryDevice: [Series]]
    private(set) var computer: String?
    var libraryDevice: LibraryDevice = .phone
    var calendarDevice: LibraryDevice = .phone
    private(set) var defaultDevice: LibraryDevice = .phone

    var lists: [UInt64: ListEntry]
    var torrents: [Torrent]
    var subscriptions: [Subscription]
    var activity: [LogLine]
    var sourceLists: [SourceList]
    var endpoints: [Endpoint]
    var checks: [Check] = []
    var dismissedAiring: Set<UInt64> = []
    var plannedAiring: Set<UInt64> = []

    var look = Look()
    var prefs = Prefs()

    init(source: any LibrarySource) {
        self.source = source
        libraries = [.phone: source.series(on: .phone), .computer: source.series(on: .computer)]
        computer = source.computerName
        lists = source.lists
        torrents = source.torrents
        subscriptions = source.subscriptions
        activity = source.activity
        sourceLists = source.sourceLists
        endpoints = source.endpoints
        readLaunchArguments()
    }

    private func readLaunchArguments() {
        let d = UserDefaults.standard
        if let p = Palette.all.first(where: { $0.id == d.string(forKey: "palette") }) {
            look.pick(p)
            look.mode = p.dark ? 0 : 1
        }
        if let t = d.string(forKey: "tab").flatMap(AppTab.init) { tab = t }
        if d.bool(forKey: "computerDefault") { useComputerAsDefault = true }
        if let s = d.string(forKey: "section").flatMap(MoreSection.init) {
            tab = .more
            paths[.more] = NavigationPath([SectionRoute(section: s)])
        }
        let show = d.integer(forKey: "show")
        if show > 0 {
            tab = .library
            paths[.library] = NavigationPath([ShowRoute(id: UInt64(show), device: defaultDevice)])
        }
    }

    func path(_ tab: AppTab) -> Binding<NavigationPath> {
        Binding(get: { self.paths[tab] ?? NavigationPath() }, set: { self.paths[tab] = $0 })
    }
    func say(_ text: String, undo: (() -> Void)? = nil) {
        withAnimation(.snappy) { notice = Notice(text: text, undo: undo) }
    }

    // MARK: Libraries

    /// Home, Library and Calendar all open on the picked library.
    var useComputerAsDefault: Bool {
        get { defaultDevice == .computer }
        set {
            defaultDevice = newValue && computer != nil ? .computer : .phone
            libraryDevice = defaultDevice
            calendarDevice = defaultDevice
            paths[.home] = nil
            paths[.library] = nil
            paths[.calendar] = nil
        }
    }
    func setComputer(_ address: String) {
        let name = address.split(separator: ":").first.map(String.init) ?? ""
        computer = name.isEmpty ? nil : name
        if computer == nil { useComputerAsDefault = false }
    }
    var devices: [LibraryDevice] { computer == nil ? [.phone] : [.phone, .computer] }
    func name(_ d: LibraryDevice) -> String { d == .phone ? "This phone" : computer ?? "Your computer" }

    func series(_ d: LibraryDevice) -> [Series] { libraries[d] ?? [] }
    func show(_ id: UInt64, on d: LibraryDevice) -> Series? { series(d).first { $0.id == id } }
    var known: [Series] { series(.phone) + series(.computer).filter { s in !series(.phone).contains { $0.id == s.id } } }

    func search(_ d: LibraryDevice, _ query: String) -> [Series] {
        let q = query.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return series(d) }
        return series(d).filter { s in
            [s.title, s.titles.romaji, s.titles.english].contains { $0?.localizedCaseInsensitiveContains(q) == true }
        }
    }

    // MARK: Home

    var now: Int64 { Int64(Date().timeIntervalSince1970) }
    /// The next episode of each show, soonest first.
    var coming: [(Series, Airing)] {
        series(defaultDevice).compactMap { s in s.nextAiring.map { (s, $0) } }.filter { $0.1.at > now }.sorted { $0.1.at < $1.1.at }
    }
    var recentlyWatched: [Series] {
        Array(series(defaultDevice).filter { ($0.progress ?? 0) > 0 }.sorted { $0.latestActivityAt > $1.latestActivityAt }.prefix(6))
    }
    var recentlyDownloaded: [Series] {
        Array(series(defaultDevice).filter { $0.episodesOnDisk > 0 }.sorted { $0.addedAt > $1.addedAt }.prefix(6))
    }
    /// The last episode of each show that is out, newest first.
    var released: [(Series, Airing)] {
        series(defaultDevice).compactMap { s in
            s.episodes.last { ($0.airedAt ?? .max) <= now }.map { (s, Airing(episode: UInt32($0.number), season: 1, at: $0.airedAt!)) }
        }.sorted { $0.1.at > $1.1.at }
    }

    // MARK: Calendar

    /// What airs on a day, from two days back to a week ahead.
    func airing(on day: Date, _ d: LibraryDevice) -> [(Series, Episode)] {
        series(d).flatMap { s in s.episodes.map { (s, $0) } }
            .filter { Calendar.current.isDate(Date(timeIntervalSince1970: TimeInterval($0.1.airedAt ?? 0)), inSameDayAs: day) && $0.0.nextAiring != nil }
            .sorted { $0.1.airedAt! < $1.1.airedAt! }
    }
    var airingShows: [AiringShow] { source.airing.filter { !dismissedAiring.contains($0.id) } }
    func isListed(_ a: AiringShow) -> Bool { plannedAiring.contains(a.id) || (a.owned.map { lists[$0]?.status != nil } ?? false) }

    // MARK: Lists and episodes

    func setStatus(_ id: UInt64, _ s: ListStatus) { lists[id, default: ListEntry()].status = s }

    /// Marks everything up to an episode watched, or unwatched from it on.
    func mark(_ id: UInt64, episode n: Double, watched: Bool) {
        edit(id) { s in
            for i in s.episodes.indices {
                if watched, s.episodes[i].number <= n { s.episodes[i].watched = true }
                if !watched, s.episodes[i].number >= n { s.episodes[i].watched = false }
            }
            s.progress = UInt32(s.episodes.filter(\.watched).count)
        }
    }
    func deleteFiles(_ id: UInt64, _ keys: Set<String>) {
        edit(id, on: [.phone]) { s in
            for i in s.episodes.indices where keys.contains(s.episodes[i].key) { s.episodes[i].file = nil }
            s.episodesOnDisk = UInt64(s.episodes.filter { $0.file != nil }.count)
        }
    }
    private func edit(_ id: UInt64, on devices: [LibraryDevice] = LibraryDevice.allCases, _ change: (inout Series) -> Void) {
        for d in devices {
            if let i = libraries[d]?.firstIndex(where: { $0.id == id }) { change(&libraries[d]![i]) }
        }
    }

    var watchedOnPhone: Int { series(.phone).flatMap(\.episodes).filter { $0.file != nil && $0.watched }.count }
    var unwatchedOnPhone: Int { series(.phone).flatMap(\.episodes).filter { $0.file != nil && !$0.watched }.count }
    func size(episodes n: Int) -> String { Fmt.bytes(UInt64(n) * source.bytesPerEpisode) }
    func deleteWatched() {
        for s in series(.phone) { deleteFiles(s.id, Set(s.episodes.filter(\.watched).map(\.key))) }
    }

    // MARK: Downloads

    func openGet(_ route: GetRoute) {
        paths[.downloads] = NavigationPath([route])
        tab = .downloads
    }
    func openGet(_ s: Series) { openGet(GetRoute(id: s.id, title: s.title, hue: s.hue, total: s.totalEpisodes ?? 12)) }
    func openSection(_ s: MoreSection) {
        paths[.more] = NavigationPath([SectionRoute(section: s)])
        tab = .more
    }

    func setPaused(_ hash: String, _ paused: Bool) {
        if let i = torrents.firstIndex(where: { $0.hash == hash }) { torrents[i].state = paused ? "paused" : "downloading" }
    }
    func get(_ route: GetRoute, episodes: [UInt32]) {
        for n in episodes {
            torrents.append(Torrent(hash: UUID().uuidString, name: "\(route.title) - \(String(format: "%02d", n))", state: "downloading", progress: 0,
                                    size: 1_400_000_000, downloadSpeed: 2_400_000, addedOn: now, seriesId: route.id, episode: n))
        }
        paths[.downloads] = nil
        say("Getting \(Fmt.count(episodes.count, "episode")).")
    }
    /// A second of downloading, at each one's own speed.
    func tick() {
        for i in torrents.indices where torrents[i].state == "downloading" {
            torrents[i].progress += Double(torrents[i].downloadSpeed) / Double(torrents[i].size)
            guard torrents[i].progress >= 1 else { continue }
            torrents[i].progress = 1
            torrents[i].state = "completed"
            guard let id = torrents[i].seriesId, let n = torrents[i].episode else { continue }
            edit(id, on: [.phone]) { s in
                guard let e = s.episodes.firstIndex(where: { UInt32($0.number) == n }) else { return }
                s.episodes[e].file = s.id * 100 + UInt64(n)
                s.episodesOnDisk = UInt64(s.episodes.filter { $0.file != nil }.count)
            }
        }
    }
    func downloading(_ id: UInt64, _ episode: Double) -> Torrent? {
        torrents.first { $0.seriesId == id && $0.episode == UInt32(episode) && !$0.done }
    }
}

enum Fmt {
    private static var formatters: [String: DateFormatter] = [:]
    static func date(_ d: Date, _ f: String) -> String {
        if let made = formatters[f] { return made.string(from: d) }
        let df = DateFormatter()
        df.locale = Locale(identifier: "en_GB")
        df.dateFormat = f
        formatters[f] = df
        return df.string(from: d)
    }
    static func date(_ at: Int64, _ f: String) -> String { date(Date(timeIntervalSince1970: TimeInterval(at)), f) }
    static func span(_ s: Int64) -> String {
        let s = max(0, s), d = s / 86_400, h = (s % 86_400) / 3_600, m = (s % 3_600) / 60
        return d > 0 ? "\(d)d \(h)h" : h > 0 ? "\(h)h \(m)m" : "\(m)m \(s % 60)s"
    }
    static func ago(_ s: Int64) -> String {
        s < 60 ? "just now" : s < 3_600 ? "\(s / 60) min ago" : s < 86_400 ? "\(s / 3_600)h ago" : "\(s / 86_400)d ago"
    }
    /// "Today 20:00", "Tomorrow 17:30", "Thu 24 Dec 18:00".
    static func when(_ at: Int64) -> String {
        let d = Date(timeIntervalSince1970: TimeInterval(at)), cal = Calendar.current
        let day = cal.isDateInToday(d) ? "Today" : cal.isDateInTomorrow(d) ? "Tomorrow" : cal.isDateInYesterday(d) ? "Yesterday" : date(d, "EEE d MMM")
        return "\(day) \(date(d, "HH:mm"))"
    }
    static func count(_ n: Int, _ word: String) -> String { n == 1 ? "1 \(word)" : "\(n) \(word)s" }
    static func bytes(_ b: UInt64) -> String {
        b >= 1_000_000_000 ? String(format: "%.1f GB", Double(b) / 1e9) : "\(b / 1_000_000) MB"
    }
    static func code(_ n: UInt32) -> String { String(format: "S01E%02d", n) }
    static func initials(_ title: String) -> String {
        title.split(separator: " ").filter { !["the", "a", "of", "and", "to"].contains($0.lowercased()) }.prefix(2).compactMap(\.first).map(String.init).joined()
    }
}
