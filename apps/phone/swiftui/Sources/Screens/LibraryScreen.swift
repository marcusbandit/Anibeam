import SwiftUI

struct LibraryScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var query = ""
    @State private var synced = "3h ago"

    var body: some View {
        @Bindable var store = store
        let device = store.libraryDevice
        let words = query.trimmingCharacters(in: .whitespaces)
        let items = store.search(device, query)
        Page {
            PageNote(device == .phone ? "This phone, \(Fmt.count(store.series(.phone).count, "show"))" : "\(store.name(.computer)), synced \(synced)")
            if store.devices.count > 1 {
                Segments(label: "Library", options: store.devices.map(store.name),
                         picked: Binding(get: { store.libraryDevice.rawValue }, set: { store.libraryDevice = LibraryDevice(rawValue: $0)! }))
            }
            if device == .phone, !words.isEmpty {
                Act("Find \"\(words)\" in Downloads", icon: "arrow.down.circle") {
                    store.openGet(GetRoute(id: nil, title: words, hue: 0.6, total: 12))
                }
            }
            if items.isEmpty {
                EmptyNote(title: !words.isEmpty ? "Nothing matches \"\(words)\"." : device == .phone ? "Nothing on this phone yet." : "That device has nothing in its library.",
                          text: words.isEmpty && device == .phone ? "Episodes you download on this phone land here. Find a show in Downloads." : "")
            }
            TileGrid {
                ForEach(items) { s in
                    if let a = s.nextAiring {
                        SeriesTile(series: s, device: device, badge: Fmt.code(a.episode), line: Fmt.span(a.at - store.now), soon: true)
                    } else {
                        SeriesTile(series: s, device: device, line: device == .phone ? "\(s.episodesOnDisk) on phone" : "\(s.episodesOnDisk) on disk")
                    }
                }
            }
            if device == .phone, words.isEmpty, !items.isEmpty {
                Text("Hold a poster to get more episodes or delete them.").font(.small).foregroundStyle(pal.dim)
            }
        }
        .refreshable { if device == .computer { synced = "just now" } }
        .navigationTitle("Library")
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always),
                    prompt: device == .phone ? "Search this phone" : "Search \(store.name(.computer))")
        .toolbar {
            if device == .computer {
                ToolbarItem(placement: .topBarTrailing) { Button("Refresh", systemImage: "arrow.clockwise") { synced = "just now" } }
            }
        }
    }
}
