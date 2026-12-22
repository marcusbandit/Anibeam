import SwiftUI

struct HomeScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var feedSort = 0

    private var device: LibraryDevice { store.defaultDevice }

    var body: some View {
        let coming = store.coming
        Page {
            PageNote(device == .phone ? "On this phone, \(Fmt.count(store.series(.phone).count, "show"))" : "\(store.name(device)), synced 3h ago")
            if let (s, a) = coming.first { NextUp(series: s, airing: a, device: device) }
            if !coming.isEmpty { after(Array(coming.dropFirst().prefix(4))) }
            shelf("Recently watched", store.recentlyWatched) { Fmt.ago(store.now - $0.latestActivityAt) }
            shelf("Recently downloaded", store.recentlyDownloaded) { Fmt.ago(store.now - $0.addedAt) }
            if !store.released.isEmpty { feed }
            if store.series(device).isEmpty {
                EmptyNote(title: "Nothing on this phone yet", text: "Shows you download here, and what airs for them, show up on Home. Find one in Downloads.")
            }
        }
        .navigationTitle("Home")
    }

    private func after(_ rest: [(Series, Airing)]) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Flow(alignment: .bottom) {
                SectionHead(title: "After that", note: rest.isEmpty ? "Nothing in the next week." : "")
                Spacer(minLength: 0)
                Act("Calendar", icon: "calendar") { store.tab = .calendar }
            }
            ForEach(rest, id: \.0.id) { s, a in
                AirRow(series: s, device: device, episode: "Episode \(a.episode)", when: Fmt.when(a.at))
            }
        }
    }

    @ViewBuilder private func shelf(_ title: String, _ items: [Series], line: @escaping (Series) -> String) -> some View {
        if !items.isEmpty {
            SectionHead(title: title, count: "\(items.count)")
            Sideways(spacing: 12) {
                ForEach(items) { SeriesTile(series: $0, device: device, line: line($0), width: 116) }
            }
        }
    }

    /// The feed's two sorts: what came out, newest first, and what is next, soonest first.
    @ViewBuilder private var feed: some View {
        let week = store.now - 7 * 86_400
        let out = store.released, coming = store.coming
        let fresh = out.filter { $0.1.at > week }
        SectionHead(title: "Feed", note: feedSort == 0
            ? (fresh.isEmpty ? "Nothing new this week." : "\(Fmt.count(fresh.count, "new episode")) this week.")
            : coming.first.map { "Next: \($0.0.title) in \(Fmt.span($0.1.at - store.now))" } ?? "Nothing scheduled yet.")
        Segments(label: "Feed", options: ["Recently released", "Coming soon"], picked: $feedSort)
        if feedSort == 0 {
            block("This week", fresh) { "aired \(Fmt.ago(store.now - $0))" }
            block("Earlier", out.filter { $0.1.at <= week }) { "aired \(Fmt.ago(store.now - $0))" }
        } else {
            block("This week", coming.filter { $0.1.at < store.now + 7 * 86_400 }, soon: true) { Fmt.span($0 - store.now) }
        }
    }
    @ViewBuilder private func block(_ title: String, _ items: [(Series, Airing)], soon: Bool = false, line: @escaping (Int64) -> String) -> some View {
        if !items.isEmpty {
            HStack(spacing: 8) {
                Text(title).font(.heading)
                Text("\(items.count)").font(.figure).foregroundStyle(pal.dim)
            }
            Sideways(spacing: 12) {
                ForEach(items, id: \.0.id) { s, a in
                    SeriesTile(series: s, device: device, badge: Fmt.code(a.episode), line: line(a.at), soon: soon, width: 116)
                }
            }
        }
    }
}

/// The next episode to air, in glass over its own poster's colours.
struct NextUp: View {
    @Environment(\.pal) var pal
    @Environment(\.dynamicTypeSize) var type
    let series: Series
    let airing: Airing
    let device: LibraryDevice
    var body: some View {
        NavigationLink(value: ShowRoute(id: series.id, device: device)) {
            Flow(spacing: 16) {
                Poster(title: series.title, hue: series.hue).frame(width: 104)
                VStack(alignment: .leading, spacing: 6) {
                    Text("Next to air").font(.small).foregroundStyle(pal.dim)
                    Text(series.title).font(.section).foregroundStyle(pal.text).lineLimit(type.isAccessibilitySize ? 5 : 3)
                    Text("\(Fmt.code(airing.episode))  \(Fmt.when(airing.at))").font(.figure).foregroundStyle(pal.dim)
                    TimelineView(.everyMinute) { t in
                        Text(Fmt.span(airing.at - Int64(t.date.timeIntervalSince1970))).font(.figureLarge).foregroundStyle(pal.accentInk)
                    }
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(14)
            .background {
                LinearGradient(colors: [Color(hue: series.hue, saturation: 0.55, brightness: pal.dark ? 0.5 : 0.9).opacity(pal.dark ? 0.45 : 0.35), .clear],
                               startPoint: .topLeading, endPoint: .bottomTrailing)
                    .clipShape(.rect(cornerRadius: 26, style: .continuous))
            }
            .glassEffect(.regular.interactive(), in: .rect(cornerRadius: 26, style: .continuous))
        }
        .buttonStyle(.plain)
    }
}

/// One airing: the poster, the show, its episode and when.
struct AirRow<Trail: View>: View {
    @Environment(\.pal) var pal
    let series: Series
    let device: LibraryDevice
    let episode: String
    let when: String
    @ViewBuilder var trail: Trail
    var body: some View {
        VStack(spacing: 0) {
            Flow(spacing: 12) {
                NavigationLink(value: ShowRoute(id: series.id, device: device)) {
                    HStack(spacing: 14) {
                        Poster(title: series.title, hue: series.hue, radius: 8).frame(width: 44)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(series.title).font(.heading).foregroundStyle(pal.text)
                            Text("\(episode), \(when)").font(.figure).foregroundStyle(pal.dim)
                        }
                        .multilineTextAlignment(.leading)
                        Spacer(minLength: 0)
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                trail
            }
            .padding(.vertical, 9)
            Rule()
        }
    }
}
extension AirRow where Trail == EmptyView {
    init(series: Series, device: LibraryDevice, episode: String, when: String) {
        self.init(series: series, device: device, episode: episode, when: when) { EmptyView() }
    }
}
