import SwiftUI
import UniformTypeIdentifiers

/// The small print under a pane.
private struct Small: View {
    @Environment(\.pal) var pal
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View { Text(text).font(.small).foregroundStyle(pal.dim).fixedSize(horizontal: false, vertical: true) }
}

/// A row that asks, then offers its choices as segments, then says what the pick means.
private struct SegmentsRow: View {
    let label: String
    let options: [String]
    @Binding var picked: Int
    let help: String
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(label).font(.strong)
            Segments(label: label, options: options, picked: $picked)
            Small(help)
        }
        .rowPadding().setting(label)
    }
}

// MARK: Accounts

struct AccountsSection: View {
    @Environment(Store.self) var store
    @State private var leaving: String?
    @State private var moving = false

    var body: some View {
        Pane {
            account("AniList", on: store.prefs.anilist)
            account("MyAnimeList", on: store.prefs.mal)
        }
        Small("Episodes you watch here update your lists, and your list progress shows up in your library.")
        if store.prefs.unsent > 0, store.prefs.anilist {
            Pane {
                ActionRow(label: "Lists on this phone", help: "\(store.prefs.unsent) shows have a status or a score only here. Move them to AniList to see them on your computer and your profile.") { moving = true }
            }
            .sheet(isPresented: $moving) { MoveSheet() }
        }
    }

    private func account(_ name: String, on: Bool) -> some View {
        ActionRow(label: name, help: on ? "Signed in as sample-user" : "Not signed in. Tap to sign in.") {
            if on { leaving = name } else { set(name, true) }
        }
        .confirmationDialog(name, isPresented: Binding(get: { leaving == name }, set: { if !$0 { leaving = nil } }), titleVisibility: .visible) {
            Button("Sign out", role: .destructive) { set(name, false) }
        }
    }
    private func set(_ name: String, _ on: Bool) {
        withAnimation(.snappy) { if name == "AniList" { store.prefs.anilist = on } else { store.prefs.mal = on } }
    }
}

struct MoveSheet: View {
    @Environment(\.pal) var pal
    @Environment(\.dismiss) var dismiss
    @Environment(Store.self) var store
    private let rows = [("Moonlit Harbor Diaries", "Watching, score 8.5", "Watching"), ("Salt and Ember", "On hold", "Watching"), ("Starfall Courier", "Planning", "Not on your list")]
    var body: some View {
        Page {
            Text("3 shows have a status or a score only on this phone. Moving them puts them on your AniList list, where your computer and your profile see them. For these shows, what AniList has now is replaced. Nothing is sent until you press Move.")
                .foregroundStyle(pal.dim)
            Pane {
                ForEach(rows, id: \.0) { r in
                    RowText(label: r.0, help: "On this phone: \(r.1)\nOn AniList now: \(r.2)").rowPadding()
                }
            }
            Act("Move 3 shows", .primary, wide: true) {
                store.prefs.unsent = 0
                dismiss()
                store.say("Moved 3 shows to AniList")
            }
            Act("Not now", wide: true) { dismiss() }
            Small("Later: More > Accounts")
        }
        .sheetBar("Move your list to AniList", tall: true)
    }
}

// MARK: Downloads

struct DownloadsSection: View {
    @Environment(Store.self) var store
    @State private var asking = false

    var body: some View {
        @Bindable var store = store
        let p = store.prefs, cap = "\(Int(p.limitGB)) GB", over = Int(p.rollOver), keep = Int(p.rollKeep)
        SectionHead(title: "Storage", note: p.limitOn ? "Capped at \(cap)" : "No cap")
        Flow(spacing: 32, alignment: .top) {
            Stat(value: store.size(episodes: store.watchedOnPhone + store.unwatchedOnPhone), caption: "used by episodes")
            Stat(value: p.limitOn ? cap : "None", caption: "cap")
            Stat(value: store.source.freeOnPhone, caption: "free on the phone")
        }
        Pane {
            ToggleRow(label: "Storage cap", help: p.limitOn ? "At \(cap), Anibeam won't start new downloads until you delete episodes." : "Off: Anibeam downloads until the phone is full.", on: $store.prefs.limitOn)
            if p.limitOn {
                NumberRow(label: "Cap", value: cap, at: $store.prefs.limitGB, range: 1...Double(store.source.phoneGB))
            }
        }
        SectionHead(title: "Network", note: p.wifiOnly ? "Wi-Fi only" : "Wi-Fi and mobile data")
        Pane {
            ToggleRow(label: "Only on Wi-Fi", help: p.wifiOnly ? "On. Downloads wait for Wi-Fi, and Anibeam asks before using mobile data." : "Off. Downloads use mobile data too.",
                      on: Binding(get: { store.prefs.wifiOnly }, set: { if $0 { store.prefs.wifiOnly = true } else { asking = true } }))
        }
        .confirmationDialog("Download over mobile data?", isPresented: $asking, titleVisibility: .visible) {
            Button("Use mobile data too") { store.prefs.wifiOnly = false }
            Button("Keep Wi-Fi only", role: .cancel) {}
        } message: { Text("One episode is often 1 to 2 GB. On a capped plan that can use up a month of data in an evening.") }
        SectionHead(title: "Rolling downloads", note: p.rollBig ? "Over \(Fmt.count(over, "episode"))" : "When asked")
        Pane {
            ToggleRow(label: "Auto-enable for long shows", help: "Anything over \(Fmt.count(over, "episode")) downloads a few at a time automatically. You can still download everything at once from Downloads.", on: $store.prefs.rollBig)
            NumberRow(label: "Episodes ahead", value: Fmt.count(Int(p.rollAhead), "episode"), help: "How many stay downloaded past the one you are on. 12 is about a season.", at: $store.prefs.rollAhead, range: 1...52)
            NumberRow(label: "Roll shows longer than", value: Fmt.count(over, "episode"), help: "Downloads with more episodes than this get a few at a time.", at: $store.prefs.rollOver, range: 12...200)
            SegmentsRow(label: "Watched episodes", options: ["Delete", "Keep all"],
                        picked: Binding(get: { store.prefs.rollDelete ? 0 : 1 }, set: { store.prefs.rollDelete = $0 == 0 }),
                        help: p.rollDelete ? "Deleted automatically once you move ahead, keeping only upcoming episodes on your phone." : "Every file stays on the phone after you watch it.")
            if p.rollDelete {
                NumberRow(label: "Watched episodes to keep", value: Fmt.count(keep, "episode"),
                          help: keep == 0 ? "Finishing an episode deletes the one before it." : "Watched episodes kept behind the one you just finished. With \(keep), finishing episode \(keep + 2) deletes episode 1.",
                          at: $store.prefs.rollKeep, range: 0...12)
            }
        }
        SectionHead(title: "Notifications", note: p.notifications ? "On" : "Off")
        Pane {
            ToggleRow(label: "Notifications", help: p.notifications ? "On. Downloads show in your notifications while they run." : "Downloads don't show in your notifications.", on: $store.prefs.notifications)
        }
    }
}

// MARK: Streaming

struct StreamingSection: View {
    @Environment(Store.self) var store
    static let qualities = ["Auto", "Original", "1080p", "720p", "480p"]
    var body: some View {
        @Bindable var store = store
        let q = store.prefs.streamQuality
        Pane {
            VStack(alignment: .leading, spacing: 10) {
                Text("How an episode from your computer plays here.").font(.strong)
                Segments(label: "Stream quality", options: Self.qualities, picked: $store.prefs.streamQuality)
                Small(q == 0 ? "Auto plays the file as it is on Wi-Fi, and converted to 720p on mobile data or when Tailscale reaches your computer through a relay."
                    : q == 1 ? "The file as it is, every time. Big files need a fast link."
                    : "Converted on your computer to \(Self.qualities[q]). Uses less data; seeking takes a moment.")
            }
            .rowPadding().setting("Stream quality")
        }
    }
}

// MARK: Subtitles

struct SubtitlesSection: View {
    @Environment(Store.self) var store

    /// "#ffcc00" as a colour, or nil for anything else.
    static func colour(_ s: String) -> Color? {
        let hex = s.trimmingCharacters(in: .whitespaces)
        guard hex.count == 7, hex.hasPrefix("#"), let n = UInt32(hex.dropFirst(), radix: 16) else { return nil }
        return RGB(n).color
    }
    private func number(_ s: String) -> Bool { (Double(s) ?? -1) >= 0 }

    var body: some View {
        @Bindable var store = store
        let s = store.prefs.subs
        SubtitlePreview(subs: s)
        SectionHead(title: "Size and place")
        Pane {
            NumberRow(label: "Size", value: "\(s.scale.formatted(.number.precision(.fractionLength(0...2))))×", at: $store.prefs.subs.scale, range: 0.5...2, step: 0.05)
            NumberRow(label: "Position", value: "\(Int(s.position))%", help: "100 sits on the bottom edge. Lower numbers lift the lines up the frame.", at: $store.prefs.subs.position, range: 0...150)
        }
        SectionHead(title: "Style")
        Pane {
            SegmentsRow(label: "Styled subtitles", options: ["Original", "Size only", "Override"], picked: $store.prefs.subs.styled,
                        help: ["Styled (ASS) subtitles display exactly as authored.", "Styled subtitle files keep their look and use your size. Plain files use your style.",
                               "Your style below overrides every file. Signs and karaoke may break."][s.styled])
            typed("Font", $store.prefs.subs.font, ok: !s.font.trimmingCharacters(in: .whitespaces).isEmpty, wrong: "Type a font name, such as Noto Sans.")
            ToggleRow(label: "Bold", on: $store.prefs.subs.bold)
            typed("Text color", $store.prefs.subs.colour, swatch: true, ok: Self.colour(s.colour) != nil, wrong: "Type a color like #ffcc00.")
            typed("Outline", $store.prefs.subs.outline, keyboard: .decimalPad, ok: number(s.outline), wrong: "The width is a number, 0 or more.")
            typed("Outline color", $store.prefs.subs.outlineColour, swatch: true, ok: Self.colour(s.outlineColour) != nil, wrong: "Type a color like #000000.")
            typed("Shadow", $store.prefs.subs.shadow, keyboard: .decimalPad, help: "How far the shadow falls, 0 for none.", ok: number(s.shadow), wrong: "A number, 0 or more. 0 means no shadow.")
            NumberRow(label: "Background box", value: s.box.formatted(.number.precision(.fractionLength(0...2))), help: "A dark box behind the lines. 0 leaves it out.", at: $store.prefs.subs.box, range: 0...1, step: 0.05)
            VStack(alignment: .leading, spacing: 10) {
                RowText(label: "Reset subtitle style", help: "Resets size, font, colors, outline, box, and position to defaults.")
                Act("Reset", icon: "arrow.counterclockwise") { withAnimation(.snappy) { store.prefs.subs = Subs() } }.disabled(s == Subs())
            }
            .rowPadding()
        }
        Small("What every episode on this phone starts with. One streamed from your computer starts with that computer's settings.")
    }

    private func typed(_ label: String, _ text: Binding<String>, swatch: Bool = false, keyboard: UIKeyboardType = .default, help: String = "", ok: Bool, wrong: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(label).font(.strong)
            HStack(spacing: 10) {
                if swatch {
                    ColorPicker(label, selection: Binding(get: { Self.colour(text.wrappedValue) ?? .white }, set: { text.wrappedValue = Self.hex($0) }), supportsOpacity: false).labelsHidden()
                }
                Field(label: label, text: text, keyboard: keyboard, wrong: !ok)
            }
            if !ok { Small(wrong) } else if !help.isEmpty { Small(help) }
        }
        .rowPadding()
    }
    private static func hex(_ c: Color) -> String {
        let r = c.resolve(in: EnvironmentValues())
        func byte(_ v: Float) -> Int { Int((min(max(v, 0), 1) * 255).rounded()) }
        return String(format: "#%02x%02x%02x", byte(r.red), byte(r.green), byte(r.blue))
    }
}

/// A frame of video with one line on it, wearing the style as it is typed.
struct SubtitlePreview: View {
    let subs: Subs
    var body: some View {
        GeometryReader { g in
            let h = g.size.height, size = h * 0.075 * subs.scale, unit = h / 720
            let ink = SubtitlesSection.colour(subs.colour) ?? .white, edge = SubtitlesSection.colour(subs.outlineColour) ?? .black
            let outline = min(max(Double(subs.outline) ?? 0, 0), 12) * unit, drop = min(max(Double(subs.shadow) ?? 0, 0), 40) * unit
            let line = Text("Where did you hide it?").font(.system(size: size, weight: subs.bold ? .bold : .medium))
            ZStack {
                if drop > 0 { line.foregroundStyle(.black.opacity(0.8)).offset(x: drop, y: drop) }
                if outline > 0 {
                    ForEach(0..<12, id: \.self) { i in
                        let a = Double(i) / 12 * 2 * .pi
                        line.foregroundStyle(edge).offset(x: cos(a) * outline, y: sin(a) * outline)
                    }
                }
                line.foregroundStyle(ink)
            }
            .fixedSize()
            .padding(.horizontal, size * 0.35).padding(.vertical, size * 0.1)
            .background(.black.opacity(subs.box))
            .frame(maxWidth: .infinity)
            .alignmentGuide(.top) { d in -min(max(h * subs.position / 100 - d.height - size * 0.3, 0), h - d.height) }
            .frame(width: g.size.width, height: h, alignment: .top)
        }
        .aspectRatio(16 / 9, contentMode: .fit)
        .background(LinearGradient(colors: [RGB(0x33505e).color, RGB(0x1c2a33).color, RGB(0x3a2f45).color], startPoint: .topLeading, endPoint: .bottomTrailing))
        .clipShape(.rect(cornerRadius: 22, style: .continuous))
        .accessibilityElement(children: .ignore).accessibilityLabel("Where did you hide it?")
    }
}

// MARK: Source lists

struct SourcesSection: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var url = ""
    @State private var preview: SourceList?
    @State private var problem = ""
    @State private var checking = false
    @State private var name = ""
    @State private var address = ""

    var body: some View {
        if !store.sourceLists.isEmpty {
            Act("Check source lists for updates", icon: "arrow.clockwise") { store.say("Every source list is up to date.") }.setting("Check source lists for updates")
        }
        if store.endpoints.contains(where: { $0.installed && $0.enabled }) {
            Act(checking ? "Checking..." : "Check sources", icon: "wifi") { check() }.disabled(checking)
        }
        Pane {
            ForEach(store.sourceLists) { list in
                Flow {
                    RowText(label: list.name, help: list.fingerprint)
                    Spacer(minLength: 0)
                    Act("Remove", .danger) {
                        withAnimation(.snappy) {
                            store.sourceLists.removeAll { $0.id == list.id }
                            store.endpoints.removeAll { $0.list == list.id }
                        }
                    }
                    .accessibilityHint(list.name)
                }
                .rowPadding()
            }
            VStack(alignment: .leading, spacing: 12) { if let preview { trust(preview) } else { add } }.rowPadding().setting("Add a source list")
        }
        SectionHead(title: "Sources")
        Pane {
            ForEach(store.endpoints) { endpoint($0) }
            byHand.rowPadding().setting("Add one by hand")
        }
    }

    @ViewBuilder private var add: some View {
        RowText(label: "Add a source list", help: "Paste the address of a source list index. Anibeam verifies its signature and shows you its key before saving anything.")
        Field(label: "Source list address", hint: "https://.../index.json", text: $url, keyboard: .URL, wrong: !problem.isEmpty) { look() }
        if !problem.isEmpty { Text(problem).font(.small).foregroundStyle(pal.bad) }
        Act("Add source list") { look() }.disabled(url.isEmpty)
    }
    private func look() {
        guard let u = URL(string: url), u.scheme == "https", let host = u.host() else {
            problem = "The source list address in this link does not use https, so nothing was added."
            return
        }
        problem = ""
        withAnimation(.snappy) { preview = SourceList(name: host, url: url, fingerprint: "A07C 44D1 9B3E 6F20") }
    }
    @ViewBuilder private func trust(_ list: SourceList) -> some View {
        Text("Trust this source list?").font(.large)
        RowText(label: list.name, help: list.url)
        Small("2 sources, signed")
        RowText(label: "Key fingerprint", help: list.fingerprint)
        Text("Its sources decide where your searches go. Only trust source lists from people you trust.").font(.small).foregroundStyle(pal.warn)
        Flow(spacing: 10) {
            Act("Trust", .primary) {
                withAnimation(.snappy) {
                    store.sourceLists.append(list)
                    store.endpoints += ["one", "two"].map { Endpoint(id: "\(list.url)-\($0)", name: "\(list.name) \($0)", line: "\(list.name)  RSS  v1.0", installed: false, enabled: false, list: list.id) }
                    preview = nil
                    url = ""
                }
            }
            Act("Cancel") { withAnimation(.snappy) { preview = nil } }
        }
    }

    private func endpoint(_ e: Endpoint) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 12) {
                if e.installed {
                    Toggle(isOn: bind(e)) { RowText(label: e.name, help: e.line) }.tint(pal.ok)
                } else {
                    RowText(label: e.name, help: e.line)
                    Spacer(minLength: 0)
                    Act("Install", .primary) { change(e) { $0.installed = true; $0.enabled = true } }.accessibilityHint(e.name)
                }
            }
            if let health = e.health {
                HStack(spacing: 8) { Circle().fill(pal.ok).frame(width: 8, height: 8); Small(health) }.accessibilityElement(children: .combine)
            }
            if e.installed {
                Act("Remove", .danger) {
                    withAnimation(.snappy) {
                        if e.list == nil { store.endpoints.removeAll { $0.id == e.id } } else { change(e) { $0.installed = false; $0.enabled = false; $0.health = nil } }
                    }
                }
                .accessibilityHint(e.name)
            }
        }
        .rowPadding()
    }
    private func change(_ e: Endpoint, _ f: (inout Endpoint) -> Void) {
        if let i = store.endpoints.firstIndex(where: { $0.id == e.id }) { withAnimation(.snappy) { f(&store.endpoints[i]) } }
    }
    private func bind(_ e: Endpoint) -> Binding<Bool> { Binding(get: { e.enabled }, set: { on in change(e) { $0.enabled = on } }) }

    private var byHand: some View {
        VStack(alignment: .leading, spacing: 12) {
            RowText(label: "Add one by hand", help: "For a site no source list carries. Any feed with {query} where the search goes. A key or token in the address is moved to this phone's secret store.")
            Field(label: "Name", text: $name)
            Field(label: "Address", hint: "https://...{query}...", text: $address, keyboard: .URL)
            Act("Add site") {
                withAnimation(.snappy) {
                    store.endpoints.append(Endpoint(id: UUID().uuidString, name: name, line: "\(URL(string: address.replacingOccurrences(of: "{query}", with: "q"))?.host() ?? address)  RSS  added by hand", installed: true, enabled: true))
                }
                (name, address) = ("", "")
            }
            .disabled(name.isEmpty || address.isEmpty)
        }
    }

    private func check() {
        checking = true
        Task {
            for (i, e) in store.endpoints.filter({ $0.installed && $0.enabled }).enumerated() {
                try? await Task.sleep(for: .milliseconds(400))
                change(e) { $0.health = "Responded in \(84 + i * 13) ms" }
            }
            checking = false
        }
    }
}

// MARK: Connection

struct ConnectionSection: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var checking = false
    @State private var shown: [Check] = []

    var body: some View {
        let rows = checking ? shown : store.checks
        Pane {
            ActionRow(label: checking ? "Checking..." : "Check the connection",
                      help: !checking && !rows.isEmpty ? "All checks passed." : "Tests each step between this phone and your download sources: DNS lookup, connection, and HTTPS.", icon: "arrow.clockwise") { run() }
                .disabled(checking).setting("Check the connection")
            ForEach(rows) { c in
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    Image(systemName: "checkmark.circle.fill").font(.strong).foregroundStyle(pal.ok).accessibilityLabel("Passed")
                    VStack(alignment: .leading, spacing: 3) {
                        Text(c.name).font(.strong)
                        Text(c.detail).font(.figure).foregroundStyle(pal.dim).lineSpacing(3)
                    }
                }
                .rowPadding().accessibilityElement(children: .combine)
            }
            if !checking, !rows.isEmpty {
                Act("Copy the results", icon: "doc.on.doc") {
                    UIPasteboard.general.string = rows.map { "\($0.name)\n\($0.detail)" }.joined(separator: "\n\n")
                    store.say("Copied. Paste it in a message.")
                }
                .rowPadding()
            }
        }
    }
    private func run() {
        checking = true
        shown = []
        Task {
            for c in store.source.checks {
                try? await Task.sleep(for: .milliseconds(500))
                withAnimation(.snappy) { shown.append(c) }
            }
            store.checks = shown
            checking = false
        }
    }
}

// MARK: Your computer

struct ComputerSection: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var address: String?
    @State private var result = ""
    @State private var wrong = false

    var body: some View {
        let typed = address ?? store.computer.map { "\($0):8790" } ?? ""
        Pane {
            VStack(alignment: .leading, spacing: 12) {
                RowText(label: "Your computer's Anibeam", help: "Its library shows in Library, and its episodes play here. A name like my-computer or an address like 100.64.0.1.")
                Field(label: "Address", hint: "my-computer:8790", text: Binding(get: { typed }, set: { address = $0; wrong = false; result = "" }), keyboard: .URL, wrong: wrong)
                if !result.isEmpty {
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Image(systemName: wrong ? "exclamationmark.circle.fill" : "checkmark.circle.fill").foregroundStyle(wrong ? pal.bad : pal.ok).accessibilityHidden(true)
                        Text(result).foregroundStyle(pal.dim)
                    }
                    .font(.small)
                }
                Flow(spacing: 10) {
                    Act("Test") { if let host = read(typed) { result = "Reached \(host), Anibeam 2.6.0." } }
                    Act("Save", .primary) { save(typed) }
                }
            }
            .rowPadding().setting("Address")
            if store.computer != nil {
                ToggleRow(label: "Use as default library", help: store.useComputerAsDefault ? "Home, Library and Calendar open on \(store.name(.computer))." : "Home, Library and Calendar open on this phone.",
                          on: Binding(get: { store.useComputerAsDefault }, set: { store.useComputerAsDefault = $0 }))
            }
        }
    }

    /// The address when it can be one; otherwise says why not.
    private func read(_ typed: String) -> String? {
        let t = typed.trimmingCharacters(in: .whitespaces)
        let parts = t.split(separator: ":")
        wrong = true
        if t.isEmpty { result = "Type the host's name or address, for example my-computer:8790." }
        else if t.hasPrefix("https://") { result = "Your computer's Anibeam answers on plain http over Tailscale; drop the https://." }
        else if t.contains(" ") { result = "\"\(t)\" is not a host name." }
        else if parts.count == 2, UInt16(parts[1]) == nil { result = "\"\(parts[1])\" is not a port." }
        else { wrong = false; return parts.count == 1 ? "\(t):8790" : t }
        return nil
    }
    private func save(_ typed: String) {
        withAnimation(.snappy) {
            if typed.trimmingCharacters(in: .whitespaces).isEmpty {
                store.setComputer("")
                wrong = false
                result = "No computer. This phone keeps to its own library."
            } else if let host = read(typed) {
                store.setComputer(host)
                result = "Saved. Syncing..."
            }
        }
    }
}

// MARK: App icon

struct IconSection: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    static let names = ["Default", "Dark", "Line art"]
    private let files = ["app", "app-dark", "app-line"]
    var body: some View {
        Pane {
            VStack(alignment: .leading, spacing: 16) {
                Text("The icon on your home screen.").font(.strong)
                HStack(alignment: .top, spacing: 12) {
                    ForEach(0..<3, id: \.self) { i in
                        let on = store.prefs.appIcon == i
                        Button { withAnimation(.snappy) { store.prefs.appIcon = i } } label: {
                            VStack(spacing: 8) {
                                Image(uiImage: UIImage(named: files[i]) ?? UIImage())
                                    .renderingMode(i == 2 ? .template : .original).resizable().scaledToFit()
                                    .foregroundStyle(pal.text)
                                    .background(i == 2 ? pal.raised : .clear)
                                    .clipShape(.rect(cornerRadius: 18, style: .continuous))
                                    .frame(maxWidth: 76)
                                    .padding(5)
                                    .overlay(RoundedRectangle(cornerRadius: 23, style: .continuous).strokeBorder(on ? pal.accentInk : .clear, lineWidth: 2.5))
                                Text(Self.names[i]).font(on ? .smallStrong : .small).foregroundStyle(on ? pal.text : pal.dim)
                            }
                            .frame(maxWidth: .infinity).contentShape(.rect)
                        }
                        .buttonStyle(.plain).accessibilityLabel(Self.names[i]).accessibilityAddTraits(on ? .isSelected : [])
                    }
                }
            }
            .rowPadding().setting("App icon")
        }
    }
}

// MARK: Stats

struct StatsSection: View {
    @Environment(\.pal) var pal
    @Environment(\.dynamicTypeSize) var type
    @Environment(Store.self) var store
    @State private var year = 0
    private let letters = Array("JFMAMJJASOND").map(String.init)

    var body: some View {
        let all = store.source.stats
        if all.isEmpty {
            EmptyNote(title: "Nothing watched yet", text: "Finish an episode and it counts here: hours, genres and the seasons you watched.")
        } else {
            let s = all[year], top = s.months.max() ?? 1, busiest = s.months.firstIndex(of: top) ?? 0
            Segments(label: "Year", options: all.map(\.year), picked: $year)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), alignment: .topLeading), count: type.isAccessibilitySize ? 1 : 2), alignment: .leading, spacing: 18) {
                Stat(value: "\(s.hours)", caption: "hours watched")
                Stat(value: "\(s.episodes)", caption: "episodes")
                Stat(value: "\(s.finished)", caption: "series finished")
                Stat(value: DateFormatter().shortStandaloneMonthSymbols[busiest], caption: "busiest month")
            }
            SectionHead(title: "By month")
            HStack(alignment: .bottom, spacing: 5) {
                ForEach(0..<12, id: \.self) { m in
                    VStack(spacing: 6) {
                        Text("\(s.months[m])").font(.custom("B612", fixedSize: 10)).foregroundStyle(pal.dim)
                        RoundedRectangle(cornerRadius: 5, style: .continuous).fill(m == busiest ? pal.accentInk : pal.faint).frame(height: 110 * CGFloat(s.months[m]) / CGFloat(top))
                        Text(letters[m]).font(.custom("Archivo UI", fixedSize: 12)).foregroundStyle(pal.dim)
                    }
                    .frame(maxWidth: .infinity)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(DateFormatter().standaloneMonthSymbols[m]).accessibilityValue("\(s.months[m]) hours")
                }
            }
            .frame(height: 160, alignment: .bottom).padding(16)
            .background(pal.surface, in: .rect(cornerRadius: 22, style: .continuous))
            ranked("Top genres", s.genres)
            ranked("Top studios", s.studios)
            ranked("Seasons watched", s.seasons)
            ranked("Watched most", s.shows)
        }
    }

    @ViewBuilder private func ranked(_ title: String, _ rows: [Rank]) -> some View {
        SectionHead(title: title)
        Pane {
            ForEach(rows) { r in
                VStack(alignment: .leading, spacing: 8) {
                    HStack(alignment: .firstTextBaseline) {
                        Text(r.name).font(.strong)
                        Spacer(minLength: 8)
                        Text("\(r.count) eps").font(.figure).foregroundStyle(pal.dim)
                    }
                    ProgressLine(share: Double(r.count) / Double(rows[0].count), ink: r.id == rows[0].id ? pal.accentInk : pal.faint)
                }
                .rowPadding().accessibilityElement(children: .combine)
            }
        }
    }
}

// MARK: Data

struct BackupFile: FileDocument {
    static let readableContentTypes = [UTType.json]
    var text = "{\"app\": \"Anibeam\", \"placeholder\": true}\n"
    init() {}
    init(configuration: ReadConfiguration) throws {}
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: Data(text.utf8)) }
}

struct DataSection: View {
    @Environment(Store.self) var store
    @State private var saving = false
    @State private var opening = false
    @State private var line = ""
    @State private var confirming = false

    var body: some View {
        @Bindable var store = store
        let n = store.prefs.cachedImages
        SectionHead(title: "Backup")
        Pane {
            ActionRow(label: "Back up the library", help: "One file with your folders, matches and what you have watched.") { saving = true }
                .fileExporter(isPresented: $saving, document: BackupFile(), contentTypes: [.json], defaultFilename: "anibeam-backup") { r in
                    if case .success = r { line = "Backed up. The file is where you saved it." } else { line = "Not saved. Nothing was written." }
                } onCancellation: { line = "Not saved. Nothing was written." }
            ToggleRow(label: "Include private data", help: "Adds AniList and MyAnimeList sign-ins, watch history and preferences. Sign-ins are written as plain text, so keep the file to yourself.", on: $store.prefs.backupPrivate)
            ActionRow(label: "Restore from a backup", help: "Restores a backup into this library. The backup's matches and settings win; nothing on this phone is deleted.") { opening = true }
                .fileImporter(isPresented: $opening, allowedContentTypes: [.json]) { r in
                    if case .success = r { line = "1 folder added, 8 matches applied, 12 views and 40 finished episodes merged." }
                }
        }
        if !line.isEmpty { Small(line) }
        SectionHead(title: "Image cache", note: "Posters, banners and portraits are kept on the phone so the library works offline. Cleared images download again as pages need them.")
        Pane {
            VStack(alignment: .leading, spacing: 12) {
                if confirming {
                    Text("Remove \(Fmt.count(n, "image"))?").font(.strong)
                    Flow(spacing: 10) {
                        Act("Clear", .danger) { withAnimation(.snappy) { store.prefs.cachedImages = 0; confirming = false } }
                        Act("Keep") { withAnimation(.snappy) { confirming = false } }
                    }
                } else {
                    Flow {
                        Text(n == 0 ? "No images cached" : "\(n * 2 / 3) MB in \(Fmt.count(n, "image"))").font(.strong)
                        Spacer(minLength: 0)
                        if n > 0 { Act("Clear") { withAnimation(.snappy) { confirming = true } } }
                    }
                }
            }
            .rowPadding().setting("Image cache")
        }
    }
}

// MARK: Appearance

struct AppearanceSection: View {
    @Environment(\.pal) var pal
    @Environment(\.colorScheme) var scheme
    @Environment(Store.self) var store

    var body: some View {
        @Bindable var store = store
        let look = store.look
        SectionHead(title: "Colors")
        Pane {
            SegmentsRow(label: "Mode", options: ["Dark", "Light", "System"], picked: $store.look.mode,
                        help: look.mode == 2 ? "Follows the phone's own setting: \(scheme == .dark ? "dark" : "light")." : "Changes show at once, here and on every page.")
        }
        themes("Dark theme", dark: true)
        themes("Light theme", dark: false)
        VStack(alignment: .leading, spacing: 10) {
            RowText(label: "Accent", help: "Marks what is selected, playing or new.")
            let p = look.palette(systemDark: scheme == .dark)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 44), spacing: 4)], alignment: .leading, spacing: 4) {
                ForEach(-1..<p.hues.count, id: \.self) { i in
                    let on = look.accent == i
                    Button { withAnimation(.snappy) { store.look.accent = i } } label: {
                        Circle().fill((i < 0 ? p.accent : p.hues[i]).color).overlay(Circle().strokeBorder(pal.line)).padding(5)
                            .overlay(Circle().strokeBorder(on ? pal.text : .clear, lineWidth: 2)).frame(width: 44, height: 44)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(["Theme accent", "Red", "Orange", "Yellow", "Green", "Cyan", "Blue"][i + 1]).accessibilityAddTraits(on ? .isSelected : [])
                }
            }
        }
        .padding(.top, 8)
        SectionHead(title: "Size")
        Pane {
            SegmentsRow(label: "Text size", options: ["Smaller", "Normal", "Large", "Larger", "Largest"], picked: $store.look.size,
                        help: "Text size across Anibeam, scaled on top of your phone's system setting.")
        }
    }

    @ViewBuilder private func themes(_ title: String, dark: Bool) -> some View {
        Text(title).font(.heading).padding(.top, 8).accessibilityAddTraits(.isHeader)
        Pane {
            ForEach(Palette.all.filter { $0.dark == dark }) { p in
                PickRow(label: p.name, picked: p.id == (dark ? store.look.darkTheme : store.look.lightTheme)) {
                    withAnimation(.snappy) { store.look.pick(p) }
                } lead: {
                    VStack(alignment: .leading, spacing: 5) {
                        Capsule().fill(p.text.color).frame(width: 18, height: 5)
                        Capsule().fill(p.accent.color).frame(width: 30, height: 5)
                    }
                    .frame(width: 54, height: 34)
                    .background(p.ground.color, in: .rect(cornerRadius: 9, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(pal.faint, lineWidth: 1))
                    .accessibilityHidden(true)
                }
            }
        }
    }
}

// MARK: Language

struct LanguageSection: View {
    @Environment(Store.self) var store
    /// Each language's own name, then its English one.
    static let names = [("English", ""), ("Dansk", "Danish"), ("Deutsch", "German"), ("Español", "Spanish"), ("Français", "French"), ("Português (Brasil)", "Portuguese (Brazil)"),
                        ("Italiano", "Italian"), ("Nederlands", "Dutch"), ("Polski", "Polish"), ("Русский", "Russian"), ("日本語", "Japanese"), ("한국어", "Korean"), ("简体中文", "Chinese (Simplified)")]
    var body: some View {
        Pane { PickRow(label: "Same as the phone", help: "English", picked: store.prefs.language < 0) { store.prefs.language = -1 } }.setting("Language")
        Pane {
            ForEach(Self.names.indices, id: \.self) { i in
                PickRow(label: Self.names[i].0, help: Self.names[i].1, picked: store.prefs.language == i) { store.prefs.language = i }
            }
        }
    }
}

// MARK: Activity

struct ActivitySection: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var filter = 0
    @State private var copied = false
    @State private var armed = false
    @State private var open: Set<Int> = []

    var body: some View {
        let rows = store.activity.filter { filter == 0 || $0.problem }
        Segments(label: "Activity", options: ["Everything", "Problems"], picked: $filter)
        Flow(spacing: 10) {
            Act(copied ? "Copied" : "Copy", icon: copied ? "checkmark" : "doc.on.doc") {
                UIPasteboard.general.string = rows.map { "\($0.time)  \($0.msg)" }.joined(separator: "\n")
                copied = true
            }
            .disabled(rows.isEmpty)
            Act(armed ? "Clear every line" : "Clear", armed ? .danger : .plain) {
                withAnimation(.snappy) {
                    if armed { store.activity = [] }
                    armed.toggle()
                }
            }
            .disabled(store.activity.isEmpty)
        }
        .task(id: copied) { if copied, (try? await Task.sleep(for: .seconds(2))) != nil { copied = false } }
        .task(id: armed) { if armed, (try? await Task.sleep(for: .seconds(4))) != nil { withAnimation(.snappy) { armed = false } } }
        if rows.isEmpty {
            EmptyNote(title: filter == 1 ? "No problems. Everything worked." : "Nothing to report yet. Anibeam's activity will show up here.")
        } else {
            Pane {
                ForEach(rows) { r in
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
                        if r.problem { Image(systemName: "exclamationmark.triangle.fill").font(.small).foregroundStyle(pal.warn).accessibilityLabel("Problem") }
                        VStack(alignment: .leading, spacing: 4) {
                            Text(r.time).font(.figure).foregroundStyle(pal.dim)
                            ForEach(0..<(open.contains(r.id) ? r.count : 1), id: \.self) { _ in Text(r.msg) }
                        }
                        Spacer(minLength: 0)
                        if r.count > 1 {
                            Button(open.contains(r.id) ? "Fold" : "×\(r.count)") { withAnimation(.snappy) { if open.remove(r.id) == nil { open.insert(r.id) } } }
                                .font(.smallStrong).buttonStyle(.glass)
                                .accessibilityLabel(open.contains(r.id) ? "Fold" : "Show all \(r.count)")
                        }
                    }
                    .rowPadding()
                    .contextMenu { Button("Copy", systemImage: "doc.on.doc") { UIPasteboard.general.string = "\(r.time)  \(r.msg)" } }
                }
            }
        }
    }
}

// MARK: About

struct AboutSection: View {
    @Environment(Store.self) var store
    @State private var news = false
    var body: some View {
        @Bindable var store = store
        Pane {
            SegmentsRow(label: "Updates", options: ["Stable", "Nightly"], picked: Binding(get: { store.prefs.nightly ? 1 : 0 }, set: { store.prefs.nightly = $0 == 1 }), help: "Which builds the update check hears about.")
            ActionRow(label: "What's new") { news = true }.sheet(isPresented: $news) { NewsSheet() }
            ActionRow(label: "Run setup again") { store.say("Setup is not part of this design yet.") }
            RowText(label: "Ratings", help: "Information courtesy of IMDb (https://www.imdb.com). Used with permission.").rowPadding().setting("Ratings")
            RowText(label: "TMDB", help: "This product uses the TMDB API but is not endorsed or certified by TMDB.").rowPadding().setting("TMDB")
        }
    }
}

struct NewsSheet: View {
    @Environment(\.dismiss) var dismiss
    var body: some View {
        Page {
            SectionHead(title: "The design skeleton", note: "Anibeam 0.1 (build 1)")
            Text("Every page reads placeholder data. Search, lists, notes, downloads and settings all answer, and forget it when the app closes.")
            Act("Got it", .primary, wide: true) { dismiss() }
        }
        .sheetBar("What's new")
    }
}
