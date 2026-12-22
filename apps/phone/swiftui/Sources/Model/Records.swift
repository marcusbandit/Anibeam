import Foundation

// Shaped like crates/host-api/src/lib.rs: the same names and optionals, camelCased.
// Times are Unix seconds. `hue` is the design's own, a placeholder tint for a poster.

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
    /// Design only.
    var hue: Double = 0.6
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
    var id: String { hash }
}

/// Where the Library reads from: the phone's own downloads or the computer's snapshot.
enum LibraryDevice: Int, CaseIterable { case phone, computer }
