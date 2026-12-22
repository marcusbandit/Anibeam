import SwiftUI

/// The series page: head, list and fix actions, episodes, characters, related, recommendations.
struct ShowScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    let id: UInt64
    @State private var status = "Watching"

    var series: Series? { (store.source.series(on: .computer)).first { $0.id == id } }

    var body: some View {
        if let s = series { content(s) } else { Text("Not found") }
    }

    func content(_ s: Series) -> some View {
        Page {
            HStack(alignment: .top, spacing: 14) {
                Poster(hue: s.hue, radius: 6).frame(width: 104)
                VStack(alignment: .leading, spacing: 6) {
                    Text(s.title).font(face(25, strong: true)).foregroundStyle(pal.text)
                    SectionLabel("\(s.format ?? "TV") - \(s.totalEpisodes ?? 0) eps - \(s.season ?? "") \(s.year ?? 0)")
                    Bar(w: 170); Bar(w: 150); Bar(w: 110)
                }
            }
            actions
            SectionHead(title: "Tracking").padding(.top, 8)
            HStack(spacing: 8) {
                tracker("AniList", "Watching \(s.progress ?? 0)/\(s.totalEpisodes ?? 0)")
                tracker("MyAnimeList", "Syncing")
                Spacer()
            }
            HStack {
                SectionHead(title: "Episodes")
                Button("Get episodes") {}.font(face(13, strong: true)).buttonStyle(.glass)
            }.padding(.top, 8)
            ForEach(s.episodes) { e in
                VStack(spacing: 0) {
                    HStack(spacing: 10) {
                        Text(String(format: "%02d", Int(e.number))).font(figure(12)).foregroundStyle(pal.dim)
                        Text(e.title ?? e.code).font(face(15)).foregroundStyle(pal.text)
                        Spacer()
                        Image(systemName: e.watched ? "checkmark.circle.fill" : "circle").foregroundStyle(e.watched ? pal.ok : pal.dim)
                    }.padding(.vertical, 6)
                    Rule()
                }
            }
            strip("Characters", count: 8, round: true)
            strip("Related", count: 4, round: false)
            strip("Recommendations", count: 6, round: false)
        }
        .navigationBarTitleDisplayMode(.inline)
        .navigationTitle("Library")
    }

    var actions: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            GlassEffectContainer(spacing: 8) {
                HStack(spacing: 8) {
                    Menu {
                        ForEach(["Watching", "Planning", "Completed", "On hold", "Dropped"], id: \.self) { n in Button(n) { status = n } }
                    } label: { chip(status, "list.bullet") }
                    chip("Score", "star")
                    Menu {
                        Button("Change dates") {}; Button("Find a match") {}; Button("Rescan folder") {}
                    } label: { chip("Fixes", "wrench.and.screwdriver") }
                    chip("Add notes", "note.text")
                }
            }
        }
    }

    func chip(_ t: String, _ icon: String) -> some View {
        Label(t, systemImage: icon).font(face(13, strong: true)).foregroundStyle(pal.text)
            .padding(.horizontal, 12).padding(.vertical, 8).glassEffect(.regular.interactive(), in: .capsule)
    }

    func tracker(_ n: String, _ v: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(n).font(face(14, strong: true)).foregroundStyle(pal.text)
            Text(v.uppercased()).font(figure(10)).foregroundStyle(pal.dim)
        }.padding(.horizontal, 14).padding(.vertical, 9).glassEffect(.regular, in: .rect(cornerRadius: 16))
    }

    func strip(_ title: String, count: Int, round: Bool) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHead(title: title).padding(.top, 8)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 10) {
                    ForEach(0..<count, id: \.self) { i in
                        VStack(spacing: 4) {
                            if round { Circle().fill(Color.gray.opacity(0.3)).frame(width: 64, height: 64).shimmer() }
                            else { Poster(hue: Double(i) * 0.13, radius: 6).frame(width: 84) }
                            Bar(w: 60)
                        }
                    }
                }
            }
        }
    }
}
