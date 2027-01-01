import SwiftUI

// MARK: Pages and heads

/// A page's scroll body on the palette's ground.
struct Page<Content: View>: View {
    @Environment(\.pal) var pal
    @ViewBuilder var content: Content
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) { content }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 18).padding(.top, 4).padding(.bottom, 24)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(pal.ground.ignoresSafeArea())
        .foregroundStyle(pal.text)
        .font(.normal)
    }
}

/// The line of fact under a page's title.
struct PageNote: View {
    @Environment(\.pal) var pal
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View { Text(text).font(.small).foregroundStyle(pal.dim) }
}

/// A heading in the display cut, its count beside it and its line of fact under it.
struct SectionHead: View {
    @Environment(\.pal) var pal
    let title: String
    var count = ""
    var note = ""
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(title).font(.section).foregroundStyle(pal.text)
                if !count.isEmpty { Text(count).font(.figure).foregroundStyle(pal.dim) }
            }
            if !note.isEmpty { Text(note).font(.small).foregroundStyle(pal.dim) }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.top, 12)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

struct EmptyNote: View {
    @Environment(\.pal) var pal
    let title: String
    var text = ""
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).font(.large).foregroundStyle(pal.text)
            if !text.isEmpty { Text(text).font(.normal).foregroundStyle(pal.dim) }
        }
        .padding(.vertical, 20)
        .accessibilityElement(children: .combine)
    }
}

/// A number worth reading from across the room, over what it counts.
struct Stat: View {
    @Environment(\.pal) var pal
    let value: String
    let caption: String
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(value).font(.figureLarge).foregroundStyle(pal.text).contentTransition(.numericText())
            Text(caption).font(.small).foregroundStyle(pal.dim)
        }
        .accessibilityElement(children: .combine)
    }
}

/// Side by side, or one under the other once the type is very large.
struct Flow<Content: View>: View {
    @Environment(\.dynamicTypeSize) var type
    var spacing: CGFloat = 12
    var alignment: VerticalAlignment = .center
    @ViewBuilder var content: Content
    var body: some View {
        let layout = type.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: spacing))
            : AnyLayout(HStackLayout(alignment: alignment, spacing: spacing))
        layout { content }
    }
}

// MARK: Panes and rows

struct Rule: View {
    @Environment(\.pal) var pal
    var body: some View { Rectangle().fill(pal.line).frame(height: 0.5) }
}

/// One pane of rows, a hairline between each.
struct Pane<Content: View>: View {
    @Environment(\.pal) var pal
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Group(subviews: content) { rows in
                ForEach(rows) { row in
                    row
                    if row.id != rows.last?.id { Rule().padding(.leading, 16) }
                }
            }
        }
        .background(pal.surface, in: .rect(cornerRadius: 22, style: .continuous))
        .clipShape(.rect(cornerRadius: 22, style: .continuous))
    }
}

/// The words of a settings row: what it is, and a line of help under it.
struct RowText: View {
    @Environment(\.pal) var pal
    let label: String
    var help = ""
    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(label).font(.strong).foregroundStyle(pal.text)
            if !help.isEmpty { Text(help).font(.small).foregroundStyle(pal.dim) }
        }
        .multilineTextAlignment(.leading)
        .fixedSize(horizontal: false, vertical: true)
    }
}

extension View {
    func rowPadding() -> some View {
        frame(maxWidth: .infinity, minHeight: 28, alignment: .leading).padding(.horizontal, 16).padding(.vertical, 12)
    }
}

struct ToggleRow: View {
    @Environment(\.pal) var pal
    let label: String
    var help = ""
    @Binding var on: Bool
    var body: some View {
        Toggle(isOn: $on) { RowText(label: label, help: help) }
            // Not the accent: a near-white one would hide the switch's white knob.
            .tint(pal.ok).rowPadding().setting(label)
    }
}

/// A row that does something, or goes somewhere.
struct ActionRow: View {
    @Environment(\.pal) var pal
    let label: String
    var help = ""
    var icon = "chevron.right"
    let act: () -> Void
    var body: some View {
        Button(action: act) {
            HStack(spacing: 12) {
                RowText(label: label, help: help)
                Spacer(minLength: 0)
                Image(systemName: icon).font(.small).foregroundStyle(pal.dim).accessibilityHidden(true)
            }
            .rowPadding().contentShape(.rect)
        }
        .buttonStyle(RowPress()).setting(label)
    }
}

/// A row of one choice among several, marked when it is the one.
struct PickRow<Lead: View>: View {
    @Environment(\.pal) var pal
    let label: String
    var help = ""
    let picked: Bool
    let act: () -> Void
    @ViewBuilder var lead: Lead
    var body: some View {
        Button(action: act) {
            HStack(spacing: 14) {
                lead
                RowText(label: label, help: help)
                Spacer(minLength: 0)
                if picked { Image(systemName: "checkmark").font(.strong).foregroundStyle(pal.accentInk).accessibilityHidden(true) }
            }
            .rowPadding().contentShape(.rect)
        }
        .buttonStyle(RowPress())
        .accessibilityAddTraits(picked ? .isSelected : [])
    }
}
extension PickRow where Lead == EmptyView {
    init(label: String, help: String = "", picked: Bool, act: @escaping () -> Void) {
        self.init(label: label, help: help, picked: picked, act: act) { EmptyView() }
    }
}

/// A number set with a slider: what it is, where it stands, and what it does.
struct NumberRow: View {
    @Environment(\.pal) var pal
    let label: String
    let value: String
    var help = ""
    @Binding var at: Double
    let range: ClosedRange<Double>
    var step = 1.0
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Flow(spacing: 4, alignment: .firstTextBaseline) {
                Text(label).font(.strong)
                Spacer(minLength: 0)
                Text(value).font(.figure).foregroundStyle(pal.dim)
            }
            .accessibilityHidden(true)
            if !help.isEmpty { Text(help).font(.small).foregroundStyle(pal.dim) }
            // The step is applied here: a stepped Slider draws a tick for every one of them.
            Slider(value: Binding(get: { at }, set: { at = ($0 / step).rounded() * step }), in: range)
                .tint(pal.accentInk)
                .accessibilityLabel(label).accessibilityValue(value)
        }
        .rowPadding().setting(label)
    }
}

struct RowPress: ButtonStyle {
    @Environment(\.pal) var pal
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.background(configuration.isPressed ? pal.raised : .clear)
    }
}

/// The setting a search landed on glows, and its section scrolls to it.
private struct LitKey: EnvironmentKey { static let defaultValue: String? = nil }
extension EnvironmentValues { var lit: String? { get { self[LitKey.self] } set { self[LitKey.self] = newValue } } }
private struct Setting: ViewModifier {
    @Environment(\.pal) var pal
    @Environment(\.lit) var lit
    let name: String
    func body(content: Content) -> some View {
        content.background(lit == name ? pal.accent.opacity(0.22) : .clear).id(name)
    }
}
extension View { func setting(_ name: String) -> some View { modifier(Setting(name: name)) } }

// MARK: Controls

/// One choice among a few: the system's segments, or its menu once the type is very large.
struct Segments: View {
    @Environment(\.dynamicTypeSize) var type
    let label: String
    let options: [String]
    @Binding var picked: Int
    var body: some View {
        let picker = Picker(label, selection: $picked) {
            ForEach(options.indices, id: \.self) { Text(options[$0]).tag($0) }
        }
        if type.isAccessibilitySize {
            picker.pickerStyle(.menu).buttonStyle(.glass)
        } else {
            picker.pickerStyle(.segmented)
        }
    }
}

enum Weight { case plain, primary, danger }

/// A Liquid Glass button in the app's own type.
struct Act: View {
    @Environment(\.pal) var pal
    let label: String
    var icon: String?
    var weight: Weight = .plain
    var wide = false
    let act: () -> Void

    init(_ label: String, icon: String? = nil, _ weight: Weight = .plain, wide: Bool = false, act: @escaping () -> Void) {
        self.label = label; self.icon = icon; self.weight = weight; self.wide = wide; self.act = act
    }

    var body: some View {
        if weight == .primary {
            Button(action: act) { words.foregroundStyle(pal.onAccent) }.buttonStyle(.glassProminent).tint(pal.accent)
        } else {
            Button(role: weight == .danger ? .destructive : nil, action: act) {
                words.foregroundStyle(weight == .danger ? pal.bad : pal.text)
            }.buttonStyle(.glass)
        }
    }
    private var words: some View {
        HStack(spacing: 7) {
            if let icon { Image(systemName: icon).accessibilityHidden(true) }
            Text(label).multilineTextAlignment(.leading)
        }
        .font(.strong).padding(.horizontal, 4).frame(maxWidth: wide ? .infinity : nil, minHeight: 28)
    }
}

/// A round Liquid Glass button of one glyph, which always says its name to VoiceOver.
struct IconAct: View {
    @Environment(\.pal) var pal
    let label: String
    let icon: String
    var ink: Color?
    let act: () -> Void
    var body: some View {
        Button(action: act) {
            Image(systemName: icon).font(.strong).foregroundStyle(ink ?? pal.text).frame(width: 28, height: 28)
        }
        .buttonStyle(.glass).buttonBorderShape(.circle).accessibilityLabel(label)
    }
}

struct Chip: View {
    @Environment(\.pal) var pal
    let label: String
    var icon: String?
    var selected = false
    let act: () -> Void
    var body: some View {
        Button(action: act) {
            HStack(spacing: 6) {
                if let icon { Image(systemName: icon).accessibilityHidden(true) }
                Text(label)
            }
            .font(.smallStrong).foregroundStyle(selected ? pal.accentInk : pal.text)
            .padding(.horizontal, 14).frame(minHeight: 40)
            .contentShape(.capsule)
            .glassEffect(.regular.interactive(), in: .capsule)
            .overlay(Capsule().strokeBorder(selected ? pal.accentInk : .clear, lineWidth: 1.5))
        }
        .buttonStyle(.plain).accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// A row that scrolls sideways past the page's edges.
struct Sideways<Content: View>: View {
    var spacing: CGFloat = 8
    @ViewBuilder var content: Content
    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) { HStack(alignment: .top, spacing: spacing) { content } }
            .scrollClipDisabled()
    }
}

/// A text field: the system's own, so it selects, copies and pastes as everywhere on iOS.
struct Field: View {
    @Environment(\.pal) var pal
    let label: String
    var hint = ""
    @Binding var text: String
    var keyboard: UIKeyboardType = .default
    var wrong = false
    var submit: () -> Void = {}
    var body: some View {
        TextField(label, text: $text, prompt: Text(hint.isEmpty ? label : hint).foregroundStyle(pal.dim))
            .font(.input).foregroundStyle(pal.text)
            .keyboardType(keyboard).textInputAutocapitalization(.never).autocorrectionDisabled()
            .submitLabel(.done).onSubmit(submit)
            .padding(.horizontal, 14).frame(minHeight: 46)
            .background(pal.raised, in: .rect(cornerRadius: 14, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(wrong ? pal.bad : pal.line))
            .accessibilityLabel(label)
    }
}

/// A tap outside a text field ends editing, on every page and sheet of the window. The tap
/// still reaches what it landed on, and one inside a field is left to the field.
struct TapOutsideEndsEditing: UIViewRepresentable {
    func makeUIView(context: Context) -> Installer { Installer() }
    func updateUIView(_ view: Installer, context: Context) {}

    final class Installer: UIView, UIGestureRecognizerDelegate {
        private lazy var tap: UITapGestureRecognizer = {
            let t = UITapGestureRecognizer(target: self, action: #selector(end))
            t.cancelsTouchesInView = false
            t.delegate = self
            return t
        }()
        override func didMoveToWindow() {
            super.didMoveToWindow()
            window?.addGestureRecognizer(tap)
        }
        @objc private func end() { tap.view?.endEditing(true) }
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
            var v = touch.view
            while let at = v {
                if at is UITextInput || at is UISearchBar { return false }
                v = at.superview
            }
            return true
        }
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }
    }
}

// MARK: Posters

/// A poster's stand-in: a gradient of the show's own tint and its initials.
struct Poster: View {
    let title: String
    let hue: Double
    var radius: CGFloat = 12
    var body: some View {
        GeometryReader { g in
            let w = g.size.width
            ZStack {
                LinearGradient(colors: [Color(hue: hue, saturation: 0.45, brightness: 0.62),
                                        Color(hue: (hue + 0.07).truncatingRemainder(dividingBy: 1), saturation: 0.62, brightness: 0.24)],
                               startPoint: .topLeading, endPoint: .bottomTrailing)
                Circle().fill(.white.opacity(0.10)).frame(width: w * 1.1).offset(x: w * 0.35, y: -w * 0.45)
                Text(Fmt.initials(title)).font(.custom("Archivo Display", fixedSize: w * 0.46)).foregroundStyle(.white.opacity(0.92))
            }
            .frame(width: w, height: g.size.height)
        }
        .aspectRatio(2 / 3, contentMode: .fit)
        .clipShape(.rect(cornerRadius: radius, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: radius, style: .continuous).strokeBorder(.white.opacity(0.12), lineWidth: 0.5))
        .accessibilityHidden(true)
    }
}

/// A poster with its episode code on it, the title and one line under it.
struct Tile: View {
    @Environment(\.pal) var pal
    @Environment(\.dynamicTypeSize) var type
    let title: String
    let hue: Double
    var badge = ""
    var line = ""
    /// The line counts down to something.
    var soon = false
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Poster(title: title, hue: hue)
                .overlay(alignment: .bottomLeading) {
                    if !badge.isEmpty {
                        Text(badge).font(.custom("B612", fixedSize: 10.5)).foregroundStyle(.white)
                            .padding(.horizontal, 7).padding(.vertical, 4)
                            .background(.black.opacity(0.62), in: .capsule).padding(6)
                    }
                }
                .padding(.bottom, 3)
            Text(title).font(.smallStrong).foregroundStyle(pal.text).lineLimit(type.isAccessibilitySize ? 3 : 2)
            if !line.isEmpty { Text(line).font(.figure).foregroundStyle(soon ? pal.accentInk : pal.dim).lineLimit(type.isAccessibilitySize ? 2 : 1) }
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .contentShape(.rect)
        .accessibilityElement(children: .combine)
    }
}

/// Tiles in rows that share a top edge, however long a title runs.
struct TileGrid<Content: View>: View {
    @Environment(\.dynamicTypeSize) var type
    @ViewBuilder var content: Content
    var body: some View {
        let column = GridItem(.flexible(), spacing: 12, alignment: .top)
        LazyVGrid(columns: Array(repeating: column, count: type.isAccessibilitySize ? 2 : 3), alignment: .leading, spacing: 20) { content }
    }
}

/// A series' tile, with what a poster held down offers.
struct SeriesTile: View {
    @Environment(\.dynamicTypeSize) var type
    @Environment(Store.self) var store
    let series: Series
    let device: LibraryDevice
    var badge = ""
    var line = ""
    var soon = false
    var width: CGFloat?
    var body: some View {
        NavigationLink(value: ShowRoute(id: series.id, device: device)) {
            Tile(title: series.title, hue: series.hue, badge: badge, line: line, soon: soon)
                .frame(width: width.map { type.isAccessibilitySize ? $0 * 1.4 : $0 })
        }
        .buttonStyle(.plain)
        .contextMenu {
            if device == .phone {
                Button("Get episodes", systemImage: "arrow.down.circle") { store.openGet(series) }
                if series.episodesOnDisk > 0 {
                    Button("Delete episodes", systemImage: "trash", role: .destructive) {
                        store.paths[store.tab, default: NavigationPath()].append(ShowRoute(id: series.id, device: device, deleting: true))
                    }
                }
            }
        }
    }
}

/// How far along something is.
struct ProgressLine: View {
    @Environment(\.pal) var pal
    let share: Double
    var ink: Color?
    var body: some View {
        Capsule().fill(pal.track).frame(height: 5).overlay(alignment: .leading) {
            GeometryReader { g in Capsule().fill(ink ?? pal.accentInk).frame(width: g.size.width * min(max(share, 0), 1)) }
        }
        .accessibilityHidden(true)
    }
}

// MARK: Sheets and notices

extension View {
    /// A sheet's own bar and size. `save` puts the confirming button in the bar.
    func sheetBar(_ title: String, tall: Bool = false, save: (label: String, on: Bool, act: () -> Void)? = nil) -> some View {
        modifier(SheetBar(title: title, tall: tall, save: save))
    }
}
private struct SheetBar: ViewModifier {
    @Environment(\.pal) var pal
    @Environment(\.dismiss) var dismiss
    @Environment(\.dynamicTypeSize) var type
    let title: String
    let tall: Bool
    let save: (label: String, on: Bool, act: () -> Void)?
    func body(content: Content) -> some View {
        NavigationStack {
            content
                .navigationTitle(title).navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) { Button(save == nil ? "Close" : "Cancel", systemImage: "xmark") { dismiss() } }
                    if let save {
                        ToolbarItem(placement: .confirmationAction) {
                            Button { save.act(); dismiss() } label: { Text(save.label).font(.strong).foregroundStyle(save.on ? pal.onAccent : pal.dim) }
                                .buttonStyle(.glassProminent).tint(pal.accent).disabled(!save.on)
                        }
                    }
                }
        }
        .presentationDetents(tall || type.isAccessibilitySize ? [.large] : [.medium, .large])
        .presentationDragIndicator(.visible)
        .presentationBackground(pal.ground)
    }
}

/// What was just done, said over the page for a few seconds.
struct NoticeBar: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    let notice: Notice
    var body: some View {
        HStack(spacing: 12) {
            Text(notice.text).font(.normal).foregroundStyle(pal.text)
            if let undo = notice.undo {
                Spacer(minLength: 0)
                Button("Undo") { undo(); withAnimation(.snappy) { store.notice = nil } }.font(.strong).foregroundStyle(pal.accentInk)
            }
        }
        .padding(.horizontal, 18).padding(.vertical, 14)
        .glassEffect(.regular, in: .rect(cornerRadius: 24, style: .continuous))
        .padding(.horizontal, 18).padding(.bottom, 8)
        .transition(.move(edge: .bottom).combined(with: .opacity))
        .task(id: notice.id) {
            AccessibilityNotification.Announcement(notice.text).post()
            guard (try? await Task.sleep(for: .seconds(4))) != nil else { return }
            withAnimation(.snappy) { store.notice = nil }
        }
    }
}
