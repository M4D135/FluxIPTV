import Foundation

/// Local, combinable filters. Unknown metadata never satisfies a requested fact.
/// A query contains no provider address, account or media URL.
public struct CatalogQuery: Codable, Equatable, Sendable {
    public var text: String
    public var genre: String
    public var person: String
    public var minYear: Int?
    public var maxYear: Int?
    public var minMinutes: Int?
    public var maxMinutes: Int?
    public var watched: CatalogWatchFilter

    public init(text: String = "", genre: String = "", person: String = "", minYear: Int? = nil,
                maxYear: Int? = nil, minMinutes: Int? = nil, maxMinutes: Int? = nil,
                watched: CatalogWatchFilter = .any) {
        self.text = text; self.genre = genre; self.person = person
        self.minYear = minYear; self.maxYear = maxYear
        self.minMinutes = minMinutes; self.maxMinutes = maxMinutes; self.watched = watched
    }

    public var hasFilters: Bool {
        !genre.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            || !person.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            || minYear != nil || maxYear != nil || minMinutes != nil || maxMinutes != nil || watched != .any
    }
    public var isValid: Bool {
        text.count <= 512 && genre.count <= 120 && person.count <= 200
            && (minYear.map { (1800...2199).contains($0) } ?? true)
            && (maxYear.map { (1800...2199).contains($0) } ?? true)
            && (minMinutes.map { (1...1440).contains($0) } ?? true)
            && (maxMinutes.map { (1...1440).contains($0) } ?? true)
            && (minYear == nil || maxYear == nil || minYear! <= maxYear!)
            && (minMinutes == nil || maxMinutes == nil || minMinutes! <= maxMinutes!)
    }

    /// `checkText` is false after the catalogue's indexed name/category search.
    public func matches(_ item: IPTVItem, history: ViewingHistory.Entry? = nil, checkText: Bool = true) -> Bool {
        guard isValid else { return false }
        if checkText, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
           !CatalogSearch.matches(item.name, term: text), !CatalogSearch.matches(item.group, term: text) { return false }
        let wantedGenre = genre.trimmingCharacters(in: .whitespacesAndNewlines)
        if !wantedGenre.isEmpty, !CatalogSearch.matches(item.details.genre ?? "", term: wantedGenre) { return false }
        let wantedPerson = person.trimmingCharacters(in: .whitespacesAndNewlines)
        if !wantedPerson.isEmpty,
           !CatalogSearch.matches(item.details.cast ?? "", term: wantedPerson),
           !CatalogSearch.matches(item.details.director ?? "", term: wantedPerson) { return false }
        if minYear != nil || maxYear != nil {
            guard let year = Self.year(item.details.year),
                  minYear.map({ year >= $0 }) ?? true, maxYear.map({ year <= $0 }) ?? true else { return false }
        }
        if minMinutes != nil || maxMinutes != nil {
            guard let minutes = Self.minutes(item.details.duration),
                  minMinutes.map({ minutes >= $0 }) ?? true, maxMinutes.map({ minutes <= $0 }) ?? true else { return false }
        }
        switch watched {
        case .any: return true
        case .seen: return history?.completed == true
        case .unseen: return history?.completed != true
        case .progress: return history?.resumable == true
        }
    }

    public static func year(_ raw: String?) -> Int? {
        guard let value = raw?.trimmingCharacters(in: .whitespacesAndNewlines),
              value.utf8.count >= 4, let year = Int(value.prefix(4)), (1800...2199).contains(year),
              value.count == 4 || value.dropFirst(4).first == "-" else { return nil }
        return year
    }

    /// Duration fields use minutes for a bare number, mm:ss for two clock
    /// fields and hh:mm:ss for three. Invalid clock fields remain unknown.
    public static func minutes(_ raw: String?) -> Int? {
        guard let value = raw?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(), !value.isEmpty, value.count <= 40 else { return nil }
        if value.contains(":") {
            let parts = value.split(separator: ":", omittingEmptySubsequences: false)
            let numbers = parts.compactMap { Int($0) }
            guard numbers.count == parts.count, (2...3).contains(parts.count), numbers.allSatisfy({ (0...86400).contains($0) }),
                  numbers.last! < 60, numbers.count != 3 || numbers[1] < 60 else { return nil }
            let amount = numbers.count == 3 ? numbers[0] * 60 + numbers[1] : numbers[0]
            return (1...1440).contains(amount) ? amount : nil
        }
        if let amount = Int(value), (1...1440).contains(amount) { return amount }
        let compact = value.replacingOccurrences(of: " ", with: "")
        if let h = compact.firstIndex(of: "h"), let hours = Int(compact[..<h]), (0...24).contains(hours) {
            var rest = String(compact[compact.index(after: h)...])
            for suffix in ["minutes", "mins", "min", "mn"] where rest.hasSuffix(suffix) { rest.removeLast(suffix.count); break }
            guard rest.isEmpty || rest.allSatisfy(\.isNumber), let after = Int(rest.isEmpty ? "0" : rest), (0..<60).contains(after) else { return nil }
            let amount = hours * 60 + after
            return (1...1440).contains(amount) ? amount : nil
        }
        for suffix in ["minutes", "mins", "min", "mn"] where compact.hasSuffix(suffix) {
            if let amount = Int(compact.dropLast(suffix.count)), (1...1440).contains(amount) { return amount }
        }
        return nil
    }
}

public enum CatalogWatchFilter: String, Codable, CaseIterable, Sendable {
    case any, seen, unseen, progress
}
