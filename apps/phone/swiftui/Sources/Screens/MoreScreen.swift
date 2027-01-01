import SwiftUI

/// The settings sections, in the app's order (apps/phone/ui/pages/more.slint).
enum MoreSection: String, CaseIterable, Identifiable {
    case accounts, downloads, streaming, subtitles, sources, connection, computer, icon, stats, data, appearance, language, activity, about
    var id: String { rawValue }

    var title: String {
        switch self {
        case .sources: "Source lists"
        case .computer: "Your computer"
        case .icon: "App icon"
        default: rawValue.capitalized
        }
    }
    var symbol: String {
        switch self {
        case .accounts: "person"
        case .downloads: "arrow.down.circle"
        case .streaming: "play"
        case .subtitles: "captions.bubble"
        case .sources: "globe"
        case .connection: "wifi"
        case .computer: "desktopcomputer"
        case .icon: "paintpalette"
        case .stats: "chart.pie"
        case .data: "archivebox"
        case .appearance: "slider.horizontal.3"
        case .language: "character.bubble"
        case .activity: "scroll"
        case .about: "info.circle"
        }
    }
}

/// What the settings search finds: a setting, where it lives, and the words that name it.
struct SettingHit: Identifiable {
    let section: MoreSection
    let label: String
    let words: String
    var id: String { label }

    static let all: [SettingHit] = [
        .init(section: .accounts, label: "AniList", words: "tracker sign in login account connect list progress"),
        .init(section: .accounts, label: "MyAnimeList", words: "mal tracker sign in login account connect list progress"),
        .init(section: .downloads, label: "Storage cap", words: "space disk limit gb full storage delete size"),
        .init(section: .downloads, label: "Only on Wi-Fi", words: "wifi wi-fi mobile data cellular network"),
        .init(section: .downloads, label: "Auto-enable for long shows", words: "rolling roll long show episodes ahead delete watched keep behind batch space"),
        .init(section: .downloads, label: "Notifications", words: "notification notify alert progress permission allow"),
        .init(section: .streaming, label: "Stream quality", words: "auto original 1080p 720p 480p convert data computer play"),
        .init(section: .sources, label: "Check source lists for updates", words: "refresh update repo endpoint"),
        .init(section: .sources, label: "Add a source list", words: "repo endpoint trust fingerprint address url"),
        .init(section: .sources, label: "Add one by hand", words: "custom endpoint feed rss torznab address site"),
        .init(section: .connection, label: "Check the connection", words: "network dns test https secure reach internet"),
        .init(section: .computer, label: "Address", words: "tailscale tailnet host address desktop library stream test save device"),
        .init(section: .computer, label: "Use as default library", words: "home library calendar follow open"),
        .init(section: .icon, label: "App icon", words: "icon launcher home screen logo dark line art"),
        .init(section: .stats, label: "Stats", words: "hours episodes genres studios seasons year watched recap busiest month history"),
        .init(section: .data, label: "Back up the library", words: "backup export file save copy move computer json private sign-ins"),
        .init(section: .data, label: "Restore from a backup", words: "restore import file load library merge"),
        .init(section: .data, label: "Image cache", words: "images posters banners clear storage space cache"),
        .init(section: .appearance, label: "Mode", words: "appearance theme dark light system accent colour color"),
        .init(section: .appearance, label: "Text size", words: "appearance font bigger smaller larger size words read"),
        .init(section: .subtitles, label: "Size", words: "subtitles captions size scale position lift bottom place"),
        .init(section: .subtitles, label: "Styled subtitles", words: "captions font colour color outline shadow box bold ass style reset"),
        .init(section: .language, label: "Language", words: "translation english locale"),
        .init(section: .activity, label: "Activity", words: "log events errors problems copy clear history what happened"),
        .init(section: .about, label: "What's new", words: "changelog patch notes changes update"),
        .init(section: .about, label: "Run setup again", words: "onboarding first run start over"),
        .init(section: .about, label: "Updates", words: "version build about stable nightly channel check"),
        .init(section: .about, label: "Ratings", words: "imdb credit scores ratings"),
        .init(section: .about, label: "TMDB", words: "themoviedb credit films movies"),
    ]
    static func find(_ query: String) -> [SettingHit] {
        let words = query.lowercased().split(separator: " ")
        let hits = all.filter { h in
            let hay = "\(h.label) \(h.words) \(h.section.title)".lowercased()
            return words.allSatisfy { hay.contains($0) }
        }
        let named = hits.filter { $0.label.localizedCaseInsensitiveContains(query) }
        return named + hits.filter { h in !named.contains { $0.id == h.id } }
    }
}

/// More: the index of sections with how each one stands, under a search over every setting.
struct MoreScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var query = ""

    var body: some View {
        let words = query.trimmingCharacters(in: .whitespaces)
        let hits = SettingHit.find(words)
        Page {
            PageNote("Settings")
            if words.isEmpty {
                Pane { ForEach(MoreSection.allCases) { index($0) } }
            } else if hits.isEmpty {
                EmptyNote(title: "Nothing matches", text: "Try keywords like storage, Wi-Fi, tracker, site, or computer.")
            } else {
                SectionHead(title: Fmt.count(hits.count, "setting"), note: "Tap one to go there")
                Pane {
                    ForEach(hits) { h in
                        NavigationLink(value: SectionRoute(section: h.section, lit: h.label)) { row(h.label, h.section.title) }.buttonStyle(RowPress())
                    }
                }
            }
        }
        .navigationTitle("More")
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Search settings")
    }

    private func index(_ s: MoreSection) -> some View {
        NavigationLink(value: SectionRoute(section: s)) { row(s.title, store.status(s), symbol: s.symbol) }
            .buttonStyle(RowPress()).accessibilityIdentifier("section-\(s.rawValue)")
    }

    private func row(_ label: String, _ help: String, symbol: String? = nil) -> some View {
        HStack(spacing: 14) {
            if let symbol { Image(systemName: symbol).font(.input).foregroundStyle(pal.accentInk).frame(width: 28).accessibilityHidden(true) }
            VStack(alignment: .leading, spacing: 2) {
                Text(label).font(.heading).foregroundStyle(pal.text)
                Text(help).font(.small).foregroundStyle(pal.dim)
            }
            .multilineTextAlignment(.leading)
            Spacer(minLength: 0)
            Image(systemName: "chevron.right").font(.small).foregroundStyle(pal.dim).accessibilityHidden(true)
        }
        .rowPadding().contentShape(.rect)
    }
}

extension Store {
    /// How a section stands right now.
    func status(_ s: MoreSection) -> String {
        switch s {
        case .accounts:
            return prefs.anilist && prefs.mal ? "Syncing to AniList and MAL" : prefs.anilist ? "Syncing to AniList" : prefs.mal ? "Syncing to MAL" : "No tracker connected"
        case .downloads:
            let cap = prefs.limitOn ? "capped at \(Int(prefs.limitGB)) GB" : "no cap"
            return "\(prefs.wifiOnly ? "Wi-Fi only" : "Wi-Fi and mobile data"), \(cap)"
        case .streaming:
            return prefs.streamQuality == 0 ? "Auto, 720p on mobile data or a relay" : prefs.streamQuality == 1 ? "The original file, every time" : "Converted to \(StreamingSection.qualities[prefs.streamQuality])"
        case .subtitles: return "Size, position, font, colors, and box"
        case .sources:
            let on = endpoints.filter { $0.installed && $0.enabled }.count
            if sourceLists.isEmpty { return on == 0 ? "No source list yet" : "\(Fmt.count(on, "source")) on" }
            return "\(Fmt.count(on, "source")) on, from \(Fmt.count(sourceLists.count, "list"))"
        case .connection: return checks.isEmpty ? "Not checked yet" : "All checks passed"
        case .computer: return computer == nil ? "Not connected yet" : useComputerAsDefault ? "\(name(.computer)), your default library" : "Synced 3h ago."
        case .icon: return IconSection.names[prefs.appIcon]
        case .stats: return source.stats.first.map { "\(Fmt.count($0.hours, "hour")) watched in \($0.year)" } ?? "A year of watching"
        case .data: return "Back up, restore, image cache"
        case .appearance: return ["Dark", "Light", "Follows the phone"][look.mode]
        case .language: return prefs.language < 0 ? "Same as the phone: English" : LanguageSection.names[prefs.language].0
        case .activity: return "What Anibeam did, newest first"
        case .about: return "Anibeam 0.1 (build 1)"
        }
    }
}

/// One section as its own page. It opens at its top, or at the setting a search landed on.
struct SectionScreen: View {
    @Environment(Store.self) var store
    let route: SectionRoute

    var body: some View {
        ScrollViewReader { reader in
            Page {
                PageNote(store.status(route.section))
                switch route.section {
                case .accounts: AccountsSection()
                case .downloads: DownloadsSection()
                case .streaming: StreamingSection()
                case .subtitles: SubtitlesSection()
                case .sources: SourcesSection()
                case .connection: ConnectionSection()
                case .computer: ComputerSection()
                case .icon: IconSection()
                case .stats: StatsSection()
                case .data: DataSection()
                case .appearance: AppearanceSection()
                case .language: LanguageSection()
                case .activity: ActivitySection()
                case .about: AboutSection()
                }
            }
            .environment(\.lit, route.lit)
            .task {
                guard let lit = route.lit, (try? await Task.sleep(for: .milliseconds(350))) != nil else { return }
                withAnimation(.snappy) { reader.scrollTo(lit, anchor: .center) }
            }
        }
        .navigationTitle(route.section.title)
        .navigationBarTitleDisplayMode(.large)
    }
}
