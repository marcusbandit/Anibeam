import Foundation
import Observation

/// What the views read. Wiring to the core replaces the implementation, not the views.
protocol LibrarySource {
    func series(on device: LibraryDevice) -> [Series]
    var computerName: String { get }
    var torrents: [Torrent] { get }
    var subscriptions: [Subscription] { get }
    var freeOnPhone: String { get }
    var usedByEpisodes: String { get }
}

@Observable
final class Store {
    var source: any LibrarySource
    var device: LibraryDevice = .phone
    var useComputerAsDefault = false

    init(source: any LibrarySource) { self.source = source }

    var series: [Series] { source.series(on: device) }
    var phoneSeries: [Series] { source.series(on: .phone) }

    /// Every airing in the next week, soonest first, with its show.
    var coming: [(Series, Airing)] {
        phoneSeries.flatMap { s in s.upcoming.map { (s, $0) } }.sorted { $0.1.at < $1.1.at }
    }
    var hero: (Series, Airing)? { coming.first }
    var recentlyWatched: [Series] { phoneSeries.sorted { $0.latestActivityAt > $1.latestActivityAt }.prefix(6).map { $0 } }
    var recentlyDownloaded: [Series] { phoneSeries.sorted { $0.addedAt > $1.addedAt }.prefix(6).map { $0 } }
    func airing(on day: Date) -> [(Series, Airing)] {
        coming.filter { Calendar.current.isDate(Date(timeIntervalSince1970: TimeInterval($0.1.at)), inSameDayAs: day) }
    }
}
