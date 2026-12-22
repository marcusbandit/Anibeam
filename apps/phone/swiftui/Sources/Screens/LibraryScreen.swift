import SwiftUI

struct LibraryScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var query = ""

    var items: [Series] {
        query.isEmpty ? store.series : store.series.filter { $0.title.localizedCaseInsensitiveContains(query) }
    }
    var note: String {
        store.device == .phone ? "This phone, \(store.phoneSeries.count) shows" : "\(store.source.computerName), synced 3h ago"
    }

    var body: some View {
        @Bindable var store = store
        Page {
            HStack {
                GlassEffectContainer(spacing: 6) {
                    HStack(spacing: 6) {
                        ForEach(LibraryDevice.allCases, id: \.self) { d in pill(d) }
                    }
                }
                Spacer()
            }
            Text(note).font(figure(10)).foregroundStyle(pal.dim)
            if items.isEmpty {
                Text(query.isEmpty ? "Nothing on this phone yet." : "Nothing matches \"\(query)\".").font(face(14)).foregroundStyle(pal.dim)
            }
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10, alignment: .top), count: 3), spacing: 14) {
                ForEach(items) { s in
                    NavigationLink(value: s.id) {
                        VStack(alignment: .leading, spacing: 3) {
                            Poster(hue: s.hue, radius: 6)
                            Text(s.title).font(face(12, strong: true)).lineLimit(2).multilineTextAlignment(.leading).foregroundStyle(pal.text)
                            Text("\(s.episodesOnDisk) on disk").font(figure(9)).foregroundStyle(pal.dim)
                        }
                    }.buttonStyle(.plain)
                }
            }
            if store.device == .phone {
                Text("\(store.source.usedByEpisodes) on the phone, \(store.source.freeOnPhone) free")
                    .font(figure(10)).foregroundStyle(pal.dim).padding(.top, 8)
                Text("Hold a poster to get more episodes or delete them.").font(face(12)).foregroundStyle(pal.dim)
            }
        }
        .navigationTitle("Library")
        .searchable(text: $query, prompt: store.device == .phone ? "Search this phone" : "Search \(store.source.computerName)")
    }

    @ViewBuilder func pill(_ d: LibraryDevice) -> some View {
        let label = Text(d == .phone ? "This phone" : "Your computer").font(face(14, strong: true)).padding(.horizontal, 6)
        if store.device == d {
            Button {} label: { label.foregroundStyle(pal.onAccent) }.buttonStyle(.glassProminent).tint(pal.accent)
        } else {
            Button { withAnimation(.snappy) { store.device = d } } label: { label.foregroundStyle(pal.text) }.buttonStyle(.glass)
        }
    }
}
