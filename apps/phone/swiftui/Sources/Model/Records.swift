import Foundation

// Shaped like crates/host-api/src/lib.rs: the same names and optionals, camelCased.
// Times are Unix seconds. What is marked "design only" has no field there yet.

enum Kind: String, Codable { case show, movie }

struct Titles: Codable, Equatable {
    var romaji: String?
    var english: String?
    var native: String?
}

struct Airing: Codable, Equatable {
    var episode: UInt32
    var season: UInt32?
    var at: Int64
}

struct EpisodeVersion: Codable, Equatable {
    var file: UInt64
    var label: String
}

struct Episode: Codable, Equatable, Identifiable {
    var key: String
    var file: UInt64?
    var number: Double
    var season: UInt32?
    var code: String
    var title: String?
    var watched: Bool
    var airedAt: Int64?
    var versions: [EpisodeVersion] = []
    var id: String { key }
}

struct Series: Codable, Equatable, Identifiable {
    var id: UInt64
    var kind: Kind
    var title: String
    var titles: Titles = Titles()
    var status: String?
    var format: String?
    var year: UInt32?
    var season: String?
    var anilistId: UInt64?
    var malId: UInt64?
    var tvmazeId: UInt64?
    var totalEpisodes: UInt32?
    var episodesOnDisk: UInt64
    var progress: UInt32?
    var nextAiring: Airing?
    var upcoming: [Airing] = []
    var poster: String?
    var episodes: [Episode] = []
    var addedAt: Int64
    var latestActivityAt: Int64
    /// Design only: the placeholder poster's tint, and the page's facts.
    var hue: Double = 0.6
    var studio: String = ""
    var synopsis: String = ""
    var averageScore: Double?
}

struct Subscription: Codable, Equatable, Identifiable {
    var name: String
    var feedUrl: String
    var query: String
    var enabled: Bool
    var torrentCount: UInt64
    var fileCount: UInt64
    var seriesId: UInt64?
    var title: String
    var nextAiring: Airing?
    var complete: Bool
    var missing: [UInt32]
    var missingSeason: UInt32?
    var id: String { name }
}

struct Torrent: Codable, Equatable, Identifiable {
    var hash: String
    var name: String
    var state: String
    var progress: Double
    var size: UInt64
    var downloadSpeed: UInt64
    var eta: Int64?
    var addedOn: Int64
    var completedOn: Int64?
    var seriesId: UInt64?
    /// Design only.
    var episode: UInt32?
    var id: String { hash }

    var done: Bool { state == "completed" }
    var paused: Bool { state == "paused" }
}

/// Where a library is read from: the phone's own downloads or the computer's snapshot.
enum LibraryDevice: Int, CaseIterable { case phone, computer }

// MARK: Design only, until the core's own records reach Swift

enum ListStatus: String, CaseIterable, Identifiable {
    case watching = "Watching", planning = "Planning", completed = "Completed", paused = "On hold", dropped = "Dropped"
    var id: String { rawValue }
    var icon: String {
        switch self {
        case .watching: "play"
        case .planning: "bookmark"
        case .completed: "checkmark.circle"
        case .paused: "pause"
        case .dropped: "nosign"
        }
    }
}

/// What the lists hold for one show. `score` counts tenths, 0 to 100.
struct ListEntry: Equatable {
    var status: ListStatus?
    var score: Int?
    var notes = ""
}

struct Person: Identifiable {
    var name: String
    var role: String
    var id: String { name }
}

/// A show in Airing now, in the library or not.
struct AiringShow: Identifiable {
    var id: UInt64
    var title: String
    var hue: Double
    var ledger: String
    var outNow: Bool
    var nextSeason = false
    var total: UInt32 = 12
    /// The series on this phone, when it is there.
    var owned: UInt64?
}

struct LogLine: Identifiable {
    var id: Int
    var time: String
    var msg: String
    var problem = false
    var count = 1
}

struct Rank: Identifiable {
    var name: String
    var count: Int
    var id: String { name }
}

struct YearStats {
    var year: String
    var hours: Int
    var episodes: Int
    var finished: Int
    var months: [Int]
    var genres, studios, seasons, shows: [Rank]
}

struct SourceList: Identifiable {
    var name: String
    var url: String
    var fingerprint: String
    var id: String { url }
}

struct Endpoint: Identifiable {
    var id: String
    var name: String
    var line: String
    var installed: Bool
    var enabled: Bool
    /// The source list that offers it, or nil for one added by hand.
    var list: String?
    var health: String?
}

struct Check: Identifiable {
    var name: String
    var detail: String
    var id: String { name }
}
