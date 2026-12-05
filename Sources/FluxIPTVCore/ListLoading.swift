import Foundation

/// What the loading panel says of a list while its provider is read: "je veux
/// voir les etapes, logo tv film serie guide et status de chacun en live
/// pendant loading liste" (David, 4/12). The states and how far the whole has
/// come; the panel itself is in ListLoadingView.
public struct ListLoading: Equatable, Sendable {
    /// In their order. The guide comes last, once the list is there.
    public enum Step: String, CaseIterable, Identifiable, Sendable {
        case live, movie, series, guide
        public var id: String { rawValue }

        public init(_ kind: IPTVMediaKind) {
            switch kind {
            case .live: self = .live
            case .movie: self = .movie
            case .series: self = .series
            }
        }
        public var frenchTitle: String {
            switch self {
            case .live: "TV"
            case .movie: "Films"
            case .series: "Séries"
            case .guide: "Guide"
            }
        }
    }

    public enum Status: Equatable, Sendable {
        case waiting
        case loading
        /// How many channels, films, series or programmes came.
        case received(Int)
        case unavailable
        /// The guide, when its user does not want it.
        case off
        /// The guide, when programmes are fetched per channel as screens ask for them.
        case onDemand

        public var settled: Bool {
            switch self {
            case .received, .unavailable, .off, .onDemand: true
            case .waiting, .loading: false
            }
        }
    }

    private var statuses: [Step: Status] = [:]
    /// Whether this source fetches its programme guide per channel on demand
    /// instead of downloading a whole XMLTV at the end of list synchronisation.
    public let guideOnDemand: Bool
    /// The three sections came and stand in the application: the guide alone is left.
    public private(set) var listInstalled = false

    public init(guide: Bool, guideOnDemand: Bool = false) {
        self.guideOnDemand = guideOnDemand
        if !guide { statuses[.guide] = .off }
        else if guideOnDemand { statuses[.guide] = .onDemand }
    }

    public subscript(step: Step) -> Status { statuses[step] ?? .waiting }

    /// Whether this synchronisation still has a whole-guide step to run after the list.
    public var wantsGuide: Bool { self[.guide] != .off && self[.guide] != .onDemand }
    /// Nothing is left to ask of the provider.
    public var isComplete: Bool { listInstalled && self[.guide].settled }

    public mutating func begin(_ step: Step) {
        guard self[step] == .waiting, step != .guide || listInstalled else { return }
        statuses[step] = .loading
    }

    /// `count`: what came; nil when the provider did not give this step.
    public mutating func end(_ step: Step, count: Int?) {
        guard self[step] != .off && self[step] != .onDemand else { return }
        statuses[step] = count.map { .received($0) } ?? .unavailable
    }

    public mutating func install() {
        listInstalled = true
        // What the provider never said a word of is not on its way any more.
        for step in Step.allCases where step != .guide && !self[step].settled { statuses[step] = .unavailable }
    }

    /// The setting of the guide, changed here or in the settings: without it
    /// its step goes, with it the step comes back, and nothing else is asked again.
    public mutating func setGuide(_ on: Bool) {
        if !on { statuses[.guide] = .off }
        else if self[.guide] == .off { statuses[.guide] = guideOnDemand ? .onDemand : .waiting }
    }

    /// How far the whole has come, between 0 and 1: each section, the guide
    /// when it is wanted as a whole download, and for the rest putting the list
    /// in place. A step on its way counts for a part of itself, since nothing
    /// tells how much of it came.
    public var fraction: Double {
        let placing = 0.4
        var total = placing
        var done = listInstalled ? placing : 0
        for step in Step.allCases {
            let status = self[step]
            if status == .off || status == .onDemand { continue }
            total += 1
            if status.settled { done += 1 }
            else if status == .loading { done += 0.3 }
        }
        return done / total
    }
}
