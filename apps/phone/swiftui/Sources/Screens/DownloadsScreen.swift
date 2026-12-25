import SwiftUI

struct DownloadsScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var query = ""
    @State private var lens = 0
    @State private var deleting = false

    var body: some View {
        let words = query.trimmingCharacters(in: .whitespaces)
        Page {
            PageNote(store.prefs.wifiOnly ? "Wi-Fi only" : "Wi-Fi and mobile data")
            if words.isEmpty {
                figures
                sources
                queue
                disk
                lenses
            } else {
                suggestions(words)
            }
        }
        .navigationTitle("Downloads")
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "A show, or a release name")
        .confirmationDialog("Delete watched", isPresented: $deleting, titleVisibility: .visible) {
            Button("Delete \(Fmt.count(store.watchedOnPhone, "watched episode"))", role: .destructive) { withAnimation(.snappy) { store.deleteWatched() } }
        } message: { Text("Files and subtitles are deleted from this phone for good.") }
    }

    private var figures: some View {
        let moving = store.torrents.filter { $0.state == "downloading" }
        return Flow(spacing: 32, alignment: .top) {
            if !moving.isEmpty {
                Stat(value: "\(Fmt.rate(moving.map(\.downloadSpeed).reduce(0, +)))", caption: "\(moving.count) downloading")
            }
            Stat(value: store.source.freeOnPhone, caption: "free on the phone")
        }
    }

    @ViewBuilder private var sources: some View {
        let on = store.endpoints.filter(\.installed)
        if !on.isEmpty {
            Sideways {
                ForEach(on) { e in
                    Chip(label: e.name, icon: e.enabled ? "dot.radiowaves.up.forward" : "pause") { store.openSection(.sources) }.opacity(e.enabled ? 1 : 0.6)
                }
            }
            .accessibilityElement(children: .contain).accessibilityLabel("Sources")
        }
    }

    // MARK: Queue

    @ViewBuilder private var queue: some View {
        let active = store.torrents.filter { !$0.done }, done = store.torrents.filter(\.done)
        if !active.isEmpty {
            SectionHead(title: "Downloading", note: active.count == 1 ? "1 episode" : "\(active.count) downloads")
            ForEach(active) { DownloadCard(torrent: $0) }
        }
        if !done.isEmpty {
            SectionHead(title: "Finished", note: "\(Fmt.count(done.count, "download")), in your library")
            VStack(spacing: 0) { ForEach(done) { finished($0) } }
        }
        if active.isEmpty, done.isEmpty { Text("Nothing downloading.").foregroundStyle(pal.dim) }
    }

    private func finished(_ t: Torrent) -> some View {
        let s = t.seriesId.flatMap { store.show($0, on: .phone) }
        return VStack(spacing: 0) {
            HStack(spacing: 14) {
                Poster(title: s?.title ?? t.name, hue: s?.hue ?? 0.6, radius: 8).frame(width: 40)
                VStack(alignment: .leading, spacing: 4) {
                    Text(s?.title ?? t.name).font(.heading)
                    Text("Episode \(t.episode ?? 0), \(Fmt.bytes(t.size))").font(.figure).foregroundStyle(pal.dim)
                }
                Spacer(minLength: 0)
                IconAct(label: "Clear \(t.name)", icon: "checkmark", ink: pal.ok) { withAnimation(.snappy) { store.torrents.removeAll { $0.hash == t.hash } } }
            }
            .padding(.vertical, 9)
            Rule()
        }
    }

    @ViewBuilder private var disk: some View {
        let seen = store.watchedOnPhone, unseen = store.unwatchedOnPhone
        if seen + unseen > 0 {
            SectionHead(title: "On this phone", note: "\(store.size(episodes: seen + unseen)) used, \(store.source.freeOnPhone) free")
            GeometryReader { g in
                HStack(spacing: 2) {
                    Rectangle().fill(pal.ok).frame(width: g.size.width * Double(seen) / Double(seen + unseen))
                    Rectangle().fill(pal.accentInk)
                }
            }
            .frame(height: 12).clipShape(.capsule).accessibilityHidden(true)
            Flow(spacing: 20) {
                key(pal.ok, "Watched", store.size(episodes: seen))
                key(pal.accentInk, "Not watched", store.size(episodes: unseen))
            }
            Act("Delete watched", icon: "trash") { deleting = true }.disabled(seen == 0)
        }
    }
    private func key(_ ink: Color, _ label: String, _ value: String) -> some View {
        HStack(spacing: 7) {
            Circle().fill(ink).frame(width: 9, height: 9)
            Text(label).font(.small).foregroundStyle(pal.dim)
            Text(value).font(.figure)
        }
        .accessibilityElement(children: .combine)
    }

    // MARK: What to get

    @ViewBuilder private var lenses: some View {
        let phone = store.series(.phone), now = store.now
        let listed = phone.filter { [.watching, .planning].contains(store.lists[$0.id]?.status) }
        let gaps = phone.filter { gap($0) > 0 }
        let airing = store.series(.phone).filter { $0.nextAiring != nil }.sorted { $0.nextAiring!.at < $1.nextAiring!.at }
        let following = phone.filter { s in store.subscriptions.contains { $0.seriesId == s.id } }
        let downloaded = phone.filter { s in store.torrents.contains { $0.seriesId == s.id && $0.done } }
        let sets = [("Your list", listed, "Watching and Planning on your list. Open one to get its episodes."),
                    ("Gaps", gaps, "Aired episodes not on this phone. Open a show to search for them."),
                    ("Airing", airing, "New episodes still to come, the soonest first."),
                    ("Following", following, "Subscriptions: new episodes download automatically. Open one to stop following."),
                    ("Downloaded", downloaded, "What this phone downloaded, a show at a time.")]
        let empty = ["Nothing on your list yet. Search a show above and add it.", "No gaps: every show you have started has its aired episodes here.",
                     "Nothing on this phone is airing.", "No subscriptions yet. Open a show and turn on Follow.", "Nothing downloaded yet."]
        SectionHead(title: "What to get", note: sets[lens].2)
        Sideways {
            ForEach(sets.indices, id: \.self) { i in
                Chip(label: "\(sets[i].0) \(sets[i].1.count)", selected: lens == i) { withAnimation(.snappy) { lens = i } }
            }
        }
        if sets[lens].1.isEmpty { Text(empty[lens]).foregroundStyle(pal.dim) }
        TileGrid {
            ForEach(sets[lens].1) { s in
                let line = switch lens {
                case 0: store.lists[s.id]?.status == .planning ? "Planning" : "\(s.progress ?? 0) of \(s.totalEpisodes ?? 0)"
                case 1: "\(gap(s)) missing"
                case 4: "downloaded"
                default: s.nextAiring.map { Fmt.span($0.at - now) } ?? ""
                }
                NavigationLink(value: GetRoute(id: s.id, title: s.title, hue: s.hue, total: s.totalEpisodes ?? 12)) {
                    Tile(title: s.title, hue: s.hue, line: line, soon: lens == 2 || lens == 3)
                }
                .buttonStyle(.plain)
            }
        }
    }
    private func gap(_ s: Series) -> Int { s.episodes.filter { $0.file == nil && !$0.watched && ($0.airedAt ?? .max) <= store.now }.count }

    @ViewBuilder private func suggestions(_ words: String) -> some View {
        let found = store.known.filter { $0.title.localizedCaseInsensitiveContains(words) }
        SectionHead(title: "Shows", note: found.isEmpty ? "No show by that name." : "Tap a show to search sources.")
        if !found.isEmpty {
            Pane {
                ForEach(found) { s in
                    let here = store.show(s.id, on: .phone)
                    NavigationLink(value: GetRoute(id: s.id, title: s.title, hue: s.hue, total: s.totalEpisodes ?? 12)) {
                        HStack(spacing: 14) {
                            Poster(title: s.title, hue: s.hue, radius: 8).frame(width: 48)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(s.title).font(.heading)
                                Text(here == nil ? "TV, \(String(s.year ?? 0))" : here!.episodesOnDisk == 0 ? "In your library, none of \(s.totalEpisodes ?? 0) on this phone" : "In your library, \(here!.episodesOnDisk) of \(s.totalEpisodes ?? 0) on this phone")
                                    .font(.small).foregroundStyle(pal.dim)
                            }
                            .multilineTextAlignment(.leading)
                            Spacer(minLength: 0)
                            Image(systemName: "chevron.right").font(.small).foregroundStyle(pal.dim).accessibilityHidden(true)
                        }
                        .rowPadding().contentShape(.rect)
                    }
                    .buttonStyle(RowPress())
                }
            }
        }
    }
}

struct DownloadCard: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    let torrent: Torrent
    var body: some View {
        let s = torrent.seriesId.flatMap { store.show($0, on: .phone) }
        let left = Double(torrent.size) * (1 - torrent.progress) / Double(max(torrent.downloadSpeed, 1))
        Flow(spacing: 14) {
            HStack(spacing: 14) {
                Poster(title: s?.title ?? torrent.name, hue: s?.hue ?? 0.6, radius: 10).frame(width: 56)
                VStack(alignment: .leading, spacing: 6) {
                    Text(s?.title ?? torrent.name).font(.heading).lineLimit(2)
                    HStack(spacing: 8) {
                        Text("\(Int(torrent.progress * 100))%").font(.figure).monospacedDigit().accessibilityIdentifier("percent-\(torrent.hash)")
                        Text("\(torrent.paused ? "Paused" : "Downloading"), Episode \(torrent.episode ?? 0)").font(.small).foregroundStyle(pal.dim)
                    }
                    ProgressLine(share: torrent.progress, ink: torrent.paused ? pal.faint : pal.purple)
                    Text(torrent.paused ? amount : "\(Fmt.rate(torrent.downloadSpeed)), \(Fmt.span(Int64(left))) left").font(.figure).foregroundStyle(pal.dim)
                }
                Spacer(minLength: 0)
            }
            VStack(spacing: 8) {
                IconAct(label: torrent.paused ? "Resume" : "Pause", icon: torrent.paused ? "play.fill" : "pause.fill") {
                    withAnimation(.snappy) { store.setPaused(torrent.hash, !torrent.paused) }
                }
                .accessibilityHint(torrent.name).accessibilityIdentifier("toggle-\(torrent.hash)")
                IconAct(label: "Cancel", icon: "xmark", ink: pal.bad) { withAnimation(.snappy) { store.torrents.removeAll { $0.hash == torrent.hash } } }
                    .accessibilityHint(torrent.name)
            }
        }
        .padding(14)
        .background(pal.surface, in: .rect(cornerRadius: 22, style: .continuous))
    }
    private var amount: String { "\(Fmt.bytes(UInt64(Double(torrent.size) * torrent.progress))) of \(Fmt.bytes(torrent.size))" }
}

/// Where to get a show, and which of its episodes: pick a source, tap squares, get them.
struct GetScreen: View {
    @Environment(\.pal) var pal
    @Environment(\.dynamicTypeSize) var type
    @Environment(Store.self) var store
    let route: GetRoute
    @State private var source: String?
    @State private var picked: Set<UInt32> = []

    var body: some View {
        let show = route.id.flatMap { store.show($0, on: .phone) }
        let sources = store.endpoints.filter { $0.installed && $0.enabled }
        Page {
            Flow(spacing: 16, alignment: .bottom) {
                Poster(title: route.title, hue: route.hue).frame(width: 108)
                VStack(alignment: .leading, spacing: 6) {
                    Text(route.title).font(.section).fixedSize(horizontal: false, vertical: true)
                    if let show { Text("In your library, \(show.episodesOnDisk) of \(route.total) on this phone").font(.small).foregroundStyle(pal.dim) }
                }
            }
            if let i = store.subscriptions.firstIndex(where: { $0.seriesId == route.id && route.id != nil }) {
                SectionHead(title: "Following", note: "New episodes download by themselves.")
                Act("Stop following") {
                    let gone = store.subscriptions.remove(at: i)
                    store.say("Stopped following \(gone.name). Its episodes stay on this phone.") { store.subscriptions.append(gone) }
                }
            }
            SectionHead(title: "Where to get it", note: source == nil ? "Pick a source to see what it has." : "Nothing downloads until you say so.")
            if sources.isEmpty {
                EmptyNote(title: "No download sources yet", text: "Add a source list or a custom feed in More.")
                Act("Open More") { store.openSection(.sources) }
            } else {
                Pane {
                    ForEach(sources) { e in
                        PickRow(label: e.name, help: source == e.id ? Fmt.count(out(show), "release") : "Tap to search", picked: source == e.id) {
                            withAnimation(.snappy) { source = e.id }
                        }
                    }
                }
            }
            if source != nil { grid(show) }
        }
        .navigationTitle("").navigationBarTitleDisplayMode(.inline)
    }

    /// How many episodes are out: the library's own dates, or all of them when it has none.
    private func out(_ s: Series?) -> Int { s?.episodes.filter { ($0.airedAt ?? .max) <= store.now }.count ?? Int(route.total) }

    @ViewBuilder private func grid(_ s: Series?) -> some View {
        SectionHead(title: "What it has", note: "Tap single episodes.")
        LazyVGrid(columns: [GridItem(.adaptive(minimum: type.isAccessibilitySize ? 72 : 46), spacing: 8)], spacing: 8) {
            ForEach(1...max(out(s), 1), id: \.self) { i in
                let n = UInt32(i), on = picked.contains(n)
                let have = s?.episodes.first { UInt32($0.number) == n }?.file != nil || (route.id.map { store.downloading($0, Double(n)) != nil } ?? false)
                Button { if picked.remove(n) == nil { picked.insert(n) } } label: {
                    Text("\(i)").font(.heading).foregroundStyle(on ? pal.onAccent : have ? pal.dim : pal.text)
                        .frame(maxWidth: .infinity, minHeight: 46)
                        .background(on ? pal.accent : have ? .clear : pal.raised, in: .rect(cornerRadius: 12, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(pal.line))
                }
                .buttonStyle(.plain).disabled(have)
                .accessibilityLabel("Episode \(i)").accessibilityValue(have ? "On this phone" : "").accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        Act(picked.isEmpty ? "Pick episodes to get" : "Get \(Fmt.count(picked.count, "episode"))", icon: "arrow.down.circle", .primary, wide: true) {
            store.get(route, episodes: picked.sorted())
        }
        .disabled(picked.isEmpty)
    }
}

extension Fmt {
    static func rate(_ b: UInt64) -> String { String(format: "%.1f MB/s", Double(b) / 1_000_000) }
}
