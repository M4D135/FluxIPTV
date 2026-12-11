#if os(tvOS) && FLUX_CATALOG_UI_TESTING
import AVFoundation
import Darwin
import MachO
import QuartzCore

/// Measures the main run loop's ability to service display callbacks. These intervals
/// describe UI pacing. Decoder drops, when reported by AVPlayer, are separate counters.
/// Every interval beyond two refreshes is also kept with its place in the phase and the
/// processor time the main thread spent in it: a pause that costs no processor time is
/// a wait, not work. `FLUX_UI_PERFORMANCE_STACKS` adds the stacks of the main thread
/// while callbacks are overdue (`TVMainThreadSampler`).
@MainActor final class TVDisplayPerformance: NSObject {
    static let shared = TVDisplayPerformance()
    private(set) var summary = "{}"

    private var link: CADisplayLink?
    private var phase = ""
    private var started: CFTimeInterval = 0
    private var previousTimestamp: CFTimeInterval?
    private var firstCallback: CFTimeInterval?
    private var nextMemorySample: CFTimeInterval = 0
    private var intervals: [Double] = []
    private var refreshPeriods: [Double] = []
    private var missedRefreshes = 0
    private var overTwoRefreshes = 0
    private var memoryAtStart: UInt64?
    private var peakFootprint: UInt64?
    private var hitches: [[Double]] = []
    private var processorAtPreviousTick: Double?
    private let mainThread = pthread_mach_thread_np(pthread_self())
    private let samplesStacks = ProcessInfo.processInfo.environment["FLUX_UI_PERFORMANCE_STACKS"] == "1"
    private var imagesWritten = false

    func start(_ phase: String) {
        link?.invalidate()
        self.phase = phase
        started = CACurrentMediaTime()
        previousTimestamp = nil
        firstCallback = nil
        hitches.removeAll(keepingCapacity: true)
        hitches.reserveCapacity(256)
        processorAtPreviousTick = nil
        intervals.removeAll(keepingCapacity: true)
        refreshPeriods.removeAll(keepingCapacity: true)
        intervals.reserveCapacity(2048)
        refreshPeriods.reserveCapacity(2048)
        missedRefreshes = 0
        overTwoRefreshes = 0
        memoryAtStart = Self.footprint()
        peakFootprint = memoryAtStart
        nextMemorySample = started + 0.25
        let display = CADisplayLink(target: self, selector: #selector(tick(_:)))
        link = display
        display.add(to: .main, forMode: .common)
        if samplesStacks { TVMainThreadSampler.shared.arm(lateAfter: 0.025) }
    }

    @objc private func tick(_ display: CADisplayLink) {
        let now = CACurrentMediaTime()
        if samplesStacks { TVMainThreadSampler.shared.beat() }
        if firstCallback == nil { firstCallback = now }
        let processor = Self.processorSeconds(of: mainThread)
        if let previousTimestamp {
            let elapsed = display.timestamp - previousTimestamp
            let period = display.duration
            if elapsed > 0, period > 0 {
                intervals.append(elapsed * 1000)
                refreshPeriods.append(period * 1000)
                let cycles = Int((elapsed / period).rounded())
                missedRefreshes += max(0, cycles - 1)
                if cycles > 2 {
                    overTwoRefreshes += 1
                    // Where the pause began in the phase, how long the display waited,
                    // and how much of it the main thread spent on a processor.
                    let spent = processor.flatMap { now in processorAtPreviousTick.map { (now - $0) * 1000 } } ?? -1
                    hitches.append([(previousTimestamp - started) * 1000, elapsed * 1000, spent])
                }
            }
        }
        processorAtPreviousTick = processor
        previousTimestamp = display.timestamp
        if now >= nextMemorySample {
            observeMemory()
            nextMemorySample = now + 0.25
        }
    }

    @discardableResult func finish(player: AVPlayer? = nil) -> String {
        guard let link else { return summary }
        link.invalidate()
        self.link = nil
        let stacks = samplesStacks ? TVMainThreadSampler.shared.disarm(since: started) : []
        let elapsed = CACurrentMediaTime() - started
        let finalFootprint = observeMemory()
        let sorted = intervals.sorted()
        var report: [String: Any] = [
            "phase": phase, "durationS": elapsed, "intervals": intervals.count,
            "missedRefreshes": missedRefreshes, "overTwoRefreshes": overTwoRefreshes,
            "thermalState": ProcessInfo.processInfo.thermalState.rawValue
        ]
        // The machine this app believes it runs on (P6, mission 0.9.64): the
        // bench can force an older model; the figure proves which one ran.
        report["machine"] = FluxGraphics.machine
        // The P8 switches this app was launched with (mission 0.9.64, 11/12):
        // every phase file says which of them were lit, so that a figure never
        // hides its conditions. The bench poses them; a delivered Apple TV is
        // never given one.
        var litSwitches: [String: String] = [:]
        for (name, value) in ProcessInfo.processInfo.environment where name.hasPrefix("FLUX_P8_") {
            litSwitches[name] = value
        }
        report["p8Switches"] = litSwitches
        if let firstCallback { report["firstCallbackMs"] = (firstCallback - started) * 1000 }
        if !sorted.isEmpty {
            func percentile(_ values: [Double], _ p: Double) -> Double {
                values[max(0, Int(ceil(Double(values.count) * p)) - 1)]
            }
            report["displayHz"] = 1000 / percentile(refreshPeriods.sorted(), 0.5)
            report["p50Ms"] = percentile(sorted, 0.50)
            report["p95Ms"] = percentile(sorted, 0.95)
            report["p99Ms"] = percentile(sorted, 0.99)
            report["maxMs"] = sorted.last
        }
        report["hitches"] = hitches
        // What the screen has rebuilt and how its moves were handled, since the launch.
        report["probes"] = FluxProbe.counts
        if samplesStacks {
            report["stacks"] = stacks
            writeImagesOnce()
        }
        report["footprintStartBytes"] = memoryAtStart
        report["footprintPeakSampledBytes"] = peakFootprint
        report["footprintEndBytes"] = finalFootprint
        if let item = player?.currentItem {
            let seconds = item.currentTime().seconds
            if seconds.isFinite { report["playerSeconds"] = seconds }
            let events = item.accessLog()?.events ?? []
            let dropped = events.map(\.numberOfDroppedVideoFrames).filter { $0 >= 0 }
            let stalls = events.map(\.numberOfStalls).filter { $0 >= 0 }
            if !dropped.isEmpty { report["itemDroppedFramesTotal"] = dropped.reduce(0, +) }
            if !stalls.isEmpty { report["itemStallsTotal"] = stalls.reduce(0, +) }
        }
        if let data = try? JSONSerialization.data(withJSONObject: report, options: [.sortedKeys]),
           let value = String(data: data, encoding: .utf8) { summary = value }
        return summary
    }

    @discardableResult private func observeMemory() -> UInt64? {
        let footprint = Self.footprint()
        if let footprint { peakFootprint = max(peakFootprint ?? 0, footprint) }
        return footprint
    }

    /// The processor time a thread has used since it started, user and system.
    private static func processorSeconds(of thread: thread_act_t) -> Double? {
        var info = thread_basic_info()
        var count = mach_msg_type_number_t(MemoryLayout<thread_basic_info>.size / MemoryLayout<integer_t>.size)
        let capacity = Int(count)
        let result = withUnsafeMutablePointer(to: &info) { pointer in
            pointer.withMemoryRebound(to: integer_t.self, capacity: capacity) {
                thread_info(thread, thread_flavor_t(THREAD_BASIC_INFO), $0, &count)
            }
        }
        guard result == KERN_SUCCESS else { return nil }
        return Double(info.user_time.seconds) + Double(info.user_time.microseconds) / 1_000_000
            + Double(info.system_time.seconds) + Double(info.system_time.microseconds) / 1_000_000
    }

    /// Where every image of the process is loaded: what turns the addresses of the
    /// sampled stacks back into names on the Mac.
    private func writeImagesOnce() {
        guard !imagesWritten else { return }
        imagesWritten = true
        var images: [[Any]] = []
        for index in 0..<_dyld_image_count() {
            guard let header = _dyld_get_image_header(index), let name = _dyld_get_image_name(index) else { continue }
            images.append([String(cString: name), UInt64(UInt(bitPattern: header))])
        }
        guard let folder = try? FileManager.default.url(for: .cachesDirectory, in: .userDomainMask, appropriateFor: nil, create: true),
              let data = try? JSONSerialization.data(withJSONObject: images) else { return }
        try? data.write(to: folder.appendingPathComponent("pacing-images.json"), options: .atomic)
    }

    private static func footprint() -> UInt64? {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
        let capacity = Int(count)
        let result = withUnsafeMutablePointer(to: &info) { pointer in
            pointer.withMemoryRebound(to: integer_t.self, capacity: capacity) {
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        return result == KERN_SUCCESS ? info.phys_footprint : nil
    }
}

/// Reads the stack of the main thread from a second thread, only while the display
/// callbacks of a timed phase are overdue: what the main thread was doing during a
/// pause, with no cost while the screen keeps its pace. Between suspending the main
/// thread and resuming it, nothing here allocates or takes a lock that thread could hold.
final class TVMainThreadSampler: @unchecked Sendable {
    static let shared = TVMainThreadSampler()

    #if arch(arm64) && !targetEnvironment(simulator)
    private static let maxFrames = 224
    private static let maxSamples = 1400
    private static let fields = 4
    private let width = TVMainThreadSampler.fields + TVMainThreadSampler.maxFrames
    private let storage: UnsafeMutablePointer<UInt64>
    private let state = UnsafeMutablePointer<arm_thread_state64_t>.allocate(capacity: 1)
    private let basic = UnsafeMutablePointer<thread_basic_info>.allocate(capacity: 1)
    private let lock = UnsafeMutablePointer<os_unfair_lock>.allocate(capacity: 1)
    private var beatTicks: UInt64 = 0
    private var lateTicks: UInt64 = 0
    private var count = 0
    private var main: thread_act_t = 0
    private var stackLow: UInt = 0
    private var stackHigh: UInt = 0
    private var timebase = mach_timebase_info_data_t()
    private var worker: Thread?

    private init() {
        storage = .allocate(capacity: (Self.fields + Self.maxFrames) * Self.maxSamples)
        state.initialize(to: arm_thread_state64_t())
        basic.initialize(to: thread_basic_info())
        lock.initialize(to: os_unfair_lock())
        mach_timebase_info(&timebase)
    }

    /// Called on the main thread when a phase starts.
    func arm(lateAfter seconds: Double) {
        os_unfair_lock_lock(lock)
        let me = pthread_self()
        main = pthread_mach_thread_np(me)
        stackHigh = UInt(bitPattern: pthread_get_stackaddr_np(me))
        stackLow = stackHigh - UInt(pthread_get_stacksize_np(me))
        lateTicks = UInt64(seconds * 1_000_000_000) * UInt64(timebase.denom) / UInt64(timebase.numer)
        count = 0
        beatTicks = mach_absolute_time()
        os_unfair_lock_unlock(lock)
        if worker == nil {
            let thread = Thread { [unowned self] in self.run() }
            thread.name = "flux-main-thread-sampler"
            thread.qualityOfService = .userInteractive
            worker = thread
            thread.start()
        }
    }

    /// Called by every display callback of the main thread.
    func beat() { beatTicks = mach_absolute_time() }

    /// Stops sampling and returns each sample as milliseconds since `started`
    /// (the clock of `CACurrentMediaTime`), milliseconds of processor time used by
    /// the main thread so far, its run state, then its return addresses from the leaf.
    func disarm(since started: CFTimeInterval) -> [[UInt64]] {
        os_unfair_lock_lock(lock)
        defer { os_unfair_lock_unlock(lock) }
        beatTicks = 0
        let origin = UInt64(max(0, started) * 1_000_000_000) * UInt64(timebase.denom) / UInt64(timebase.numer)
        var samples: [[UInt64]] = []
        samples.reserveCapacity(count)
        for index in 0..<count {
            let slot = storage + index * width
            let ticks = slot[0] > origin ? slot[0] - origin : 0
            var sample = [ticks * UInt64(timebase.numer) / UInt64(timebase.denom) / 1_000_000, slot[1], slot[2]]
            sample.reserveCapacity(3 + Int(slot[3]))
            for frame in 0..<Int(slot[3]) { sample.append(slot[Self.fields + frame]) }
            samples.append(sample)
        }
        count = 0
        return samples
    }

    private func run() {
        while true {
            usleep(4000)
            os_unfair_lock_lock(lock)
            let beat = beatTicks
            if beat != 0, count < Self.maxSamples {
                let now = mach_absolute_time()
                if now > beat, now - beat > lateTicks { capture(now) }
            }
            os_unfair_lock_unlock(lock)
        }
    }

    private func capture(_ now: UInt64) {
        let slot = storage + count * width
        let thread = main, low = stackLow, high = stackHigh
        let registers = UnsafeMutableRawPointer(state).assumingMemoryBound(to: natural_t.self)
        let information = UnsafeMutableRawPointer(basic).assumingMemoryBound(to: integer_t.self)
        var registerCount = mach_msg_type_number_t(MemoryLayout<arm_thread_state64_t>.size / MemoryLayout<natural_t>.size)
        var informationCount = mach_msg_type_number_t(MemoryLayout<thread_basic_info>.size / MemoryLayout<integer_t>.size)
        guard thread_suspend(thread) == KERN_SUCCESS else { return }
        var depth = 0
        if thread_get_state(thread, ARM_THREAD_STATE64, registers, &registerCount) == KERN_SUCCESS {
            slot[Self.fields] = state.pointee.__pc
            slot[Self.fields + 1] = state.pointee.__lr
            depth = 2
            var frame = UInt(state.pointee.__fp)
            while depth < Self.maxFrames, frame >= low, frame &+ 16 <= high, frame & 7 == 0 {
                let record = UnsafePointer<UInt>(bitPattern: frame).unsafelyUnwrapped
                let next = record[0], returns = record[1]
                if returns == 0 { break }
                slot[Self.fields + depth] = UInt64(returns)
                depth += 1
                if next <= frame { break }
                frame = next
            }
        }
        var processor: UInt64 = 0, running: UInt64 = 0
        if thread_info(thread, thread_flavor_t(THREAD_BASIC_INFO), information, &informationCount) == KERN_SUCCESS {
            let user = UInt64(basic.pointee.user_time.seconds) * 1000 + UInt64(basic.pointee.user_time.microseconds) / 1000
            let system = UInt64(basic.pointee.system_time.seconds) * 1000 + UInt64(basic.pointee.system_time.microseconds) / 1000
            processor = user + system
            running = UInt64(basic.pointee.run_state)
        }
        thread_resume(thread)
        slot[0] = now
        slot[1] = processor
        slot[2] = running
        slot[3] = UInt64(depth)
        count += 1
    }
    #else
    func arm(lateAfter seconds: Double) {}
    func beat() {}
    func disarm(since started: CFTimeInterval) -> [[UInt64]] { [] }
    #endif
}
#endif
