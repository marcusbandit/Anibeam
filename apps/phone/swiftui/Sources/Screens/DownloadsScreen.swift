import SwiftUI

struct DownloadsScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var query = ""

    var active: [Torrent] { store.source.torrents.filter { $0.state == "downloading" } }
    var done: [Torrent] { store.source.torrents.filter { $0.state != "downloading" } }

    var body: some View {
        Page {
            Text("\(store.source.freeOnPhone) free on the phone. Wi-Fi only").font(figure(10)).foregroundStyle(pal.dim)
            SectionHead(title: "Downloading", note: "\(active.count) downloads")
            ForEach(active) { t in
                VStack(alignment: .leading, spacing: 6) {
                    HStack { Text(t.name).font(face(15)).foregroundStyle(pal.text); Spacer()
                        Text("\(Int(t.progress * 100))%").font(figure(11)).foregroundStyle(pal.dim) }
                    ProgressLine(f: t.progress)
                    HStack {
                        Text(String(format: "%.1f MB/s", Double(t.downloadSpeed) / 1_000_000)).font(figure(10)).foregroundStyle(pal.dim)
                        Spacer()
                        Button("Pause") {}.font(face(13, strong: true)).buttonStyle(.glass)
                    }
                }.padding(12).glassEffect(.regular, in: .rect(cornerRadius: 16))
            }
            SectionHead(title: "Finished", note: "\(done.count) episodes").padding(.top, 8)
            ForEach(done) { t in
                VStack(spacing: 0) {
                    HStack { Text(t.name).font(face(15)).foregroundStyle(pal.text); Spacer()
                        Image(systemName: "checkmark.circle.fill").foregroundStyle(pal.ok) }.padding(.vertical, 8)
                    Rule()
                }
            }
            SectionHead(title: "Sources").padding(.top, 8)
            ForEach(store.source.subscriptions) { s in
                HStack { Text(s.title).font(face(15)).foregroundStyle(pal.text); Spacer()
                    Text(Fmt.episodes(Int(s.fileCount))).font(figure(11)).foregroundStyle(pal.dim) }
            }
        }
        .navigationTitle("Downloads")
        .searchable(text: $query, prompt: "A show, or a release name")
    }
}
