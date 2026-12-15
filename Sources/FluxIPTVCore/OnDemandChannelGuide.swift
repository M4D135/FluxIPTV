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
        /// Rest of the whole guide after a server that was asked too often.
        public var busyRest: TimeInterval
        /// Maximum number of channels kept in RAM.
        public var maxCachedChannels: Int
        /// Cap on a single wish call so callers stay bounded by screen size.
        public var maxWishedChannels: Int
        /// Cap on the warming of channels a screen will likely ask for, at a
        /// time (« Plus de tampon pour la fluidité », chantier 3, David 7/12).
        public var maxWarmConcurrent: Int

        public init(
            maxConcurrent: Int = 3,
            maxFreshness: TimeInterval = 4 * 3600,
            leadBeforeEnd: TimeInterval = 30 * 60,
            minFreshness: TimeInterval = 5 * 60,
            emptyFreshness: TimeInterval = 30 * 60,
            failureCooldown: TimeInterval = 2 * 60,
            maxCachedChannels: Int = 500,
            maxWishedChannels: Int = 64,
            maxWarmConcurrent: Int = 4,
            busyRest: TimeInterval = 20
        ) {
            self.busyRest = max(0, busyRest)
            self.maxConcurrent = max(1, maxConcurrent)
            self.maxFreshness = maxFreshness
            self.leadBeforeEnd = leadBeforeEnd
            self.minFreshness = minFreshness
            self.emptyFreshness = emptyFreshness
            self.failureCooldown = failureCooldown
            self.maxCachedChannels = max(1, maxCachedChannels)
            self.maxWishedChannels = max(1, maxWishedChannels)
            self.maxWarmConcurrent = max(1, maxWarmConcurrent)
        }

        /// Until when the programmes asked for at `asked` need not be asked
        /// for again; `latestEnd`: when the last one of them ends.
        public func freshUntil(asked: Date, latestEnd: Date?) -> Date {
            guard let latestEnd else { return asked.addingTimeInterval(emptyFreshness) }
            return min(asked.addingTimeInterval(maxFreshness), max(asked.addingTimeInterval(minFreshness), latestEnd.addingTimeInterval(-leadBeforeEnd)))
        }
    }

    /// The programmes that the device kept of a channel, and when its provider
    /// was asked for them.
    public struct Kept: Sendable {
        public let programmes: [EPGProgramme]
        public let asked: Date
        public init(_ programmes: [EPGProgramme], asked: Date) { self.programmes = programmes; self.asked = asked }
    }

    /// A list that comes again may give the number of a channel to another one,
    /// or another guide, or another time zone to what it says of its hours: the
    /// programmes are those of all of that.
    private struct ChannelKey: Hashable {
        let sourceID: UUID
        let channelID: String
        let name: String
        let guideID: String?
        let timeZoneID: String?

        init?(item: IPTVItem) {
            guard item.kind == .live else { return nil }
            let trimmedStream = item.xtreamStreamID?.trimmingCharacters(in: .whitespacesAndNewlines)
            channelID = (trimmedStream?.isEmpty == false) ? trimmedStream! : item.id
            sourceID = item.sourceID
            name = item.name
            guideID = item.epgChannelID
            timeZoneID = item.catchup?.timeZoneID
        }
    }
    /// Whether what one channel broadcasts is what the other one does, for a list that came again.
    nonisolated public static func sharesProgrammes(_ one: IPTVItem, _ other: IPTVItem) -> Bool { ChannelKey(item: one) == ChannelKey(item: other) }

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
        /// A wish of the warming of channels a screen will likely ask for:
        /// it waits behind every wish of the screen (chantier 3, David 7/12).
        let warm: Bool
        // A disk miss belongs to this request, including its provider retries.
        var unkept = false
    }

    public let policy: Policy
    private let now: @MainActor () -> Date
    private let pause: @MainActor (TimeInterval) async throws -> Void
    private let kept: (@MainActor (IPTVItem) async -> Kept?)?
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
    /// The keys of the fetches in flight for the warming (chantier 3): a wish
    /// of the screen never cancels them, and a video starting drops them.
    private var warmKeys = Set<ChannelKey>()
    private var pending: [PendingWish] = []
    private var inFlight: [ChannelKey: (id: UUID, task: Task<Void, Never>)] = [:]
    private var cache: [ChannelKey: Entry] = [:]
    private var accessStamp: [ChannelKey: UInt64] = [:]
    /// Runs while nothing is asked of a server that had too many questions.
    private var resting: Task<Void, Never>?
    /// The rests taken since the server last answered.
    private var rests = 0
    private static let restsBeforeGivingUp = 4
    /// Goes through what the device kept of the channels that are asked for.
    private var reading: Task<Void, Never>?
    private var readings: UInt64 = 0
    /// Those that the device was still to be asked about after the last rest: their provider is not.
    private var localOnly = Set<ChannelKey>()

    /// - Parameter kept: what the device kept of the programmes of a channel.
    /// - Parameter pause: how the rests are taken: for the tests.
    public init(
        policy: Policy = Policy(),
        now: @escaping @MainActor () -> Date = { Date() },
        pause: @escaping @MainActor (TimeInterval) async throws -> Void = { try await Task.sleep(nanoseconds: UInt64($0 * 1_000_000_000)) },
        kept: (@MainActor (IPTVItem) async -> Kept?)? = nil,
        fetch: @escaping @MainActor (IPTVItem) async throws -> [EPGProgramme]
    ) {
        self.policy = policy
        self.now = now
        self.pause = pause
        self.kept = kept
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

    /// The programmes of this channel were asked for and did not come: it is
    /// not a channel whose provider gives none.
    public func failed(_ item: IPTVItem) -> Bool {
        guard isEnabled, let key = ChannelKey(item: item), let entry = cache[key] else { return false }
        // Those of another day, that the device had kept, are not an answer.
        return entry.retryAfter != nil && entry.schedule.latestEnd.map { $0 <= now() } ?? true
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
        // A channel being warmed that the screen asks for is the screen's: it
        // gave its place up to another one, or left when a video started.
        warmKeys.subtract(seen)
        // Cancel wishes that left the screen. The warming of channels a screen
        // will likely ask for is left alone: it waits behind this wish (David, 7/12).
        for (key, running) in inFlight where !seen.contains(key) && !warmKeys.contains(key) {
            running.task.cancel()
            inFlight.removeValue(forKey: key)
        }
        var priorPending: [ChannelKey: PendingWish] = [:]
        for wish in pending where seen.contains(wish.key) {
            priorPending[wish.key] = wish
        }
        // The waiting of the warming survives a wish of the screen.
        pending.removeAll { !$0.warm || seen.contains($0.key) }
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
            let prior = priorPending[key]
            let generation = prior?.warm == false ? prior?.generation ?? currentGen : currentGen
            pending.append(PendingWish(key: key, item: item, generation: generation, order: index, warm: false,
                                       unkept: prior?.unkept ?? false))
        }
        pending.sort { a, b in
            if a.generation != b.generation { return a.generation > b.generation }
            return a.order < b.order
        }
        // What was decided after the last rest is for the wishes of then that the screen keeps.
        if !localOnly.isEmpty { localOnly = localOnly.filter { key in pending.contains { $0.key == key } } }
        // A wish of the screen never waits behind a warming channel: the warm
        // fetches give their place up (chantier 3, David 7/12).
        while inFlight.count >= policy.maxConcurrent, pending.contains(where: { !$0.warm }) {
            guard let victim = inFlight.keys.first(where: { warmKeys.contains($0) }) else { break }
            let running = inFlight.removeValue(forKey: victim)
            warmKeys.remove(victim)
            running?.task.cancel()
        }
        pump()
        if wasLoading != hasInFlight {
            onChange?(false, hasInFlight)
        }
    }

    /// « Plus de tampon pour la fluidité » (chantier 3, David 7/12) : channels
    /// a screen will likely ask for, warmed in the background. They wait behind
    /// every wish of the screen — they never jump ahead of it, and never more
    /// than `policy.maxWarmConcurrent` fetches at once. Channels already fresh
    /// are left alone; `cancelWarm()`, a video starting, drops them all.
    public func warm(_ channels: [IPTVItem]) {
        guard isEnabled, !Task.isCancelled else { return }
        let currentNow = now()
        for (index, item) in channels.enumerated() {
            guard let key = ChannelKey(item: item), inFlight[key] == nil,
                  !pending.contains(where: { $0.key == key }),
                  !(cache[key].map { isFresh($0, at: currentNow) } ?? false) else { continue }
            pending.append(PendingWish(key: key, item: item, generation: 0, order: index, warm: true))
        }
        pump()
    }

    /// « arrêt si l'utilisateur lance une lecture » (chantier 3, David 7/12):
    /// a video starting drops every warming channel, in flight and waiting.
    /// The wishes of the screen and what the cache holds are untouched.
    public func cancelWarm() {
        let victims = inFlight.keys.filter { warmKeys.contains($0) }
        let waiting = pending.contains(where: { $0.warm })
        guard !victims.isEmpty || waiting else { return }
        for key in victims {
            let running = inFlight.removeValue(forKey: key)
            warmKeys.remove(key)
            running?.task.cancel()
        }
        pending.removeAll { $0.warm }
        pump()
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
        warmKeys.removeAll()
        resting?.cancel(); resting = nil; rests = 0
        stopReading(); localOnly.removeAll()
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
        warmKeys.removeAll()
        stopReading()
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

    /// What the device kept shows first, whatever the provider does: behind
    /// three slow answers, or through the rest of a server that was asked too
    /// often, a channel read an hour before waited for its turn. What is no
    /// longer fresh shows as well until its provider answers: a day of
    /// programmes does not change much in a morning.
    private func readKept() {
        guard let kept, reading == nil, nextToRead != nil else { return }
        readings &+= 1
        let id = readings
        reading = Task { @MainActor [weak self] in
            // Several come in the time of one picture: they are told together.
            var changed = false, told = ProcessInfo.processInfo.systemUptime
            while let self, self.readings == id, let wish = self.nextToRead {
                let answer = await kept(wish.item)
                guard self.readings == id else { return }
                let wasLoading = self.hasInFlight
                if self.take(answer, for: wish.key) { changed = true }
                self.pump()
                let time = ProcessInfo.processInfo.systemUptime
                guard changed && (time - told > 0.1 || self.nextToRead == nil) || wasLoading != self.hasInFlight else { continue }
                self.onChange?(changed, self.hasInFlight)
                changed = false; told = time
            }
            if let self, self.readings == id { self.reading = nil }
        }
    }
    private func stopReading() { reading?.cancel(); reading = nil; readings &+= 1 }
    private var nextToRead: PendingWish? {
        pending.first { !$0.warm && !$0.unkept } ?? pending.first { !$0.unkept }
    }
    /// Whether the programmes of the channel are others than those that showed.
    private func take(_ answer: Kept?, for key: ChannelKey) -> Bool {
        guard let index = pending.firstIndex(where: { $0.key == key }) else { return false }
        // After the last rest, what the device did not have, or not fresh, is told without a guide
        // for now: its provider is not asked after all.
        let local = localOnly.remove(key) != nil
        guard let answer else {
            // Told without a guide: the screen has to know it, though no programme changed.
            if local { pending.remove(at: index); recordFailure(for: key, at: now()); return true }
            pending[index].unkept = true
            return false
        }
        let schedule = EPGSchedule(XtreamGuide.normalize(answer.programmes)), currentNow = now()
        let entry = Entry(schedule: schedule, fetched: answer.asked, freshUntil: policy.freshUntil(asked: answer.asked, latestEnd: schedule.latestEnd), retryAfter: nil)
        let fresh = isFresh(entry, at: currentNow)
        if fresh || local { pending.remove(at: index) } else { pending[index].unkept = true }
        let previous = cache[key]
        var changed = false
        if answer.asked > previous?.fetched ?? .distantPast {
            cache[key] = entry
            touch(key)
            evictIfNeeded()
            changed = previous?.schedule != schedule
        }
        if local, !fresh { recordFailure(for: key, at: currentNow); changed = true }
        return changed
    }

    private func pump() {
        guard isEnabled else { return }
        readKept()
        guard resting == nil else { return }
        while inFlight.count < policy.maxConcurrent, let index = pending.firstIndex(where: { !$0.warm && isForProvider($0) }) {
            let wish = pending.remove(at: index)
            guard wishedKeys.contains(wish.key), inFlight[wish.key] == nil else { continue }
            if let cached = cache[wish.key], isFresh(cached, at: now()) { continue }
            startFetch(wish)
        }
        // The warming waits behind every wish of the screen, and never more
        // than `policy.maxWarmConcurrent` fetches at once (chantier 3, David 7/12).
        // It took the place of the next one while some still waited.
        guard !pending.contains(where: { !$0.warm }) else { return }
        while inFlight.count < policy.maxWarmConcurrent, let index = pending.firstIndex(where: { $0.warm && isForProvider($0) }) {
            let wish = pending.remove(at: index)
            guard inFlight[wish.key] == nil else { continue }
            if let cached = cache[wish.key], isFresh(cached, at: now()) { continue }
            startFetch(wish)
        }
    }

    private func isForProvider(_ wish: PendingWish) -> Bool { kept == nil || wish.unkept }

    private func startFetch(_ wish: PendingWish) {
        let runEpoch = epoch
        let taskID = UUID()
        let key = wish.key
        let item = wish.item
        let task = Task { @MainActor [weak self] in
            guard let self, !Task.isCancelled else { return }
            do {
                let asked = self.now(), programmes = try await self.fetch(item)
                guard self.epoch == runEpoch, self.inFlight[key]?.id == taskID else { return }
                self.inFlight.removeValue(forKey: key)
                self.warmKeys.remove(key)
                guard self.isEnabled, !Task.isCancelled else {
                    self.pump()
                    return
                }
                // What was given up after the last rest stays so: those that come next are asked again.
                self.rests = 0
                let changed = self.recordSuccess(programmes, for: key, asked: asked)
                self.pump()
                self.onChange?(changed, self.hasInFlight)
            } catch {
                guard self.epoch == runEpoch, self.inFlight[key]?.id == taskID else { return }
                self.inFlight.removeValue(forKey: key)
                self.warmKeys.remove(key)
                let cancelled = (error is CancellationError) || Task.isCancelled
                if !cancelled && self.isEnabled {
                    if (error as? IPTVError)?.asksToWait == true { self.rest(before: wish) }
                    else { self.recordFailure(for: key, at: self.now()) }
                }
                self.pump()
                self.onChange?(false, self.hasInFlight)
            }
        }
        inFlight[key] = (taskID, task)
        if wish.warm { warmKeys.insert(key) }
    }

    /// The channels of the screen wait, and are asked for again after the
    /// rest: asked one after the other, they were all refused. Each rest is
    /// twice as long as the one before; after the last, they are told without
    /// a guide for now, rather than loading without end.
    private func rest(before wish: PendingWish) {
        pending.removeAll { $0.warm }
        if wishedKeys.contains(wish.key), !pending.contains(where: { $0.key == wish.key }) {
            // A warm request may have become visible while awaiting the provider.
            pending.insert(PendingWish(key: wish.key, item: wish.item, generation: wish.warm ? wishGeneration : wish.generation,
                                       order: wish.order, warm: false, unkept: wish.unkept), at: 0)
        }
        guard resting == nil else { return }
        guard rests < Self.restsBeforeGivingUp else {
            // Not those that the device has not been asked about yet.
            for waiting in pending where isForProvider(waiting) { recordFailure(for: waiting.key, at: now()) }
            pending.removeAll { isForProvider($0) }
            localOnly.formUnion(pending.map(\.key))
            return
        }
        let pause = policy.busyRest * pow(2, Double(rests))
        rests += 1
        resting = Task { @MainActor [weak self, wait = self.pause] in
            try? await wait(pause)
            guard let self, !Task.isCancelled else { return }
            self.resting = nil
            self.pump()
            self.onChange?(false, self.hasInFlight)
        }
    }

    private func recordSuccess(_ programmes: [EPGProgramme], for key: ChannelKey, asked: Date) -> Bool {
        let schedule = EPGSchedule(XtreamGuide.normalize(programmes))
        let previous = cache[key]?.schedule
        cache[key] = Entry(schedule: schedule, fetched: asked, freshUntil: policy.freshUntil(asked: asked, latestEnd: schedule.latestEnd), retryAfter: nil)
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
