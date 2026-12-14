import Foundation
import XCTest
@testable import FluxIPTVCore

@MainActor
final class OnDemandChannelGuideTests: XCTestCase {
    private let sourceA = UUID()
    private let sourceB = UUID()

    private func channel(_ id: Int, source: UUID? = nil) -> IPTVItem {
        let sid = source ?? sourceA
        return IPTVItem(
            id: "\(sid.uuidString):live:\(id)", sourceID: sid, name: "Chaîne \(id)", group: "TV",
            logoURL: nil, kind: .live, directURL: nil, xtreamStreamID: "\(id)", fileExtension: nil,
            epgChannelID: "epg.\(id)"
        )
    }

    private func waitUntil(_ description: String, timeout: TimeInterval = 2, _ condition: () -> Bool) async throws {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if condition() { return }
            try await Task.sleep(nanoseconds: 5_000_000)
        }
        XCTFail("Timed out waiting for: \(description)")
    }

    func testFetchesOnlyAskedChannelsAndIsolatesSources() async throws {
        let base = Date(timeIntervalSince1970: 1_800_000_000)
        var fetched: [String] = []
        let guide = OnDemandChannelGuide(now: { base }) { item in
            let id = item.xtreamStreamID ?? item.id
            fetched.append("\(item.sourceID.uuidString):\(id)")
            return [EPGProgramme(channelID: id, title: "Émission \(id)",
                                 start: base.addingTimeInterval(-600), end: base.addingTimeInterval(3000))]
        }
        let askedA = channel(1, source: sourceA)
        let unaskedA = channel(2, source: sourceA)
        let askedB = channel(1, source: sourceB)

        guide.want([askedA])
        try await waitUntil("askedA loaded") { !guide.hasInFlight && guide.currentProgramme(for: askedA, at: base) != nil }
        XCTAssertEqual(fetched, ["\(sourceA.uuidString):1"])
        XCTAssertEqual(guide.currentProgramme(for: askedA, at: base)?.title, "Émission 1")
        XCTAssertNil(guide.currentProgramme(for: unaskedA, at: base))
        XCTAssertNil(guide.currentProgramme(for: askedB, at: base), "different source with same streamID stays isolated")

        guide.want([askedB])
        try await waitUntil("askedB loaded") { !guide.hasInFlight && guide.currentProgramme(for: askedB, at: base) != nil }
        XCTAssertEqual(fetched.count, 2)
    }

    func testCapsConcurrencyAtThreePrioritizesNewestWishAndCancelsLeftScreen() async throws {
        let base = Date(timeIntervalSince1970: 1_800_000_000)
        final class GateBox: @unchecked Sendable {
            let lock = NSLock()
            var active = 0
            var maxActive = 0
            var gates: [String: CheckedContinuation<[EPGProgramme], Error>] = [:]
            var cancelled: [String] = []
        }
        let box = GateBox()
        var started: [String] = []

        let guide = OnDemandChannelGuide(policy: .init(maxConcurrent: 3), now: { base }) { item in
            let id = item.xtreamStreamID!
            started.append(id)
            return try await withTaskCancellationHandler {
                try await withCheckedThrowingContinuation { continuation in
                    box.lock.withLock {
                        box.active += 1
                        box.maxActive = max(box.maxActive, box.active)
                        box.gates[id] = continuation
                    }
                }
            } onCancel: {
                let pending = box.lock.withLock { () -> CheckedContinuation<[EPGProgramme], Error>? in
                    box.cancelled.append(id)
                    if let cont = box.gates.removeValue(forKey: id) {
                        box.active -= 1
                        return cont
                    }
                    return nil
                }
                pending?.resume(throwing: CancellationError())
            }
        }

        func finish(_ id: String, title: String) {
            let pending = box.lock.withLock { () -> CheckedContinuation<[EPGProgramme], Error>? in
                if let cont = box.gates.removeValue(forKey: id) {
                    box.active -= 1
                    return cont
                }
                return nil
            }
            pending?.resume(returning: [
                EPGProgramme(channelID: id, title: title, start: base, end: base.addingTimeInterval(3600))
            ])
        }

        let channels = (1...6).map { channel($0) }
        // Wish 1..4: 1, 2, 3 start immediately; 4 waits in queue.
        guide.want(Array(channels[0..<4]))
        try await waitUntil("3 requests started") { started.count == 3 }
        XCTAssertEqual(box.lock.withLock { box.maxActive }, 3)
        XCTAssertEqual(guide.activeCount, 3)
        XCTAssertEqual(guide.pendingCount, 1)

        // New wish adds channel 5 while keeping 1..4: 5 is newer so it must run before 4!
        guide.want(Array(channels[0..<5]))
        finish("1", title: "Un")
        try await waitUntil("newest wish 5 started before older wish 4") { started.contains("5") }
        XCTAssertEqual(started, ["1", "2", "3", "5"])
        XCTAssertEqual(box.lock.withLock { box.maxActive }, 3)

        // Screen scrolls away to channel 6 alone: in-flight 2, 3, 5 must be cancelled and 6 starts immediately.
        guide.want([channels[5]])
        try await waitUntil("wishes left screen cancelled and 6 started") {
            let cancelled = box.lock.withLock { box.cancelled }
            return cancelled.contains("2") && cancelled.contains("3") && cancelled.contains("5") && started.contains("6")
        }
        finish("6", title: "Six")
        try await waitUntil("6 completed") { !guide.hasInFlight && guide.currentProgramme(for: channels[5], at: base)?.title == "Six" }
        XCTAssertEqual(box.lock.withLock { box.maxActive }, 3)
    }

    func testFreshnessStalenessEmptyRememberedAndFailureCooldown() async throws {
        var clock = Date(timeIntervalSince1970: 1_800_000_000)
        var calls: [String: Int] = [:]
        var shouldFail = true

        let policy = OnDemandChannelGuide.Policy(
            maxConcurrent: 3,
            maxFreshness: 4 * 3600,
            leadBeforeEnd: 30 * 60,
            minFreshness: 5 * 60,
            emptyFreshness: 30 * 60,
            failureCooldown: 2 * 60
        )
        let guide = OnDemandChannelGuide(policy: policy, now: { clock }) { item in
            let id = item.xtreamStreamID!
            calls[id, default: 0] += 1
            switch id {
            case "1":
                // Ends in 2 hours -> fresh for 1h30 (leadBeforeEnd = 30m)
                return [EPGProgramme(channelID: id, title: "Show v\(calls[id]!)",
                                     start: clock, end: clock.addingTimeInterval(2 * 3600))]
            case "2":
                return [] // No programme for this channel
            case "3":
                if shouldFail { throw IPTVError.serverError(503) }
                return [EPGProgramme(channelID: id, title: "Rétabli",
                                     start: clock, end: clock.addingTimeInterval(3600))]
            default:
                return []
            }
        }

        let ch1 = channel(1), ch2 = channel(2), ch3 = channel(3)
        guide.want([ch1, ch2, ch3])
        try await waitUntil("initial batch done") { !guide.hasInFlight && calls["1"] == 1 && calls["2"] == 1 && calls["3"] == 1 }
        XCTAssertEqual(guide.currentProgramme(for: ch1, at: clock)?.title, "Show v1")
        XCTAssertNil(guide.currentProgramme(for: ch2, at: clock))
        XCTAssertNil(guide.currentProgramme(for: ch3, at: clock))

        // 1 minute later: ch1 fresh, ch2 remembered empty, ch3 still in 2-minute failure cooldown (no retry loop!)
        clock = clock.addingTimeInterval(60)
        guide.want([ch1, ch2, ch3])
        try await Task.sleep(nanoseconds: 20_000_000)
        XCTAssertEqual(calls["1"], 1)
        XCTAssertEqual(calls["2"], 1)
        XCTAssertEqual(calls["3"], 1, "failed channel must not retry in a loop")

        // 3 minutes later: ch3 failure cooldown passed -> retries and succeeds; ch1 and ch2 still fresh
        shouldFail = false
        clock = clock.addingTimeInterval(2 * 60)
        guide.want([ch1, ch2, ch3])
        try await waitUntil("ch3 retried after cooldown") { !guide.hasInFlight && calls["3"] == 2 }
        XCTAssertEqual(guide.currentProgramme(for: ch3, at: clock)?.title, "Rétabli")
        XCTAssertEqual(calls["1"], 1)
        XCTAssertEqual(calls["2"], 1)

        // 31 minutes from start: ch2 empty cache expired -> re-asked; ch1 still fresh (ends at 2h -> stale at 1h30)
        clock = Date(timeIntervalSince1970: 1_800_000_000).addingTimeInterval(31 * 60)
        guide.want([ch1, ch2])
        try await waitUntil("ch2 refreshed after emptyFreshness") { !guide.hasInFlight && calls["2"] == 2 }
        XCTAssertEqual(calls["1"], 1)

        // 1h31 from start: ch1 is within leadBeforeEnd (30m) of last programme's end -> stale, refetched!
        clock = Date(timeIntervalSince1970: 1_800_000_000).addingTimeInterval(91 * 60)
        guide.want([ch1])
        try await waitUntil("ch1 refreshed when stale") { !guide.hasInFlight && calls["1"] == 2 }
        XCTAssertEqual(guide.currentProgramme(for: ch1, at: clock)?.title, "Show v2")
    }

    func testDisabledAndLanguageChangeClearCacheAndStopRequests() async throws {
        let base = Date(timeIntervalSince1970: 1_800_000_000)
        var calls = 0
        let guide = OnDemandChannelGuide(now: { base }) { item in
            calls += 1
            return [EPGProgramme(channelID: item.xtreamStreamID!, title: "Journal",
                                 start: base.addingTimeInterval(-300), end: base.addingTimeInterval(1800))]
        }
        guide.setLanguage("fr")
        let ch1 = channel(1)
        guide.want([ch1])
        try await waitUntil("loaded") { !guide.hasInFlight && calls == 1 }
        XCTAssertNotNil(guide.currentProgramme(for: ch1, at: base))

        // Language change clears cache
        guide.setLanguage("en")
        XCTAssertNil(guide.currentProgramme(for: ch1, at: base))
        guide.want([ch1])
        try await waitUntil("reloaded after language change") { !guide.hasInFlight && calls == 2 }
        XCTAssertNotNil(guide.currentProgramme(for: ch1, at: base))

        // Turning guide off clears cache and prevents any further requests
        guide.setEnabled(false)
        XCTAssertNil(guide.currentProgramme(for: ch1, at: base))
        XCTAssertEqual(guide.cachedChannelCount, 0)
        guide.want([ch1, channel(2), channel(3)])
        try await Task.sleep(nanoseconds: 25_000_000)
        XCTAssertEqual(calls, 2, "disabled guide must make zero requests")
        XCTAssertFalse(guide.hasInFlight)
    }

    /// « Plus de tampon pour la fluidité » (chantier 3, David 7/12) : the
    /// warming of channels a screen will likely ask for waits behind every
    /// wish of the screen, never more than four fetches at once, is dropped
    /// whole by `cancelWarm()` — a video starting — and leaves a fresh cache
    /// alone.
    func testWarmWaitsBehindTheScreenWishesCapsAtFourAndStopsOnCancel() async throws {
        let base = Date(timeIntervalSince1970: 1_800_000_000)
        final class GateBox: @unchecked Sendable {
            let lock = NSLock()
            var active = 0
            var maxActive = 0
            var gates: [String: CheckedContinuation<[EPGProgramme], Error>] = [:]
            var cancelled: [String] = []
        }
        let box = GateBox()
        var started: [String] = []
        var calls: [String: Int] = [:]

        let guide = OnDemandChannelGuide(policy: .init(maxConcurrent: 3), now: { base }) { item in
            let id = item.xtreamStreamID!
            calls[id, default: 0] += 1
            started.append(id)
            return try await withTaskCancellationHandler {
                try await withCheckedThrowingContinuation { continuation in
                    box.lock.withLock {
                        box.active += 1
                        box.maxActive = max(box.maxActive, box.active)
                        box.gates[id] = continuation
                    }
                }
            } onCancel: {
                let pending = box.lock.withLock { () -> CheckedContinuation<[EPGProgramme], Error>? in
                    box.cancelled.append(id)
                    if let cont = box.gates.removeValue(forKey: id) {
                        box.active -= 1
                        return cont
                    }
                    return nil
                }
                pending?.resume(throwing: CancellationError())
            }
        }

        func finish(_ id: String, title: String) {
            let pending = box.lock.withLock { () -> CheckedContinuation<[EPGProgramme], Error>? in
                if let cont = box.gates.removeValue(forKey: id) {
                    box.active -= 1
                    return cont
                }
                return nil
            }
            pending?.resume(returning: [
                EPGProgramme(channelID: id, title: title, start: base, end: base.addingTimeInterval(3600))
            ])
        }

        let channels = (1...6).map { channel($0) }
        // The warming starts at most four at a time; the rest waits.
        guide.warm(Array(channels[0..<6]))
        try await waitUntil("4 warming requests started") { started.count == 4 }
        XCTAssertEqual(started, ["1", "2", "3", "4"])
        XCTAssertEqual(box.lock.withLock { box.maxActive }, 4)
        XCTAssertEqual(guide.pendingCount, 2)

        // A wish of the screen on a channel already warming leaves the warming
        // alone: nothing is cancelled, the waiting of the warming survives.
        guide.want([channels[1]])
        try await Task.sleep(nanoseconds: 20_000_000)
        XCTAssertEqual(box.lock.withLock { box.cancelled }, [], "the warming of a channel wished again is left alone")
        XCTAssertEqual(guide.pendingCount, 2, "the waiting of the warming survives the wish")

        // A wish of the screen never waits behind a warming channel: the warm
        // fetches give their place up, and the wish runs.
        let screen = channel(7)
        guide.want([screen])
        try await waitUntil("the screen wish started and warm fetches gave their place") {
            started.contains("7") && box.lock.withLock { box.cancelled.count >= 2 }
        }
        finish("7", title: "Sept")
        try await waitUntil("the screen wish completed") { guide.currentProgramme(for: screen, at: base)?.title == "Sept" }
        XCTAssertNil(guide.currentProgramme(for: channels[0], at: base), "a cancelled warming leaves nothing behind")

        // « arrêt si l'utilisateur lance une lecture » : cancelWarm drops the
        // warming, in flight and waiting; the screen and its cache stay.
        guide.cancelWarm()
        try await waitUntil("the warming cancelled") { box.lock.withLock { box.cancelled.count >= 5 } }
        XCTAssertEqual(guide.pendingCount, 0, "no warming waits any more")
        XCTAssertEqual(guide.currentProgramme(for: screen, at: base)?.title, "Sept", "the cache of the screen stays")
        XCTAssertEqual(calls["7"], 1, "a fresh channel is never asked again")

        // The warming of a channel the cache holds fresh is not asked again.
        guide.warm([screen, channel(8)])
        try await waitUntil("the fresh channel is left alone") { started.count == 7 }
        try await Task.sleep(nanoseconds: 20_000_000)
        XCTAssertEqual(calls["7"], 1)
        XCTAssertEqual(started.last, "8", "only the channel the cache does not hold is warmed")
        guide.cancelWarm()
    }

    /// A channel being warmed that comes on screen kept its place in the
    /// warming: a video that started took its programmes away.
    func testAWarmedChannelThatComesOnScreenIsTheScreens() async throws {
        let base = Date(timeIntervalSince1970: 1_800_000_000)
        var gates: [String: CheckedContinuation<Void, Never>] = [:]
        var asked: [String] = []
        let guide = OnDemandChannelGuide(now: { base }) { item in
            let id = item.xtreamStreamID ?? item.id
            asked.append(id)
            await withCheckedContinuation { gates[id] = $0 }
            try Task.checkCancellation()
            return [EPGProgramme(channelID: id, title: "Émission \(id)", start: base.addingTimeInterval(-600), end: base.addingTimeInterval(3000))]
        }
        guide.warm([channel(1)])
        try await waitUntil("channel 1 asked") { gates["1"] != nil }
        guide.want([channel(1)])
        guide.cancelWarm()
        XCTAssertEqual(guide.activeCount, 1)
        gates["1"]?.resume()
        try await waitUntil("channel 1 loaded") { guide.currentProgramme(for: self.channel(1), at: base) != nil }
        XCTAssertEqual(asked, ["1"])

        // Three of the screen are read and two wait: no warming goes first.
        guide.want([2, 3, 4, 5, 6].map { channel($0) })
        guide.warm([channel(9)])
        try await waitUntil("three asked") { gates["4"] != nil }
        XCTAssertEqual(asked.suffix(3), ["2", "3", "4"])
        for id in ["2", "3", "4"] { gates[id]?.resume() }
        try await waitUntil("the last of the screen, then the warming") { gates["6"] != nil && gates["9"] != nil }
        XCTAssertEqual(asked.suffix(3), ["5", "6", "9"])
        for id in ["5", "6", "9"] { gates[id]?.resume() }
        try await waitUntil("all read") { !guide.hasInFlight }
    }

    func testAServerAskedTooOftenRestsAndThenAnswers() async throws {
        let base = Date(timeIntervalSince1970: 1_800_000_000)
        var asked: [String] = [], busy = true
        let guide = OnDemandChannelGuide(policy: .init(busyRest: 0.05), now: { base }) { item in
            let id = item.xtreamStreamID ?? item.id
            asked.append(id)
            if busy { throw IPTVError.serverError(429) }
            if id == "3" { throw IPTVError.serverError(500) }
            return [EPGProgramme(channelID: id, title: "Émission \(id)", start: base.addingTimeInterval(-600), end: base.addingTimeInterval(3000))]
        }
        let channels = (1...8).map { channel($0) }
        guide.want(channels)
        try await waitUntil("refused") { !guide.hasInFlight }
        XCTAssertEqual(asked.count, 3, "the five others are not asked of a server that refuses")
        XCTAssertTrue(guide.isLoading(channels[0]))
        XCTAssertFalse(guide.failed(channels[0]))
        busy = false
        try await waitUntil("read after the rest") { channels.filter { guide.currentProgramme(for: $0, at: base) != nil }.count == 7 }
        XCTAssertTrue(guide.failed(channels[2]))
        XCTAssertFalse(guide.failed(channels[1]))
    }

    func testAServerThatKeepsRefusingIsLeftAlone() async throws {
        let base = Date(timeIntervalSince1970: 1_800_000_000)
        var asked = 0
        let guide = OnDemandChannelGuide(policy: .init(busyRest: 0.01), now: { base }) { _ in
            asked += 1
            throw IPTVError.serverError(429)
        }
        let channels = (1...8).map { channel($0) }
        guide.want(channels)
        try await waitUntil("told without a guide") { channels.allSatisfy { guide.failed($0) && !guide.isLoading($0) } }
        XCTAssertLessThanOrEqual(asked, 15, "three at a time, at once and after each of the four rests")
        try await Task.sleep(nanoseconds: 100_000_000)
        XCTAssertFalse(guide.hasInFlight)
        XCTAssertLessThanOrEqual(asked, 15)
    }

    /// Read from the device at each launch, the programmes of a channel are
    /// as old as they are: asked for again when they would have been.
    func testProgrammesThatTheDeviceKeptDoNotGrowYounger() async throws {
        let base = Date(timeIntervalSince1970: 1_800_000_000)
        var clock = base, asked = base.addingTimeInterval(-3 * 3600), turns = 0
        let guide = OnDemandChannelGuide.answered(by: { item in
            turns += 1
            return .init([EPGProgramme(channelID: "epg.1", title: "Tour \(turns)", start: base.addingTimeInterval(-600), end: base.addingTimeInterval(40 * 3600))],
                         asked: asked)
        }, now: { clock })
        let one = channel(1)
        guide.want([one])
        try await waitUntil("kept") { !guide.hasInFlight && guide.currentProgramme(for: one, at: base) != nil }
        guide.want([one])
        XCTAssertFalse(guide.hasInFlight); XCTAssertEqual(turns, 1)
        // Four hours after its provider gave them, not four hours after the launch.
        clock = base.addingTimeInterval(3590)
        guide.want([one]); XCTAssertFalse(guide.hasInFlight)
        clock = base.addingTimeInterval(3610); asked = clock
        guide.want([one])
        try await waitUntil("asked again") { !guide.hasInFlight && turns == 2 }
        XCTAssertEqual(guide.currentProgramme(for: one, at: base)?.title, "Tour 2")
    }

    func testHowLongProgrammesAreWorthKeeping() {
        let policy = OnDemandChannelGuide.Policy(), asked = Date(timeIntervalSince1970: 1_800_000_000)
        func hours(_ end: Double?) -> Double { policy.freshUntil(asked: asked, latestEnd: end.map { asked.addingTimeInterval($0 * 3600) }).timeIntervalSince(asked) / 3600 }
        XCTAssertEqual(hours(nil), 0.5); XCTAssertEqual(hours(40), 4); XCTAssertEqual(hours(2), 1.5)
        XCTAssertEqual(hours(0.2), 5.0 / 60, accuracy: 0.0001); XCTAssertEqual(hours(-3), 5.0 / 60, accuracy: 0.0001)
    }
}
