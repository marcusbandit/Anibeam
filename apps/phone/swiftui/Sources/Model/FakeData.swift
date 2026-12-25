import Foundation

/// Placeholder library, shaped like a host-api snapshot. Every name in it is made up.
struct FakeData: LibrarySource {
    let computerName = "my-computer"
    let freeOnPhone = "41 GB"
    let phoneGB = 128
    let bytesPerEpisode: UInt64 = 420_000_000

    private static let now = Int64(Date().timeIntervalSince1970)
    private static func at(day: Int, hour: Int, minute: Int = 0) -> Int64 {
        let cal = Calendar.current
        let d = cal.date(byAdding: .day, value: day, to: cal.startOfDay(for: Date()))!
        return Int64(cal.date(bySettingHour: hour, minute: minute, second: 0, of: d)!.timeIntervalSince1970)
    }

    private static let episodeTitles = [
        "The Harbor at Dusk", "A Letter Unsent", "Lanterns on the Water", "What the Tide Kept", "Small Hours",
        "The Ferry Home", "Low Season", "Someone Else's Umbrella", "North of the Lighthouse", "An Honest Mistake",
        "The Long Way Round", "Until the Fog Lifts", "First Snow",
    ]

    /// `aired` episodes are out, `disk` of them are on the device, `seen` are watched. `next`
    /// is the day, hour and minute the next one airs; without it the show has finished.
    private static func make(_ id: UInt64, _ title: String, _ hue: Double, total: UInt32, aired: UInt32,
                             disk: ClosedRange<UInt32>?, seen: UInt32, next: (Int, Int, Int)? = nil,
                             studio: String, score: Double, age: Int64, romaji: String? = nil, _ synopsis: String) -> Series {
        let nextAt = next.map { at(day: $0.0, hour: $0.1, minute: $0.2) }
        let base = nextAt ?? now - 86_400 * 40
        let eps = (1...total).map { n in
            Episode(key: "\(id)-\(n)", file: disk?.contains(n) == true ? id * 100 + UInt64(n) : nil, number: Double(n), season: 1,
                    code: String(format: "S01E%02d", n), title: episodeTitles[Int(n - 1 + UInt32(id)) % episodeTitles.count],
                    watched: n <= seen, airedAt: base - (Int64(aired) + 1 - Int64(n)) * 604_800)
        }
        let up = nextAt.map { a in
            (0..<min(6, total - aired)).map { Airing(episode: aired + 1 + $0, season: 1, at: a + Int64($0) * 604_800) }
        } ?? []
        return Series(id: id, kind: .show, title: title, titles: Titles(romaji: romaji, english: title, native: nil),
                      status: next == nil ? "Finished" : "Airing", format: "TV", year: 2026, season: next == nil ? "Fall" : "Winter",
                      anilistId: 100_000 + id, totalEpisodes: total, episodesOnDisk: UInt64(disk?.count ?? 0), progress: seen,
                      nextAiring: up.first, upcoming: up, episodes: eps,
                      addedAt: now - age * 86_400 * 2 - 3_600, latestActivityAt: now - age * 3_600 * 7, hue: hue,
                      studio: studio, synopsis: synopsis, averageScore: score)
    }

    private static let moonlit = make(1, "Moonlit Harbor Diaries", 0.60, total: 12, aired: 7, disk: 1...7, seen: 6, next: (1, 20, 0),
        studio: "Studio Pier", score: 8.2, age: 1, romaji: "Tsukiyo no Minato Nikki",
        "A night-shift ferry clerk starts answering the letters left in the lost property box, and the harbor town begins to write back.")
    private static let orchard = make(2, "Clockwork Orchard", 0.09, total: 24, aired: 4, disk: 1...2, seen: 1, next: (2, 17, 30),
        studio: "Brass Leaf", score: 7.6, age: 2, romaji: "Karakuri Kajuen",
        "Three apprentices keep a mechanical orchard running through a winter that refuses to end.")
    private static let paper = make(5, "Paper Kingdom Rising", 0.98, total: 25, aired: 18, disk: 12...18, seen: 17, next: (4, 19, 0),
        studio: "Fold Works", score: 8.7, age: 5, romaji: "Kami no Oukoku",
        "A court origamist finds that every crown she folds comes true for exactly one day.")

    private static let phone: [Series] = [
        orchard, moonlit,
        make(8, "Northern Lights Bakery", 0.74, total: 10, aired: 2, disk: 1...2, seen: 1, next: (2, 23, 30),
             studio: "Studio Pier", score: 7.9, age: 8, "Bread, snow and a radio that only picks up tomorrow's weather."),
        paper,
        make(6, "Salt and Ember", 0.04, total: 12, aired: 5, disk: 1...5, seen: 4, next: (5, 23, 0),
             studio: "Kiln", score: 7.4, age: 6, "Two rival glassblowers share one furnace and one very stubborn dragon."),
        make(4, "Starfall Courier", 0.47, total: 12, aired: 1, disk: nil, seen: 0, next: (6, 18, 0),
             studio: "Brass Leaf", score: 7.1, age: 4, "She delivers parcels between falling stars. The tips are terrible."),
        make(3, "The Quiet Lantern Club", 0.85, total: 13, aired: 11, disk: 9...11, seen: 10, next: (2, 21, 0),
             studio: "Low Lamp", score: 8.4, age: 3, "A school club with no talking, no phones and one ghost, who keeps the minutes."),
        make(7, "Tidewater Detectives", 0.53, total: 26, aired: 9, disk: 1...8, seen: 8, next: (0, 23, 45),
             studio: "Undertow", score: 7.8, age: 7, "Every case in this town is solved twice a day, at low tide."),
    ]

    private static let computer: [Series] = [
        make(24, "A Small Ocean", 0.55, total: 12, aired: 12, disk: 1...12, seen: 0, studio: "Undertow", score: 8.1, age: 9,
             "A boy finds the sea in a biscuit tin and has to keep it fed."),
        make(27, "Cartographers of Dust", 0.10, total: 24, aired: 6, disk: 1...6, seen: 5, next: (1, 16, 0), studio: "Fold Works", score: 8.0, age: 3,
             "The desert moves at night. Somebody has to redraw it by morning."),
        orchard,
        make(25, "Foxglove Station", 0.90, total: 26, aired: 8, disk: 1...8, seen: 3, next: (3, 22, 0), studio: "Low Lamp", score: 7.7, age: 2,
             "The last train stops at a platform that is not on the timetable, and the stationmaster is a fox."),
        make(21, "Glass Meridian", 0.50, total: 12, aired: 12, disk: 1...12, seen: 12, studio: "Kiln", score: 9.0, age: 6,
             "Twelve cities, one line of longitude, and a clock that has to be carried between them."),
        make(28, "Hollow Mountain Radio", 0.35, total: 13, aired: 3, disk: 1...3, seen: 2, next: (0, 23, 15), studio: "Studio Pier", score: 7.9, age: 1,
             "A pirate radio crew broadcasts from inside a mountain that hums along."),
        make(26, "Late Bloom", 0.95, total: 12, aired: 7, disk: 1...7, seen: 7, next: (5, 17, 0), studio: "Brass Leaf", score: 7.5, age: 4,
             "She starts high school at thirty-one. The entrance exam was the easy part."),
        make(29, "Marrow and Moss", 0.30, total: 12, aired: 12, disk: 1...12, seen: 4, studio: "Undertow", score: 8.3, age: 5,
             "A forest doctor treats things that were never quite alive."),
        make(23, "Ninth Floor Choir", 0.80, total: 24, aired: 20, disk: 1...20, seen: 20, next: (4, 21, 30), studio: "Low Lamp", score: 8.6, age: 7,
             "An apartment block discovers it sings, but only when the lift is broken."),
        paper,
        make(30, "Seven Umbrellas", 0.62, total: 11, aired: 11, disk: 1...11, seen: 11, studio: "Fold Works", score: 7.2, age: 12,
             "One rainy week, told seven times."),
        make(31, "The Understudy Moon", 0.68, total: 12, aired: 2, disk: 1...2, seen: 1, next: (6, 20, 30), studio: "Kiln", score: 7.6, age: 8,
             "The moon takes a night off and a stagehand has to fill in."),
        make(22, "Winter Signal", 0.57, total: 13, aired: 13, disk: 1...13, seen: 13, studio: "Studio Pier", score: 8.8, age: 10,
             "Two lighthouse keepers who have never met fall in step across a frozen strait."),
    ]

    func series(on device: LibraryDevice) -> [Series] { device == .phone ? Self.phone : Self.computer }

    var lists: [UInt64: ListEntry] {
        var out: [UInt64: ListEntry] = [:]
        for s in Self.phone + Self.computer {
            let seen = s.progress ?? 0
            out[s.id] = ListEntry(status: seen == 0 ? .planning : seen == s.totalEpisodes ? .completed : .watching)
        }
        out[1]?.score = 85
        out[1]?.notes = "Recommended by Mika. Watch the credits, they change every week."
        out[21]?.score = 95
        out[6]?.status = .paused
        return out
    }

    var torrents: [Torrent] {
        let n = Self.now
        return [
            Torrent(hash: "a1", name: "Clockwork Orchard - 03", state: "downloading", progress: 0.46, size: 1_400_000_000,
                    downloadSpeed: 3_200_000, addedOn: n - 900, seriesId: 2, episode: 3),
            Torrent(hash: "a2", name: "Starfall Courier - 01", state: "paused", progress: 0.12, size: 1_300_000_000,
                    downloadSpeed: 2_100_000, addedOn: n - 300, seriesId: 4, episode: 1),
            Torrent(hash: "a3", name: "Moonlit Harbor Diaries - 07", state: "completed", progress: 1, size: 1_450_000_000,
                    downloadSpeed: 0, addedOn: n - 86_400, completedOn: n - 80_000, seriesId: 1, episode: 7),
        ]
    }

    var subscriptions: [Subscription] {
        [(Self.orchard, 2), (Self.moonlit, 7)].map { s, files in
            Subscription(name: s.title, feedUrl: "", query: s.title, enabled: true, torrentCount: files, fileCount: files,
                         seriesId: s.id, title: s.title, nextAiring: s.nextAiring, complete: false, missing: [], missingSeason: nil)
        }
    }

    let people = [
        Person(name: "Hana Morisaki", role: "Main"), Person(name: "Old Teshima", role: "Main"),
        Person(name: "Rui", role: "Supporting"), Person(name: "The Postmistress", role: "Supporting"),
        Person(name: "Captain Ide", role: "Supporting"), Person(name: "Kohaku", role: "Background"),
    ]

    var airing: [AiringShow] {
        let mine = Self.phone.map {
            AiringShow(id: $0.id, title: $0.title, hue: $0.hue, ledger: "", outNow: $0.id == 3 || $0.id == 7, total: $0.totalEpisodes ?? 12, owned: $0.id)
        }
        return mine + [
            AiringShow(id: 41, title: "Borrowed Constellations", hue: 0.66, ledger: "Tue", outNow: true),
            AiringShow(id: 42, title: "The Snail Post Office", hue: 0.24, ledger: "Wed", outNow: false),
            AiringShow(id: 43, title: "Red Kite Summer", hue: 0.01, ledger: "Thu", outNow: false),
            AiringShow(id: 44, title: "Midnight Greenhouse", hue: 0.38, ledger: "Sat", outNow: true),
            AiringShow(id: 45, title: "Umbra Academy", hue: 0.78, ledger: "April", outNow: false, nextSeason: true),
            AiringShow(id: 46, title: "Letters to a Volcano", hue: 0.05, ledger: "April", outNow: false, nextSeason: true),
            AiringShow(id: 47, title: "Kettle and Crow", hue: 0.13, ledger: "April", outNow: false, nextSeason: true),
        ]
    }

    let activity = [
        LogLine(id: 1, time: "20:14:09", msg: "Saved Moonlit Harbor Diaries episode 6 to AniList and MyAnimeList"),
        LogLine(id: 2, time: "19:58:31", msg: "Moonlit Harbor Diaries episode 7 is ready"),
        LogLine(id: 3, time: "19:40:02", msg: "Example feed B did not respond; the next source was tried", problem: true, count: 3),
        LogLine(id: 4, time: "18:22:47", msg: "Synced 13 shows from my-computer"),
        LogLine(id: 5, time: "18:22:45", msg: "Reached my-computer:8790"),
        LogLine(id: 6, time: "21 Dec 23:05", msg: "Could not reach MyAnimeList; the score is sent again later", problem: true),
        LogLine(id: 7, time: "21 Dec 22:51", msg: "Followed Clockwork Orchard"),
    ]

    let stats = [
        YearStats(year: "2026", hours: 214, episodes: 538, finished: 31, months: [22, 14, 17, 25, 12, 9, 15, 28, 19, 21, 18, 14],
                  genres: [Rank(name: "Slice of life", count: 172), Rank(name: "Mystery", count: 121), Rank(name: "Fantasy", count: 96), Rank(name: "Drama", count: 74)],
                  studios: [Rank(name: "Studio Pier", count: 88), Rank(name: "Low Lamp", count: 61), Rank(name: "Kiln", count: 47)],
                  seasons: [Rank(name: "Fall 2026", count: 140), Rank(name: "Summer 2026", count: 122), Rank(name: "Spring 2026", count: 97)],
                  shows: [Rank(name: "Ninth Floor Choir", count: 20), Rank(name: "Paper Kingdom Rising", count: 17), Rank(name: "Winter Signal", count: 13)]),
        YearStats(year: "2025", hours: 131, episodes: 327, finished: 18, months: [4, 6, 9, 12, 16, 8, 11, 13, 7, 15, 18, 12],
                  genres: [Rank(name: "Fantasy", count: 110), Rank(name: "Comedy", count: 82), Rank(name: "Slice of life", count: 60)],
                  studios: [Rank(name: "Undertow", count: 52), Rank(name: "Brass Leaf", count: 40)],
                  seasons: [Rank(name: "Fall 2025", count: 90), Rank(name: "Spring 2025", count: 71)],
                  shows: [Rank(name: "Seven Umbrellas", count: 11), Rank(name: "Glass Meridian", count: 12)].sorted { $0.count > $1.count }),
    ]

    let sourceLists = [SourceList(name: "Example list", url: "https://example.org/index.json", fingerprint: "5F2A 91C4 0E7B D338")]
    let endpoints = [
        Endpoint(id: "a", name: "Example feed A", line: "feed-a.example  RSS  v1.2", installed: true, enabled: true, list: "https://example.org/index.json"),
        Endpoint(id: "b", name: "Example feed B", line: "feed-b.example  Torznab  v2.0", installed: true, enabled: true, list: "https://example.org/index.json"),
        Endpoint(id: "c", name: "Example feed C", line: "feed-c.example  JSON  v1.0", installed: false, enabled: false, list: "https://example.org/index.json"),
    ]
    let checks = [
        Check(name: "Internet", detail: "Connected  8 ms"),
        Check(name: "Example feed A", detail: "DNS lookup  12 ms\nConnection  31 ms\nHTTPS  84 ms"),
        Check(name: "Example feed B", detail: "DNS lookup  14 ms\nConnection  40 ms\nHTTPS  97 ms"),
    ]
}
