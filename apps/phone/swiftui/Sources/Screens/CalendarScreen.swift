import SwiftUI

struct CalendarScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var pick = 0
    @State private var airingView = false

    private let offsets = Array(-2...7)
    private func date(_ o: Int) -> Date { Calendar.current.date(byAdding: .day, value: o, to: Calendar.current.startOfDay(for: Date()))! }

    var body: some View {
        let device = store.calendarDevice
        let week = (0...7).flatMap { store.airing(on: date($0), device) }.filter { ($0.1.airedAt ?? 0) > store.now && ($0.1.airedAt ?? 0) < store.now + 7 * 86_400 }.count
        Page {
            if !airingView { PageNote(week == 0 ? "Nothing airs this week" : "\(Fmt.count(week, "episode")) in the next 7 days") }
            Segments(label: "Calendar", options: store.devices.map(store.name) + ["Airing now"], picked: Binding(
                get: { airingView ? store.devices.count : device.rawValue },
                set: { i in
                    airingView = i == store.devices.count
                    if let d = LibraryDevice(rawValue: i), !airingView { store.calendarDevice = d }
                }))
            if airingView {
                AiringNow()
            } else {
                strip(device)
                agenda(device)
            }
        }
        .navigationTitle("Calendar")
    }

    private func strip(_ device: LibraryDevice) -> some View {
        ScrollViewReader { reader in
            Sideways {
                GlassEffectContainer(spacing: 8) {
                    HStack(spacing: 8) {
                        ForEach(offsets, id: \.self) { o in
                            let n = store.airing(on: date(o), device).count
                            Button { withAnimation(.snappy) { pick = o } } label: { pill(o, n) }
                                .buttonStyle(.plain).id(o)
                                .accessibilityLabel("\(Fmt.date(date(o), "EEEE d MMMM")), \(n == 0 ? "Nothing" : Fmt.count(n, "episode"))")
                                .accessibilityAddTraits(pick == o ? .isSelected : [])
                        }
                    }
                }
            }
            .onAppear { reader.scrollTo(max(pick - 1, -2), anchor: .leading) }
        }
    }

    private func pill(_ o: Int, _ n: Int) -> some View {
        VStack(spacing: 4) {
            Text(o == 0 ? "Today" : Fmt.date(date(o), "EEE")).font(.small)
            Text(Fmt.date(date(o), "d")).font(.large)
            HStack(spacing: 3) { ForEach(0..<min(n, 4), id: \.self) { _ in Circle().frame(width: 4, height: 4) } }.frame(height: 4)
        }
        .foregroundStyle(pick == o ? pal.onAccent : o < 0 ? pal.dim : pal.text)
        .padding(.horizontal, 10).padding(.vertical, 10).frame(minWidth: 56)
        .contentShape(.rect)
        .glassEffect(pick == o ? .regular.tint(pal.accent).interactive() : .regular.interactive(), in: .rect(cornerRadius: 18, style: .continuous))
    }

    @ViewBuilder private func agenda(_ device: LibraryDevice) -> some View {
        let items = store.airing(on: date(pick), device)
        let full = Fmt.date(date(pick), "EEEE d MMMM")
        SectionHead(title: ["-1": "Yesterday", "0": "Today", "1": "Tomorrow"]["\(pick)"] ?? Fmt.date(date(pick), "EEEE"),
                    note: items.isEmpty ? full : "\(full), \(Fmt.count(items.count, "episode"))")
        if items.isEmpty {
            Text(["-2": "Nothing aired that day.", "-1": "Nothing aired yesterday.", "0": "Nothing airs today.", "1": "Nothing airs tomorrow."]["\(pick)"] ?? "Nothing airs that day.")
                .foregroundStyle(pal.dim)
            if let next = offsets.first(where: { $0 > pick && !store.airing(on: date($0), device).isEmpty }) {
                Act("Next airing: \(Fmt.date(date(next), "EEEE"))") { withAnimation(.snappy) { pick = next } }
            }
        }
        VStack(spacing: 0) {
            ForEach(items, id: \.1.key) { s, e in
                let at = e.airedAt ?? 0
                AirRow(series: s, device: device, episode: "Episode \(Int(e.number))", when: Fmt.date(at, "HH:mm")) {
                    if at > store.now {
                        Text(Fmt.span(at - store.now)).font(.figure).foregroundStyle(pal.accentInk)
                    } else if e.file != nil {
                        Text(device == .phone ? "On the phone" : "On your computer").font(.small).foregroundStyle(pal.dim)
                    } else {
                        Act("Get", icon: "arrow.down.circle") { store.openGet(s) }
                    }
                }
            }
        }
    }
}

/// What is on air, in the library or not: a season, then everything, your lists or this phone.
struct AiringNow: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var season = 0
    @State private var filter = 0
    @State private var open: AiringShow?

    var body: some View {
        let all = store.airingShows.filter { $0.nextSeason == (season == 1) }
        let listed = all.filter(store.isListed), owned = all.filter { $0.owned != nil }
        let shown = [all, listed, owned][filter]
        let out = shown.filter(\.outNow)
        Segments(label: "Season", options: ["This season", "Next season"], picked: $season)
        Sideways {
            ForEach(Array(["Everything \(all.count)", "On my lists \(listed.count)", "On this phone \(owned.count)"].enumerated()), id: \.offset) { i, name in
                Chip(label: name, selected: filter == i) { withAnimation(.snappy) { filter = i } }
            }
        }
        if !out.isEmpty {
            SectionHead(title: "Out now", note: "The last two days")
            Sideways(spacing: 12) { ForEach(out) { a in tile(a).frame(width: 116) } }
        }
        if shown.isEmpty, filter > 0 {
            EmptyNote(title: filter == 1 ? "Nothing on air is on your lists" : "Nothing on air is on this phone",
                      text: filter == 1 ? "Plan to watch on a show puts it on your list." : "Get episodes on a show downloads it here.")
        } else {
            SectionHead(title: season == 0 ? "This season" : "Next season", count: "\(shown.count)")
            TileGrid { ForEach(shown) { tile($0) } }
        }
        Color.clear.frame(height: 0).sheet(item: $open) { AiringSheet(show: $0) }
    }

    private func tile(_ a: AiringShow) -> some View {
        let s = a.owned.flatMap { store.show($0, on: .phone) }
        return Button { open = a } label: {
            Tile(title: a.title, hue: a.hue, badge: s?.nextAiring.map { Fmt.code($0.episode) } ?? "",
                 line: s?.nextAiring.map { Fmt.span($0.at - store.now) } ?? a.ledger, soon: s != nil)
        }
        .buttonStyle(.plain)
    }
}

struct AiringSheet: View {
    @Environment(Store.self) var store
    @Environment(\.dismiss) var dismiss
    let show: AiringShow
    var body: some View {
        let listed = store.isListed(show)
        Page {
            if !listed {
                Act("Plan to watch", icon: "bookmark", .primary, wide: true) {
                    store.plannedAiring.insert(show.id)
                    dismiss()
                    store.say("\(show.title) is going on Planning.")
                }
            }
            Act(show.owned == nil ? "Get episodes" : "Get more episodes", icon: "arrow.down.circle", listed ? .primary : .plain, wide: true) {
                dismiss()
                store.openGet(GetRoute(id: show.owned, title: show.title, hue: show.hue, total: show.total))
            }
            Act("Not interested", icon: "xmark", wide: true) {
                store.dismissedAiring.insert(show.id)
                dismiss()
                store.say("\(show.title) is marked not interested.") { store.dismissedAiring.remove(show.id) }
            }
        }
        .sheetBar(show.title)
    }
}
