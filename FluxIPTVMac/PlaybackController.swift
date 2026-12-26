import AVKit
import CoreImage
#if os(tvOS)
import os
#endif
#if os(macOS)
import AppKit
typealias PlatformVideoView = NSView
#else
import UIKit
typealias PlatformVideoView = UIView
#endif
import Combine
import Foundation
#if !os(macOS) || FLUX_MAC_VLC
import VLCKit
@MainActor protocol VLCOutputHost: AnyObject {
    func renewVideoOutput() -> PlatformVideoView
}

/// Owns only a retired session. Access moves from the main actor to the
/// release queue after polling has finished; active playback never uses it.
private final class RetiredVLCSession: @unchecked Sendable {
    private var decoder: VLCMediaPlayer?
    @MainActor private var output: PlatformVideoView?

    @MainActor init(_ decoder: VLCMediaPlayer, output: PlatformVideoView?) {
        self.decoder = decoder
        self.output = output
    }

    @MainActor func releaseWhenStopped() {
        Task { @MainActor in
            var looks = 0
            repeat {
                // VLC 4 can hold a secure connection for a minute before it stops.
                looks += 1
                try? await Task.sleep(nanoseconds: looks < 50 ? 100_000_000 : 1_000_000_000)
            } while decoder?.state != .stopped || decoder?.hasVideoOut == true
            // VLC 3 reports stopped before its input worker finishes. The last
            // release waits for that worker; it must not block the UI thread.
            DispatchQueue.global(qos: .utility).async { [self] in
                decoder = nil
                // The old drawable stays alive through the decoder's actual
                // destruction, then AppKit/UIKit releases it on the main thread.
                DispatchQueue.main.async { [self] in output = nil }
            }
        }
    }
}
#endif

#if os(tvOS)
/// The rate at which the television really refreshes: tvOS changes it with
/// what plays when its owner lets it, and says nowhere which one it took.
@MainActor private final class ScreenBeat: NSObject {
    private(set) var rate: Int?
    private var link: CADisplayLink?
    /// The shortest of a few: a late one is no slower screen.
    private var step = Double.infinity, beats = 0

    func read() {
        link?.invalidate()
        step = .infinity; beats = 0
        link = CADisplayLink(target: self, selector: #selector(beat))
        link?.add(to: .main, forMode: .common)
    }
    @objc private func beat(_ beat: CADisplayLink) {
        step = min(step, beat.targetTimestamp - beat.timestamp); beats += 1
        guard beats >= 6 else { return }
        beat.invalidate(); link = nil
        if step > 0.004, step < 0.06 { rate = Int((1 / step).rounded()) }
    }
}
#endif

/// One audio or subtitle track of the media on screen, whichever engine
/// reads it.
struct PlaybackTrack: Identifiable, Hashable {
    let id: String
    let title: String
    let selected: Bool
    var language: String? = nil
    var forced: Bool? = nil
    var auxiliary: Bool? = nil
    var rememberedTitle: String { TrackLanguage.remembered(title: title, language: language) }
}

/// Where the media is, told several times a second. Apart from the
/// controller: only what shows it is drawn again, not every screen that
/// observes the controller, as the whole desk did 2.5 times a second while
/// a film played.
@MainActor
final class PlaybackProgress: ObservableObject {
    @Published fileprivate(set) var seekPreview: PlaybackSeekPreview?
    @Published fileprivate(set) var position = 0.0
    @Published fileprivate(set) var elapsed = "0:00"
    @Published fileprivate(set) var duration = "–:––"
    @Published fileprivate(set) var liveWindowSeconds = 0.0
    @Published fileprivate(set) var secondsBehindLive = 0.0
}

/// A time is always available. Images carry their actual sample time.
struct PlaybackSeekPreview {
    let seconds: Double
    let image: CGImage?
}

/// Times are in the decoder's media timeline. Only the intersection of the
/// available ranges and the time spent on this channel belongs to the slider.
struct LivePlaybackWindow {
    static let minimumHistory = 30.0
    private var arrival: (media: Double, uptime: TimeInterval)?
    private(set) var ranges: [ClosedRange<Double>] = []
    var start: Double { ranges.first?.lowerBound ?? 0 }
    var end: Double { ranges.last?.upperBound ?? 0 }
    var duration: Double { end - start }

    mutating func newAttempt() {
        arrival = nil
        ranges = []
    }

    mutating func update(current: Double, available: [ClosedRange<Double>], uptime: TimeInterval, playing: Bool, retention: Double = .infinity) {
        // Separate ranges can be separated by a timestamp discontinuity. A slider
        // spanning the gap would advertise time the decoder cannot actually play.
        guard current.isFinite, current >= 0,
              let range = available.first(where: { $0.lowerBound - 0.5 <= current && current <= $0.upperBound + 0.5 })
        else { ranges = []; return }
        if arrival.map({ range.upperBound < $0.media }) ?? true {
            guard playing, current > 0 else { ranges = []; return }
            arrival = (current, uptime)
        }
        guard let arrival else { return }
        let upper = min(range.upperBound, max(current, arrival.media + max(0, uptime - arrival.uptime)))
        let lower = max(arrival.media, range.lowerBound, upper - retention)
        ranges = upper > lower ? [lower...upper] : []
    }

    mutating func useCapturedRange(_ range: ClosedRange<Double>?) {
        // Every byte of this range arrived on the connection opened for this channel.
        ranges = range.map { [$0] } ?? []
    }

    func target(at fraction: Double) -> Double? {
        guard fraction.isFinite, duration > 0 else { return nil }
        let requested = start + min(1, max(0, fraction)) * duration
        return requested
    }
}

@MainActor
final class PlaybackController: ObservableObject {
    @Published private(set) var player = AVPlayer()
    // Defer VideoLAN engine initialization until a VLC stream is actually selected.
    #if !os(macOS) || FLUX_MAC_VLC
    private var vlcPlayer: VLCMediaPlayer?
    private var transportBuffer: LiveTransportBuffer?
    private var transportReader: LiveTransportBuffer.Reader?
    private static var vlcReaderKey: UInt8 = 0
    private var transportClockBase: Double?
    /// Where a film has just been sent: sent to its last moment, VLC stops
    /// before it has told its new time.
    private var vlcSought: (seconds: Double, until: TimeInterval)?
    private var transportSeekTask: Task<Void, Never>?
    private var pauseAfterTransportSeek = false
    private var openingTransportReader = false
    private var transportCatchUpUntil: TimeInterval?
    private var directTransportURL: URL?
    #endif
    #if os(tvOS)
    // This guard covers the corrected asynchronous TS reader. A failure from
    // the previous decoder must not disable this one after an update.
    private static let recoveryKey = "fluxiptv.tv.vlc.startup.v2"
    #elseif FLUX_MAC_VLC
    private static let recoveryKey = "fluxiptv.mac.vlc3.unclean.v1"
    #else
    private static let recoveryKey = "fluxiptv.vlc.unclean.v1"
    #endif
    @Published private(set) var recoveryMode = UserDefaults.standard.bool(forKey: PlaybackController.recoveryKey)
    func resumeNormalMode() {
        // Explicit action only; next playback may try VLC again.
        guard playingItem == nil || engine == .native else { return }
        recoveryMode = false
        UserDefaults.standard.removeObject(forKey: Self.recoveryKey)
    }
    @Published private(set) var playingItem: IPTVItem?
    @Published private(set) var engine: PlaybackEngine = .native
    @Published private(set) var opening = false
    @Published private(set) var isPlaying = false
    @Published private(set) var seekable = false
    let progress = PlaybackProgress()
    var position: Double { progress.position }
    @Published private(set) var localVolume = 1.0
    @Published private(set) var muted = false
    private var durationSeconds = 0.0
    private var liveWindow = LivePlaybackWindow()
    private var requestedLiveTime: Double?
    private var liveSeekRevision = 0
    var liveSeekRange: ClosedRange<Double>? { seekable ? liveWindow.ranges.first : nil }
    var historyIDForItem: (IPTVItem) -> String = { $0.id }
    private static let historyKey = "fluxiptv.history.v1"
    @Published private(set) var history = (PersonalProfileStorage.defaults.data(forKey: PlaybackController.historyKey).flatMap(ViewingHistory.written(as:)) ?? ViewingHistory()) {
        didSet { historyRevision &+= 1 }
    }
    /// One more at every change of the history, for a screen that would
    /// otherwise read a thousand titles to know that nothing moved.
    private(set) var historyRevision = 0
    @Published var resumeEnabled = PersonalProfileStorage.defaults.object(forKey: "fluxiptv.resumeEnabled") as? Bool ?? true
    // Kept across attempts until the decoder confirms a picture at the bookmark.
    private var pendingResume: Double?
    private var resumeSeekIssued = false
    private var displayedAtResume: Int?
    private var nativeResumeOutput: AVPlayerItemVideoOutput?
    private var pictureDeadline: Date?
    /// When, in seconds of `systemUptime`, where it stands was last written: a clock set back does not move it.
    private var lastHistoryWrite = -TimeInterval.infinity
    private var currentSeconds = 0.0
    private var hasPlayed = false
    func setResumeEnabled(_ value: Bool) { resumeEnabled = value; PersonalProfileStorage.defaults.set(value, forKey: "fluxiptv.resumeEnabled") }
    /// « Enchaîner les épisodes » (David, 9/12) : at the end of an episode the next one is offered,
    /// then opened after a short countdown.
    @Published var nextEpisodeEnabled = PersonalProfileStorage.defaults.object(forKey: "fluxiptv.nextEpisode") as? Bool ?? true
    func setNextEpisodeEnabled(_ value: Bool) { nextEpisodeEnabled = value; PersonalProfileStorage.defaults.set(value, forKey: "fluxiptv.nextEpisode") }
    /// The film or episode that was read to its end, once; cleared when another one opens.
    @Published private(set) var endedItemID: String? { didSet { nap?.cancel() } }
    /// Where the film on screen stands, written down while it plays and told
    /// to no one until it pauses or ends.
    private var ahead = ViewingHistory.Standing()
    /// What was last told of it: a title marked « non vu » while it stands
    /// still is not marked seen again by the list that opens, nor by the stop.
    private var toldStanding: ViewingHistory.Entry?
    /// Nothing is told where nothing is new: whoever shows the history is drawn again.
    private func tellStanding() {
        guard ahead.entry != nil else { return }
        var told = history
        if told.take(&ahead) { history = told }
    }
    func adoptMigratedHistory(_ migrated: ViewingHistory) {
        history = migrated
    }

    func clearHistory() {
        ahead.clear(); history.clear(); pendingResume = nil; persistHistory()
        journal = PlaybackJournal(); lastReport = PlaybackReport()
        UserDefaults.standard.removeObject(forKey: PlaybackJournal.storageKey)
    }
    func forgetProgress(_ id: String) { ahead.drop(id); history.remove(id: id); persistHistory() }
    /// « Marquer comme vu » / « Marquer comme non vu » (David, 9/12).
    func restoreHistoryEntries(_ ids: Set<String>, from previous: ViewingHistory) {
        tellStanding()
        history.restoreEntries(ids, from: previous)
        persistHistory()
    }

    func setWatched(_ id: String, _ watched: Bool) {
        tellStanding()
        if watched { history.markWatched(id: id) } else { history.markUnwatched(id: id) }
        if playingItem.map(historyIDForItem) == id, !watched { pendingResume = nil }
        persistHistory()
    }
    /// Where the position of a film is written while it plays.
    private static let historyWriting = DispatchQueue(label: "flux.history", qos: .utility)
    private func persistHistory() {
        tellStanding()
        guard let data = try? JSONEncoder().encode(history) else { return }
        // A position still being written there is older than this one.
        Self.historyWriting.sync {}
        PersonalProfileStorage.defaults.set(data, forKey: Self.historyKey)
    }
    /// Told once, whatever was still to be told of it before.
    private func record(_ seconds: Double, of duration: Double, for item: IPTVItem) {
        var told = history
        told.take(&ahead)
        told.record(id: progressID(for: item), seconds: seconds, duration: duration)
        history = told
        // What was told before is no longer what the history says.
        toldStanding = nil
        persistHistory()
    }
    private func rewindHistory(_ id: String) {
        tellStanding()
        if let entry = history.entries[id] { history.record(id: id, seconds: 0, duration: entry.duration) }
    }
    /// Where the film or the episode stands, when that is worth keeping.
    private var standing: (id: String, seconds: Double, duration: Double)? {
        guard endedItemID == nil, hasPlayed, !opening, pendingResume == nil, let item = playingItem, item.kind != .live, currentSeconds >= 5, durationSeconds > 0 else { return nil }
        return (progressID(for: item), currentSeconds, durationSeconds)
    }
    /// Tells everyone where it stands: at a pause, at its end, and before a
    /// list that shows how far each title went. Between two streams, or while
    /// one opens again, it is where it stood a minute ago at most.
    func saveProgress() {
        guard let standing else {
            if ahead.entry != nil { persistHistory() }
            return
        }
        let now = ViewingHistory.Entry(id: standing.id, seconds: standing.seconds, duration: standing.duration, updated: Date())
        // A second more may be the one that makes it seen, or one to resume.
        if let told = toldStanding, told.id == now.id, abs(told.seconds - now.seconds) < 1, told.completed == now.completed, told.resumable == now.resumable { return }
        toldStanding = now
        // Told once, and after what was written down while it played: a clock
        // set back since gives that one the later date.
        var told = history
        told.take(&ahead)
        told.record(id: now.id, seconds: now.seconds, duration: now.duration, now: now.updated)
        history = told
        persistHistory(); lastHistoryWrite = ProcessInfo.processInfo.systemUptime
    }
    /// The same while it plays, for the next launch alone. Told to everyone
    /// three times a minute, it drew the whole screen again under the film,
    /// and filled its lists again.
    private func keepStanding() {
        guard let standing else { return }
        lastHistoryWrite = ProcessInfo.processInfo.systemUptime
        ahead.record(id: standing.id, seconds: standing.seconds, duration: standing.duration, over: history)
        toldStanding = nil
        let known = history, ahead = ahead, revision = historyRevision
        // A migration, profile switch or explicit save can supersede
        // this snapshot while it is being encoded.
        let save: @MainActor @Sendable (Data) -> Void = { [weak self, defaults = PersonalProfileStorage.defaults] data in
            guard let self, self.historyRevision == revision, self.ahead.entry == ahead.entry else { return }
            defaults.set(data, forKey: Self.historyKey)
        }
        Self.historyWriting.async {
            guard let data = try? JSONEncoder().encode(known.taking(ahead)) else { return }
            DispatchQueue.main.async { save(data) }
        }
    }
    var elapsed: String { progress.elapsed }
    var duration: String { progress.duration }
    @Published private(set) var attemptLabel = ""
    @Published private(set) var playbackError: String?
    @Published var preferredEngine: PlaybackEngine? = nil
    /// The engine its viewer has asked for this stream, where the other one
    /// showed nothing (`tryOtherEngine`): it goes first until another stream.
    private var askedEngine: PlaybackEngine?
    @Published private(set) var settings: PlaybackSettings = {
        guard let data = PersonalProfileStorage.defaults.data(forKey: "fluxiptv.playback.settings.v1"), let value = try? JSONDecoder().decode(PlaybackSettings.self, from: data) else { return PlaybackSettings() }
        return value.normalized
    }()
    @Published private(set) var reconnectCount = 0
    /// Those since the stream last held for a minute: what Réglages › Lecture
    /// allows is for one bad moment, not for a whole evening.
    private var recentReconnects = 0
    private static let steadyTime: TimeInterval = 60
    private var activeSettings = PlaybackSettings()
    @Published private var userPaused = false { didSet { nap?.cancel() } }
    /// The long rest of the monitor, while a film stands still: cut short by
    /// whatever moves it again.
    private var nap: Task<Void, Never>?
    private var sessionStarted = ProcessInfo.processInfo.systemUptime
    private var sessionOpened = Date()
    /// Every stop of the picture of this stream, its sound going on or not:
    /// two readings of the monitor without a new picture.
    private var stops = Standstill(least: 0.6)
    private var soughtAt: TimeInterval = 0 { didSet { nap?.cancel() } }
    #if !os(macOS)
    /// Pictures a second, as last read: the one in the middle is told.
    private var rates: [Double] = []
    /// Those that the file of a film says it has, when AVPlayer reads it.
    private var fileRate: Double?
    #endif
    /// What the readers of this stream that are gone had counted.
    private var earlier = (joins: 0, shown: 0, lost: 0)
    /// The last streams, for Réglages › Diagnostic.
    private(set) lazy var journal = UserDefaults.standard.data(forKey: PlaybackJournal.storageKey)
        .flatMap { try? JSONDecoder().decode(PlaybackJournal.self, from: $0) } ?? PlaybackJournal()
    private var sessionID = UUID()
    private var firstPictureMS: Int?
    private var lastReport = PlaybackReport()
    private var lastReliableTime: (position: Double, duration: Double)?
    private var recoveringVOD = false
    private var endObservation: AnyCancellable?
    private var failureObservation: AnyCancellable?
    private var stallObservation: AnyCancellable?
    /// When AVPlayer last ran out of media.
    private var nativeStall: TimeInterval?
    /// VLC is paused here for a call: it would play on without its sound.
    private var heldVLC = false
    #if !os(macOS)
    private var soundObservations: [AnyCancellable] = []
    /// It played when the system stopped it, or when the application left the
    /// front: it goes on by itself afterwards.
    private var leftPlaying = false
    #endif
    @Published private(set) var sleepTimer = PlaybackSleepTimer()
    @Published private(set) var sleepStopID: UUID?
    private var sleepTask: Task<Void, Never>?
    var fallbackOptions: (IPTVItem) -> [IPTVItem] = { _ in [] }
    var replayChannel: (IPTVItem) -> IPTVItem? = { _ in nil }
    var fallbackURLs: (IPTVItem) -> [URL] = { _ in [] }
    private var triedVersions: Set<String> = []

    private var versionReferenceDuration: Double?
    private var rewindAfterDurationCheck = false

    private func progressID(for item: IPTVItem) -> String {
        let own = "version:" + item.id
        return history.entries[own] != nil ? own : historyIDForItem(item)
    }
    /// Where this version goes on from: a longer cut of the same film keeps
    /// its own place, and the question asked before it says that one.
    func resumeSeconds(for item: IPTVItem) -> Double? { history.resumeSeconds(for: progressID(for: item)) }

    var availableFallbacks: [IPTVItem] {
        guard playbackError != nil, let current = playingItem else { return [] }
        return fallbackOptions(current).filter {
            $0.sourceID == current.sourceID && $0.kind == current.kind &&
                $0.id != current.id && !triedVersions.contains($0.id)
        }
    }

    func returnToLive() {
        guard let replay = playingItem, let channel = replayChannel(replay), channel.kind == .live,
              channel.sourceID == replay.sourceID else { return }
        let addresses = fallbackURLs(channel)
        guard !addresses.isEmpty else { return }
        play(channel, urls: addresses)
    }

    func playFallback(_ id: String) {
        guard let old = playingItem, let option = availableFallbacks.first(where: { $0.id == id }) else { return }
        let addresses = fallbackURLs(option)
        guard !addresses.isEmpty else { return }
        let tried = triedVersions.union([old.id, option.id])
        let collection = trackCollection
        let referenceDuration = lastReliableTime?.duration ?? history.entries[progressID(for: old)]?.duration
        play(option, urls: addresses, collection: collection)
        if history.entries["version:" + option.id] == nil { versionReferenceDuration = referenceDuration }
        triedVersions = tried
    }

    func setSleepMinutes(_ minutes: Int) {
        cancelSleepTimer()
        guard playingItem != nil, minutes > 0 else { return }
        sleepTimer.setMinutes(minutes)
        let deadline = sleepTimer.deadline
        sleepTask = Task { @MainActor [weak self] in
            guard let deadline else { return }
            // Recheck the wall clock on wake, including after app suspension.
            while !Task.isCancelled {
                let remaining = deadline.timeIntervalSinceNow
                if remaining <= 0 { break }
                do { try await Task.sleep(nanoseconds: UInt64(min(remaining, 15) * 1_000_000_000)) } catch { return }
            }
            guard let self, !Task.isCancelled, self.sleepTimer.deadline == deadline, self.sleepTimer.tick() else { return }
            self.stopForSleep()
        }
    }

    func setSleepEpisodes(_ count: Int) {
        cancelSleepTimer()
        guard playingItem?.kind == .series else { return }
        sleepTimer.setEpisodes(count)
    }

    func cancelSleepTimer() {
        sleepTask?.cancel()
        sleepTask = nil
        if sleepTimer.isActive || sleepTimer.stopped { sleepTimer.cancel() }
    }

    private func stopForSleep() {
        stop()
        sleepStopID = UUID()
    }

    private func finishNaturally() {
        guard !userPaused, let item = playingItem, item.kind != .live, endedItemID == nil else { return }
        if let time = lastReliableTime {
            record(time.duration, of: time.duration, for: item)
            // Taken back from its end, it stands somewhere anew, wherever it had paused.
            toldStanding = nil
        }
        let deadlineReached = sleepTimer.deadline != nil && sleepTimer.tick()
        if deadlineReached || (item.kind == .series && sleepTimer.episodesRemaining != nil && sleepTimer.didFinish(sessionID.uuidString)) {
            // The completed entry has already been saved. Stop owns this end event.
            hasPlayed = false
            stopForSleep()
        } else {
            endedItemID = item.id
        }
    }
    /// True while the stream on screen was opened with other settings than
    /// those saved now: the engine reads them when it opens a stream.
    var restartPending: Bool {
        guard playingItem != nil else { return false }
        var active = activeSettings, saved = settings
        // The length of a jump is read at each jump.
        active.skipSeconds = 0; saved.skipSeconds = 0
        return active != saved
    }
    func saveSettings(_ value: PlaybackSettings, restart: Bool) {
        if value.engine != settings.engine { askedEngine = nil }
        settings = value.normalized
        if let data = try? JSONEncoder().encode(settings) { PersonalProfileStorage.defaults.set(data, forKey: "fluxiptv.playback.settings.v1") }
        if restart, playingItem != nil { retry(preferred: nil) }
    }
    // MARK: Tracks of the media on screen, for both engines

    @Published private(set) var audioTracks: [PlaybackTrack] = []
    @Published private(set) var subtitleTracks: [PlaybackTrack] = []
    /// False when the media gives no way of showing no subtitle at all.
    @Published private(set) var subtitlesCanBeOff = true

    /// The sound and the subtitles chosen before, given again to each title
    /// that has them (`TrackMemory`): "faut les garder une fois setté", David, 2/12.
    private var trackMemory: TrackMemory = {
        guard let data = PersonalProfileStorage.defaults.data(forKey: TrackMemory.storageKey),
              let memory = try? JSONDecoder().decode(TrackMemory.self, from: data) else { return TrackMemory() }
        return memory
    }()
    /// Called after stopping in the old profile and selecting the new defaults.
    func reloadPersonalProfile() {
        let defaults = PersonalProfileStorage.defaults
        history = defaults.data(forKey: "fluxiptv.history.v1").flatMap(ViewingHistory.written(as:)) ?? ViewingHistory()
        trackMemory = defaults.data(forKey: TrackMemory.storageKey).flatMap { try? JSONDecoder().decode(TrackMemory.self, from: $0) } ?? TrackMemory()
        settings = defaults.data(forKey: "fluxiptv.playback.settings.v1").flatMap { try? JSONDecoder().decode(PlaybackSettings.self, from: $0) }?.normalized ?? PlaybackSettings()
        resumeEnabled = defaults.object(forKey: "fluxiptv.resumeEnabled") as? Bool ?? true
        nextEpisodeEnabled = defaults.object(forKey: "fluxiptv.nextEpisode") as? Bool ?? true
        lastReport = PlaybackReport()
    }
    /// The series of the episode that plays: its sound is kept apart.
    private var trackCollection: String?
    private var audioMemoryApplied = false
    private var subtitleMemoryApplied = false

    private func keepTrackMemory() {
        guard let data = try? JSONEncoder().encode(trackMemory) else { return }
        PersonalProfileStorage.defaults.set(data, forKey: TrackMemory.storageKey)
    }

    /// Gives a title that has just published its tracks those chosen before,
    /// once for its sound and once for its subtitles: what the viewer then
    /// changes by hand is never undone.
    private func applyTrackMemory() {
        guard playingItem != nil, playingItem?.kind != .live else { return }
        let policy = settings.languagePolicy
        if !audioMemoryApplied, !audioTracks.isEmpty {
            audioMemoryApplied = true
            let titles = audioTracks.map(\.rememberedTitle)
            let remembered = trackMemory.audioChoice(collection: trackCollection)?.bestIndex(among: titles)
            let ranked = audioTracks.indices.filter { audioTracks[$0].auxiliary != true }
            let labels = ranked.map { (audioTracks[$0].language ?? "") + " " + audioTracks[$0].title }
            let preferred = policy.audioIndex(titles: labels).map { ranked[$0] }
            if let index = remembered ?? preferred, !audioTracks[index].selected {
                selectAudioTrack(audioTracks[index].id, remembered: true)
            }
        }
        // The subtitles follow the sound that plays: after it is settled.
        if audioMemoryApplied, !subtitleMemoryApplied, !subtitleTracks.isEmpty {
            subtitleMemoryApplied = true
            let sound = audioTracks.first(where: \.selected)?.rememberedTitle
            let choice = trackMemory.subtitleChoice(underAudio: sound)
            if choice == .off {
                if subtitlesCanBeOff, subtitleTracks.contains(where: \.selected) { selectSubtitleTrack(nil, remembered: true) }
                return
            }
            if case .track(let remembered) = choice, let index = remembered.bestIndex(among: subtitleTracks.map(\.rememberedTitle)) {
                if !subtitleTracks[index].selected { selectSubtitleTrack(subtitleTracks[index].id, remembered: true) }
                return
            }
            if policy.subtitles == .off, subtitlesCanBeOff { selectSubtitleTrack(nil, remembered: true) }
            else {
                let ranked = subtitleTracks.indices.filter { policy.subtitles != .forced || subtitleTracks[$0].forced != false }
                let labels = ranked.map { i in
                    (subtitleTracks[i].language ?? "") + " " + subtitleTracks[i].title + (subtitleTracks[i].forced == true ? " forced" : "")
                }
                if let i = policy.subtitleIndex(titles: labels), !subtitleTracks[ranked[i]].selected {
                    selectSubtitleTrack(subtitleTracks[ranked[i]].id, remembered: true)
                }
            }
        }
    }

    /// `remembered`: the choice comes from the memory, and is not written back to it.
    func selectAudioTrack(_ id: String, remembered: Bool = false) {
        #if FLUX_CATALOG_UI_TESTING
        if fixtureTracks { fixtureSelect(audio: id); return }
        #endif
        if !remembered, playingItem?.kind != .live, let title = audioTracks.first(where: { $0.id == id })?.rememberedTitle {
            trackMemory.rememberAudio(title: title, collection: trackCollection)
            keepTrackMemory()
        }
        if engine == .native {
            guard let group = nativeGroup(.audible), let index = Self.nativeIndex(id), group.options.indices.contains(index) else { return }
            selectTrack(group.options[index], characteristic: .audible)
        }
        #if FLUX_MAC_VLC
        if engine == .vlc, vlcActive, let index = Int32(id) { vlcPlayer?.currentAudioTrackIndex = index }
        #elseif !os(macOS)
        if engine == .vlc, vlcActive, let track = vlcPlayer?.audioTracks.first(where: { $0.trackId == id }) {
            track.isSelectedExclusively = true
        }
        #endif
        refreshTracks()
    }

    /// `nil` turns the subtitles off.
    func selectSubtitleTrack(_ id: String?, remembered: Bool = false) {
        #if FLUX_CATALOG_UI_TESTING
        if fixtureTracks { fixtureSelect(subtitle: id); return }
        #endif
        if !remembered, playingItem?.kind != .live {
            let title = id.flatMap { wanted in subtitleTracks.first(where: { $0.id == wanted })?.rememberedTitle }
            if id == nil || title != nil {
                trackMemory.rememberSubtitles(title: title, underAudio: audioTracks.first(where: \.selected)?.rememberedTitle)
                keepTrackMemory()
            }
        }
        if engine == .native {
            if let id {
                guard let group = nativeGroup(.legible), let index = Self.nativeIndex(id), group.options.indices.contains(index) else { return }
                selectTrack(group.options[index], characteristic: .legible)
            } else { selectTrack(nil, characteristic: .legible) }
        }
        #if FLUX_MAC_VLC
        if engine == .vlc, vlcActive { vlcPlayer?.currentVideoSubTitleIndex = id.flatMap(Int32.init) ?? -1 }
        #elseif !os(macOS)
        if engine == .vlc, vlcActive, let vlcPlayer {
            if let id, let track = vlcPlayer.textTracks.first(where: { $0.trackId == id }) { track.isSelectedExclusively = true }
            else if id == nil { vlcPlayer.deselectAllTextTracks() }
        }
        #endif
        refreshTracks()
    }

    private static func nativeIndex(_ id: String) -> Int? { id.hasPrefix("n") ? Int(id.dropFirst()) : nil }

    private func nativeTracks(_ characteristic: AVMediaCharacteristic) -> [PlaybackTrack] {
        guard let group = nativeGroup(characteristic), let media = nativeSelectionItem else { return [] }
        let current = media.currentMediaSelection.selectedMediaOption(in: group)
        return group.options.enumerated().map { index, option in
            PlaybackTrack(id: "n\(index)", title: option.displayName, selected: option == current,
                          language: option.extendedLanguageTag?.components(separatedBy: "-").first,
                          forced: option.hasMediaCharacteristic(.containsOnlyForcedSubtitles),
                          auxiliary: option.hasMediaCharacteristic(.describesVideoForAccessibility) || option.hasMediaCharacteristic(.isAuxiliaryContent))
        }
    }

    /// Publishes audio and subtitle options when the engine reports a change.
    private func refreshTracks() {
        #if FLUX_CATALOG_UI_TESTING
        if fixtureTracks { return }
        #endif
        var audio: [PlaybackTrack] = [], subtitles: [PlaybackTrack] = [], canBeOff = true
        if playingItem != nil {
            if engine == .native {
                audio = nativeTracks(.audible); subtitles = nativeTracks(.legible)
                canBeOff = nativeGroup(.legible)?.allowsEmptySelection ?? true
            }
            #if FLUX_MAC_VLC
            if engine == .vlc, vlcActive, let vlcPlayer {
                audio = Self.vlcTracks(vlcPlayer.audioTrackIndexes, vlcPlayer.audioTrackNames, selected: vlcPlayer.currentAudioTrackIndex)
                subtitles = Self.vlcTracks(vlcPlayer.videoSubTitlesIndexes, vlcPlayer.videoSubTitlesNames, selected: vlcPlayer.currentVideoSubTitleIndex)
            }
            #elseif !os(macOS)
            if engine == .vlc, vlcActive, let vlcPlayer {
                audio = Self.vlcTracks(vlcPlayer.audioTracks); subtitles = Self.vlcTracks(vlcPlayer.textTracks)
            }
            #endif
        }
        // VLC tells its tracks one after the other: the one that was chosen
        // before may be the last to come. What the viewer changes by hand is
        // in the memory too, and is given back, not undone.
        if Self.hasNewTrack(audio, after: audioTracks) { audioMemoryApplied = false; subtitleMemoryApplied = false }
        else if Self.hasNewTrack(subtitles, after: subtitleTracks) { subtitleMemoryApplied = false }
        if audioTracks != audio { audioTracks = audio }
        if subtitleTracks != subtitles { subtitleTracks = subtitles }
        if subtitlesCanBeOff != canBeOff { subtitlesCanBeOff = canBeOff }
        applyTrackMemory()
    }

    private static func hasNewTrack(_ tracks: [PlaybackTrack], after former: [PlaybackTrack]) -> Bool {
        let known = Set(former.map(\.id))
        return tracks.contains { !known.contains($0.id) }
    }

    #if FLUX_MAC_VLC
    private static func vlcTracks(_ ids: [Any], _ names: [Any], selected: Int32) -> [PlaybackTrack] {
        zip(ids, names).compactMap { id, name in
            guard let index = id as? NSNumber, index.int32Value >= 0, let title = name as? String else { return nil }
            return PlaybackTrack(id: index.stringValue, title: title, selected: index.int32Value == selected)
        }
    }
    #elseif !os(macOS)
    private static func vlcTracks(_ tracks: [VLCMediaPlayer.Track]) -> [PlaybackTrack] {
        tracks.enumerated().map { index, track in
            // A provider names its tracks, describes them, or only gives a language code.
            let candidates = [track.trackName, track.trackDescription ?? "", track.language ?? ""]
                .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            let title = candidates.first(where: { !$0.isEmpty }) ?? "Piste \(index + 1)"
            return PlaybackTrack(id: track.trackId, title: title, selected: track.isSelected, language: track.language)
        }
    }
    #endif

    #if FLUX_CATALOG_UI_TESTING
    private var fixtureTracks = false
    /// Only the generated movie in the guide test bundle may replace a network stream.
    var bundledFixtureMovie: URL?
    /// A capture or a remote flow shows the commands of a media that plays,
    /// without opening any connection: only the published state is set.
    func showFixture(_ item: IPTVItem, playing: Bool, opening: Bool = false, fraction: Double = 0, elapsed: String = "0:00",
                     duration: String = "–:––", audio: [PlaybackTrack] = [], subtitles: [PlaybackTrack] = []) {
        playingItem = item; self.opening = opening; isPlaying = playing; playbackError = nil
        seekable = item.kind != .live; progress.position = fraction
        progress.elapsed = elapsed; progress.duration = duration
        fixtureTracks = true; audioTracks = audio; subtitleTracks = subtitles
        attemptLabel = "Maquette"
    }
    /// The fixture answers the commands the way an engine would.
    private func fixtureSelect(audio id: String) {
        audioTracks = audioTracks.map { PlaybackTrack(id: $0.id, title: $0.title, selected: $0.id == id) }
    }
    private func fixtureSelect(subtitle id: String?) {
        subtitleTracks = subtitleTracks.map { PlaybackTrack(id: $0.id, title: $0.title, selected: $0.id == id) }
    }
    var showsFixture: Bool { fixtureTracks }
    /// FLUX_UI_TICK=1: a film the fixture shows goes on as a stream would,
    /// its position told every 0.4 second, as the engines tell it.
    private var fixtureTicker: Task<Void, Never>?
    func tickFixture() {
        fixtureTicker?.cancel()
        fixtureTicker = Task { @MainActor [weak self] in
            var seconds = 2_530.0
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 400_000_000)
                guard let self else { return }
                guard self.isPlaying, self.playingItem?.kind != .live else { continue }
                seconds += 0.4
                self.updateTime(current: seconds, total: 7_080)
            }
        }
    }
    /// FLUX_UI_END=1: the episode the fixture shows is told read to its end a
    /// moment after it plays, as an engine tells it: the countdown of the next
    /// episode stands over the picture as at a television (lot F, 0.9.64).
    func endFixturePlayback() {
        guard let item = playingItem, item.kind != .live, endedItemID == nil else { return }
        finishNaturally()
    }
    /// What is asked to play is shown as playing, without a connection,
    /// for a scenario that starts outside the player.
    func simulateFixturePlayback() { fixtureTracks = true }
    /// A title left unfinished, for what the dock then shows of it. Kept
    /// for the scenario only: nothing is written to the preferences.
    func recordFixtureProgress(id: String, seconds: Double, duration: Double) {
        history.record(id: id, seconds: seconds, duration: duration)
    }
    func clearFixtureProgress() { history.clear() }
    /// Titles the fixture cannot show: they take the ordinary path.
    var fixtureUnplayable: Set<String> = []
    /// Titles whose simulated stream opens and then fails, as a dead channel does.
    var fixtureFailing: Set<String> = []
    /// Showing this title only changes the simulated state: the catalogue of
    /// a fixture has no address to open.
    func simulates(_ item: IPTVItem) -> Bool { fixtureTracks && !fixtureUnplayable.contains(item.id) }
    #endif
    private var nativeAudioGroup: AVMediaSelectionGroup?
    private var nativeSubtitleGroup: AVMediaSelectionGroup?
    private weak var nativeSelectionItem: AVPlayerItem?
    private var nativeSelectionLoad: Task<Void, Never>?
    private var nativeSelectionChanges: AnyCancellable?
    private func nativeGroup(_ characteristic: AVMediaCharacteristic) -> AVMediaSelectionGroup? {
        guard engine == .native, let media = nativeSelectionItem, player.currentItem === media else { return nil }
        if characteristic == .audible { return nativeAudioGroup }
        if characteristic == .legible { return nativeSubtitleGroup }
        return nil
    }
    private func selectTrack(_ option: AVMediaSelectionOption?, characteristic: AVMediaCharacteristic) {
        guard let group = nativeGroup(characteristic), let media = nativeSelectionItem else { return }
        // A settings button from an earlier item must not select its old option
        // in the current item's group after a rapid channel/episode change.
        if let option, !group.options.contains(where: { $0 === option }) { return }
        guard option != nil || group.allowsEmptySelection else { return }
        media.select(option, in: group)
    }
    private func nativeSelectionIsCurrent(_ media: AVPlayerItem, token: UUID) -> Bool {
        generation == token && engine == .native && nativeSelectionItem === media && player.currentItem === media
    }
    private func loadNativeSelection(for media: AVPlayerItem, token: UUID) {
        nativeSelectionItem = media
        let selectionChanged = NotificationCenter.default.publisher(for: AVPlayerItem.mediaSelectionDidChangeNotification, object: media)
            .map { _ in () }
        nativeSelectionChanges = media.publisher(for: \.tracks, options: [.new])
            .map { _ in () }
            .merge(with: selectionChanged)
            .receive(on: DispatchQueue.main)
            .sink { [weak self, weak media] in
                guard let self, let media, self.nativeSelectionIsCurrent(media, token: token) else { return }
                self.refreshTracks()
            }
        nativeSelectionLoad = Task { @MainActor [weak self, weak media] in
            guard let media, !Task.isCancelled else { return }
            defer {
                if self?.nativeSelectionIsCurrent(media, token: token) == true { self?.nativeSelectionLoad = nil }
            }
            // These calls load metadata asynchronously; settings rendering only
            // reads the published groups and never starts a network request.
            let audio = try? await media.asset.loadMediaSelectionGroup(for: .audible)
            guard !Task.isCancelled, self?.nativeSelectionIsCurrent(media, token: token) == true else { return }
            self?.nativeAudioGroup = audio
            // A film with a single sound offers no choice of sound: its
            // subtitles do not wait for one.
            if audio?.options.isEmpty ?? true { self?.audioMemoryApplied = true }
            self?.refreshTracks()
            let subtitles = try? await media.asset.loadMediaSelectionGroup(for: .legible)
            guard !Task.isCancelled, self?.nativeSelectionIsCurrent(media, token: token) == true else { return }
            self?.nativeSubtitleGroup = subtitles
            self?.refreshTracks()
            #if !os(macOS)
            guard let picture = try? await media.asset.loadTracks(withMediaType: .video).first,
                  let rate = try? await picture.load(.nominalFrameRate), rate > 0,
                  !Task.isCancelled, self?.nativeSelectionIsCurrent(media, token: token) == true else { return }
            self?.fileRate = Double(rate)
            #endif
        }
    }
    private func cancelNativeSelection() {
        nativeSelectionChanges = nil
        if nativeSelectionLoad != nil {
            nativeSelectionLoad?.cancel()
            // This helper runs when the old playback attempt is being stopped;
            // cancelling its asset cannot interrupt the replacement item.
            nativeSelectionItem?.asset.cancelLoading()
        }
        nativeSelectionLoad = nil
        nativeSelectionItem = nil
        if nativeAudioGroup != nil { nativeAudioGroup = nil }
        if nativeSubtitleGroup != nil { nativeSubtitleGroup = nil }
    }
    private var observation: AnyCancellable?
    private var playerObservation: AnyCancellable?
    private var monitor: Task<Void, Never>?
    private var transition: Task<Void, Never>?
    private var attempts: [PlaybackAttempt] = []
    private var urls: [URL] = []
    private var index = 0
    private var generation = UUID()
    private var previewGeneration = UUID()
    private var previewTask: Task<Void, Never>?
    private var previewDismiss: Task<Void, Never>?
    private var previewGenerator: AVAssetImageGenerator?
    private var previewOutput: AVPlayerItemVideoOutput?
    private var thumbnailTask: Task<Void, Never>?
    private var samples: [PlaybackSeekPreview] = []
    private var lastSampleUptime: TimeInterval = 0
    /// The last time that a place in the film was looked for.
    private var previewedAt: TimeInterval = 0
    private lazy var previewContext = CIContext(options: [.cacheIntermediates: false])

    private var pendingVLCURL: URL?
    private weak var surface: PlatformVideoView?
    var pictureLayer: AVPlayerLayer? { PlayerPicture.layer(showing: player) }
    /// When each stream was cut while the application runs, by the id of its
    /// title and never by an address: its cache grows after repeated cuts and
    /// comes back once it holds (`StreamPolicy`).
    private var streamCuts: [String: [Date]] = [:]
    #if os(tvOS)
    private var displayMatch: Task<Void, Never>?
    private var displayRelease: Task<Void, Never>?
    private var displayMatched = false
    /// The rate asked of the screen for a channel or for what VLC plays, kept
    /// from one channel, or one episode, to the next.
    private var displayRate: (hertz: Double, live: Bool)?
    /// The last rate read on the stream, and how many times in a row.
    private var rateSeen: (hertz: Double, count: Int)?
    #endif
    // MARK: The opening of a channel

    /// What each channel was last seen with (`LiveStreamMemory`): the next
    /// opening begins there.
    private var liveMemory: LiveStreamMemory = {
        guard let data = UserDefaults.standard.data(forKey: LiveStreamMemory.storageKey),
              let memory = try? JSONDecoder().decode(LiveStreamMemory.self, from: data) else { return LiveStreamMemory() }
        return memory
    }()
    /// The addresses the preview of the tile has just read without a picture.
    private var blindURLs: Set<URL> = []
    /// The addresses no byte came from, whichever engine asked.
    private var silentURLs: Set<URL> = []
    /// Something was received from one of them.
    private var streamHeard = false
    /// Some of it played, without a picture.
    private var pictureMissed = false
    private var pictureSeen = false
    private var tried = 0
    private var refusal: Int?
    private var refusals = 0
    /// The server has just refused this film to the player of Apple: VLC, which can
    /// hang on such an answer, is not waited for as long.
    private var refusedFilm = false
    private var lastChance = false
    private var openingStarted = Date()
    /// Told under "Ouverture du flux…" when a channel takes its time.
    @Published private(set) var openingNote: String?
    /// A channel whose sound plays while it sends no picture.
    @Published private(set) var soundOnly = false
    /// Its picture stands still: what comes next is late.
    @Published private(set) var starves = false
    private var audioOnlyFallback: PlaybackAttempt?
    private var usingAudioOnlyFallback = false
    /// The sound of the player of Apple waits for its picture: what it cannot
    /// show is left to VLC before a word of it is heard (David, 14/12: « il
    /// sort que le son »).
    private var holdsSound = false {
        didSet { if holdsSound != oldValue { applyVolume() } }
    }
    /// The player of Apple gave this stream its sound alone.
    private var appleHeardOnly = false
    /// The player in course comes from a tile, which showed its picture: not
    /// seen here yet.
    private var adopted = false
    private var pictureCheck: Task<Void, Never>?
    /// What came of the player of Apple on the HLS of this channel, before the
    /// attempt in course.
    private var appleSetback: LiveStreamMemory.Setback?
    /// The pictures VLC loses on this channel, and whether the player of Apple
    /// has already been asked to take it over.
    private var pictureWatch = PictureWatch()
    private var handedToApple = false
    private var softwareTried = false
    private var softwareVideoRetry = false
    private var vlcActive = false
    /// VLC has shown its picture for a while since it last started.
    private var vlcProved = false
    private var lastDiagnostic = ""
    #if os(macOS)
    private var diagnosticTask: Task<Void, Never>?
    var accountDiagnostic: (() async -> String?)?
    #endif

    /// `collection`: the series of an episode, whose choice of sound is kept apart from the films'.
    /// `preview`: the player of the tile, which goes on as it is. `blind`: what that tile has read without a picture.
    /// `resumeAt`: where the question asked before it said it stood, when that is under another number.
    func play(_ item: IPTVItem, urls: [URL], preview: AVPlayer? = nil, blind: Set<URL> = [], fromBeginning: Bool = false, collection: String? = nil,
              resumeAt: Double? = nil) {
        let sameSeries = collection != nil && collection == trackCollection && item.kind == .series
        let retainTimer = sleepTimer.deadline != nil || sameSeries
        // The episodes of a series come in one format: what one of them was asked, the next one keeps.
        let asked = sameSeries ? askedEngine : nil
        if !retainTimer { cancelSleepTimer() }
        sessionID = UUID()
        #if FLUX_CATALOG_UI_TESTING
        // The fixture changes channel as an engine would, without a connection:
        // the stream opens for a moment, then plays.
        if fixtureTracks {
            endedItemID = nil
            trackCollection = collection
            if fromBeginning { rewindHistory(progressID(for: item)) }
            let entry = history.entries[progressID(for: item)]
            let seconds = resumeEnabled ? history.resumeSeconds(for: progressID(for: item)) ?? 0 : 0
            let total = entry?.duration ?? 0
            generation = UUID()
            let token = generation
            showFixture(item, playing: false, opening: true, fraction: total > 0 ? seconds / total : 0,
                        elapsed: Self.timeLabel(seconds), duration: total > 0 ? Self.timeLabel(total) : "–:––",
                        audio: audioTracks, subtitles: subtitleTracks)
            let fails = fixtureFailing.contains(item.id)
            Task { @MainActor [weak self] in
                try? await Task.sleep(nanoseconds: 400_000_000)
                guard let self, self.generation == token, self.playingItem?.id == item.id, self.opening else { return }
                self.opening = false
                if fails { self.playbackError = "Le flux de démonstration ne répond pas." } else { self.isPlaying = true }
            }
            return
        }
        #endif
        stop(preservingTimer: retainTimer)
        #if os(tvOS)
        rateSeen = nil
        // From one channel, or one episode, to the next the screen keeps its rate.
        if let displayRate, settings.displayMatching, displayRate.live == (item.kind == .live), displayRate.live || sameSeries {
            displayRelease?.cancel()
        }
        #endif
        sessionStarted = ProcessInfo.processInfo.systemUptime
        sessionOpened = Date()
        firstPictureMS = nil
        #if os(tvOS)
        videoResyncs = 0
        disabledEnhancement = false
        #endif
        lastReport = PlaybackReport()
        stops = Standstill(least: 0.6); earlier = (0, 0, 0)
        playingItem = item
        toldStanding = nil
        askedEngine = asked
        trackCollection = collection
        blindURLs = blind
        self.urls = PlaybackPlan.candidateURLs(urls)
        let previous = history.entries[progressID(for: item)]
        if let previous, previous.duration > 0, history.entries["version:" + item.id] == nil,
           item.kind == .movie, fallbackOptions(item).count > 1 {
            versionReferenceDuration = previous.duration
            rewindAfterDurationCheck = fromBeginning
        } else if fromBeginning, previous != nil {
            rewindHistory(progressID(for: item))
            persistHistory()
        }
        pendingResume = !fromBeginning && resumeEnabled && item.kind != .live ? resumeAt ?? history.resumeSeconds(for: progressID(for: item)) : nil
        startPlan(preview: preview)
    }

    func retry(preferred: PlaybackEngine? = nil) {
        guard playingItem != nil else { return }
        #if FLUX_CATALOG_UI_TESTING
        // The fixture has no stream to open again: it only takes the settings.
        if fixtureTracks { objectWillChange.send(); activeSettings = settings; return }
        #endif
        saveProgress()
        if pendingResume == nil, endedItemID == nil, let item = playingItem, item.kind != .live {
            // Where it was cut, even in its last minutes: the history calls
            // them seen, and the film began again.
            if let time = lastReliableTime, time.position >= 5 { pendingResume = time.position }
            else if resumeEnabled { pendingResume = history.resumeSeconds(for: progressID(for: item)) }
        }
        endedItemID = nil
        preferredEngine = preferred
        blindURLs = []
        startPlan()
    }

    /// The engine that has not been asked yet for this stream, where it may
    /// read it: the player of Apple has nothing to do with a channel that
    /// comes as a raw transport stream alone.
    var otherEngine: PlaybackEngine? {
        #if os(macOS) && !FLUX_MAC_VLC
        return nil
        #else
        guard playingItem != nil, !urls.isEmpty else { return nil }
        guard engine == .vlc else { return .vlc }
        return !playsLive || urls.contains { LiveStreamChoice.form(of: $0) == .hls || PlaybackPlan.hlsTwin(of: $0) != nil } ? .native : nil
        #endif
    }

    /// « Pas d'image ? »: its viewer sees what a player cannot tell of itself.
    /// The other engine opens this stream, and the one that leaves comes after
    /// it. A channel the player of Apple did not show is remembered so.
    func tryOtherEngine() {
        guard let item = playingItem, let other = otherEngine else { return }
        if other == .vlc, playsLive, let address = urls.first(where: { LiveStreamChoice.form(of: $0) == .ts }) ?? urls.first,
           liveMemory.remember(LiveStreamChoice(url: address, engine: .vlc), for: item, after: .unreadable),
           let data = try? JSONEncoder().encode(liveMemory) {
            UserDefaults.standard.set(data, forKey: LiveStreamMemory.storageKey)
        }
        askedEngine = other
        retry()
    }

    private func startPlan(preview: AVPlayer? = nil) {
        activeSettings = settings
        reconnectCount = 0; recentReconnects = 0
        recoveringVOD = false
        #if !os(macOS)
        followSound()
        leftPlaying = false
        #endif
        audioOnlyFallback = nil
        usingAudioOnlyFallback = false
        softwareTried = false
        silentURLs = []; streamHeard = false; pictureMissed = false
        refusal = nil; refusals = 0; refusedFilm = false; lastChance = false; tried = 0
        appleSetback = blindURLs.contains { LiveStreamChoice.form(of: $0) == .hls } ? .lasting : nil
        handedToApple = false
        appleHeardOnly = false
        adopted = false
        openingStarted = Date()
        userPaused = false
        #if os(macOS) && !FLUX_MAC_VLC
        // Standalone test harnesses can also exercise AVPlayer without the bundled decoder.
        let ordered: PlaybackEngine? = .native
        let chosen: PlaybackEngine? = nil
        #else
        // An engine asked for this playback is an order. The engine of
        // Réglages › Vidéo, and the player of Apple after a VLC that did not
        // end well, only go first: the other one takes what they cannot show.
        let ordered = preferredEngine
        let chosen = askedEngine ?? PlaybackRecovery(uncleanVLCSession: recoveryMode).firstEngine(activeSettings.engine.preferred)
        #endif
        if let item = playingItem, item.kind == .live {
            let offersHLS = urls.contains { LiveStreamChoice.form(of: $0) == .hls }
            // Asked by hand, the player of Apple begins even where VLC is known to do better.
            let remembered = askedEngine == .native ? LiveStreamChoice(form: .hls, engine: .native)
                : liveMemory.choice(for: item, offersHLS: offersHLS, chosen: chosen)
            attempts = PlaybackPlan.liveAttempts(urls: urls, preferred: ordered, chosen: chosen, remembered: remembered, blind: blindURLs)
        } else {
            // The chosen engine opens a film or an episode first; the other one takes over when it fails.
            attempts = PlaybackPlan.attempts(urls: urls, preferred: ordered, chosen: chosen)
        }
        #if FLUX_CATALOG_UI_TESTING
        if let movie = bundledFixtureMovie, movie.isFileURL, movie == playingItem?.directURL {
            attempts = [PlaybackAttempt(url: movie, engine: .native)]
        }
        #endif
        index = 0
        softwareVideoRetry = false
        #if !os(macOS) || FLUX_MAC_VLC
        directTransportURL = nil
        #endif
        lastDiagnostic = ""
        // The picture of the tile goes on full screen: no second connection,
        // and nothing to wait for. Its pixels are the proof that it plays: a
        // sound without any was taken for one, and a channel known for VLC
        // opened with the player that only hears it. One that still opens goes
        // on too, where the plan begins with it.
        if playingItem?.kind == .live, let preview, preview.status != .failed,
           let media = preview.currentItem, let asset = media.asset as? AVURLAsset,
           let playing = attempts.firstIndex(where: { $0.url == asset.url && $0.engine == .native }),
           playing == 0 || chosen != .vlc && preview.timeControlStatus == .playing && media.presentationSize.width > 0 {
            let currentAttempt = attempts.remove(at: playing)
            attempts.insert(currentAttempt, at: 0)
            engine = .native
            opening = true
            attemptLabel = PlaybackPlan.variantTitle(url: asset.url, index: playing)
            player = preview
            adopted = media.presentationSize.width > 0
            player.preventsDisplaySleepDuringVideoPlayback = true
            configureNative(media, url: asset.url, token: generation)
            startMonitor(token: generation)
            return
        }
        preview?.pause()
        preview?.replaceCurrentItem(with: nil)
        startAttempt()
    }

    private var playsLive: Bool { playingItem?.kind == .live }

    /// The player of Apple takes over a channel whose pictures VLC loses: it
    /// decodes in the chip and holds more of the stream. Once for a channel,
    /// and never where it has recently failed; what it shows is remembered.
    private func handToApple(_ url: URL) {
        guard attempts.indices.contains(index) else { return }
        handedToApple = true
        let current = attempts[index], next = PlaybackAttempt(url: url, engine: .native)
        attempts = [next, current] + attempts.filter { $0 != current && $0 != next }
        index = 0
        openingStarted = Date()
        startAttempt()
    }

    /// Where it would read the channel VLC shows badly.
    private var appleAddress: URL? {
        #if !os(macOS) || FLUX_MAC_VLC
        guard !handedToApple, !opening, !openingTransportReader, transportCatchUpUntil == nil,
              let item = playingItem, item.kind == .live, attempts.indices.contains(index), appleSetback == nil,
              preferredEngine == nil, askedEngine == nil, activeSettings.engine == .automatic, !recoveryMode, channelCodec == .h264,
              progress.secondsBehindLive < 30, liveMemory.choice(for: item, offersHLS: true)?.engine != .vlc else { return nil }
        let offered = attempts.first { $0.engine == .native && LiveStreamChoice.form(of: $0.url) == .hls }?.url
        return offered ?? PlaybackPlan.hlsTwin(of: attempts[index].url)
        #else
        return nil
        #endif
    }

    /// The video of the channel VLC shows. In the HLS that a server makes of
    /// it, a transport stream too, the player of Apple reads H.264 only: of
    /// the others it plays the sound.
    private var channelCodec: TransportTables.Codec? {
        #if !os(macOS) || FLUX_MAC_VLC
        if let named = transportBuffer?.codec { return named }
        #endif
        #if !os(macOS)
        guard engine == .vlc, let track = vlcPlayer?.videoTracks.first, track.codec != 0 else { return nil }
        return StreamPolicy.codec(track.codec)
        #else
        return nil
        #endif
    }

    /// A picture nobody can see is not shown: it is neither lost nor late.
    private var visible: Bool {
        #if !os(macOS)
        UIApplication.shared.applicationState == .active
        #elseif FLUX_MAC_VLC
        surface?.window?.occlusionState.contains(.visible) == true
        #else
        true
        #endif
    }

    private var losesPictures: Bool {
        #if !os(macOS) || FLUX_MAC_VLC
        guard engine == .vlc, visible, !userPaused, pictureShown, let counts = vlcPlayer?.media?.statistics else {
            pictureWatch = PictureWatch()
            return false
        }
        return pictureWatch.falters(shown: Int(counts.displayedPictures), lost: Int(counts.lostPictures), at: ProcessInfo.processInfo.systemUptime)
        #else
        return false
        #endif
    }

    private var liveFailure: LiveFailure {
        if pictureMissed { return .pictureless }
        if let refusal { return .refused(refusal) }
        return streamHeard ? .other : .silent
    }

    private func startAttempt() {
        cancelEngine()
        adopted = false
        pictureWatch = PictureWatch()
        playbackError = nil
        // The cache of Réglages › Lecture, raised while this stream falters.
        if let id = playingItem?.id {
            activeSettings.cacheMS = StreamPolicy.cacheMS(settings: openingCacheMS, cuts: streamCuts[id] ?? [], now: Date(), live: playsLive)
        }
        if playsLive {
            // A form that gave one engine nothing at all gives the other one nothing either.
            while attempts.indices.contains(index), !lastChance, silentURLs.contains(attempts[index].url) { index += 1 }
            if !attempts.indices.contains(index) {
                if let fallback = audioOnlyFallback, !usingAudioOnlyFallback {
                    attempts.append(fallback)
                    usingAudioOnlyFallback = true
                } else if !streamHeard, refusal == nil, !lastChance, audioOnlyFallback == nil,
                          let patient = attempts.first(where: { $0.url.pathExtension.lowercased() == "ts" }) ?? attempts.first {
                    // Not a byte from any form: one of them is given all its
                    // time, VLC opening the address itself.
                    attempts.append(patient)
                    lastChance = true
                    #if !os(macOS) || FLUX_MAC_VLC
                    directTransportURL = patient.url
                    #endif
                }
            }
        }
        guard attempts.indices.contains(index) else {
            opening = false
            if openingNote != nil { openingNote = nil }
            #if os(macOS)
            let tellsChannel = playsLive && !attempts.isEmpty
            if tellsChannel {
                playbackError = liveFailure.message
                attemptLabel = lastDiagnostic
            } else {
                playbackError = lastDiagnostic.isEmpty
                    ? "Aucune adresse de lecture utilisable."
                    : lastDiagnostic
                attemptLabel = "Échec des tentatives de lecture"
            }
            if let url = urls.first {
                let token = generation
                diagnosticTask = Task { [weak self] in
                    let message = await Self.mediaResponseDiagnostic(url)
                    guard !Task.isCancelled, let self, self.generation == token else { return }
                    let issue = message ?? self.lastDiagnostic
                    if tellsChannel { self.attemptLabel = issue } else { self.playbackError = issue }
                    if let usage = await self.accountDiagnostic?(), !Task.isCancelled, self.generation == token {
                        if tellsChannel { self.attemptLabel = issue + " " + usage } else { self.playbackError = issue + " " + usage }
                    }
                }
            }
            #else
            if playsLive, !attempts.isEmpty {
                playbackError = liveFailure.message
                attemptLabel = lastDiagnostic
            } else {
                playbackError = "Lecture impossible avec les moteurs disponibles. " + lastDiagnostic
                attemptLabel = "Vérifiez le flux ou réessayez."
            }
            #endif
            return
        }
        let attempt = attempts[index]
        let token = generation
        engine = attempt.engine
        opening = true
        tried += 1
        attemptLabel = "\(attempt.engine.title) · essai \(tried)"
        // A provider that has just refused is given the time to release the
        // connection it still counts, and a channel cut again and again too.
        let cuts = playsLive ? max(0, min(recentReconnects, 4) - 1) : 0
        let pause = 450_000_000 + UInt64(min(refusals, 3)) * 900_000_000 + UInt64(cuts) * 1_000_000_000
        // A channel left within the pause no longer waits for nothing.
        transition?.cancel()
        transition = Task { @MainActor [weak self] in
            // Release the previous connection before starting another one.
            try? await Task.sleep(nanoseconds: pause)
            guard let self, !Task.isCancelled, self.generation == token else { return }
            // The opening timeout includes any asynchronous video metadata loads.
            self.startMonitor(token: token)
            #if os(macOS) && !FLUX_MAC_VLC
            await self.startNative(attempt.url, token: token)
            #else
            if attempt.engine == .native { await self.startNative(attempt.url, token: token) }
            else { self.pendingVLCURL = attempt.url; self.startVLCIfReady() }
            #endif
        }
    }

    #if os(macOS)
    /// AVPlayer can return the same CoreMedia error for an expired link and a non-media page.
    /// Read just the response header and media signature, after the decoder releases its connection.
    private static func mediaResponseDiagnostic(_ url: URL) async -> String? {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 6
        config.timeoutIntervalForResource = 8
        let session = URLSession(configuration: config)
        defer { session.invalidateAndCancel() }
        do {
            let (bytes, response) = try await session.bytes(from: url)
            defer { bytes.task.cancel() }
            guard let http = response as? HTTPURLResponse else { return nil }
            guard (200...299).contains(http.statusCode) else { return "Le serveur du média répond HTTP " + String(http.statusCode) + "." }
            var prefix = Data()
            for try await byte in bytes {
                prefix.append(byte)
                if prefix.count == 188 { break }
            }
            if prefix.isEmpty { return "Le serveur du média renvoie une réponse vide." }
            let text = String(decoding: prefix, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if text.hasPrefix("<!doctype html") || text.hasPrefix("<html") {
                return "Le serveur du média renvoie une page web."
            }
            if text.hasPrefix("#extm3u") { return "Le serveur fournit une playlist HLS. La lecture de son contenu a échoué." }
            return nil
        } catch { return nil }
    }
    #endif

    private func startNative(_ url: URL, token: UUID) async {
        let media = AVPlayerItem(url: url)
        #if os(tvOS)
        if wantsEnhancement, ProcessInfo.processInfo.thermalState.rawValue < ProcessInfo.ThermalState.serious.rawValue,
           ["mov", "mp4", "m4v"].contains(url.pathExtension.lowercased()) {
            let filter = OSAllocatedUnfairLock(initialState: true)
            let composition = try? await Self.enhancedVideo(media.asset, filter: filter)
            guard !Task.isCancelled, generation == token else { return }
            media.videoComposition = composition
            enhanced = composition != nil
            nativeFilter = enhanced ? filter : nil
        }
        #endif
        configureNative(media, url: url, token: token)
    }

    #if os(tvOS)
    private var videoResyncs = 0
    private var enhanced = false
    private var nativeFilter: OSAllocatedUnfairLock<Bool>?
    private var disabledEnhancement = false
    private var wantsEnhancement: Bool {
        !playsLive && activeSettings.enhanceVideo && !disabledEnhancement
    }

    /// Keep the source timeline and sound. Only scale small, progressive SDR files.
    private static func enhancedVideo(_ asset: AVAsset, filter: OSAllocatedUnfairLock<Bool>) async throws -> AVVideoComposition? {
        guard let track = try await asset.loadTracks(withMediaType: .video).first,
              try await track.load(.preferredTransform) == .identity,
              let format = try await track.load(.formatDescriptions).first,
              CMFormatDescriptionGetMediaSubType(format) == kCMVideoCodecType_H264,
              CMFormatDescriptionGetExtension(format, extensionKey: kCMFormatDescriptionExtension_FieldCount) as? Int != 2,
              try await !track.load(.mediaCharacteristics).contains(.containsHDRVideo) else { return nil }
        let size = try await track.load(.naturalSize)
        let fps = try await track.load(.nominalFrameRate)
        guard let scale = StreamPolicy.enhancementScale(width: size.width, height: size.height, fps: Double(fps),
                                                        standardRange: true, device: .current) else { return nil }
        let output = CGSize(width: (size.width * scale / 2).rounded() * 2, height: (size.height * scale / 2).rounded() * 2)
        let composition = try await AVMutableVideoComposition.videoComposition(with: asset, applyingCIFiltersWithHandler: { request in
            let source = request.sourceImage
            // Removing a running composition changes the output dimensions
            // during the seek. Keep its format and bypass both expensive filters.
            if !filter.withLock({ $0 }) {
                let fit = CGAffineTransform(scaleX: output.width / source.extent.width, y: output.height / source.extent.height)
                request.finish(with: source.transformed(by: fit), context: nil)
                return
            }
            let enlarged = source.applyingFilter("CILanczosScaleTransform", parameters: [
                kCIInputScaleKey: output.height / source.extent.height,
                kCIInputAspectRatioKey: output.width * source.extent.height / (output.height * source.extent.width)
            ])
            let image = enlarged.applyingFilter("CISharpenLuminance", parameters: [kCIInputSharpnessKey: 0.22])
            request.finish(with: image.cropped(to: CGRect(origin: .zero, size: output)), context: nil)
        })
        composition.renderSize = output
        return composition
    }

    /// VLC draws directly, so use its own adjustable filter without reading back pixels.
    private func enhanceVLCIfPossible() {
        guard wantsEnhancement, !enhanced, let decoder = vlcPlayer, let track = decoder.videoTracks.first,
              track.codec != 0, let fps = streamRate, fps > 0, decoder.videoSize.height > 0 else { return }
        guard StreamPolicy.enhancementScale(width: decoder.videoSize.width,
                height: decoder.videoSize.height, fps: fps,
                standardRange: StreamPolicy.isStandardRange(codec: track.codec, profile: Int(track.profile)),
                device: .current) != nil else { disabledEnhancement = true; return }
        decoder.adjustFilter.contrast.value = NSNumber(value: Float(1.035))
        decoder.adjustFilter.saturation.value = NSNumber(value: Float(1.04))
        enhanced = decoder.adjustFilter.isEnabled
    }

    private func dropEnhancement() {
        disabledEnhancement = true
        guard enhanced else { return }
        if engine == .vlc { vlcPlayer?.adjustFilter.isEnabled = false }
        else { nativeFilter?.withLock { $0 = false } }
        enhanced = false
    }

    private var watchesMovie: Bool {
        guard let item = playingItem else { return false }
        return OnDemandPictureWatch.applies(to: .current, kind: item.kind)
    }

    var canResyncVideo: Bool {
        watchesMovie && seekable && !opening && playbackError == nil && endedItemID == nil
    }

    /// Also available to the viewer when the wrong pictures arrive with valid
    /// timestamps. Flush both queues at the decoder's own time, never an estimate.
    func resyncVideo() {
        guard canResyncVideo else { return }
        if engine == .native {
            let time = player.currentTime()
            guard time.seconds.isFinite, !player.isExternalPlaybackActive else { return }
            dropEnhancement()
            player.seek(to: time, toleranceBefore: .zero, toleranceAfter: .zero)
        } else {
            guard vlcActive, let decoder = vlcPlayer, decoder.isSeekable else { return }
            let time = decoder.time
            guard let milliseconds = time.value, milliseconds.doubleValue >= 0 else { return }
            dropEnhancement()
            decoder.time = time
        }
        videoResyncs += 1
        soughtAt = ProcessInfo.processInfo.systemUptime
    }

    private func checkNativeTime(_ watch: inout OnDemandPictureWatch, at now: TimeInterval) {
        guard let output = nativeResumeOutput, !player.isExternalPlaybackActive, pictureShown,
              seekable, !OnDemandRecovery.ends(at: currentSeconds, of: durationSeconds) else {
            watch.interrupt()
            return
        }
        let time = player.currentTime()
        var stamp = CMTime.invalid
        guard output.hasNewPixelBuffer(forItemTime: time),
              output.copyPixelBuffer(forItemTime: time, itemTimeForDisplay: &stamp) != nil else {
            watch.interrupt()
            return
        }
        if watch.needsSeek(position: time.seconds, displayed: stamp.seconds, at: now) {
            resyncVideo()
        }
    }

    /// « exploiter tout le flux niveau qualité image et son » (David, 10/12).
    /// An Apple TV whose owner asked tvOS to match the content (Réglages ›
    /// Vidéo et audio › Adapter au contenu) is told what a film is: its
    /// dynamic range and its frame rate, as its own file or list says them.
    /// tvOS matches on its own only the picture of its own player; the
    /// picture of this one is drawn in a layer of the application. A channel,
    /// and what VLC plays, go by `matchPlayedDisplay`. Nothing is asked when
    /// tvOS has it off, or when Réglages › Vidéo turns it off.
    private func matchDisplay(to asset: AVAsset, token: UUID) {
        guard playingItem?.kind != .live, settings.displayMatching,
              let manager = Self.displayManager, manager.isDisplayCriteriaMatchingEnabled else { return }
        displayMatch?.cancel()
        displayRelease?.cancel()
        displayMatch = Task { @MainActor [weak self] in
            let criteria = try? await asset.load(.preferredDisplayCriteria)
            guard let self, self.generation == token, !Task.isCancelled else { return }
            guard let criteria else { self.releaseDisplay(); return }
            manager.preferredDisplayCriteria = criteria
            self.displayMatched = true
            self.displayRate = nil
        }
    }

    /// A channel of 25 or 50 pictures a second cannot move evenly on a screen
    /// at 60 Hz (David, 13/12: « le flux est saccadé sur toutes les chaines »),
    /// nor a film of 24. The screen takes the rate of a channel once three
    /// readings agree, and that of a film at once, as its file declares it.
    /// The next channel keeps it, so that running down channels of one rate
    /// changes nothing. A film of AVPlayer goes by `matchDisplay`.
    private func matchPlayedDisplay() {
        guard playsLive || engine == .vlc, settings.displayMatching, let manager = Self.displayManager,
              manager.isDisplayCriteriaMatchingEnabled else { return }
        guard playsLive || !mayBeHDR, let fps = streamRate,
              let rate = StreamPolicy.refreshRate(fps: fps, declared: engine == .vlc) else {
            // This episode does not go by the one before it.
            if !playsLive, displayRate != nil { displayRate = nil; releaseDisplay() }
            return
        }
        let count = rateSeen?.hertz == rate ? (rateSeen?.count ?? 0) + 1 : 1
        rateSeen = (rate, count)
        guard count >= (playsLive ? 3 : 1) else { return }
        displayRelease?.cancel()
        guard displayRate?.hertz != rate else { displayRate?.live = playsLive; return }
        var format: CMFormatDescription?
        CMVideoFormatDescriptionCreate(allocator: kCFAllocatorDefault, codecType: kCMVideoCodecType_H264,
                                       width: 1920, height: 1080, extensions: nil, formatDescriptionOut: &format)
        guard let format else { return }
        displayMatch?.cancel()
        manager.preferredDisplayCriteria = AVDisplayCriteria(refreshRate: Float(rate), formatDescription: format)
        displayMatched = true
        displayRate = (rate, playsLive)
    }

    /// VLC shows a film in HDR and does not say that it is: the screen then
    /// stays as its owner set it. An Apple TV HD shows none.
    private var mayBeHDR: Bool {
        guard AVPlayer.eligibleForHDRPlayback, let track = vlcPlayer?.videoTracks.first else { return false }
        return !StreamPolicy.isStandardRange(codec: track.codec, profile: Int(track.profile))
    }

    /// The screen goes back to its own setting a moment after the film
    /// stops: an episode that follows another keeps the mode they share.
    private func releaseDisplay() {
        displayMatch?.cancel()
        guard displayMatched else { return }
        displayRelease?.cancel()
        displayRelease = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 1_500_000_000)
            guard let self, !Task.isCancelled else { return }
            Self.displayManager?.preferredDisplayCriteria = nil
            self.displayMatched = false
            self.displayRate = nil
        }
    }

    private static var displayManager: AVDisplayManager? {
        let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
        return (windows.first(where: \.isKeyWindow) ?? windows.first)?.avDisplayManager
    }
    /// Réglages › Vidéo et audio › Adapter au contenu, on the Apple TV.
    static var matchesContent: Bool { displayManager?.isDisplayCriteriaMatchingEnabled != false }
    private let screenBeat = ScreenBeat()
    #endif

    #if !os(macOS)
    /// Pictures a second, as the stream or the file declares them, or as
    /// AVPlayer measures a channel at this moment.
    private var streamRate: Double? {
        if engine == .vlc {
            guard let track = vlcPlayer?.videoTracks.first?.video, track.frameRateDenominator > 0 else { return nil }
            return Double(track.frameRate) / Double(track.frameRateDenominator)
        }
        if let fileRate { return fileRate }
        return player.currentItem?.tracks.first { $0.assetTrack?.mediaType == .video || $0.currentVideoFrameRate > 0 }
            .map { Double($0.currentVideoFrameRate) }
    }
    #endif

    private func configureNative(_ media: AVPlayerItem, url: URL, token: UUID) {
        // An AVPlayer that has failed cannot recover by replacing its item.
        // Keep healthy players (including live previews), but retire a failed one.
        if player.status == .failed { player = AVPlayer() }
        let nativePlayer = player
        if playingItem?.kind == .live { media.canUseNetworkResourcesForLiveStreamingWhilePaused = true }
        // Override both tile preferences on every handoff and every new item.
        // AVPlayer can still adapt to the connection and the user's bitrate cap.
        media.preferredMaximumResolution = FluxDeviceClass.current.fullScreenVideoSize
        media.preferredPeakBitRate = activeSettings.nativePeakBitrate
        media.preferredForwardBufferDuration = activeSettings.nativeBufferSeconds
        #if compiler(>=6.2)
        if #available(tvOS 26.0, macOS 26.0, iOS 26.0, *) {
            nativePlayer.networkResourcePriority = .high
        }
        #endif
        #if os(tvOS)
        matchDisplay(to: media.asset, token: token)
        #endif
        // HLS must acquire its first segment before low-latency playback can take over.
        // Starting HLS with waiting disabled can leave AVPlayer at rate zero indefinitely.
        // A channel keeps it: emptied, a player that does not wait stops for good.
        player.automaticallyWaitsToMinimizeStalling = playsLive || activeSettings.nativeWait || url.pathExtension.lowercased() == "m3u8"
        playerObservation = nativePlayer.publisher(for: \.status, options: [.initial, .new])
            .receive(on: DispatchQueue.main)
            .sink { [weak self, weak nativePlayer] status in
                guard let self, let nativePlayer, self.generation == token,
                      self.player === nativePlayer, status == .failed else { return }
                let error = nativePlayer.error
                let description = PlaybackDiagnostics.native(Self.nativeFailureKind(error), error: error)
                let variant = PlaybackPlan.variantTitle(url: url, index: self.urls.firstIndex(of: url) ?? 0)
                self.fail(token: token, reason: "\(variant) : \(description)", transient: OnDemandRecovery.isTransient(error, httpStatus: self.player.currentItem?.errorLog()?.events.last?.errorStatusCode))
            }
        observation = media.publisher(for: \.status, options: [.initial, .new])
            .receive(on: DispatchQueue.main)
            .sink { [weak self, weak media] status in
                guard let self, self.generation == token else { return }
                if status == .failed {
                    let error = media?.error
                    var description = PlaybackDiagnostics.native(Self.nativeFailureKind(error), error: error)
                    if let status = media?.errorLog()?.events.last?.errorStatusCode, (400...599).contains(status) {
                        description += " Le serveur a répondu HTTP " + String(status) + "."
                        self.noteRefusal(status)
                    }
                    if OnDemandRecovery.isRefusal(error) { self.refusedFilm = true }
                    let variant = PlaybackPlan.variantTitle(url: url, index: self.urls.firstIndex(of: url) ?? 0)
                    self.fail(token: token, reason: "\(variant) : \(description)", transient: OnDemandRecovery.isTransient(error, httpStatus: self.player.currentItem?.errorLog()?.events.last?.errorStatusCode))
                }
            }
        var sampleVideo = pendingResume != nil
        #if os(tvOS)
        sampleVideo = sampleVideo || watchesMovie
        #endif
        if sampleVideo {
            let output = AVPlayerItemVideoOutput(pixelBufferAttributes: nil)
            media.add(output)
            nativeResumeOutput = output
        }
        endObservation = NotificationCenter.default.publisher(for: AVPlayerItem.didPlayToEndTimeNotification, object: media)
            .receive(on: DispatchQueue.main)
            .sink { [weak self, weak media] _ in
                guard let self, self.generation == token, self.player.currentItem === media else { return }
                self.finishNaturally()
            }
        failureObservation = NotificationCenter.default.publisher(for: AVPlayerItem.failedToPlayToEndTimeNotification, object: media)
            .receive(on: DispatchQueue.main)
            .sink { [weak self, weak media] note in
                guard let self, self.generation == token, self.player.currentItem === media else { return }
                let error = note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? Error
                self.fail(token: token, reason: PlaybackDiagnostics.native(Self.nativeFailureKind(error), error: error),
                          transient: OnDemandRecovery.isTransient(error, httpStatus: media?.errorLog()?.events.last?.errorStatusCode))
            }
        stallObservation = NotificationCenter.default.publisher(for: AVPlayerItem.playbackStalledNotification, object: media)
            .receive(on: DispatchQueue.main)
            .sink { [weak self, weak media] _ in
                guard let self, self.generation == token, self.player.currentItem === media else { return }
                self.nativeStall = ProcessInfo.processInfo.systemUptime
            }
        if player.currentItem !== media { player.replaceCurrentItem(with: media) }
        loadNativeSelection(for: media, token: token)
        leaveUnreadablePicture(of: media, token: token)
        // The player of a tile goes on with its picture: its sound comes at once.
        holdsSound = !usingAudioOnlyFallback && !pictureShown
        applyVolume()
        player.play()
    }

    /// The system tells the pictures it cannot decode as soon as it has read
    /// the head of a file: HEVC filed « hev1 », VP9, AV1 where no chip reads
    /// it. It would play their sound all the same, for twelve seconds.
    private func leaveUnreadablePicture(of media: AVPlayerItem, token: UUID) {
        guard !playsLive, attempts.indices.contains(index + 1) else { return }
        pictureCheck = Task { @MainActor [weak self, weak media] in
            guard let asset = media?.asset, let pictures = try? await asset.loadTracks(withMediaType: .video), !pictures.isEmpty else { return }
            for picture in pictures where (try? await picture.load(.isPlayable)) != false { return }
            guard let self, !Task.isCancelled, self.generation == token, let media, self.player.currentItem === media,
                  self.opening, !self.pictureShown else { return }
            _ = self.recoverMissingPicture()
        }
    }

    private static func nativeFailureKind(_ error: Error?) -> PlaybackDiagnostics.NativeFailure {
        guard let error = error as NSError? else { return .other }
        if error.domain == NSURLErrorDomain { return .network }
        guard error.domain == AVFoundationErrorDomain,
              let code = AVError.Code(rawValue: error.code) else { return .other }
        switch code {
        case .fileFormatNotRecognized: return .unrecognizedFormat
        case .fileFailedToParse: return .invalidMedia
        case .decoderNotFound: return .missingDecoder
        case .decodeFailed, .undecodableMediaData: return .decodingFailed
        default: return .other
        }
    }

    #if !os(macOS) || FLUX_MAC_VLC
    func attachVLC(_ view: PlatformVideoView) {
        guard engine == .vlc, playingItem != nil, view.window != nil, view.bounds.width >= 32, view.bounds.height >= 32 else { return }
        guard surface !== view else { startVLCIfReady(); return }
        surface = view
        if vlcActive && engine == .vlc { vlcPlayer?.drawable = (view as? VLCOutputHost)?.renewVideoOutput() ?? view }
        startVLCIfReady()
    }

    private func startVLCIfReady() {
        guard engine == .vlc, let view = surface, view.window != nil, view.bounds.width >= 32, view.bounds.height >= 32,
              let url = pendingVLCURL else { return }
        pendingVLCURL = nil
        let media: VLCMedia?
        if playingItem?.kind == .live, url.pathExtension.lowercased() == "ts", directTransportURL != url {
            let buffer = LiveTransportBuffer(retention: liveRetention, cushion: activeSettings.nativeBufferSeconds,
                                             patience: activeSettings.canReconnect(isLive: true, attempt: 0) ? Double(activeSettings.stallTimeout) : 0)
            let reader = buffer.reader()
            transportBuffer = buffer
            transportReader = reader
            media = VLCMedia(stream: reader)
            buffer.start(url)
        } else { media = VLCMedia(url: url) }
        guard let media else {
            fail(token: generation, reason: "VLC : adresse média refusée.")
            return
        }
        playVLC(media, on: view)
    }

    private func playVLC(_ media: VLCMedia, on view: PlatformVideoView, software: Bool = false) {
        if transportBuffer != nil { media.addOption(":demux=ts") }
        var decoderSettings = activeSettings
        if softwareVideoRetry || software { decoderSettings.hardware = false }
        if !decoderSettings.hardware { media.addOption(":codec=avcodec,all") }
        for option in decoderSettings.vlcOptions { media.addOption(option) }
        #if os(tvOS)
        if watchesMovie {
            // Let the A8 discard overdue pictures and skip decoding when it falls behind.
            media.addOption(":drop-late-frames")
            media.addOption(":skip-frames")
        }
        #endif
        #if os(macOS)
        // Of its own accord, VLCKit for Mac pauses on the last picture: a film read to its end would
        // never be told finished, and the next episode would never follow.
        media.addOption(":no-play-and-pause")
        #endif
        // Keep the marker until the VLC attempt is cleanly stopped, or has proved
        // itself (`trustVLC`). It contains no credentials.
        UserDefaults.standard.set(true, forKey: Self.recoveryKey)
        vlcProved = false
        retireVLC()
        let vlcPlayer = VLCMediaPlayer()
        if let transportReader {
            // libVLC closes its input asynchronously using an unretained C pointer.
            // Keep the reader alive through the decoder's final close callback.
            objc_setAssociatedObject(vlcPlayer, &Self.vlcReaderKey, transportReader, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
        }
        self.vlcPlayer = vlcPlayer
        vlcPlayer.drawable = (view as? VLCOutputHost)?.renewVideoOutput() ?? view
        vlcPlayer.media = media
        // An interlaced channel carries 50 pictures a second. Left to itself,
        // VLC shows 25 of them; this gives them all for the same work, and for
        // a third less on a modest machine.
        vlcPlayer.setDeinterlace(.auto, withFilter: FluxDeviceClass.current.modest ? "bob" : "linear")
        vlcActive = true
        vlcPlayer.play()
        applyVolume()
    }

    /// Its picture has held: an application closed or killed from here on says
    /// nothing against VLC. The marker stayed until a clean stop, and a set
    /// switched off during a channel then opened everything with the player of
    /// Apple alone: some channels with their sound only, no film in MKV.
    private func trustVLC() {
        vlcProved = true
        UserDefaults.standard.removeObject(forKey: Self.recoveryKey)
        if recoveryMode { recoveryMode = false }
    }

    /// stop() is asynchronous in both bundled VLCKit versions. An old stop,
    /// seek or video output must never belong to the next playback attempt.
    @discardableResult
    private func retireVLC() -> VLCMediaPlayer? {
        guard let retiring = vlcPlayer else { return nil }
        vlcPlayer = nil
        vlcActive = false
        let output = retiring.drawable as? PlatformVideoView
        // VLCKit 4 queues play(). The drawable setter synchronizes that queue,
        // so a queued play cannot run after this stop request.
        retiring.drawable = output
        retiring.stop()
        RetiredVLCSession(retiring, output: output).releaseWhenStopped()
        return retiring
    }

    /// Switching the local reader releases its blocking read before stopping VLC.
    /// The incoming HTTP body keeps filling the same ring while paused or delayed.
    private func seekTransport(to target: Double, catchUp: Bool = false, retry: Bool = false) {
        transportSeekTask?.cancel()
        transportCatchUpUntil = nil
        let token = generation
        transportSeekTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 160_000_000)
            guard !Task.isCancelled, let self, self.generation == token, let buffer = self.transportBuffer,
                  self.surface?.window != nil else { return }
            let reader = buffer.reader(at: target)
            let media: VLCMedia? = VLCMedia(stream: reader)
            guard let media else { return }
            self.openingTransportReader = true
            self.transportReader?.close()
            // Both VLCKit versions stop asynchronously. A fresh decoder cannot
            // inherit the old clock, pictures or a late stop while opening this reader.
            weak var previous = self.retireVLC()
            for _ in 0..<10 where previous?.hasVideoOut == true {
                try? await Task.sleep(nanoseconds: 50_000_000)
                guard !Task.isCancelled, self.generation == token else { return }
            }
            // The host can change while the previous decoder is stopping.
            guard let view = self.surface, view.window != nil, view.bounds.width >= 32, view.bounds.height >= 32 else {
                reader.close()
                self.openingTransportReader = false
                self.fail(token: token, reason: "VLC : impossible de rétablir l’image du direct différé.")
                return
            }
            self.transportReader = reader
            self.transportClockBase = nil
            self.transportCatchUpUntil = catchUp ? ProcessInfo.processInfo.systemUptime + 10 : nil
            self.pauseAfterTransportSeek = self.userPaused
            self.playVLC(media, on: view, software: retry)
            for _ in 0..<24 {
                try? await Task.sleep(nanoseconds: 250_000_000)
                guard !Task.isCancelled, self.generation == token else { return }
                if let decoder = self.vlcPlayer, decoder.hasVideoOut, media.statistics.displayedPictures > 0 {
                    self.openingTransportReader = false
                    let clock = (decoder.time.value?.doubleValue ?? .nan) / 1000
                    if self.transportClockBase == nil, clock.isFinite { self.transportClockBase = clock }
                    self.currentSeconds = reader.startTime + max(0, clock.isFinite ? clock - (self.transportClockBase ?? clock) : 0)
                    self.requestedLiveTime = nil
                    self.publishLivePosition()
                    if self.pauseAfterTransportSeek, self.userPaused { decoder.pause() }
                    self.pauseAfterTransportSeek = false
                    return
                }
            }
            self.openingTransportReader = false
            if retry { self.fail(token: token, reason: "L’image du direct différé ne s’affiche pas.") }
            else { self.seekTransport(to: target, catchUp: catchUp, retry: true) }
        }
    }
    #endif

    private func startMonitor(token: UUID) {
        monitor = Task { @MainActor [weak self] in
            let startedAt = Date()
            var started = false
            var heard = false
            var lastPlaying = startedAt
            var round = 0, playedRounds = 0
            var audioWithoutPictureSince: Date?
            // By the clock of the player of Apple: what it has played without
            // a picture, and all it has played while its sound was held.
            var alone = SoundAlone(), held = SoundAlone(), seenHere = 0
            var steadySince: Date?
            var vlcEnded = false, nearEnd = false, vlcSince: Date?, clock = DecoderClock()
            #if os(tvOS)
            var moviePicture = OnDemandPictureWatch()
            var filteredLosses: Int?
            #endif
            var toldAtRest = false
            var picture = Standstill(), stream = Standstill()
            while !Task.isCancelled {
                guard let self, self.generation == token else { return }
                #if os(macOS) && !FLUX_MAC_VLC
                let playing = self.player.timeControlStatus == .playing && self.player.rate != 0
                self.updateTime(current: self.player.currentTime().seconds, total: self.player.currentItem?.duration.seconds ?? 0, playing: playing)
                #else
                if self.engine == .vlc { self.startVLCIfReady() }
                let playing: Bool
                if self.engine == .native {
                    playing = self.player.timeControlStatus == .playing && self.player.rate != 0
                    let current = self.player.currentTime().seconds
                    let total = self.player.currentItem?.duration.seconds ?? 0
                    self.updateTime(current: current, total: total, playing: playing)
                } else if let vlcPlayer = self.vlcPlayer {
                    let state = vlcPlayer.state
                    #if os(macOS)
                    playing = vlcPlayer.isPlaying
                    #else
                    // VLC 4 says that it plays as soon as it begins to open: a slow
                    // server was then left after twelve seconds without a picture.
                    playing = vlcPlayer.isPlaying && state != .opening
                    #endif
                    if !self.vlcActive { vlcSince = nil } else if vlcSince == nil { vlcSince = Date() }
                    // It stands at rest until it has begun.
                    let stopped = self.vlcActive && !self.openingTransportReader && Self.hasStopped(state)
                        && (started || vlcSince.map { Date().timeIntervalSince($0) > 2 } ?? false)
                    // VLC may forget its time once it stops: the end is the stop that came near it.
                    if stopped && started && nearEnd { vlcEnded = true }
                    // Reconnecting, a film is given all its tries.
                    if self.vlcActive && state == .error && !self.openingTransportReader {
                        self.fail(token: token, reason: "VLC : ouverture ou décodage impossible.", transient: started || self.recoveringVOD); return
                    }
                    if stopped, !vlcEnded, self.endedItemID == nil, !self.userPaused {
                        // Refused, it stops without an error. Cut, it leaves its last
                        // picture on screen: waiting would bring nothing more.
                        if self.opening || !started {
                            self.fail(token: token, reason: self.playsLive ? "VLC : le flux s’est fermé à l’ouverture."
                                      : self.recoveringVOD ? "Lecture interrompue" : "VLC : ouverture ou décodage impossible.", transient: self.recoveringVOD)
                        } else {
                            self.fail(token: token, reason: self.playsLive ? "Flux direct interrompu." : "Lecture interrompue", transient: true)
                        }
                        return
                    }
                    // What VLC has read to the end, it has closed: the bar keeps
                    // its last position, to go back from. VLC 4 has then forgotten
                    // its time, and says that nothing can be sought any more.
                    if self.vlcActive, self.endedItemID == nil, self.playsLive || !started || !Self.hasStopped(state) {
                        var current = (vlcPlayer.time.value?.doubleValue ?? .nan) / 1000
                        let total = (vlcPlayer.media?.length.value?.doubleValue ?? 0) / 1000
                        if !self.playsLive {
                            let stats = vlcPlayer.media?.statistics
                            let shown = Int(stats?.displayedPictures ?? 0)
                            let now = ProcessInfo.processInfo.systemUptime
                            #if os(tvOS)
                            if self.watchesMovie {
                                if let stats, playing, !self.opening, !self.userPaused, self.visible, self.surface?.window != nil,
                                   vlcPlayer.hasVideoOut, vlcPlayer.isSeekable, vlcPlayer.rate == 1, now - self.soughtAt > 4,
                                   current + 5 < total, !OnDemandRecovery.ends(at: current, of: total) {
                                    if moviePicture.needsSeek(position: current, audio: Int(stats.playedAudioBuffers),
                                                              shown: shown, late: Int(stats.latePictures),
                                                              lost: Int(stats.lostPictures), at: now) {
                                        self.resyncVideo()
                                        clock = DecoderClock()
                                    }
                                } else { moviePicture.interrupt() }
                            }
                            #endif
                            current = clock.read(current, pictures: shown, rate: Double(vlcPlayer.rate), playing: playing, at: now)
                            if total > 0, current > total { current = total }
                        }
                        self.updateTime(current: current, total: total, canSeek: vlcPlayer.isSeekable, playing: playing)
                        // Without a length, nothing tells a cut from the end.
                        let sought = self.vlcSought.flatMap { ProcessInfo.processInfo.systemUptime < $0.until ? $0.seconds : nil }
                        if !self.playsLive, self.currentSeconds > 0 {
                            nearEnd = self.durationSeconds <= 5 || OnDemandRecovery.ends(at: sought ?? self.currentSeconds, of: self.durationSeconds)
                        }
                    }
                } else {
                    playing = false
                }
                #endif
                let live = self.playsLive
                if self.engine == .native, playing {
                    // The cache of Réglages › Lecture is what it opens with.
                    // Held to it afterwards, AVPlayer kept one to three seconds
                    // of a channel, and froze at the first hole of the network;
                    // left to itself it keeps twelve to twenty-four.
                    if let media = self.player.currentItem, media.preferredForwardBufferDuration != 0 {
                        media.preferredForwardBufferDuration = 0
                    }
                    if !live, !self.activeSettings.nativeWait, self.player.automaticallyWaitsToMinimizeStalling,
                       self.player.currentTime().seconds > 0.1 {
                        self.player.automaticallyWaitsToMinimizeStalling = false
                    }
                }
                // A film or an episode read to its end: told once, the position saved as complete.
                if !live, started, !playing, !self.userPaused, let item = self.playingItem, self.endedItemID != item.id,
                   vlcEnded {
                    self.finishNaturally()
                }
                if live {
                    if self.opening && !self.usingAudioOnlyFallback { self.tellOpening() }
                    if !heard {
                        if let reason = self.emptyTransport() { self.fail(token: token, reason: reason); return }
                        heard = self.hearsStream
                        if heard { self.streamHeard = true }
                        else if Date().timeIntervalSince(startedAt) > self.silencePatience {
                            self.leaveSilentAttempt(token: token); return
                        }
                    }
                    if self.opening && !self.usingAudioOnlyFallback && self.carriesNoPicture { _ = self.recoverMissingPicture() }
                }
                #if os(tvOS)
                let watchesPicture = live || !self.opening
                #else
                let watchesPicture = live
                #endif
                if watchesPicture && (heard || !live) && playing && !self.userPaused && self.expectsMissingPicture {
                    let since = audioWithoutPictureSince ?? Date()
                    audioWithoutPictureSince = since
                    let waited = Date().timeIntervalSince(since), delay = self.missingPictureDelay
                    if self.engine == .native ? self.soundAlone(&alone) >= delay || waited >= Self.longestWithoutPicture : waited >= delay {
                        if self.recoverMissingPicture() { return }
                        audioWithoutPictureSince = nil; alone = SoundAlone()
                    }
                } else {
                    audioWithoutPictureSince = nil
                    if live || !self.opening { alone = SoundAlone() }
                }
                // Two seconds on, the tile has gone: the picture seen is this one.
                if self.adopted, playing, self.pictureShown {
                    seenHere += 1
                    if seenHere >= 5 { self.adopted = false }
                }
                if live && playing { self.tellSoundOnly() }
                if self.isPlaying != playing { self.isPlaying = playing }
                // A call, headphones taken out: what the system has paused stays so until
                // its viewer plays it again. Taken for a stall, it began again by itself
                // after twenty seconds, for the whole room to hear.
                let uptime = ProcessInfo.processInfo.systemUptime
                var rests = started && !self.opening && !self.userPaused && self.systemPaused
                if let emptied = self.nativeStall {
                    // Told not to wait, AVPlayer stops too when it runs out of media:
                    // it goes on as soon as it can.
                    if playing, uptime - emptied > 2 { self.nativeStall = nil }
                    else if rests {
                        rests = false
                        if self.endedItemID == nil, self.player.currentItem?.isPlaybackLikelyToKeepUp == true { self.player.play() }
                    }
                }
                let signs = self.signs
                let runs = started && !self.opening && !self.userPaused && !rests && self.endedItemID == nil && !vlcEnded && !signs.isEmpty
                let still = picture.read(Array(signs.prefix(2)), expected: runs, at: uptime) >= Standstill.told
                // Told by Réglages › Diagnostic. The wait after an advance is its viewer's own.
                _ = self.stops.read(Array(signs.prefix(1)), expected: runs && signs.first != 0 && uptime - self.soughtAt > 4
                                    && (self.engine == .native || self.visible), at: uptime)
                if self.starves != still {
                    self.starves = still
                    // The next opening of this channel takes more ahead.
                    if still, live, let id = self.playingItem?.id { self.noteCut(id) }
                }
                // VLC waits without end for a server that neither sends nor closes.
                if stream.read(signs, expected: runs, at: uptime) > Double(self.activeSettings.stallTimeout) {
                    self.fail(token: token, reason: live ? "Flux direct interrompu." : "Lecture interrompue", transient: true); return
                }
                // AVPlayer notifies us about track and media selection changes.
                // VLC still needs polling as it discovers streams and subtitles.
                if self.engine == .vlc && (!started || (playing && playedRounds < 20) || round % 5 == 0) {
                    self.refreshTracks()
                }
                round &+= 1
                if playing {
                    playedRounds &+= 1
                    lastPlaying = Date()
                    // VLC's audio output can be absent while the media is opening.
                    if !started { self.applyVolume() }
                    started = true
                    self.hasPlayed = true
                    if live && self.opening && heard && audioWithoutPictureSince == nil {
                        self.opening = false
                        if self.openingNote != nil { self.openingNote = nil }
                    }
                }
                if started && self.opening && !live {
                    if playing { self.checkOpeningPicture() }
                    if self.opening, self.engine == .native, playing, !self.pictureShown, self.soundAlone(&alone) >= self.missingPictureDelay {
                        _ = self.recoverMissingPicture()
                        return
                    }
                    if self.pictureDeadline.map({ Date() >= $0 }) == true {
                        _ = self.recoverMissingPicture()
                        return
                    }
                }
                if playing, !self.opening, !live, self.currentSeconds > 0, self.durationSeconds >= self.currentSeconds {
                    self.lastReliableTime = (self.currentSeconds, self.durationSeconds)
                    self.recoveringVOD = false
                    self.samplePlayingFrame(token: token)
                }
                if self.holdsSound, !self.opening || playing && held.read(self.player.currentTime().seconds) >= LivePatience.heldSound {
                    self.holdsSound = false
                }
                // What has shown a picture for ten seconds did not fail at its start.
                #if !os(macOS) || FLUX_MAC_VLC
                if self.engine == .vlc, !self.vlcProved, playing, !self.opening, self.pictureShown,
                   Date().timeIntervalSince(steadySince ?? Date()) >= PlaybackRecovery.proof { self.trustVLC() }
                #endif
                if self.firstPictureMS == nil, playing, self.pictureShown {
                    self.firstPictureMS = Int((ProcessInfo.processInfo.systemUptime - self.sessionStarted) * 1000)
                }
                // After a minute without a hitch the figures of the Diagnostic
                // are read once a minute, and the rate of the screen now and then.
                let calm = steadySince.map { Date().timeIntervalSince($0) >= Self.steadyTime } ?? false
                #if os(tvOS)
                if self.engine == .native, self.watchesMovie {
                    if !runs || !playing || !self.visible || uptime - self.soughtAt < 4 { moviePicture.interrupt() }
                    else if round % 3 == 0 { self.checkNativeTime(&moviePicture, at: uptime) }
                }
                if self.wantsEnhancement, runs, playing, self.visible, uptime - self.soughtAt > 4 {
                    if still || ProcessInfo.processInfo.thermalState.rawValue >= ProcessInfo.ThermalState.serious.rawValue {
                        self.dropEnhancement()
                    } else if round % 5 == 0 {
                        let lost = self.engine == .vlc ? Int(self.vlcPlayer?.media?.statistics.lostPictures ?? 0)
                            : self.player.currentItem?.accessLog()?.events.last?.numberOfDroppedVideoFrames ?? 0
                        if let previous = filteredLosses, lost - previous >= 3 { self.dropEnhancement() }
                        else if self.engine == .vlc, playedRounds >= 12 { self.enhanceVLCIfPossible() }
                        filteredLosses = lost
                    }
                }
                let matched = self.displayRate != nil && self.displayRate?.hertz == self.rateSeen?.hertz
                if playing, !self.opening, !(matched || calm) || playedRounds % 5 == 0 { self.matchPlayedDisplay() }
                if playing, playedRounds % (calm ? 150 : 12) == 10 { self.screenBeat.read() }
                #endif
                #if !os(macOS)
                if playing, playedRounds % (calm ? 150 : 3) == 0, let rate = self.streamRate, rate.isFinite, rate > 0 {
                    self.rates = self.rates.suffix(14) + [rate]
                }
                #endif
                if live, playing, self.losesPictures, let address = self.appleAddress {
                    self.handToApple(address)
                    return
                }
                // Either way: the clock may be set back meanwhile.
                if playing && !self.opening && ProcessInfo.processInfo.systemUptime - self.lastHistoryWrite >= 60 { self.keepStanding() }
                let atRest = started && (self.userPaused || rests)
                if atRest, !toldAtRest { self.saveProgress() }
                toldAtRest = atRest
                if !playing || self.opening { steadySince = nil }
                else if let since = steadySince {
                    if self.recentReconnects > 0, Date().timeIntervalSince(since) >= Self.steadyTime { self.recentReconnects = 0 }
                } else { steadySince = Date() }
                if started && (self.userPaused || rests || self.endedItemID != nil) { lastPlaying = Date() }
                if started && !playing && !self.userPaused && self.endedItemID == nil && Date().timeIntervalSince(lastPlaying) > Double(self.activeSettings.stallTimeout) {
                    self.fail(token: token, reason: live ? "Flux direct interrompu." : "Lecture interrompue", transient: true); return
                }
                let patience = live ? self.startPatience : Double(self.refusedFilm && self.engine == .vlc ? min(8, self.activeSettings.timeout) : self.activeSettings.timeout)
                if !started && Date().timeIntervalSince(startedAt) > patience {
                    self.fail(token: token, reason: "\(self.engine.title) : délai d’ouverture dépassé.", transient: true); return
                }
                // A film paused, or read to its end, changes by a press alone,
                // which wakes this. A channel goes on while it is paused.
                if !live, started, playedRounds >= 20, !self.opening, self.userPaused || self.endedItemID != nil,
                   ProcessInfo.processInfo.systemUptime - self.soughtAt > 10 {
                    let nap = Task { _ = try? await Task.sleep(nanoseconds: 5_000_000_000) }
                    self.nap = nap
                    await withTaskCancellationHandler(operation: { await nap.value }, onCancel: { nap.cancel() })
                    lastPlaying = Date()
                    continue
                }
                // A sound held for its picture is let go as soon as that one shows.
                try? await Task.sleep(nanoseconds: self.holdsSound ? 100_000_000 : 400_000_000)
            }
        }
    }

    #if FLUX_MAC_VLC
    private static func hasStopped(_ state: VLCMediaPlayerState) -> Bool { state == .stopped || state == .ended }
    #elseif !os(macOS)
    private static func hasStopped(_ state: VLCMediaPlayerState) -> Bool { state == .stopped || state == .stopping }
    #endif

    private var systemPaused: Bool {
        if engine == .native { return player.timeControlStatus == .paused }
        #if !os(macOS) || FLUX_MAC_VLC
        return vlcActive && vlcPlayer?.state == .paused
        #else
        return false
        #endif
    }

    #if !os(macOS)
    /// The application leaves the front: the system may then pause what plays.
    func appLeft() {
        leftPlaying = leftPlaying || (isPlaying && !userPaused)
        // The system may end the application while it is away, and its place
        // in the film is written once a minute only.
        if playingItem != nil { saveProgress(); keep(diagnosticReport()) }
    }
    /// Back to it: what was playing goes on.
    func appCameBack() {
        guard leftPlaying else { return }
        leftPlaying = false
        guard playingItem != nil, playbackError == nil, endedItemID == nil, !userPaused, !opening, systemPaused else { return }
        heldVLC = false
        if engine == .native { player.play() } else { vlcPlayer?.play() }
    }

    /// A call, Siri, headphones taken out. AVPlayer is paused by the system,
    /// which says afterwards whether to go on; VLC only loses its sound.
    private func followSound() {
        guard soundObservations.isEmpty else { return }
        let center = NotificationCenter.default
        center.publisher(for: AVAudioSession.interruptionNotification).receive(on: DispatchQueue.main)
            .sink { [weak self] note in
                guard let self, let type = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt else { return }
                if type == AVAudioSession.InterruptionType.began.rawValue {
                    self.appLeft()
                    if self.engine == .vlc, self.isPlaying, !self.userPaused, !self.opening, !self.openingTransportReader {
                        self.heldVLC = true
                        self.vlcPlayer?.pause()
                    }
                } else if AVAudioSession.InterruptionOptions(rawValue: note.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0).contains(.shouldResume) {
                    self.appCameBack()
                }
            }
            .store(in: &soundObservations)
    }
    #endif

    /// What the engine has shown, played and received so far. Empty when
    /// nothing can be told of it.
    private var signs: [Int] {
        if engine == .native {
            let time = player.currentTime().seconds
            return time.isFinite ? [Int(time * 100)] : []
        }
        #if !os(macOS) || FLUX_MAC_VLC
        guard vlcActive, !openingTransportReader, let counts = vlcPlayer?.media?.statistics else { return [] }
        return [Int(counts.displayedPictures), Int(counts.playedAudioBuffers), Int(counts.demuxReadBytes)]
        #else
        return []
        #endif
    }

    // MARK: What a channel sends

    /// Something of the stream has reached the engine: its playlist and first
    /// segment for AVPlayer, bytes for VLC and for the local transport reader.
    private var hearsStream: Bool {
        if engine == .native {
            guard let media = player.currentItem else { return false }
            return media.status == .readyToPlay || !media.loadedTimeRanges.isEmpty
                || (media.accessLog()?.events.last?.numberOfBytesTransferred ?? 0) > 0
        }
        #if !os(macOS) || FLUX_MAC_VLC
        if let transportBuffer { return transportBuffer.arrival.bytes > 0 }
        guard let decoder = vlcPlayer, vlcActive else { return false }
        let statistics = decoder.media?.statistics
        return (statistics?.readBytes ?? 0) > 0 || (statistics?.demuxReadBytes ?? 0) > 0 || hasVideoTrack
        #else
        return false
        #endif
    }

    /// The body of a transport stream that ended before its first byte, or
    /// that its server refused: nothing more will come of this attempt.
    private func emptyTransport() -> String? {
        #if !os(macOS) || FLUX_MAC_VLC
        guard let arrival = transportBuffer?.arrival, arrival.bytes == 0, arrival.ended else { return nil }
        if let status = arrival.refused {
            noteRefusal(status)
            return "Le serveur a répondu HTTP \(status)."
        }
        return "Le serveur a renvoyé une réponse vide."
        #else
        return nil
        #endif
    }

    private func noteRefusal(_ status: Int) {
        guard playsLive else { refusedFilm = true; return }
        refusal = status
        refusals += 1
    }

    private var silencePatience: TimeInterval {
        guard attempts.indices.contains(index) else { return Double(activeSettings.timeout) }
        let url = attempts[index].url
        return LivePatience.silence(timeout: activeSettings.timeout, form: LiveStreamChoice.form(of: url), last: lastChance)
    }

    private var startPatience: TimeInterval {
        let patience = LivePatience.start(timeout: activeSettings.timeout, anotherAttempt: attempts.indices.contains(index + 1))
        #if !os(macOS) || FLUX_MAC_VLC
        // The local reader first fills its cushion: VLC has nothing to play until then.
        if transportBuffer != nil { return patience + activeSettings.nativeBufferSeconds }
        #endif
        return patience
    }

    /// The transport stream itself has no video in it, and its decoder found none.
    private var carriesNoPicture: Bool {
        #if !os(macOS) || FLUX_MAC_VLC
        guard let arrival = transportBuffer?.arrival, arrival.pictureless else { return false }
        return arrival.namesVideo || !hasVideoTrack
        #else
        return false
        #endif
    }

    private func leaveSilentAttempt(token: UUID) {
        if attempts.indices.contains(index) { silentURLs.insert(attempts[index].url) }
        fail(token: token, reason: "\(engine.title) : aucune donnée reçue.", silent: true)
    }

    private func tellOpening() {
        guard Date().timeIntervalSince(openingStarted) >= LivePatience.told else { return }
        let note = lastChance ? "Toujours rien : dernier essai…" : "La chaîne met du temps à répondre…"
        if openingNote != note { openingNote = note }
    }

    private func tellSoundOnly() {
        guard usingAudioOnlyFallback else { return }
        let silentPicture = !pictureShown
        if soundOnly != silentPicture { soundOnly = silentPicture }
        if opening { opening = false }
        if openingNote != nil { openingNote = nil }
    }

    private var openingCacheMS: Int {
        #if os(tvOS)
        if playsLive { return StreamPolicy.televisionLiveCache(settings: settings.cacheMS) }
        #endif
        return settings.cacheMS
    }

    private var hasVideoTrack: Bool {
        #if FLUX_MAC_VLC
        if engine == .vlc { return (vlcPlayer?.numberOfVideoTracks ?? 0) > 0 }
        #elseif !os(macOS)
        if engine == .vlc { return vlcPlayer?.videoTracks.isEmpty == false }
        #endif
        guard let media = player.currentItem else { return false }
        return media.presentationSize.width > 0 || media.tracks.contains { $0.assetTrack?.mediaType == .video }
    }

    private var missingPictureDelay: TimeInterval {
        if adopted { return LivePatience.picture(announced: false, by: .native, anotherAttempt: true) }
        // A picture already seen, and lost since, may come back.
        guard playsLive ? !pictureSeen : opening else { return Self.longestWithoutPicture }
        return LivePatience.picture(announced: pictureAnnounced, by: engine, anotherAttempt: attempts.indices.contains(index + 1))
    }
    private static let longestWithoutPicture: TimeInterval = 12

    /// The stream has a video that the engine in course reads. AVPlayer lists
    /// those it does not show too, without a size.
    private var pictureAnnounced: Bool {
        guard engine == .native else { return hasVideoTrack }
        guard let media = player.currentItem else { return false }
        return media.presentationSize.width > 0 || media.tracks.contains { track in
            guard let video = track.assetTrack, video.mediaType == .video, let format = video.formatDescriptions.first else { return false }
            return CMFormatDescriptionGetMediaSubType(format as! CMFormatDescription) == kCMVideoCodecType_H264
        }
    }

    /// How long the player of Apple has played without a picture. Not counted
    /// while nobody can see it, nor before it has its place on the screen.
    private func soundAlone(_ wait: inout SoundAlone) -> TimeInterval {
        #if !os(macOS)
        guard UIApplication.shared.applicationState == .active else { return 0 }
        #endif
        guard let layer = pictureLayer, layer.player === player else { return 0 }
        return wait.read(player.currentTime().seconds)
    }

    private var pictureShown: Bool {
        if engine == .native {
            // Sent to a television by AirPlay, it is shown over there.
            if player.isExternalPlaybackActive { return true }
            guard let layer = pictureLayer, layer.player === player else { return false }
            return layer.isReadyForDisplay
        }
        #if !os(macOS) || FLUX_MAC_VLC
        guard let decoder = vlcPlayer, vlcActive, surface?.window != nil else { return false }
        return decoder.hasVideoOut && (decoder.media?.statistics.displayedPictures ?? 0) > 0
        #else
        return false
        #endif
    }

    private var expectsMissingPicture: Bool {
        guard let item = playingItem else { return false }
        if engine == .native { guard player.currentItem != nil else { return false } }
        #if !os(macOS) || FLUX_MAC_VLC
        if engine == .vlc { guard vlcPlayer != nil, vlcActive else { return false } }
        #endif
        if pictureShown {
            if item.kind == .live, !pictureSeen { pictureSeen = true; rememberChannel(item) }
            return false
        }
        guard item.kind == .live else { return true }
        #if !os(tvOS)
        // Once seen, the picture of a window hidden or of an application
        // left for another is not taken for a stream that lost it.
        if pictureSeen, !adopted { return false }
        #endif
        if usingAudioOnlyFallback { return false }
        if hasVideoTrack { return true }
        let audioExtensions = ["aac", "mp3", "m4a", "flac", "ogg", "wav", "opus"]
        return attempts.indices.contains(index) && !audioExtensions.contains(attempts[index].url.pathExtension.lowercased())
    }

    /// The form and the engine that have just shown this channel. Where VLC
    /// is the one chosen, nothing is learnt of the player of Apple.
    private func rememberChannel(_ item: IPTVItem) {
        guard attempts.indices.contains(index), preferredEngine == nil, activeSettings.engine != .vlc else { return }
        var setback = appleSetback
        if engine == .vlc, let codec = channelCodec {
            if codec != .h264 { setback = .unreadable }
            // It reads this one: without a picture, it had only missed a start.
            else if setback == .lasting, appleHeardOnly || !blindURLs.isEmpty { setback = .passing }
        }
        guard liveMemory.remember(LiveStreamChoice(url: attempts[index].url, engine: engine), for: item, after: setback),
              let data = try? JSONEncoder().encode(liveMemory) else { return }
        UserDefaults.standard.set(data, forKey: LiveStreamMemory.storageKey)
    }

    /// Whether the tile of a channel begins with the player of Apple. Not
    /// where that player has shown nothing, nor where its name says HEVC: the
    /// tile then waited for a picture that could not come.
    func beginsWithApple(_ item: IPTVItem, urls: [URL]) -> Bool {
        liveMemory.choice(for: item, offersHLS: urls.contains { LiveStreamChoice.form(of: $0) == .hls })?.engine != .vlc
    }

    // A running audio clock and a layer which rendered before the seek can both
    // look healthy while the picture at the bookmark is still black.
    private func hasOpeningPicture() -> Bool {
        let targetRange = pendingResume.map { ($0 - 2)...($0 + 8) }
        if resumeSeekIssued, let targetRange, !targetRange.contains(currentSeconds) { return false }
        if engine == .native {
            if player.isExternalPlaybackActive { return true }
            guard let layer = pictureLayer, layer.player === player, layer.isReadyForDisplay else { return false }
            guard let targetRange else { return true }
            guard let output = nativeResumeOutput else { return false }
            let time = player.currentTime()
            var displayTime = CMTime.invalid
            guard output.hasNewPixelBuffer(forItemTime: time),
                  output.copyPixelBuffer(forItemTime: time, itemTimeForDisplay: &displayTime) != nil else { return false }
            return !resumeSeekIssued || targetRange.contains(displayTime.seconds)
        }
        #if !os(macOS) || FLUX_MAC_VLC
        guard let decoder = vlcPlayer, vlcActive, surface?.window != nil, decoder.hasVideoOut,
              let displayed = decoder.media?.statistics.displayedPictures, displayed > 0 else { return false }
        guard resumeSeekIssued, targetRange != nil else { return true }
        // Sample once the clock has landed, then wait for the next picture.
        let previous = displayedAtResume
        displayedAtResume = Int(displayed)
        return previous.map { Int(displayed) > $0 } ?? false
        #else
        return false
        #endif
    }

    private func checkOpeningPicture() {
        if let reference = versionReferenceDuration, durationSeconds.isFinite, durationSeconds > 0, let item = playingItem {
            versionReferenceDuration = nil
            // Provider metadata can group the same film with a different cut. Never apply
            // a bookmark to that timeline; keep the work's existing history untouched.
            if !OnDemandRecovery.compatibleDuration(reference, durationSeconds) {
                history.record(id: "version:" + item.id, seconds: 0, duration: durationSeconds)
                persistHistory()
                pendingResume = nil
                resumeSeekIssued = false
            } else if rewindAfterDurationCheck {
                rewindHistory(progressID(for: item))
                persistHistory()
            }
            rewindAfterDurationCheck = false
        }
        if pictureDeadline == nil { pictureDeadline = Date().addingTimeInterval(Self.longestWithoutPicture) }
        guard hasOpeningPicture() else { return }
        if let target = pendingResume, !resumeSeekIssued {
            guard seekable, durationSeconds > target else { return }
            resumeSeekIssued = true
            pictureDeadline = Date().addingTimeInterval(Double(activeSettings.timeout))
            if engine == .native {
                let time = CMTime(seconds: target, preferredTimescale: 600)
                player.seek(to: time, toleranceBefore: .zero, toleranceAfter: .zero)
            } else {
                #if !os(macOS) || FLUX_MAC_VLC
                seekVLC(to: target, fraction: target / durationSeconds)
                #endif
            }
            return
        }
        if pendingResume != nil { lastHistoryWrite = ProcessInfo.processInfo.systemUptime }
        pendingResume = nil
        pictureDeadline = nil
        // The item releases its output on replacement. Removing it while
        // video is rendering makes AVFoundation rebuild the active compositor.
        #if os(tvOS)
        if !watchesMovie { nativeResumeOutput = nil }
        #else
        nativeResumeOutput = nil
        #endif
        opening = false
    }

    /// True when another attempt was started.
    private func recoverMissingPicture() -> Bool {
        if playsLive { return recoverChannelPicture() }
        #if os(tvOS)
        if transportBuffer != nil, attempts.indices.contains(index), directTransportURL != attempts[index].url {
            directTransportURL = attempts[index].url
            startAttempt()
            return true
        }
        #endif
        if !opening, seekable, currentSeconds > 0 { pendingResume = currentSeconds }
        if engine == .native { appleHeardOnly = true }
        if engine == .vlc && activeSettings.hardware && !softwareVideoRetry {
            softwareVideoRetry = true
        } else {
            softwareVideoRetry = false
            index += 1
        }
        lastDiagnostic = pendingResume == nil ? "La piste audio joue mais le lecteur ne reçoit aucune image vidéo."
            : "Le lecteur ne reçoit aucune image vidéo au point de reprise."
        startAttempt()
        return true
    }

    /// A channel that plays without a picture. What its transport stream
    /// carries decides: without any video in it, no other engine and no other
    /// form will show one, and its sound goes on under a message.
    private func recoverChannelPicture() -> Bool {
        // Shown in its tile and not here: the passage from the one to the
        // other has failed, not the channel. It opens again with a new player.
        if adopted {
            cancelEngine()
            player = AVPlayer()
            startAttempt()
            return true
        }
        pictureMissed = true
        noteSetback(silent: false, transient: pictureSeen)
        if engine == .native { appleHeardOnly = true }
        let video = hasVideoTrack
        // Heard before without any video, and nothing is left that could show
        // one: its sound goes on as it is. It was cut, and opened once more.
        if audioOnlyFallback != nil, !video,
           !attempts.dropFirst(index + 1).contains(where: { $0.engine == .vlc || LiveStreamChoice.form(of: $0.url) != .ts }) {
            usingAudioOnlyFallback = true
            return false
        }
        if audioOnlyFallback == nil, attempts.indices.contains(index), !video { audioOnlyFallback = attempts[index] }
        lastDiagnostic = "La piste audio joue mais le lecteur ne reçoit aucune image vidéo."
        #if !os(macOS) || FLUX_MAC_VLC
        if carriesNoPicture {
            usingAudioOnlyFallback = true
            return false
        }
        if let arrival = transportBuffer?.arrival, attempts.indices.contains(index) {
            // A source labelled TS that is another container: VLC opens it itself.
            if !arrival.programme, directTransportURL != attempts[index].url {
                directTransportURL = attempts[index].url
                startAttempt()
                return true
            }
        }
        #endif
        if engine == .vlc && video && activeSettings.hardware && !softwareVideoRetry && !softwareTried {
            softwareTried = true
            softwareVideoRetry = true
        } else {
            softwareVideoRetry = false
            index += 1
        }
        startAttempt()
        return true
    }

    private func updateTime(current: Double, total: Double, canSeek: Bool = true, playing: Bool = false) {
        if playingItem?.kind == .live {
            updateLiveTime(current: current, playing: playing)
            return
        }
        currentSeconds = current.isFinite ? max(0, current) : 0
        durationSeconds = total.isFinite && total > 0 ? total : 0
        let newSeekable = canSeek && total.isFinite && total > 0
        if seekable != newSeekable { seekable = newSeekable }
        let newPosition = seekable && current.isFinite ? min(1, max(0, current / total)) : 0
        if abs(position - newPosition) >= 0.0001 || newPosition == 0 && position != 0 { progress.position = newPosition }
        let newElapsed = Self.timeLabel(current), newDuration = Self.timeLabel(total)
        if elapsed != newElapsed { progress.elapsed = newElapsed }
        if duration != newDuration { progress.duration = newDuration }
    }

    private var liveRetention: Double {
        activeSettings.liveBufferMinutes == 0 ? .infinity : Double(activeSettings.liveBufferMinutes) * 60
    }

    private func updateLiveTime(current: Double, playing: Bool) {
        var available: [ClosedRange<Double>] = []
        if engine == .native, let media = player.currentItem {
            available = media.seekableTimeRanges.compactMap { value in
                let range = value.timeRangeValue
                let start = range.start.seconds, end = range.end.seconds
                guard start.isFinite, end.isFinite, end > start else { return nil }
                // CMTimeRange excludes its end point.
                return start...max(start, end - 0.05)
            }.sorted { $0.lowerBound < $1.lowerBound }
        }
        #if !os(macOS) || FLUX_MAC_VLC
        var clock = current
        if let buffer = transportBuffer, let reader = transportReader {
            if transportClockBase == nil, playing, current.isFinite, current >= 0 { transportClockBase = current }
            clock = reader.startTime + max(0, current - (transportClockBase ?? current))
            liveWindow.useCapturedRange(buffer.available)
            if let deadline = transportCatchUpUntil, playing, let decoder = vlcPlayer,
               (decoder.media?.statistics.displayedPictures ?? 0) > 0 {
                let catchUp = !userPaused && liveWindow.end - clock > max(1.5, activeSettings.nativeBufferSeconds) && ProcessInfo.processInfo.systemUptime < deadline
                let rate: Float = catchUp ? 1.5 : 1
                if decoder.rate != rate { decoder.rate = rate }
                if !catchUp { transportCatchUpUntil = nil }
            }
        }
        // VLC's HLS position is relative to each playlist reload. It has no
        // absolute DVR timestamps, so use the captured reader or plain live TV.
        if transportBuffer == nil {
            liveWindow.update(current: requestedLiveTime ?? clock, available: available, uptime: ProcessInfo.processInfo.systemUptime, playing: playing, retention: liveRetention)
        }
        #else
        let clock = current
        liveWindow.update(current: requestedLiveTime ?? clock, available: available, uptime: ProcessInfo.processInfo.systemUptime, playing: playing, retention: liveRetention)
        #endif
        currentSeconds = clock.isFinite ? clock : 0
        publishLivePosition()
    }

    private func publishLivePosition() {
        durationSeconds = liveWindow.duration
        let enabled = durationSeconds >= LivePlaybackWindow.minimumHistory
        if seekable != enabled { seekable = enabled }
        let behind = enabled ? min(durationSeconds, max(0, liveWindow.end - (requestedLiveTime ?? currentSeconds))) : 0
        let fraction = enabled ? 1 - behind / durationSeconds : 0
        if abs(position - fraction) > 0.0001 { progress.position = fraction }
        let windowSeconds = enabled ? durationSeconds.rounded(.down) : 0
        if progress.liveWindowSeconds != windowSeconds { progress.liveWindowSeconds = windowSeconds }
        if progress.secondsBehindLive != behind.rounded() { progress.secondsBehindLive = behind.rounded() }
    }

    static func timeLabel(_ seconds: Double) -> String {
        guard seconds.isFinite, seconds >= 0, seconds < 1_000_000_000 else { return "–:––" }
        let s = Int(seconds)
        return s >= 3600 ? String(format: "%d:%02d:%02d", s / 3600, (s / 60) % 60, s % 60) : String(format: "%d:%02d", s / 60, s % 60)
    }

    /// What the key Lecture does now: it pauses what plays, and what waits for
    /// the network to play on. Named « Lecture » then, it took two presses.
    var pauses: Bool {
        if userPaused || heldVLC || endedItemID != nil { return false }
        guard !opening, playbackError == nil, playingItem != nil else { return isPlaying }
        return isPlaying || hasPlayed && (engine == .vlc || player.timeControlStatus != .paused)
    }

    func togglePause() {
        guard !opening, playbackError == nil else { return }
        #if !os(macOS)
        leftPlaying = false
        #endif
        // Read to its end, it begins again.
        if endedItemID != nil { seek(0); return }
        if engine == .native {
            // The system pauses a film by itself — a call, headphones taken
            // out, the app left for another: the first press starts it again.
            let stands = userPaused || player.timeControlStatus == .paused
            if !stands { userPaused = true; player.pause() } else { userPaused = false; player.play() }
        }
        #if !os(macOS) || FLUX_MAC_VLC
        if engine == .vlc, vlcActive, let vlcPlayer {
            if openingTransportReader {
                userPaused.toggle()
                pauseAfterTransportSeek = userPaused
                return
            }
            if !userPaused, !heldVLC { userPaused = true; vlcPlayer.pause() }
            else {
                userPaused = false; heldVLC = false
                if let floor = transportBuffer?.available?.lowerBound, currentSeconds < floor {
                    seekTransport(to: floor)
                } else { vlcPlayer.play() }
            }
        }
        #endif
    }

    func previewSeek(_ fraction: Double, briefly: Bool = false) {
        guard !playsLive, fraction.isFinite, durationSeconds.isFinite, durationSeconds > 0 else { return }
        let seconds = min(1, max(0, fraction)) * durationSeconds
        previewTask?.cancel()
        previewGenerator?.cancelAllCGImageGeneration()
        previewGenerator = nil
        previewDismiss?.cancel()
        previewGeneration = UUID()
        previewedAt = ProcessInfo.processInfo.systemUptime
        let request = previewGeneration
        let token = generation
        let sample = samples.min { abs($0.seconds - seconds) < abs($1.seconds - seconds) }
        let matching = sample.flatMap { abs($0.seconds - seconds) <= 1 ? $0 : nil }
        progress.seekPreview = matching ?? PlaybackSeekPreview(seconds: seconds, image: nil)
        if briefly {
            previewDismiss = Task { @MainActor [weak self] in
                do { try await Task.sleep(nanoseconds: 1_800_000_000) } catch { return }
                guard let self, self.previewGeneration == request else { return }
                self.dismissSeekPreview()
            }
        }
        guard engine == .native, let media = player.currentItem, matching == nil else { return }
        guard let asset = media.asset as? AVURLAsset, asset.url.isFileURL else {
            // Remote media only contributes pictures already decoded by the active player.
            if previewOutput == nil {
                let output = AVPlayerItemVideoOutput(pixelBufferAttributes: nil)
                media.add(output)
                previewOutput = output
            }
            return
        }
        previewTask = Task { @MainActor [weak self] in
            do { try await Task.sleep(nanoseconds: 160_000_000) } catch { return }
            guard let self, self.generation == token, self.previewGeneration == request else { return }
            let generator = AVAssetImageGenerator(asset: asset)
            generator.maximumSize = CGSize(width: 240, height: 135)
            generator.appliesPreferredTrackTransform = true
            generator.requestedTimeToleranceBefore = CMTime(seconds: 0.5, preferredTimescale: 600)
            generator.requestedTimeToleranceAfter = generator.requestedTimeToleranceBefore
            self.previewGenerator = generator
            guard let result = try? await generator.image(at: CMTime(seconds: seconds, preferredTimescale: 600)),
                  !Task.isCancelled, self.generation == token, self.previewGeneration == request,
                  abs(result.actualTime.seconds - seconds) <= 1 else { return }
            let preview = PlaybackSeekPreview(seconds: result.actualTime.seconds, image: result.image)
            self.keepSample(preview)
            self.progress.seekPreview = preview
        }
    }

    private func keepSample(_ preview: PlaybackSeekPreview) {
        if samples.count == 12 { samples.removeFirst() }
        samples.append(preview)
    }

    private func samplePlayingFrame(token: UUID) {
        guard let output = previewOutput, thumbnailTask == nil else { return }
        let uptime = ProcessInfo.processInfo.systemUptime
        // Pictures for who goes back and forth: nobody seeks any more after
        // that, and one was drawn every eight seconds until the end of the film.
        guard uptime - lastSampleUptime >= 8, uptime - previewedAt < 90 else { return }
        lastSampleUptime = uptime
        let at = player.currentTime()
        var actual = CMTime.invalid
        guard at.seconds.isFinite, output.hasNewPixelBuffer(forItemTime: at),
              let buffer = output.copyPixelBuffer(forItemTime: at, itemTimeForDisplay: &actual), actual.seconds.isFinite else { return }
        let seconds = actual.seconds
        let context = previewContext
        thumbnailTask = Task { @MainActor [weak self] in
            let image = await Task.detached(priority: .utility) {
                let frame = CIImage(cvPixelBuffer: buffer)
                let scale = min(1, 240 / max(1, frame.extent.width), 135 / max(1, frame.extent.height))
                let small = frame.transformed(by: CGAffineTransform(scaleX: scale, y: scale))
                return context.createCGImage(small, from: small.extent)
            }.value
            guard let self, self.generation == token else { return }
            if let image { self.keepSample(PlaybackSeekPreview(seconds: seconds, image: image)) }
            self.thumbnailTask = nil
        }
    }

    func dismissSeekPreview() {
        previewGenerator?.cancelAllCGImageGeneration()
        previewGenerator = nil
        previewTask?.cancel(); previewTask = nil
        previewDismiss?.cancel(); previewDismiss = nil
        previewGeneration = UUID()
        if progress.seekPreview != nil { progress.seekPreview = nil }
    }

    #if !os(macOS) || FLUX_MAC_VLC
    private func seekVLC(to seconds: Double, fraction: Double) {
        #if os(tvOS)
        // A provider's estimate of the file duration can change after opening.
        // Keep a bookmark in milliseconds on the HD, even with a bad duration.
        if watchesMovie, seconds >= 0, seconds * 1000 <= Double(Int32.max), durationSeconds > 0 {
            vlcPlayer?.time = VLCTime(number: NSNumber(value: (seconds * 1000).rounded()))
            return
        }
        #endif
        vlcPlayer?.position = .init(fraction)
    }
    #endif

    func seek(_ fraction: Double) {
        guard seekable, !opening, fraction.isFinite else { return }
        if playingItem?.kind == .live {
            guard let target = liveWindow.target(at: fraction) else { return }
            seekLive(to: target)
            return
        }
        let f = min(1, max(0, fraction))
        soughtAt = ProcessInfo.processInfo.systemUptime
        previewSeek(f, briefly: true)
        progress.position = f
        // Read to its end and taken back: it plays on from there, its position
        // is kept again, and what was to follow it is called off.
        let ended = endedItemID != nil
        if ended { endedItemID = nil; userPaused = false }
        if engine == .native, let total = player.currentItem?.duration.seconds, total.isFinite, total > 0 {
            player.seek(to: CMTime(seconds: total * f, preferredTimescale: 600))
            if ended { player.play() }
        }
        #if !os(macOS) || FLUX_MAC_VLC
        if engine == .vlc && vlcActive {
            if ended {
                // VLC has closed it: it is opened again there.
                let target = f * durationSeconds
                pendingResume = target >= 1 ? target : nil
                startAttempt()
            } else {
                vlcSought = (f * durationSeconds, ProcessInfo.processInfo.systemUptime + 4)
                seekVLC(to: f * durationSeconds, fraction: f)
            }
        }
        #endif
    }

    func seekLive(to seconds: Double, catchUp: Bool = false) {
        guard playingItem?.kind == .live, !opening, seconds.isFinite, let range = liveSeekRange else { return }
        let target = min(range.upperBound, max(range.lowerBound, seconds))
        soughtAt = ProcessInfo.processInfo.systemUptime
        liveSeekRevision &+= 1
        let revision = liveSeekRevision
        requestedLiveTime = target
        publishLivePosition()
        if engine == .native {
            player.seek(to: CMTime(seconds: target, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] _ in
                Task { @MainActor in
                    guard let self, self.liveSeekRevision == revision else { return }
                    self.requestedLiveTime = nil
                    let clock = self.player.currentTime().seconds
                    if clock.isFinite { self.currentSeconds = clock }
                    self.publishLivePosition()
                }
            }
        }
        #if !os(macOS) || FLUX_MAC_VLC
        if transportBuffer != nil { seekTransport(to: target, catchUp: catchUp) }
        #endif
    }

    func skip(seconds: Double) {
        guard seekable, durationSeconds > 0 else { return }
        if playingItem?.kind == .live {
            seekLive(to: (requestedLiveTime ?? currentSeconds) + seconds)
        } else {
            seek(position + seconds / durationSeconds)
        }
    }

    func goLive() {
        guard playingItem?.kind == .live, let range = liveSeekRange, !opening else { return }
        if userPaused { togglePause() }
        seekLive(to: range.upperBound, catchUp: true)
    }

    func setVolume(_ value: Double) {
        let clamped = min(1, max(0, value))
        if localVolume != clamped { localVolume = clamped }
        if muted { muted = false }
        applyVolume()
    }
    func adjustVolume(_ delta: Double) { setVolume(localVolume + delta) }

    func toggleMute() { muted.toggle(); applyVolume() }

    private func applyVolume() {
        player.volume = Float(localVolume); player.isMuted = muted || holdsSound
        // VLCKit imports audio as VLCAudio?. It can be nil before playback.
        #if !os(macOS) || FLUX_MAC_VLC
        if let audio = vlcPlayer?.audio {
            audio.volume = Int32((localVolume * 100).rounded())
            audio.isMuted = muted
        }
        #endif
    }

    /// Sample expensive decoder counters only while a report is requested, or before teardown.
    func diagnosticReport() -> PlaybackReport {
        // Before any stream, the last one of the day before.
        guard playingItem != nil else { return lastReport.openedAt == nil ? journal.reports.first ?? lastReport : lastReport }
        var report = (playbackError != nil || recoveringVOD) ? lastReport : PlaybackReport()
        report.engine = engine == .native ? .apple : .vlc
        report.live = playsLive
        if playbackError != nil { report.state = .failed }
        else if endedItemID != nil { report.state = .ended }
        else if recoveringVOD { report.state = .reconnecting }
        else if opening { report.state = .opening }
        else if userPaused { report.state = .paused }
        else if isPlaying { report.state = .playing }
        else { report.state = .idle }
        report.openedAt = sessionOpened
        // An error left on the screen is no longer a stream.
        if playbackError == nil || report.openSeconds == nil {
            report.openSeconds = Self.measured(ProcessInfo.processInfo.systemUptime - sessionStarted)
        }
        report.reconnects = reconnectCount
        #if os(tvOS)
        if watchesMovie { report.videoResyncs = videoResyncs }
        if !playsLive && activeSettings.enhanceVideo { report.videoEnhanced = enhanced }
        #endif
        report.freezes = stops.count
        report.frozenMS = Self.measured(stops.total * 1000)
        report.firstPictureMS = firstPictureMS
        if hasPlayed { report.positionSeconds = Self.measured(currentSeconds) }
        report.hardwareRequested = engine == .vlc ? activeSettings.hardware : nil
        // A radio has nothing but its sound: VLC must have shown a picture since.
        if appleHeardOnly, engine == .vlc, pictureShown { report.appleSoundOnly = true }
        if engine == .native, let media = player.currentItem {
            report.width = Self.measured(media.presentationSize.width, positive: true)
            report.height = Self.measured(media.presentationSize.height, positive: true)
            if let events = media.accessLog()?.events, let last = events.last {
                report.observedBitrate = Self.measured(last.observedBitrate, positive: true)
                // Every version of the stream has its own event, which counts its own.
                func sum(_ counts: [Int]) -> Int? { counts.contains { $0 >= 0 } ? counts.reduce(0) { $0 + max(0, $1) } : nil }
                report.droppedFrames = sum(events.map(\.numberOfDroppedVideoFrames))
                report.stalls = sum(events.map(\.numberOfStalls))
            }
            let at = player.currentTime()
            if let range = media.loadedTimeRanges.map(\.timeRangeValue).first(where: { $0.containsTime(at) }) {
                report.bufferMS = Self.measured((range.end.seconds - at.seconds) * 1000)
            }
        }
        #if !os(macOS) || FLUX_MAC_VLC
        let joins = earlier.joins + (transportBuffer?.arrival.joins ?? 0)
        if transportBuffer != nil || joins > 0 { report.joins = joins }
        if engine == .vlc, let decoder = vlcPlayer, vlcActive, let media = decoder.media {
            let counts = media.statistics
            report.displayedFrames = earlier.shown + max(0, Int(counts.displayedPictures))
            report.droppedFrames = earlier.lost + max(0, Int(counts.lostPictures))
            // VLC counts in bytes a microsecond.
            report.observedBitrate = Self.measured(Double(counts.demuxBitrate) * 8_000_000, positive: true)
            report.width = Self.measured(decoder.videoSize.width, positive: true)
            report.height = Self.measured(decoder.videoSize.height, positive: true)
            if let transportBuffer { report.bufferMS = Self.measured(transportBuffer.ahead * 1000) }
        }
        #endif
        #if !os(macOS)
        if !rates.isEmpty {
            let rate = rates.sorted()[rates.count / 2]
            report.frameRate = ((engine == .native ? StreamPolicy.usualRate(rate) ?? rate : rate) * 1000).rounded() / 1000
        }
        #endif
        #if os(tvOS)
        report.screenRate = screenBeat.rate
        #endif
        return report
    }

    private func keep(_ report: PlaybackReport) {
        guard journal.add(report) else { return }
        UserDefaults.standard.set(try? JSONEncoder().encode(journal), forKey: PlaybackJournal.storageKey)
    }

    private static func measured(_ value: Double, positive: Bool = false) -> Int? {
        guard value.isFinite, value >= 0, value < Double(Int.max), !positive || value > 0 else { return nil }
        return Int(value)
    }

    private func noteCut(_ id: String) {
        let now = Date()
        streamCuts[id] = StreamPolicy.kept((streamCuts[id] ?? []) + [now], now: now)
        // A few streams at most: the one cut longest ago is forgotten first.
        if streamCuts.count > 64,
           let oldest = streamCuts.min(by: { ($0.value.last ?? .distantPast) < ($1.value.last ?? .distantPast) })?.key {
            streamCuts.removeValue(forKey: oldest)
        }
    }

    private func noteReconnect() {
        reconnectCount += 1
        recentReconnects += 1
    }

    private func fail(token: UUID, reason: String, silent: Bool = false, transient: Bool = false) {
        guard generation == token, endedItemID == nil else { return }
        lastDiagnostic = reason
        if !playsLive, (!opening || recoveringVOD) {
            lastReport = diagnosticReport()
            if transient, let time = lastReliableTime,
               let delay = OnDemandRecovery.delay(attempt: recentReconnects, position: time.position, duration: time.duration,
                                                  paused: userPaused, enabled: activeSettings.reconnectOnDemand, limit: activeSettings.retries) {
                if let item = playingItem {
                    // Cut in its first seconds, it leaves the place it had.
                    if time.position >= 5 { record(time.position, of: time.duration, for: item) }
                    noteCut(item.id)
                }
                pendingResume = time.position
                noteReconnect()
                recoveringVOD = true
                cancelEngine()
                opening = true
                let retryToken = generation
                transition = Task { @MainActor [weak self] in
                    do { try await Task.sleep(nanoseconds: UInt64(delay * 1_000_000_000)) } catch { return }
                    guard let self, self.generation == retryToken else { return }
                    self.startAttempt()
                }
            } else {
                saveProgress()
                cancelEngine()
                recoveringVOD = false
                playbackError = reason
                attemptLabel = "Lecture interrompue"
            }
            return
        }
        // A stream that was playing and stopped: it opens again with more cache.
        if !opening, !silent, hasPlayed, let id = playingItem?.id {
            noteCut(id)
            lastReport = diagnosticReport()
        }
        #if !os(macOS) || FLUX_MAC_VLC
        if !silent, let buffer = transportBuffer, attempts.indices.contains(index),
           opening || (!userPaused && activeSettings.canReconnect(isLive: true, attempt: recentReconnects)) {
            // A source labelled TS can use another container or require VLC's HTTP access module.
            // One that played keeps the local reader, and the reserve that goes with it.
            if opening || !buffer.arrival.programme { directTransportURL = attempts[index].url }
            if !opening { noteReconnect(); openingStarted = Date() }
            startAttempt()
            return
        }
        #endif
        if opening, playsLive { noteSetback(silent: silent, transient: transient) }
        // Do not silently restart a movie after it was already playing.
        if opening {
            softwareVideoRetry = false
            index += 1
            startAttempt()
        } else if !userPaused && activeSettings.canReconnect(isLive: playingItem?.kind == .live, attempt: recentReconnects) {
            noteReconnect()
            openingStarted = Date()
            startAttempt()
        } else {
            saveProgress()
            cancelEngine()
            playbackError = reason
            attemptLabel = "Lecture interrompue"
        }
    }

    /// The HLS of this channel has not been shown by the player of Apple: what
    /// VLC shows after it is remembered with that.
    private func noteSetback(silent: Bool, transient: Bool) {
        guard engine == .native, appleSetback != .lasting, attempts.indices.contains(index),
              LiveStreamChoice.form(of: attempts[index].url) == .hls else { return }
        appleSetback = .init(silent: silent, status: player.currentItem?.errorLog()?.events.last?.errorStatusCode, transient: transient)
    }

    private func cancelEngine() {
        #if os(tvOS)
        enhanced = false
        nativeFilter = nil
        #endif
        // Another engine, or the same one again, publishes its tracks anew:
        // it is given what was chosen before, the choice of a moment ago included.
        audioMemoryApplied = false; subtitleMemoryApplied = false
        #if os(macOS)
        diagnosticTask?.cancel()
        diagnosticTask = nil
        #endif
        generation = UUID()
        dismissSeekPreview()
        thumbnailTask?.cancel(); thumbnailTask = nil
        previewOutput = nil
        samples.removeAll(keepingCapacity: true)
        monitor?.cancel(); monitor = nil
        transition?.cancel(); transition = nil
        observation = nil
        endObservation = nil; failureObservation = nil; stallObservation = nil; nativeStall = nil
        playerObservation = nil
        pictureCheck?.cancel(); pictureCheck = nil
        cancelNativeSelection()
        nativeResumeOutput = nil
        resumeSeekIssued = false
        displayedAtResume = nil
        pictureDeadline = nil
        pictureSeen = false
        if soundOnly { soundOnly = false }
        if starves { starves = false }
        heldVLC = false
        liveWindow.newAttempt()
        liveSeekRevision &+= 1
        requestedLiveTime = nil
        if progress.liveWindowSeconds != 0 { progress.liveWindowSeconds = 0 }
        if progress.secondsBehindLive != 0 { progress.secondsBehindLive = 0 }
        pendingVLCURL = nil
        player.pause(); player.replaceCurrentItem(with: nil)
        // Not before: what it was held for would be heard for an instant.
        holdsSound = false
        #if !os(macOS)
        rates = []; fileRate = nil
        #endif
        #if !os(macOS) || FLUX_MAC_VLC
        let cleanVLCStop = vlcActive || transportBuffer != nil
        earlier.joins += transportBuffer?.arrival.joins ?? 0
        if vlcActive, let counts = vlcPlayer?.media?.statistics {
            earlier.shown += max(0, Int(counts.displayedPictures)); earlier.lost += max(0, Int(counts.lostPictures))
        }
        transportSeekTask?.cancel(); transportSeekTask = nil
        transportReader?.close()
        transportBuffer?.stop()
        transportReader = nil; transportBuffer = nil
        transportClockBase = nil; pauseAfterTransportSeek = false; openingTransportReader = false
        vlcSought = nil
        if transportCatchUpUntil != nil { vlcPlayer?.rate = 1 }
        transportCatchUpUntil = nil
        retireVLC()
        if cleanVLCStop && !recoveryMode { UserDefaults.standard.removeObject(forKey: Self.recoveryKey) }
        #endif
        opening = false; isPlaying = false; seekable = false; progress.position = 0
        progress.elapsed = "0:00"; progress.duration = "–:––"; durationSeconds = 0; currentSeconds = 0; hasPlayed = false
        if !audioTracks.isEmpty { audioTracks = [] }
        if !subtitleTracks.isEmpty { subtitleTracks = [] }
        if !subtitlesCanBeOff { subtitlesCanBeOff = true }
    }

    #if os(macOS)
    var externalVLCVariants: [PlaybackVariant] { PlaybackPlan.variants(urls: urls) }

    /// Explicit hand-off; never put the authenticated URL in the shell, logs or preferences.
    func openExternalVLC(variantID: Int) {
        guard urls.indices.contains(variantID) else { return }
        let url = urls[variantID]
        guard let application=NSWorkspace.shared.urlForApplication(withBundleIdentifier:"org.videolan.vlc") else {
            playbackError="VLC n’est pas installé sur ce Mac. Installez le lecteur officiel VideoLAN pour les formats non pris en charge par Apple."
            return
        }
        saveProgress();cancelEngine()
        let token = generation
        let config=NSWorkspace.OpenConfiguration();config.activates=true
        NSWorkspace.shared.open([url],withApplicationAt:application,configuration:config) { [weak self] _, error in
            Task { @MainActor in
                guard let self, self.generation == token else { return }
                if error != nil {self.playbackError="Impossible d’ouvrir le flux dans VLC."}
                else {self.playbackError=nil;self.attemptLabel="Lecture confiée à VLC externe"}
            }
        }
    }
    #endif
    func stop() { stop(preservingTimer: false) }

    private func stop(preservingTimer: Bool) {
        if playingItem != nil { lastReport = diagnosticReport(); keep(lastReport) }
        if !preservingTimer { cancelSleepTimer() }
        recoveringVOD = false
        lastReliableTime = nil
        triedVersions = []
        versionReferenceDuration = nil
        rewindAfterDurationCheck = false
        #if os(macOS)
        accountDiagnostic = nil
        #endif
        saveProgress()
        pendingResume = nil
        endedItemID = nil
        cancelEngine()
        #if os(tvOS)
        releaseDisplay()
        #endif
        liveWindow = LivePlaybackWindow()
        playingItem = nil; playbackError = nil; attemptLabel = ""
        urls = []; attempts = []; index = 0; userPaused = false; preferredEngine = nil; askedEngine = nil; reconnectCount = 0; recentReconnects = 0
        blindURLs = []; silentURLs = []
        if openingNote != nil { openingNote = nil }
        trackCollection = nil; audioMemoryApplied = false; subtitleMemoryApplied = false
    }
}
