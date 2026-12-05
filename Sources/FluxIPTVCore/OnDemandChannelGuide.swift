import Foundation

/// On-demand per-channel EPG cache and request scheduler for Xtream sources.
///
/// Screens declare which live channels are currently visible via `want(_:)`.
/// Only missing or stale channels are requested, at most `policy.maxConcurrent`
/// (default 3) at once, newest wish first, cancelling wishes that left the
/// screen. Never iterates over the full channel list.
@MainActor
public final class OnDemandChannelGuide {
    public struct Policy: Equatable, Sendable {
        public var maxConcurrent: Int
        /// Upper bound on how long a fetched schedule stays fresh.
        public var maxFreshness: TimeInterval
        /// Refresh starts this long before the last known programme ends.
        public var leadBeforeEnd: TimeInterval
        /// Lower bound on freshness when a provider returned programmes.
        public var minFreshness: TimeInterval
        /// How long a channel with no programmes is remembered as empty.
        public var emptyFreshness: TimeInterval
        /// Cooldown before retrying a channel whose request failed.
        public var failureCooldown: TimeInterval
        /// Maximum number of channels kept in RAM.
        public var maxCachedChannels: Int
        /// Cap on a single wish call so callers stay bounded by screen size.
        public var maxWishedChannels: Int

        public init(
            maxConcurrent: Int = 3,
            maxFreshness: TimeInterval = 4 * 3600,
            leadBeforeEnd: TimeInterval = 30 * 60,
            minFreshness: TimeInterval = 5 * 60,
            emptyFreshness: TimeInterval = 30 * 60,
            failureCooldown: TimeInterval = 2 * 60,
            maxCachedChannels: Int = 500,
            maxWishedChannels: Int = 64
        ) {
            self.maxConcurrent = max(1, maxConcurrent)
            self.maxFreshness = maxFreshness
            self.leadBeforeEnd = leadBeforeEnd
            self.minFreshness = minFreshness
            self.emptyFreshness = emptyFreshness
            self.failureCooldown = failureCooldown
            self.maxCachedChannels = max(1, maxCachedChannels)
            self.maxWishedChannels = max(1, maxWishedChannels)
        }
    }

    public struct ChannelKey: Hashable, Sendable {
        public let sourceID: UUID
        public let channelID: String

        public init(sourceID: UUID, channelID: String) {
            self.sourceID = sourceID
            self.channelID = channelID
        }

        public init?(item: IPTVItem) {
            guard item.kind == .live else { return nil }
            let trimmedStream = item.xtreamStreamID?.trimmingCharacters(in: .whitespacesAndNewlines)
            let channelID = (trimmedStream?.isEmpty == false) ? trimmedStream! : item.id
            self.sourceID = item.sourceID
            self.channelID = channelID
        }
    }

    private struct Entry {
        var schedule: EPGSchedule
        var fetched: Date
        var freshUntil: Date
        var retryAfter: Date?
    }

    private struct PendingWish {
        let key: ChannelKey
        let item: IPTVItem
        let generation: UInt64
        let order: Int
    }

    public let policy: Policy
    private let now: @MainActor () -> Date
    private let fetch: @MainActor (IPTVItem) async throws -> [EPGProgramme]

    /// Called when cached schedules change or when in-flight loading state transitions.
    public var onChange: ((_ scheduleChanged: Bool, _ isLoading: Bool) -> Void)?

    public private(set) var isEnabled = true
    public private(set) var language: String?
    public var hasInFlight: Bool { !inFlight.isEmpty }
    public var activeCount: Int { inFlight.count }
    public var pendingCount: Int { pending.count }
    public var cachedChannelCount: Int { cache.count }

    private var epoch: UInt64 = 0
    private var wishGeneration: UInt64 = 0
    private var accessCounter: UInt64 = 0
    private var wishedKeys = Set<ChannelKey>()
    private var pending: [PendingWish] = []
    private var inFlight: [ChannelKey: (id: UUID, task: Task<Void, Never>)] = [:]
    private var cache: [ChannelKey: Entry] = [:]
    private var accessStamp: [ChannelKey: UInt64] = [:]

    public init(
        policy: Policy = Policy(),
        now: @escaping @MainActor () -> Date = { Date() },
        fetch: @escaping @MainActor (IPTVItem) async throws -> [EPGProgramme]
    ) {
        self.policy = policy
        self.now = now
        self.fetch = fetch
    }

    public func currentProgramme(for item: IPTVItem, at date: Date) -> EPGProgramme? {
        guard isEnabled, let key = ChannelKey(item: item), let entry = cache[key] else { return nil }
        return entry.schedule.currentProgramme(at: date)
    }

    public func programmes(for item: IPTVItem, from date: Date, before end: Date? = nil, limit: Int = 24) -> [EPGProgramme] {
        guard isEnabled, let key = ChannelKey(item: item), let entry = cache[key] else { return [] }
        return entry.schedule.programmes(from: date, before: end, limit: limit)
    }

    public func isLoading(_ item: IPTVItem) -> Bool {
        guard isEnabled, let key = ChannelKey(item: item) else { return false }
        return inFlight[key] != nil || pending.contains(where: { $0.key == key })
    }

    /// Declares the exact live channels currently on screen. Channels missing or
    /// stale are fetched (newest wish first, at most `policy.maxConcurrent` at a
    /// time); in-flight or pending wishes not in `channels` are cancelled.
    public func want(_ channels: [IPTVItem]) {
        guard isEnabled else {
            if !inFlight.isEmpty || !pending.isEmpty { cancelPendingAndInFlight() }
            return
        }
        var unique: [(ChannelKey, IPTVItem)] = []
        unique.reserveCapacity(min(channels.count, policy.maxWishedChannels))
        var seen = Set<ChannelKey>()
        for item in channels {
            guard unique.count < policy.maxWishedChannels,
                  let key = ChannelKey(item: item),
                  seen.insert(key).inserted else { continue }
            unique.append((key, item))
        }
        let wasLoading = hasInFlight
        // Cancel wishes that left the screen.
        for (key, running) in inFlight where !seen.contains(key) {
            running.task.cancel()
            inFlight.removeValue(forKey: key)
        }
        var priorPending: [ChannelKey: PendingWish] = [:]
        for wish in pending where seen.contains(wish.key) {
            priorPending[wish.key] = wish
        }
        pending.removeAll(keepingCapacity: true)
        wishedKeys = seen
        wishGeneration &+= 1
        let currentGen = wishGeneration
        let currentNow = now()
        for (index, (key, item)) in unique.enumerated() {
            guard inFlight[key] == nil else { continue }
            if let cached = cache[key], isFresh(cached, at: currentNow) {
                touch(key)
                continue
            }
            // Newly wished channels get the newer generation so they jump ahead
            // of older pending wishes ("newest wish first").
            let generation = priorPending[key]?.generation ?? currentGen
            pending.append(PendingWish(key: key, item: item, generation: generation, order: index))
        }
        pending.sort { a, b in
            if a.generation != b.generation { return a.generation > b.generation }
            return a.order < b.order
        }
        pump()
        if wasLoading != hasInFlight {
            onChange?(false, hasInFlight)
        }
    }

    public func setEnabled(_ enabled: Bool) {
        guard isEnabled != enabled else { return }
        isEnabled = enabled
        if !enabled { clear() }
    }

    /// Clears the in-memory cache when the active interface language changes.
    public func setLanguage(_ newLanguage: String) {
        guard language != newLanguage else { return }
        let hadPrevious = language != nil
        language = newLanguage
        if hadPrevious { clear() }
    }

    /// Cancels all in-flight/pending requests and forgets every cached channel.
    public func clear() {
        let hadData = !cache.isEmpty
        let wasLoading = hasInFlight
        epoch &+= 1
        for (_, running) in inFlight { running.task.cancel() }
        inFlight.removeAll()
        pending.removeAll()
        wishedKeys.removeAll()
        cache.removeAll()
        accessStamp.removeAll()
        if hadData || wasLoading {
            onChange?(hadData, false)
        }
    }

    private func cancelPendingAndInFlight() {
        let wasLoading = hasInFlight
        for (_, running) in inFlight { running.task.cancel() }
        inFlight.removeAll()
        pending.removeAll()
        wishedKeys.removeAll()
        if wasLoading { onChange?(false, false) }
    }

    private func isFresh(_ entry: Entry, at currentNow: Date) -> Bool {
        // Clock set back invalidates freshness.
        guard currentNow >= entry.fetched.addingTimeInterval(-60) else { return false }
        if let retryAfter = entry.retryAfter {
            return currentNow < retryAfter
        }
        return currentNow < entry.freshUntil
    }

    private func touch(_ key: ChannelKey) {
        accessCounter &+= 1
        accessStamp[key] = accessCounter
    }

    private func pump() {
        guard isEnabled else { return }
        while inFlight.count < policy.maxConcurrent, !pending.isEmpty {
            let wish = pending.removeFirst()
            guard wishedKeys.contains(wish.key), inFlight[wish.key] == nil else { continue }
            if let cached = cache[wish.key], isFresh(cached, at: now()) { continue }
            startFetch(wish)
        }
    }

    private func startFetch(_ wish: PendingWish) {
        let runEpoch = epoch
        let taskID = UUID()
        let key = wish.key
        let item = wish.item
        let task = Task { @MainActor [weak self] in
            guard let self else { return }
            do {
                let programmes = try await self.fetch(item)
                guard self.epoch == runEpoch, self.inFlight[key]?.id == taskID else { return }
                self.inFlight.removeValue(forKey: key)
                guard self.isEnabled, !Task.isCancelled else {
                    self.pump()
                    return
                }
                let changed = self.recordSuccess(programmes, for: key, at: self.now())
                self.pump()
                self.onChange?(changed, self.hasInFlight)
            } catch {
                guard self.epoch == runEpoch, self.inFlight[key]?.id == taskID else { return }
                self.inFlight.removeValue(forKey: key)
                let cancelled = (error is CancellationError) || Task.isCancelled
                if !cancelled && self.isEnabled {
                    self.recordFailure(for: key, at: self.now())
                }
                self.pump()
                self.onChange?(false, self.hasInFlight)
            }
        }
        inFlight[key] = (taskID, task)
    }

    private func recordSuccess(_ programmes: [EPGProgramme], for key: ChannelKey, at currentNow: Date) -> Bool {
        let normalized = XtreamGuide.normalize(programmes)
        let schedule = EPGSchedule(normalized)
        let freshUntil: Date
        if let latestEnd = schedule.latestEnd {
            let beforeEnd = latestEnd.addingTimeInterval(-policy.leadBeforeEnd)
            let minDate = currentNow.addingTimeInterval(policy.minFreshness)
            let maxDate = currentNow.addingTimeInterval(policy.maxFreshness)
            freshUntil = min(maxDate, max(minDate, beforeEnd))
        } else {
            freshUntil = currentNow.addingTimeInterval(policy.emptyFreshness)
        }
        let previous = cache[key]?.schedule
        cache[key] = Entry(schedule: schedule, fetched: currentNow, freshUntil: freshUntil, retryAfter: nil)
        touch(key)
        evictIfNeeded()
        return previous != schedule
    }

    private func recordFailure(for key: ChannelKey, at currentNow: Date) {
        let retryAfter = currentNow.addingTimeInterval(policy.failureCooldown)
        if var existing = cache[key] {
            existing.fetched = currentNow
            existing.retryAfter = retryAfter
            cache[key] = existing
        } else {
            cache[key] = Entry(schedule: .empty, fetched: currentNow, freshUntil: currentNow, retryAfter: retryAfter)
        }
        touch(key)
        evictIfNeeded()
    }

    private func evictIfNeeded() {
        while cache.count > policy.maxCachedChannels {
            let candidate = cache.keys
                .filter { !wishedKeys.contains($0) && inFlight[$0] == nil }
                .min { (accessStamp[$0] ?? 0) < (accessStamp[$1] ?? 0) }
                ?? cache.keys.min { (accessStamp[$0] ?? 0) < (accessStamp[$1] ?? 0) }
            guard let victim = candidate else { break }
            cache.removeValue(forKey: victim)
            accessStamp.removeValue(forKey: victim)
        }
    }
}
