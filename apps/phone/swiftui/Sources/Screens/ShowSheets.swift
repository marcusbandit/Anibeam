import SwiftUI

enum ShowSheet: String, Identifiable {
    case status, score, notes, fixes, dates, match
    var id: String { rawValue }
}

struct StatusSheet: View {
    @Environment(\.pal) var pal
    @Environment(\.dismiss) var dismiss
    @Environment(Store.self) var store
    let series: Series
    var body: some View {
        Page {
            PageNote("Change it on each list that is connected.")
            Pane {
                ForEach(ListStatus.allCases) { s in
                    PickRow(label: s.rawValue, picked: store.lists[series.id]?.status == s) {
                        store.setStatus(series.id, s)
                        dismiss()
                        store.say("Moved to \(s.rawValue).")
                    } lead: {
                        Image(systemName: s.icon).font(.strong).foregroundStyle(pal.dim).frame(width: 24).accessibilityHidden(true)
                    }
                }
            }
        }
        .sheetBar(series.title)
    }
}

struct ScoreSheet: View {
    @Environment(\.pal) var pal
    @Environment(\.dismiss) var dismiss
    @Environment(Store.self) var store
    let series: Series
    let had: Int?
    @State private var draft: Double

    init(series: Series, at score: Int?) {
        self.series = series
        had = score
        _draft = State(initialValue: Double(score ?? 80))
    }
    static func words(_ tenths: Int) -> String { String(format: "%.1f", Double(tenths) / 10) }

    var body: some View {
        Page {
            PageNote("Change it on each list that is connected.")
            HStack {
                IconAct(label: "Lower by 0.1", icon: "minus") { draft = max(0, draft - 1) }
                Spacer()
                Text(Self.words(Int(draft))).font(.custom("B612", size: 56, relativeTo: .largeTitle)).monospacedDigit()
                    .contentTransition(.numericText(value: draft)).animation(.snappy, value: draft)
                    .lineLimit(1).minimumScaleFactor(0.5)
                    .accessibilityHidden(true)
                Spacer()
                IconAct(label: "Raise by 0.1", icon: "plus") { draft = min(100, draft + 1) }
            }
            .padding(.vertical, 8)
            Slider(value: Binding(get: { draft }, set: { draft = $0.rounded() }), in: 0...100).tint(pal.accentInk)
                .accessibilityLabel("Your score").accessibilityValue(Self.words(Int(draft)))
            if had != nil {
                Act("Clear", .danger) {
                    store.lists[series.id]?.score = nil
                    dismiss()
                    store.say("Score cleared.")
                }
            }
        }
        .sheetBar(series.title, save: ("Save", Int(draft) != had, {
            store.lists[series.id, default: ListEntry()].score = Int(draft)
            store.say("Score saved.")
        }))
    }
}

struct NotesSheet: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    let series: Series
    let saved: String
    @State private var draft: String
    @FocusState private var typing: Bool
    private let limit = 2000

    init(series: Series, saved: String) {
        self.series = series
        self.saved = saved
        _draft = State(initialValue: saved)
    }

    var body: some View {
        let over = draft.count - limit
        Page {
            PageNote(series.title)
            TextEditor(text: $draft)
                .font(.input).foregroundStyle(pal.text).scrollContentBackground(.hidden).focused($typing)
                .frame(minHeight: 170).fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, 10).padding(.vertical, 6)
                .background(alignment: .topLeading) {
                    if draft.isEmpty {
                        Text("Where you left off, who recommended it, which release to get").font(.input).foregroundStyle(pal.dim)
                            .padding(.horizontal, 15).padding(.vertical, 14).accessibilityHidden(true)
                    }
                }
                .background(pal.raised, in: .rect(cornerRadius: 18, style: .continuous))
                .accessibilityLabel("Notes")
            Text(over > 0 ? "\(Fmt.count(over, "character")) over the limit" : sites).font(.small).foregroundStyle(over > 0 ? pal.bad : pal.dim)
        }
        .onAppear { typing = saved.isEmpty }
        .sheetBar("Notes", save: ("Save", draft != saved && over <= 0, {
            store.lists[series.id, default: ListEntry()].notes = draft
            store.say(draft.isEmpty ? "Clearing your notes." : sites)
        }))
    }

    private var sites: String {
        switch (store.prefs.anilist, store.prefs.mal) {
        case (true, true): "Saved to AniList and MyAnimeList."
        case (true, false): "Saved to AniList."
        case (false, true): "Saved to MyAnimeList."
        case (false, false): "Kept on this phone until you connect AniList or MyAnimeList."
        }
    }
}

struct FixesSheet: View {
    @Environment(\.dismiss) var dismiss
    @Environment(Store.self) var store
    let series: Series
    let open: (ShowSheet) -> Void
    var body: some View {
        Page {
            PageNote(series.title)
            Pane {
                ActionRow(label: "Episodes and dates") { open(.dates) }
                ActionRow(label: "Match") { open(.match) }
                ActionRow(label: "Rescan folder", icon: "arrow.clockwise") {
                    dismiss()
                    store.say("Rescan started.")
                }
            }
        }
        .sheetBar("Fixes")
    }
}

/// Dates set by hand over what the lists say.
struct DatesSheet: View {
    @Environment(\.pal) var pal
    @Environment(\.dynamicTypeSize) var type
    @Environment(Store.self) var store
    let series: Series
    @State private var picked: Double?
    @State private var day = Date()
    @State private var set: [Double: Date] = [:]

    var body: some View {
        Page {
            PageNote(set.isEmpty ? "Tap an episode to date it." : "\(set.count) set by you")
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: type.isAccessibilitySize ? 2 : 4), spacing: 8) {
                ForEach(series.episodes) { e in
                    let mine = set[e.number], on = picked == e.number
                    Button {
                        day = mine ?? Date(timeIntervalSince1970: TimeInterval(e.airedAt ?? store.now))
                        picked = e.number
                    } label: {
                        VStack(spacing: 2) {
                            Text("\(Int(e.number))").font(.heading)
                            Text(mine.map { Fmt.date($0, "d MMM") } ?? Fmt.date(e.airedAt ?? 0, "d MMM")).font(.figure)
                        }
                        .foregroundStyle(on ? pal.onAccent : pal.text)
                        .frame(maxWidth: .infinity, minHeight: 60)
                        .background(on ? pal.accent : pal.raised, in: .rect(cornerRadius: 14, style: .continuous))
                        .overlay { if mine != nil, !on { RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(pal.ok, lineWidth: 2) } }
                    }
                    .buttonStyle(.plain).accessibilityLabel("Episode \(Int(e.number))").accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            if let n = picked {
                DatePicker("Episode \(Int(n))", selection: $day, displayedComponents: .date).font(.strong)
                Flow(spacing: 10) {
                    Act("Set date", .primary) { set[n] = day; picked = nil }
                    if set[n] != nil { Act("Clear date", .danger) { set[n] = nil; picked = nil } }
                }
            }
        }
        .sheetBar("Episodes and dates", tall: true, save: ("Save", !set.isEmpty, { store.say("Saved.") }))
    }
}

struct MatchSheet: View {
    @Environment(\.pal) var pal
    @Environment(\.dismiss) var dismiss
    @Environment(Store.self) var store
    let series: Series
    @State private var query = ""

    var body: some View {
        let found = query.count < 2 ? [] : store.known.filter { $0.title.localizedCaseInsensitiveContains(query) }
        Page {
            PageNote("Matched on AniList")
            Field(label: "Search AniList", text: $query)
            if query.count < 2 {
                Text("Type at least two letters to search AniList.").font(.small).foregroundStyle(pal.dim)
            } else if found.isEmpty {
                Text("No titles found on AniList.").font(.small).foregroundStyle(pal.dim)
            } else {
                Pane {
                    ForEach(found) { s in
                        PickRow(label: s.title, help: "\(s.format ?? "TV"), \(String(s.year ?? 0))", picked: s.id == series.id) {
                            dismiss()
                            store.say("Matched to \(s.title).")
                        } lead: { Poster(title: s.title, hue: s.hue, radius: 6).frame(width: 34) }
                    }
                }
            }
            Act("Refresh info", icon: "arrow.clockwise") { dismiss(); store.say("Refreshing \(series.title).") }
        }
        .sheetBar("Match", tall: true)
    }
}
