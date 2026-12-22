import SwiftUI

struct HomeScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store

    var body: some View {
        Page {
            Text("On this phone, \(store.phoneSeries.count) shows").font(figure(10)).foregroundStyle(pal.dim)
            if let (s, a) = store.hero { nextUp(s, a) }
            let rest = Array(store.coming.dropFirst().prefix(4))
            SectionHead(title: store.hero == nil ? "Coming up" : "After that", note: rest.isEmpty ? "Nothing in the next week." : "")
            ForEach(rest, id: \.1.at) { s, a in
                NavigationLink(value: s.id) { row(s, a) }.buttonStyle(.plain)
            }
            shelf("Recently watched", store.recentlyWatched)
            shelf("Recently downloaded", store.recentlyDownloaded)
        }
        .navigationTitle("Home")
        .navigationDestination(for: UInt64.self) { ShowScreen(id: $0) }
    }

    func nextUp(_ s: Series, _ a: Airing) -> some View {
        NavigationLink(value: s.id) {
            HStack(spacing: 14) {
                Poster(hue: s.hue, radius: 6).frame(width: 96)
                VStack(alignment: .leading, spacing: 6) {
                    Text("Next to air").font(figure(10)).foregroundStyle(pal.dim)
                    Text(s.title).font(face(22)).foregroundStyle(pal.text).multilineTextAlignment(.leading)
                    Text("Episode \(a.episode)").font(figure(11)).foregroundStyle(pal.dim)
                    Text(Fmt.countdown(a.at)).font(figure(20)).foregroundStyle(pal.accent)
                }
                Spacer(minLength: 0)
            }
            .padding(12).glassEffect(.regular, in: .rect(cornerRadius: 20))
        }.buttonStyle(.plain)
    }

    func row(_ s: Series, _ a: Airing) -> some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Poster(hue: s.hue, radius: 3).frame(width: 34)
                VStack(alignment: .leading, spacing: 2) {
                    Text(s.title).font(face(15)).foregroundStyle(pal.text)
                    Text("Episode \(a.episode)").font(figure(11)).foregroundStyle(pal.dim)
                }
                Spacer()
                Text(Fmt.date(Date(timeIntervalSince1970: TimeInterval(a.at)), "EEE HH:mm")).font(figure(11)).foregroundStyle(pal.dim)
            }.padding(.vertical, 6)
            Rule()
        }
    }

    @ViewBuilder func shelf(_ title: String, _ items: [Series]) -> some View {
        SectionHead(title: title, note: "\(items.count)").padding(.top, 8)
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .top, spacing: 10) {
                ForEach(items) { s in
                    NavigationLink(value: s.id) {
                        VStack(alignment: .leading, spacing: 3) {
                            Poster(hue: s.hue, radius: 6).frame(width: 108)
                            Text(s.title).font(face(12, strong: true)).foregroundStyle(pal.text).lineLimit(2)
                                .multilineTextAlignment(.leading).frame(width: 108, alignment: .leading)
                        }
                    }.buttonStyle(.plain)
                }
            }
        }.scrollClipDisabled()
    }
}
