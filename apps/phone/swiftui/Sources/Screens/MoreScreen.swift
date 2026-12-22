import SwiftUI

/// More: the real app's settings index (apps/phone/ui/pages/more.slint), in its order.
struct MoreScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store

    private var sections: [(String, String)] {
        [("Accounts", "Syncing to AniList and MAL"),
         ("Downloads", "Wi-Fi only, no cap"),
         ("Streaming", "Auto, 720p on mobile data or a relay"),
         ("Subtitles", "Size, position, font, colors, and box"),
         ("Source lists", "No source list yet"),
         ("Connection", "Not checked yet"),
         ("Your computer", store.useComputerAsDefault ? "Default library" : "Not connected yet"),
         ("App icon", "Default"),
         ("Stats", "A year of watching"),
         ("Data", "Back up, restore, image cache"),
         ("Appearance", "Follows the phone"),
         ("Language", "Same as the phone: English"),
         ("Activity", "What Anibeam did, newest first"),
         ("About", "Anibeam 0.1 (build 1)")]
    }

    var body: some View {
        Page {
            Text("Settings").font(figure(10)).foregroundStyle(pal.dim)
            VStack(spacing: 0) {
                ForEach(Array(sections.enumerated()), id: \.offset) { i, s in
                    NavigationLink { SectionScreen(title: s.0, status: s.1) } label: {
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(s.0).font(face(16)).foregroundStyle(pal.text)
                                Text(s.1).font(figure(10)).foregroundStyle(pal.dim).lineLimit(1)
                            }
                            Spacer()
                            Image(systemName: "chevron.right").font(.system(size: 12)).foregroundStyle(pal.dim)
                        }.padding(.vertical, 11)
                    }.buttonStyle(.plain)
                    if i < sections.count - 1 { Rule() }
                }
            }.padding(.horizontal, 16).glassEffect(.regular, in: .rect(cornerRadius: 20))
        }
        .navigationTitle("More")
    }
}

/// One settings section. Accounts, Your computer and Appearance carry their real rows;
/// the rest show their status until the design for them lands.
struct SectionScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    let title: String
    let status: String

    var body: some View {
        @Bindable var store = store
        Page {
            switch title {
            case "Accounts":
                card { row("AniList", "Signed in"); Rule(); row("MyAnimeList", "Signed out") }
                Text("Episodes you watch here update your lists, and your list progress shows up in your library.")
                    .font(face(12)).foregroundStyle(pal.dim)
            case "Your computer":
                SectionLabel("Your computer's Anibeam")
                card {
                    row("Address", store.source.computerName + ":8790"); Rule()
                    Toggle("Use as default library", isOn: $store.useComputerAsDefault).font(face(16)).tint(pal.accent).padding(.vertical, 7)
                }
                Text("Its library shows in Library, and its episodes play here. A name like my-computer or an address like 100.64.0.1.")
                    .font(face(12)).foregroundStyle(pal.dim)
                HStack { Button("Test") {}.buttonStyle(.glass); Button("Save") {}.buttonStyle(.glassProminent).tint(pal.accent) }
            case "Appearance":
                card {
                    ForEach(Pal.all, id: \.id) { p in
                        row(p.name, p.id == pal.id ? "Active" : p.dark ? "Dark" : "Light")
                        if p.id != Pal.all.last?.id { Rule() }
                    }
                }
                Text("The skeleton picks its palette at launch with -palette <id>.").font(face(12)).foregroundStyle(pal.dim)
            case "Downloads":
                card {
                    row("Storage cap", "No cap"); Rule()
                    row("Wi-Fi only", "On"); Rule()
                    row("Rolling downloads", "When asked")
                }
            default:
                Text(status).font(face(15)).foregroundStyle(pal.dim)
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
    }

    func card<C: View>(@ViewBuilder _ c: () -> C) -> some View {
        VStack(spacing: 0) { c() }.padding(.horizontal, 16).glassEffect(.regular, in: .rect(cornerRadius: 18))
    }
    func row(_ l: String, _ v: String) -> some View {
        HStack { Text(l).font(face(16)).foregroundStyle(pal.text); Spacer(); Text(v.uppercased()).font(figure(11)).foregroundStyle(pal.dim) }.padding(.vertical, 11)
    }
}
