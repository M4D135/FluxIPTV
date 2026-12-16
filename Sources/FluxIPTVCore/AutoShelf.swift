import Foundation

/// A library that fills itself: what was watched last, what was left
/// unfinished, what has just come. "les bibliotheques auto […] on doit
/// choisir les combien de n derniers on affiche aussi dans le dock" (David,
/// 14/12/2026). The catalogue and dock can show every library. Arrivals
/// describe the provider's catalogue and stay out of Favourites.
public enum AutoShelf: String, CaseIterable, Identifiable, Sendable {
    case watchedChannels, watchedFilms, watchedSeries, resumeFilms, resumeSeries, newFilms, newSeries

    /// What it is filled from.
    public enum Content: Sendable { case watched, unfinished, newest }

    public static let listPrefix = "auto:"
    public var id: String { rawValue }
    /// What the list is known by, beside those of the user.
    public var listID: String { Self.listPrefix + rawValue }
    public init?(listID: String) {
        guard listID.hasPrefix(Self.listPrefix), let shelf = Self(rawValue: String(listID.dropFirst(Self.listPrefix.count))) else { return nil }
        self = shelf
    }
    public init(watched kind: IPTVMediaKind) {
        switch kind {
        case .live: self = .watchedChannels
        case .movie: self = .watchedFilms
        case .series: self = .watchedSeries
        }
    }

    public var kind: IPTVMediaKind {
        switch self {
        case .watchedChannels: .live
        case .watchedFilms, .resumeFilms, .newFilms: .movie
        case .watchedSeries, .resumeSeries, .newSeries: .series
        }
    }
    public var content: Content {
        switch self {
        case .watchedChannels, .watchedFilms, .watchedSeries: .watched
        case .resumeFilms, .resumeSeries: .unfinished
        case .newFilms, .newSeries: .newest
        }
    }
    public var title: String {
        switch self {
        case .watchedChannels: "Dernières chaînes regardées"
        case .watchedFilms: "Derniers films vus"
        case .watchedSeries: "Dernières séries vues"
        case .resumeFilms: "Films à reprendre"
        case .resumeSeries: "Séries à reprendre"
        case .newFilms: "Derniers films ajoutés"
        case .newSeries: "Dernières séries ajoutées"
        }
    }
    public var symbol: String {
        switch content {
        case .watched: "clock.arrow.circlepath"
        case .unfinished: "play.circle.fill"
        case .newest: "sparkles"
        }
    }
}

/// Which of these libraries are shown, where, and with how many titles.
/// Written on one line, which an application setting keeps.
public struct AutoShelves: Equatable, Sendable, RawRepresentable {
    public enum Place: String, CaseIterable, Sendable {
        case off
        /// In the catalogue, and in Favourites for watched and unfinished titles.
        case lists
        /// There, and in the dock as a folder.
        case dock

        public var title: String {
            switch self {
            case .off: "Masquée"
            case .lists: "Dans les listes"
            case .dock: "Listes et dock"
            }
        }
    }

    public static let storageKey = "fluxiptv.libraries.auto.v1"
    public static let counts = [5, 10, 15, 20, 30]
    public static let countDefault = 15
    public static let largest = 30

    /// How many titles each of them holds at most.
    public var count = countDefault
    private var places: [AutoShelf: Place] = [:]

    public init() {}
    public func place(of shelf: AutoShelf) -> Place { places[shelf] ?? .lists }
    public mutating func put(_ shelf: AutoShelf, _ place: Place) { places[shelf] = place == .lists ? nil : place }

    public var rawValue: String {
        ([String(count)] + AutoShelf.allCases.compactMap { shelf in places[shelf].map { shelf.rawValue + "=" + $0.rawValue } })
            .joined(separator: ";")
    }
    /// What it cannot read keeps its default: a library that another version
    /// knew, a number that is not offered.
    public init?(rawValue: String) {
        for part in rawValue.split(separator: ";") {
            if let count = Int(part) { if Self.counts.contains(count) { self.count = count }; continue }
            let sides = part.split(separator: "=", maxSplits: 1)
            guard sides.count == 2, let shelf = AutoShelf(rawValue: String(sides[0])), let place = Place(rawValue: String(sides[1])) else { continue }
            put(shelf, place)
        }
    }
}

extension FavoritePreset {
    /// Identify the built-in lists by stable ID. A user can name a list anything.
    public var isArrivalList: Bool { AutoShelf(listID: id)?.content == .newest }

    /// Filled by the application, from a rule or from what is watched: it has
    /// no title to add or to take out, and no name to change.
    public var isAutomatic: Bool { [AutoShelf.listPrefix, "smart:", "collection:"].contains(where: id.hasPrefix) }
    /// The icon of its row in a column.
    public var symbol: String { AutoShelf(listID: id)?.symbol ?? (isDefault ? "star.fill" : "text.badge.star") }
}
