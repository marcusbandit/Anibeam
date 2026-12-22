import SwiftUI

/// The series page: head, what to do with it, episodes, characters, related, recommendations.
struct ShowScreen: View {
    @Environment(\.pal) var pal
    @Environment(\.dynamicTypeSize) var type
    @Environment(Store.self) var store
    let route: ShowRoute
    @State private var sheet: ShowSheet?
    @State private var deleting: Bool
    @State private var picked: Set<String> = []

    init(route: ShowRoute) {
        self.route = route
        _deleting = State(initialValue: route.deleting)
    }

    var body: some View {
        if let s = store.show(route.id, on: route.device) {
            Page {
                head(s)
                primary(s)
                chips(s)
                Text(s.synopsis).foregroundStyle(pal.dim).lineSpacing(3)
                episodes(s)
                people
                others(s)
            }
            .navigationTitle("").navigationBarTitleDisplayMode(.inline)
            .sheet(item: $sheet) { which in
                switch which {
                case .status: StatusSheet(series: s)
                case .score: ScoreSheet(series: s, at: store.lists[s.id]?.score)
                case .notes: NotesSheet(series: s, saved: store.lists[s.id]?.notes ?? "")
                case .fixes: FixesSheet(series: s) { sheet = $0 }
                case .dates: DatesSheet(series: s)
                case .match: MatchSheet(series: s)
                }
            }
        } else {
            EmptyNote(title: "That show is no longer in the library on this phone.").padding(18)
        }
    }

    private func head(_ s: Series) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            Flow(spacing: 16, alignment: .bottom) {
                Poster(title: s.title, hue: s.hue, radius: 14).frame(width: 128)
                VStack(alignment: .leading, spacing: 7) {
                    Text(s.title).font(.section).accessibilityAddTraits(.isHeader)
                    if let r = s.titles.romaji { Text(r).font(.normal).foregroundStyle(pal.dim) }
                    Text([s.format ?? "TV", "\(s.season ?? "") \(String(s.year ?? 0))", s.studio, Fmt.count(Int(s.totalEpisodes ?? 0), "episode"), s.status ?? ""].joined(separator: ", "))
                        .font(.small).foregroundStyle(pal.dim)
                    if let a = s.averageScore { Text("Average score \(String(format: "%.1f", a))").font(.small).foregroundStyle(pal.dim) }
                }
                .fixedSize(horizontal: false, vertical: true)
            }
            if let a = s.nextAiring { Text("Episode \(a.episode) airs in \(Fmt.span(a.at - store.now))").font(.strong).foregroundStyle(pal.accentInk) }
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 14, maximum: 14), spacing: 4)], alignment: .leading, spacing: 4) {
                ForEach(s.episodes) { e in EpisodeMark(state: state(s, e)).frame(width: 14, height: 14) }
            }
            .accessibilityHidden(true)
            Text("\(s.progress ?? 0) of \(s.totalEpisodes ?? 0) watched, \(s.episodesOnDisk) on \(route.device == .phone ? "this phone" : "disk")").font(.figure).foregroundStyle(pal.dim)
        }
    }

    private func primary(_ s: Series) -> some View {
        let next = s.episodes.first { $0.file != nil && !$0.watched } ?? s.episodes.first { $0.file != nil }
        return Flow(spacing: 10) {
            if let next {
                Act("Play episode \(Int(next.number))", icon: "play.fill", .primary, wide: true) { play() }
            }
            if route.device == .phone {
                Act("Get episodes", icon: "arrow.down.circle", next == nil ? .primary : .plain, wide: true) { store.openGet(s) }
            }
        }
    }
    private func play() { store.say("The player is not part of this design yet.") }

    private func chips(_ s: Series) -> some View {
        let entry = store.lists[s.id] ?? ListEntry()
        return Sideways {
            Chip(label: entry.score.map { "Your score \(ScoreSheet.words($0))" } ?? "Rate", icon: entry.score == nil ? "star" : "star.fill", selected: entry.score != nil) { sheet = .score }
            Chip(label: entry.status?.rawValue ?? "Add to a list", icon: entry.status?.icon ?? "bookmark", selected: entry.status != nil) { sheet = .status }
            if entry.status != nil {
                Chip(label: entry.notes.isEmpty ? "Add notes" : "Your notes", icon: "pencil", selected: !entry.notes.isEmpty) { sheet = .notes }
            }
            Chip(label: "Fixes", icon: "wrench.and.screwdriver") { sheet = .fixes }
        }
    }

    // MARK: Episodes

    private func state(_ s: Series, _ e: Episode) -> EpisodeMark.State {
        if store.downloading(s.id, e.number) != nil { return .downloading }
        if e.watched { return .watched }
        if e.file != nil { return .here }
        if (e.airedAt ?? .max) > store.now { return .later }
        return s.episodes.contains { $0.number > e.number && $0.file != nil } ? .missing : .absent
    }

    @ViewBuilder private func episodes(_ s: Series) -> some View {
        SectionHead(title: "Episodes", count: "\(s.episodes.count)")
        if deleting {
            deleteBar(s)
        } else if route.device == .phone, s.episodesOnDisk > 0 {
            Act("Delete episodes", icon: "trash", .danger) { withAnimation(.snappy) { deleting = true } }
        }
        let next = s.episodes.first { $0.file != nil && !$0.watched }?.key
        VStack(spacing: 0) {
            ForEach(s.episodes) { e in
                row(s, e, next: e.key == next)
                Rule()
            }
        }
    }

    private func row(_ s: Series, _ e: Episode, next: Bool) -> some View {
        let st = state(s, e), at = e.airedAt ?? 0
        let note: String = switch st {
        case .downloading: "Downloading \(Int((store.downloading(s.id, e.number)?.progress ?? 0) * 100))%"
        case .missing: "Missing"
        case .absent: "Not downloaded"
        case .watched where e.file == nil: "Not on this phone"
        case .here where next: "Next up"
        default: ""
        }
        return Button { tap(s, e) } label: {
            HStack(spacing: 12) {
                if deleting, e.file != nil {
                    Image(systemName: picked.contains(e.key) ? "checkmark.circle.fill" : "circle").font(.input).foregroundStyle(picked.contains(e.key) ? pal.bad : pal.faint).frame(width: 20)
                } else {
                    EpisodeMark(state: st).frame(width: 14, height: 14).frame(width: 20)
                }
                Text(type.isAccessibilitySize ? "\(Int(e.number))" : e.code).font(.figure).foregroundStyle(pal.dim)
                VStack(alignment: .leading, spacing: 2) {
                    Text(e.title ?? "Episode \(Int(e.number))").font(next ? .strong : .normal).foregroundStyle(st == .later ? pal.dim : pal.text)
                    if !note.isEmpty { Text(note).font(.small).foregroundStyle(next ? pal.accentInk : pal.dim) }
                    if type.isAccessibilitySize { date(at) }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 4)
                if !type.isAccessibilitySize { date(at) }
            }
            .frame(minHeight: 34).padding(.vertical, 8).contentShape(.rect)
        }
        .buttonStyle(RowPress())
        .accessibilityElement(children: .combine)
        .accessibilityValue(deleting ? (picked.contains(e.key) ? "Selected" : "") : e.watched ? "Watched" : "Not watched yet")
        .contextMenu {
            if at <= store.now {
                Button(e.watched ? "Mark unwatched from here" : "Mark watched up to here", systemImage: e.watched ? "arrow.uturn.backward" : "checkmark") { mark(s, e) }
            }
        }
    }
    private func date(_ at: Int64) -> some View {
        Text(at > store.now && at - store.now < 7 * 86_400 ? Fmt.span(at - store.now) : Fmt.date(at, "d MMM")).font(.figure).foregroundStyle(pal.dim)
    }

    private func tap(_ s: Series, _ e: Episode) {
        if deleting {
            guard e.file != nil else { return }
            if picked.remove(e.key) == nil { picked.insert(e.key) }
        } else if e.file != nil {
            play()
        } else if route.device == .phone, (e.airedAt ?? .max) <= store.now {
            store.openGet(s)
        }
    }
    private func mark(_ s: Series, _ e: Episode) {
        let before = Double(s.progress ?? 0)
        store.mark(s.id, episode: e.number, watched: !e.watched)
        store.say(e.watched ? "Unwatched from Episode \(Int(e.number))" : "Watched up to Episode \(Int(e.number))") {
            store.mark(s.id, episode: 1, watched: false)
            store.mark(s.id, episode: before, watched: true)
        }
    }

    private func deleteBar(_ s: Series) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(picked.isEmpty ? "Tap the episodes to delete." : "\(Fmt.count(picked.count, "episode")) selected.").font(.strong)
            Text("Their files are deleted from this phone. What you watched stays tracked.").font(.small).foregroundStyle(pal.dim)
            Flow(spacing: 10) {
                Act("Delete \(Fmt.count(picked.count, "episode"))", .danger) {
                    store.deleteFiles(s.id, picked)
                    stopDeleting()
                }
                .disabled(picked.isEmpty)
                Act("Cancel") { stopDeleting() }
            }
        }
        .rowPadding().background(pal.surface, in: .rect(cornerRadius: 22, style: .continuous))
    }
    private func stopDeleting() {
        withAnimation(.snappy) { deleting = false; picked = [] }
    }

    // MARK: Around the show

    @ViewBuilder private var people: some View {
        SectionHead(title: "Characters", count: "\(store.source.people.count)")
        Sideways(spacing: 14) {
            ForEach(store.source.people) { p in
                VStack(spacing: 4) {
                    Text(Fmt.initials(p.name)).font(.heading).foregroundStyle(pal.text).dynamicTypeSize(...DynamicTypeSize.xxLarge)
                        .frame(width: 68, height: 68).background(pal.raised, in: .circle)
                        .accessibilityHidden(true)
                    Text(p.name).font(.smallStrong)
                    Text(p.role).font(.small).foregroundStyle(pal.dim)
                }
                .multilineTextAlignment(.center)
                .frame(width: type.isAccessibilitySize ? 170 : 92)
                .accessibilityElement(children: .combine)
            }
        }
    }

    @ViewBuilder private func others(_ s: Series) -> some View {
        let rest = store.series(route.device).filter { $0.id != s.id }
        SectionHead(title: "Related", count: "2")
        Pane {
            ForEach(Array(zip(rest, ["Sequel", "Side story"])), id: \.0.id) { r, relation in
                NavigationLink(value: ShowRoute(id: r.id, device: route.device)) {
                    HStack(spacing: 14) {
                        Poster(title: r.title, hue: r.hue, radius: 8).frame(width: 48)
                        VStack(alignment: .leading, spacing: 3) {
                            Text(r.title).font(.heading)
                            Text("\(relation), TV, \(String(r.year ?? 0))").font(.small).foregroundStyle(pal.dim)
                            Text("In your library").font(.small).foregroundStyle(pal.dim)
                        }
                        .multilineTextAlignment(.leading)
                    }
                    .rowPadding().contentShape(.rect)
                }
                .buttonStyle(RowPress())
            }
        }
        SectionHead(title: "Recommendations", count: "\(rest.dropFirst(2).prefix(5).count)")
        Sideways(spacing: 12) {
            ForEach(rest.dropFirst(2).prefix(5)) { SeriesTile(series: $0, device: route.device, line: "In your library", width: 116) }
        }
    }
}

/// One episode as a mark. The shape says it as well as the colour.
struct EpisodeMark: View {
    enum State { case watched, here, later, missing, absent, downloading }
    @Environment(\.pal) var pal
    let state: State
    var body: some View {
        let box = RoundedRectangle(cornerRadius: 4, style: .continuous)
        switch state {
        case .watched: box.fill(pal.ok).overlay { Image(systemName: "checkmark").resizable().scaledToFit().fontWeight(.heavy).padding(3.5).foregroundStyle(pal.ground) }
        case .here: box.fill(pal.text)
        case .later: box.strokeBorder(pal.faint, lineWidth: 1)
        case .missing: box.strokeBorder(pal.warn, lineWidth: 2)
        case .absent: box.fill(pal.track)
        case .downloading: box.fill(pal.purple).overlay { Image(systemName: "arrow.down").resizable().scaledToFit().fontWeight(.heavy).padding(3.5).foregroundStyle(pal.ground) }
        }
    }
}
