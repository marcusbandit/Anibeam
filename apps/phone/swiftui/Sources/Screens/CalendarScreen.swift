import SwiftUI

struct CalendarScreen: View {
    @Environment(\.pal) var pal
    @Environment(Store.self) var store
    @State private var pick = 0
    @State private var mode = 0

    var days: [Date] { (0..<7).map { Calendar.current.date(byAdding: .day, value: $0, to: Calendar.current.startOfDay(for: Date()))! } }

    var body: some View {
        Page {
            Text("\(store.coming.count) episodes in the next 7 days").font(figure(10)).foregroundStyle(pal.dim)
            Picker("", selection: $mode) { Text("Days").tag(0); Text("Week").tag(1) }.pickerStyle(.segmented)
            if mode == 0 { strip; dayList } else { week }
        }
        .navigationTitle("Calendar")
        .navigationDestination(for: UInt64.self) { ShowScreen(id: $0) }
    }

    var strip: some View {
        GlassEffectContainer(spacing: 6) {
            HStack(spacing: 6) {
                ForEach(0..<7, id: \.self) { i in
                    Button { withAnimation(.snappy) { pick = i } } label: {
                        VStack(spacing: 2) {
                            Text(Fmt.date(days[i], "EEE").uppercased()).font(figure(9))
                            Text(Fmt.date(days[i], "d")).font(face(18, strong: true))
                            HStack(spacing: 2) {
                                ForEach(0..<store.airing(on: days[i]).count, id: \.self) { _ in Circle().frame(width: 4, height: 4) }
                            }.frame(height: 4)
                        }
                        .foregroundStyle(pick == i ? pal.onAccent : pal.text)
                        .frame(maxWidth: .infinity).padding(.vertical, 8)
                        .glassEffect(pick == i ? .regular.tint(pal.accent).interactive() : .regular.interactive(), in: .rect(cornerRadius: 14))
                    }.buttonStyle(.plain)
                }
            }
        }
    }

    var dayList: some View {
        let items = store.airing(on: days[pick])
        return VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(pick == 0 ? "Today" : Fmt.date(days[pick], "EEEE")).font(face(22, strong: true))
                SectionLabel(Fmt.date(days[pick], "d MMMM"))
            }
            Rule()
            if items.isEmpty { Text("Nothing airs today.").font(face(14)).foregroundStyle(pal.dim) }
            ForEach(items, id: \.1.at) { s, a in
                NavigationLink(value: s.id) {
                    VStack(spacing: 0) {
                        HStack(spacing: 12) {
                            Text(Fmt.time(a.at)).font(figure(13)).frame(width: 52, alignment: .leading).foregroundStyle(pal.text)
                            Poster(hue: s.hue, radius: 6).frame(width: 34)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(s.title).font(face(15, strong: true)).foregroundStyle(pal.text)
                                Text("Episode \(a.episode)").font(figure(11)).foregroundStyle(pal.dim)
                            }
                            Spacer()
                            Text("Get").font(face(13, strong: true)).foregroundStyle(pal.accent)
                        }.padding(.vertical, 8)
                        Rule()
                    }
                }.buttonStyle(.plain)
            }
        }
    }

    var week: some View {
        ForEach(0..<7, id: \.self) { i in
            let items = store.airing(on: days[i])
            VStack(spacing: 0) {
                Rule()
                HStack(alignment: .top, spacing: 12) {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(Fmt.date(days[i], "EEE").uppercased()).font(figure(11)).foregroundStyle(i == 0 ? pal.accent : pal.dim)
                        Text(Fmt.date(days[i], "d")).font(face(24, strong: true)).foregroundStyle(i == 0 ? pal.accent : pal.text)
                    }.frame(width: 44, alignment: .leading)
                    VStack(alignment: .leading, spacing: 6) {
                        if items.isEmpty { Text("Nothing").font(face(15)).foregroundStyle(pal.dim) }
                        ForEach(items, id: \.1.at) { s, a in
                            HStack { Text(s.title).font(face(15)).foregroundStyle(pal.text); Spacer(); Text("Ep \(a.episode) - \(Fmt.time(a.at))").font(figure(11)).foregroundStyle(pal.dim) }
                        }
                    }
                }.padding(.vertical, 9)
            }
        }
    }
}
