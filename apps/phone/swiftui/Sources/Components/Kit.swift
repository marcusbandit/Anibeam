import SwiftUI

struct SectionLabel: View {
    @Environment(\.pal) var pal
    let t: String
    init(_ t: String) { self.t = t }
    var body: some View { Text(t.uppercased()).font(figure(10)).tracking(1.0).foregroundStyle(pal.dim) }
}

struct Rule: View {
    @Environment(\.pal) var pal
    var body: some View { Rectangle().fill(pal.line).frame(height: 0.5) }
}

struct ProgressLine: View {
    @Environment(\.pal) var pal
    let f: Double
    var h: CGFloat = 3
    var body: some View {
        Rectangle().fill(pal.text.opacity(0.15)).frame(height: h).overlay(alignment: .leading) {
            GeometryReader { g in Rectangle().fill(pal.accent).frame(width: g.size.width * min(max(f, 0), 1)) }
        }
    }
}

/// Moving sweep over a placeholder.
private struct Shimmer: ViewModifier {
    @State private var phase: CGFloat = -1
    func body(content: Content) -> some View {
        content.overlay(
            GeometryReader { g in
                LinearGradient(colors: [.clear, .white.opacity(0.25), .clear], startPoint: .leading, endPoint: .trailing)
                    .frame(width: g.size.width * 0.6)
                    .offset(x: phase * g.size.width * 1.6)
            }.mask(content)
        )
        .onAppear { withAnimation(.linear(duration: 1.6).repeatForever(autoreverses: false)) { phase = 1 } }
    }
}
extension View { func shimmer() -> some View { modifier(Shimmer()) } }

/// A poster stand-in, tinted by a hue until the real image arrives.
struct Poster: View {
    var hue: Double = 0.6
    var radius: CGFloat = 6
    var body: some View {
        RoundedRectangle(cornerRadius: radius, style: .continuous)
            .fill(Color(hue: hue, saturation: 0.18, brightness: 0.55).opacity(0.55))
            .aspectRatio(2.0 / 3.0, contentMode: .fit)
            .shimmer()
    }
}

/// A grey bar standing in for a line of text.
struct Bar: View {
    var w: CGFloat = 100
    var body: some View { Capsule().fill(Color.gray.opacity(0.3)).frame(width: w, height: 10).shimmer() }
}

/// A page's scroll body on the palette's ground.
struct Page<Content: View>: View {
    @Environment(\.pal) var pal
    @ViewBuilder var content: Content
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) { content }
                .padding(.horizontal, 18).padding(.top, 4).padding(.bottom, 12)
        }
        .background(pal.ground.ignoresSafeArea())
    }
}

/// A heading with an optional note at its right, like the app's SectionHead.
struct SectionHead: View {
    @Environment(\.pal) var pal
    let title: String
    var note: String = ""
    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            SectionLabel(title)
            Spacer()
            if !note.isEmpty { Text(note).font(figure(10)).foregroundStyle(pal.dim) }
        }
    }
}

/// A row of a poster, title and trailing detail.
struct SeriesRow: View {
    @Environment(\.pal) var pal
    let series: Series
    var detail: String
    var progress: Double? = nil
    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Poster(hue: series.hue, radius: 3).frame(width: 30)
                VStack(alignment: .leading, spacing: 4) {
                    Text(series.title).font(face(15)).foregroundStyle(pal.text)
                    if let progress { ProgressLine(f: progress, h: 2).frame(width: 120) }
                }
                Spacer()
                Text(detail).font(figure(11)).foregroundStyle(pal.dim)
            }.padding(.vertical, 7)
            Rule()
        }
    }
}
