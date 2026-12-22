import Foundation

/// Placeholder library, shaped like a host-api snapshot.
struct FakeData: LibrarySource {
    var computerName = "my-computer"
    var freeOnPhone = "41 GB"
    var usedByEpisodes = "6.2 GB"

    private static let now = Int64(Date().timeIntervalSince1970)
    private static func at(day: Int, hour: Int, minute: Int = 0) -> Int64 {
        let cal = Calendar.current
        let d = cal.date(byAdding: .day, value: day, to: cal.startOfDay(for: Date()))!
        return Int64(cal.date(bySettingHour: hour, minute: minute, second: 0, of: d)!.timeIntervalSince1970)
    }

    private static func make(_ id: UInt64, _ title: String, _ total: UInt32, _ progress: UInt32, _ hue: Double,
                             _ airs: [(Int, Int, Int)] = [], _ age: Int64 = 1) -> Series {
        let eps = (1...min(total, 12)).map { n in
            Episode(key: "\(id)-\(n)", file: UInt64(id * 100) + UInt64(n), number: Double(n), season: 1,
                    code: String(format: "S01E%02d", n), title: Self.episodeTitles[Int(n - 1) % Self.episodeTitles.count],
                    watched: n <= progress, airedAt: now - Int64(total - n) * 604_800)
        }
        let up = airs.enumerated().map { i, a in Airing(episode: progress + UInt32(i) + 1, season: 1, at: at(day: a.0, hour: a.1, minute: a.2)) }
        return Series(id: id, kind: .show, title: title, titles: Titles(romaji: title, english: title, native: nil),
                      status: "RELEASING", format: "TV", year: 2026, season: "Winter", anilistId: 100_000 + id,
                      totalEpisodes: total, episodesOnDisk: UInt64(progress + 1), progress: progress,
                      nextAiring: up.first, upcoming: up, episodes: eps,
                      addedAt: now - age * 86_400 * 3, latestActivityAt: now - age * 3_600 * 7, hue: hue)
    }

    static let episodeTitles = ["The Harbor at Dusk", "A Letter Unsent", "Lanterns on the Water", "What the Tide Kept",
                                "Small Hours", "The Ferry Home", "Low Season"]

    private static let phone: [Series] = [
        make(1, "Moonlit Harbor Diaries", 12, 6, 0.60, [(0, 20, 0), (7, 20, 0)], 1),
        make(2, "Clockwork Orchard", 24, 2, 0.08, [(1, 17, 30)], 2),
        make(3, "The Quiet Lantern Club", 13, 10, 0.80, [(2, 21, 0)], 3),
        make(4, "Starfall Courier", 12, 0, 0.45, [(3, 18, 0)], 4),
        make(5, "Paper Kingdom Rising", 25, 17, 0.00, [(4, 19, 0)], 5),
        make(6, "Salt and Ember", 12, 4, 0.12, [(5, 23, 0)], 6),
        make(7, "Tidewater Detectives", 26, 8, 0.52, [(6, 22, 30)], 7),
        make(8, "Northern Lights Bakery", 10, 1, 0.70, [(2, 23, 30)], 8),
    ]
    private static let computer: [Series] = phone + [
        make(21, "Glass Meridian", 12, 12, 0.30), make(22, "Winter Signal", 13, 13, 0.55),
        make(23, "Ninth Floor Choir", 24, 20, 0.90), make(24, "A Small Ocean", 12, 0, 0.20),
        make(25, "Foxglove Station", 26, 3, 0.05), make(26, "Late Bloom", 12, 7, 0.65),
    ]

    func series(on device: LibraryDevice) -> [Series] { device == .phone ? Self.phone : Self.computer }

    var torrents: [Torrent] {
        let n = Self.now
        return [
            Torrent(hash: "a1", name: "Clockwork Orchard - 03", state: "downloading", progress: 0.46, size: 1_400_000_000,
                    downloadSpeed: 3_200_000, eta: 420, addedOn: n - 900, completedOn: nil, seriesId: 2),
            Torrent(hash: "a2", name: "Starfall Courier - 01", state: "downloading", progress: 0.12, size: 1_300_000_000,
                    downloadSpeed: 1_100_000, eta: 1_500, addedOn: n - 300, completedOn: nil, seriesId: 4),
            Torrent(hash: "a3", name: "Moonlit Harbor Diaries - 07", state: "completed", progress: 1, size: 1_450_000_000,
                    downloadSpeed: 0, eta: nil, addedOn: n - 86_400, completedOn: n - 80_000, seriesId: 1),
        ]
    }

    var subscriptions: [Subscription] {
        [Subscription(name: "Clockwork Orchard", feedUrl: "", query: "Clockwork Orchard", enabled: true, torrentCount: 3,
                      fileCount: 3, seriesId: 2, title: "Clockwork Orchard", nextAiring: Self.phone[1].nextAiring,
                      complete: false, missing: [], missingSeason: nil)]
    }
}
