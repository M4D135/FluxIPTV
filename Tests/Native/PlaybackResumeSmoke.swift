#if FLUX_PLAYBACK_RESUME_SMOKE && (os(tvOS) || (os(macOS) && FLUX_MAC_VLC))
#if os(macOS)
import AppKit
typealias SmokeWindow = NSWindow
#else
import UIKit
typealias SmokeWindow = UIWindow
#endif
import AVFoundation
import CoreImage
import MediaToolbox
import SwiftUI
import VLCKit

// The real PlayerSurface is mounted in quiet mode. Its loading and error
// panels are hidden, so the smoke need not compile the catalogue's theme.
enum Desk {
    static func pt(_ value: CGFloat) -> CGFloat { value }
    static func font(_ style: Font.TextStyle) -> Font { .system(style) }
}
extension View {
    func fluxThemedMedia(radius: CGFloat) -> some View { self }
    func fluxWindow(radius: CGFloat) -> some View { self }
    func deskKey(prominent: Bool) -> some View { self }
}

private struct SmokeFailure: Error, CustomStringConvertible {
    let description: String
    init(_ message: String) { description = message }
}

private extension SmokeWindow {
    func mountPlayback(_ playback: PlaybackController) {
        let surface = PlayerSurface(playback: playback, quiet: true)
        #if os(macOS)
        contentView = NSHostingView(rootView: surface)
        #else
        rootViewController = UIHostingController(rootView: surface)
        #endif
    }

    func unmountPlayback() {
        #if os(macOS)
        contentView = nil
        #else
        rootViewController = UIViewController()
        #endif
    }
}

#if os(macOS)
@MainActor private final class FullScreenProbe: NSObject, NSWindowDelegate {
    private(set) var inFullScreen = false
    func windowDidEnterFullScreen(_ notification: Notification) { inFullScreen = true }
    func windowDidExitFullScreen(_ notification: Notification) { inFullScreen = false }
}

#endif

// VLCKit 3's stop calls libvlc_media_player_stop_async. Only that command
// crosses the queue; the controller's state and UI stay on the main actor.
private final class LateVLCStop: Operation, @unchecked Sendable {
    private let decoder: VLCMediaPlayer
    init(_ decoder: VLCMediaPlayer) { self.decoder = decoder }
    override func main() { decoder.stop() }
}

// This logger exists only in the local-fixture executable. Keep the video
// output's errors, without enabling VLC's verbose stream/network logging.
#if os(macOS)
private final class VideoOutputDiagnostics: NSObject, VLCLogging {
    var level: VLCLogLevel = .error
    private let lock = NSLock()
    private var recorded = Set<String>()

    func handleMessage(_ message: String, logLevel level: VLCLogLevel, context: VLCLogContext?) {
        guard level == .error else { return }
        let lower = message.lowercased()
        let module = context?.module.lowercased() ?? "unknown"
        let object = context?.objectType.lowercased() ?? "unknown"
        guard [lower, module, object].contains(where: { text in
            ["video output", "vout", "opengl", "gl context", "pixel format", "macosx"].contains { text.contains($0) }
        }) else { return }
        let redacted = message.replacingOccurrences(of: #"\b[a-zA-Z][a-zA-Z0-9+.-]*://\S+"#,
                                                    with: "<URL>", options: .regularExpression)
        let diagnostic = "TRACE VLC video-error module=\(module) object=\(object) message=\(redacted)"
        if lock.withLock({ recorded.insert(diagnostic).inserted }) { print(diagnostic) }
    }
}

#endif

private final class AudioEvidence: @unchecked Sendable {
    private let lock = NSLock()
    private var count = 0
    var blocks: Int { lock.withLock { count } }

    @MainActor private static let attached = NSMapTable<AVPlayerItem, AudioEvidence>.weakToStrongObjects()

    @MainActor static func observing(_ item: AVPlayerItem) throws -> AudioEvidence {
        guard let track = item.tracks.first(where: { $0.isEnabled && $0.assetTrack?.mediaType == .audio })?.assetTrack
        else { throw SmokeFailure("The native audio track is missing or disabled") }
        if let evidence = attached.object(forKey: item) { return evidence }
        // Replacing an active AVPlayerItem's audio mix can restart its timebase.
        // Observe an item once, including across fullscreen transitions.
        let evidence = AudioEvidence()
        try evidence.attach(to: item, track: track)
        attached.setObject(evidence, forKey: item)
        return evidence
    }

    private func attach(to item: AVPlayerItem, track: AVAssetTrack) throws {
        let retained = Unmanaged.passRetained(self)
        var callbacks = MTAudioProcessingTapCallbacks(
            version: kMTAudioProcessingTapCallbacksVersion_0, clientInfo: retained.toOpaque(),
            init: { _, info, storage in storage.pointee = info }, finalize: { tap in
                Unmanaged<AudioEvidence>.fromOpaque(MTAudioProcessingTapGetStorage(tap)).release()
            }, prepare: nil, unprepare: nil, process: { tap, requested, _, buffers, produced, flags in
                guard MTAudioProcessingTapGetSourceAudio(tap, requested, buffers, flags, nil, produced) == noErr,
                      produced.pointee > 0 else { return }
                let hasSound = UnsafeMutableAudioBufferListPointer(buffers).contains { buffer in
                    guard let data = buffer.mData else { return false }
                    return UnsafeRawBufferPointer(start: data, count: min(128, Int(buffer.mDataByteSize))).contains { $0 != 0 }
                }
                if hasSound {
                    let evidence = Unmanaged<AudioEvidence>.fromOpaque(MTAudioProcessingTapGetStorage(tap)).takeUnretainedValue()
                    evidence.lock.withLock { evidence.count += 1 }
                }
            })
        var tap: MTAudioProcessingTap?
        let status = MTAudioProcessingTapCreate(nil, &callbacks, kMTAudioProcessingTapCreationFlag_PreEffects, &tap)
        guard status == noErr, let tap else {
            retained.release()
            throw SmokeFailure("Cannot observe native PCM audio (OSStatus \(status))")
        }
        let input = AVMutableAudioMixInputParameters(track: track)
        input.audioTapProcessor = tap
        let mix = AVMutableAudioMix()
        mix.inputParameters = [input]
        item.audioMix = mix
    }
}

#if os(macOS)
@main
#endif
enum PlaybackResumeSmoke {
    #if os(macOS)
    @MainActor static func main() {
        // Preserve the timing of native diagnostics when CI captures stdout.
        setbuf(stdout, nil)
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        DispatchQueue.global().asyncAfter(deadline: .now() + 240) {
            fputs("Playback resume smoke exceeded four minutes.\n", stderr)
            exit(1)
        }
        Task { @MainActor in
            do { try await run(); exit(0) }
            catch { fputs("FAIL: \(error)\n", stderr); exit(1) }
        }
        app.run()
    }

    #endif

    // The checked-in trailer provides the moving picture. Add a generated tone
    // using Apple's media frameworks so a clean checkout needs no media encoder.
    static func writeMedia(video: URL, to movie: URL) async throws {
        let tone = movie.deletingLastPathComponent().appendingPathComponent("tone.caf")
        let format = AVAudioFormat(standardFormatWithSampleRate: 8_000, channels: 1)!
        let block = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 8_000)!
        block.frameLength = block.frameCapacity
        for n in 0..<Int(block.frameLength) { block.floatChannelData![0][n] = Float(sin(Double(n) * 2 * .pi * 440 / 8_000)) * 0.25 }
        do {
            let audio = try AVAudioFile(forWriting: tone, settings: format.settings)
            for _ in 0..<110 { try audio.write(from: block) }
        }
        let composition = AVMutableComposition()
        let range = CMTimeRange(start: .zero, duration: CMTime(value: 110, timescale: 1))
        for (url, type) in [(video, AVMediaType.video), (tone, .audio)] {
            let asset = AVURLAsset(url: url)
            guard let source = try await asset.loadTracks(withMediaType: type).first,
                  let target = composition.addMutableTrack(withMediaType: type, preferredTrackID: kCMPersistentTrackID_Invalid)
            else { throw SmokeFailure("Missing \(type.rawValue) fixture track") }
            try target.insertTimeRange(range, of: source, at: .zero)
        }
        guard let export = AVAssetExportSession(asset: composition, presetName: AVAssetExportPresetPassthrough)
        else { throw SmokeFailure("Cannot create the local test movie") }
        export.outputURL = movie
        export.outputFileType = .mov
        export.shouldOptimizeForNetworkUse = true
        await export.export()
        guard export.status == .completed else { throw export.error ?? SmokeFailure("Media export failed") }
    }

    @MainActor private static func wait(_ message: String, seconds: Double = 35,
                                       playback: PlaybackController? = nil, until predicate: () -> Bool) async throws {
        let deadline = ProcessInfo.processInfo.systemUptime + seconds
        var previousState: String?
        var lastTrace = -Double.infinity
        while true {
            let done = predicate()
            if let playback, let trace = playbackTrace(playback) {
                let now = ProcessInfo.processInfo.systemUptime
                if done || trace.state != previousState || now - lastTrace >= 1 {
                    print(trace.message)
                    previousState = trace.state
                    lastTrace = now
                }
            }
            if done { return }
            guard ProcessInfo.processInfo.systemUptime < deadline else { throw SmokeFailure(message) }
            try await Task.sleep(nanoseconds: 60_000_000)
        }
    }

    @MainActor private static func playbackTrace(_ controller: PlaybackController) -> (state: String, message: String)? {
        guard controller.engine == .vlc else { return nil }
        let fields = Mirror(reflecting: controller).children
        let generation = (fields.first(where: { $0.label == "generation" })?.value as? UUID)?.uuidString.prefix(8) ?? "unknown"
        let seekIssued = fields.first(where: { $0.label == "resumeSeekIssued" })?.value as? Bool ?? false
        let bookmark = fields.first(where: { $0.label == "pendingResume" })?.value as? Double
        let software = fields.first(where: { $0.label == "softwareVideoRetry" })?.value as? Bool ?? false
        let surface = fields.first(where: { $0.label == "surface" })?.value as? PlatformVideoView
        let decoder = vlcDecoder(controller)
        let output = decoder?.drawable as? PlatformVideoView
        let state = decoder.map { String($0.state.rawValue) } ?? "absent"
        let hasVideo = decoder?.hasVideoOut == true
        let playing = decoder?.isPlaying == true
        // VLCKit 3 does not initialize its statistics result before input opens.
        let stats = playing ? decoder?.media?.statistics : nil
        let displayed = stats.map { String($0.displayedPictures) } ?? "unavailable"
        let decodedVideo = stats.map { String($0.decodedVideo) } ?? "unavailable"
        let decodedAudio = stats.map { String($0.decodedAudio) } ?? "unavailable"
        let clock = (decoder?.time.value?.doubleValue ?? -1000) / 1000
        let length = (decoder?.media?.length.value?.doubleValue ?? -1000) / 1000
        let surfaceMounted = surface?.window != nil
        let outputMounted = output?.window != nil
        let phase = "gen=\(generation) state=\(state) opening=\(controller.opening) playing=\(playing) software=\(software) seekIssued=\(seekIssued) hasVideoOut=\(hasVideo) surfaceMounted=\(surfaceMounted) outputMounted=\(outputMounted) error=\(controller.playbackError != nil)"
        let stateKey = "\(phase) picture=\((stats?.displayedPictures ?? 0) > 0) video=\((stats?.decodedVideo ?? 0) > 0) audio=\((stats?.decodedAudio ?? 0) > 0)"
        let message = "TRACE VLC \(phase) clock=\(clock) duration=\(length) seekable=\(decoder?.isSeekable == true) bookmark=\(bookmark.map { String($0) } ?? "none") displayed=\(displayed) decodedVideo=\(decodedVideo) decodedAudio=\(decodedAudio) surface=\(surface.map { String(describing: $0.bounds) } ?? "none") output=\(output.map { String(describing: $0.bounds) } ?? "none")"
        return (stateKey, message)
    }

    #if os(macOS)
    @MainActor private static func checkVideoOutputEnvironment(_ window: NSWindow) {
        // Match modules/video_output/macosx.m in the bundled libVLC 79128878.
        // This is a diagnostic probe, not an alternate renderer or a skip gate.
        // NSOpenGL.h defines NSOpenGLPFAWindow as 80. Swift hides that obsolete
        // symbol, so retain its exact ABI value used by the bundled Obj-C code.
        let windowAttribute: NSOpenGLPixelFormatAttribute = 80
        let attributes: [NSOpenGLPixelFormatAttribute] = [
            UInt32(NSOpenGLPFADoubleBuffer), UInt32(NSOpenGLPFAAccelerated), UInt32(NSOpenGLPFANoRecovery),
            UInt32(NSOpenGLPFAColorSize), 24, UInt32(NSOpenGLPFAAlphaSize), 8,
            UInt32(NSOpenGLPFADepthSize), 24, windowAttribute, UInt32(NSOpenGLPFAAllowOfflineRenderers), 0
        ]
        let format = NSOpenGLPixelFormat(attributes: attributes)
        let context = format.flatMap { NSOpenGLContext(format: $0, share: nil) }
        context?.makeCurrentContext()
        let current = context != nil && NSOpenGLContext.current === context
        NSOpenGLContext.clearCurrentContext()
        print("TRACE OpenGL accelerated=\(CGDisplayUsesOpenGLAcceleration(CGMainDisplayID())) pixelFormat=\(format != nil) context=\(context != nil) makeCurrent=\(current) screens=\(NSScreen.screens.count) windowVisible=\(window.isVisible)")
    }

    #endif

    @MainActor private static func checkAV(_ controller: PlaybackController, expected: Double) async throws {
        guard let item = controller.player.currentItem else { throw SmokeFailure("The native item is missing") }
        let audio = try AudioEvidence.observing(item)
        let startingBlocks = audio.blocks
        let output: AVPlayerItemVideoOutput
        if let attached = item.outputs.compactMap({ $0 as? AVPlayerItemVideoOutput }).first { output = attached }
        else { output = AVPlayerItemVideoOutput(pixelBufferAttributes: nil); item.add(output) }
        let context = CIContext()
        var samples = Set<Data>()
        var timestamps: [Double] = []
        var lastFrameTime: Double?
        var verified = false
        defer {
            if !verified {
                print("AV output clock=\(controller.player.currentTime().seconds) first=\(timestamps.first.map { String($0) } ?? "none") lastFrame=\(lastFrameTime.map { String($0) } ?? "none") distinct=\(samples.count) audio=\(audio.blocks - startingBlocks) layerReady=\(controller.pictureLayer?.isReadyForDisplay == true)")
            }
        }
        try await wait("AVPlayer did not render distinct pictures near \(expected) s", seconds: 10) {
            let time = output.itemTime(forHostTime: CACurrentMediaTime())
            guard output.hasNewPixelBuffer(forItemTime: time) else { return false }
            var stamp = CMTime.invalid
            guard let frame = output.copyPixelBuffer(forItemTime: time, itemTimeForDisplay: &stamp) else { return false }
            #if os(tvOS)
            if let size = item.videoComposition?.renderSize {
                guard CVPixelBufferGetWidth(frame) == Int(size.width),
                      CVPixelBufferGetHeight(frame) == Int(size.height) else { return false }
            }
            #endif
            lastFrameTime = stamp.seconds
            guard abs(stamp.seconds - time.seconds) < 0.5,
                  stamp.seconds >= expected - 1, stamp.seconds <= expected + 10,
                  controller.pictureLayer?.isReadyForDisplay == true else { return false }
            let image = CIImage(cvPixelBuffer: frame)
            let sample = image.transformed(by: CGAffineTransform(scaleX: 16 / image.extent.width, y: 12 / image.extent.height))
            var pixels = [UInt8](repeating: 0, count: 16 * 12 * 4)
            context.render(sample, toBitmap: &pixels, rowBytes: 64, bounds: CGRect(x: 0, y: 0, width: 16, height: 12),
                           format: .RGBA8, colorSpace: CGColorSpaceCreateDeviceRGB())
            samples.insert(Data(pixels))
            timestamps.append(stamp.seconds)
            return samples.count >= 3 && timestamps.last! > timestamps.first! && audio.blocks > startingBlocks
        }
        verified = true
        print(String(format: "AVPlayer %.3f–%.3f s, %d distinct frames, %d non-silent PCM blocks",
                     timestamps.first!, timestamps.last!, samples.count, audio.blocks - startingBlocks))
    }

    @MainActor private static func vlcDecoder(_ controller: PlaybackController) -> VLCMediaPlayer? {
        Mirror(reflecting: controller).children.first(where: { $0.label == "vlcPlayer" })?.value as? VLCMediaPlayer
    }

    #if os(tvOS)
    /// Keep a known ASS cue on screen long enough for an independent device
    /// screenshot. Selecting a track alone does not demonstrate glyph rendering.
    @MainActor private static func showSubtitleFixture(_ playback: PlaybackController) async throws {
        guard let decoder = vlcDecoder(playback) else { throw SmokeFailure("Missing VLC decoder for subtitle fixture") }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".ass")
        defer { try? FileManager.default.removeItem(at: url) }
        let subtitle = """
        [Script Info]
        ScriptType: v4.00+
        PlayResX: 640
        PlayResY: 360
        [V4+ Styles]
        Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
        Style: Default,Helvetica,34,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,3,0,2,10,10,32,1
        [Events]
        Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
        Dialogue: 0,0:00:00.00,0:01:49.00,Default,,0,0,0,,FLUX SUBTITLE 742
        """
        try subtitle.write(to: url, atomically: true, encoding: .utf8)
        guard decoder.addPlaybackSlave(url, type: .subtitle, enforce: true) == 0 else {
            throw SmokeFailure("Could not load the ASS subtitle fixture")
        }
        try await wait("VLC did not select the subtitle track", seconds: 10, playback: playback) {
            decoder.textTracks.contains(where: { $0.isSelected })
        }
        print("CAPTURE SUBTITLE: FLUX SUBTITLE 742")
        try await Task.sleep(nanoseconds: 20_000_000_000)
    }
    #endif

    @MainActor private static func checkVLC(_ controller: PlaybackController, expected: Double) async throws {
        // VLCKit keeps the actual decoder private to the app. Inspect its public
        // output statistics without adding test accessors to the shipping controller.
        guard let decoder = vlcDecoder(controller),
              let media = decoder.media else { throw SmokeFailure("Cannot observe the active VLC decoder") }
        let initial = media.statistics
        try await wait("VLC audio or displayed-picture counters did not advance at \(expected) s", seconds: 10, playback: controller) {
            let current = (decoder.time.value?.doubleValue ?? -1000) / 1000
            let stats = media.statistics
            return current >= expected - 1 && current <= expected + 10 && decoder.hasVideoOut &&
                stats.displayedPictures >= initial.displayedPictures + 4 && stats.decodedAudio > initial.decodedAudio
        }
        let stats = media.statistics
        print("VLC \((decoder.time.value?.doubleValue ?? 0) / 1000) s, pictures \(initial.displayedPictures)→\(stats.displayedPictures), audio \(initial.decodedAudio)→\(stats.decodedAudio)")
    }

    #if os(tvOS)
    #if FLUX_HLS_SMOKE
    @MainActor static func checkAdaptiveVideo(_ url: URL, window: SmokeWindow) async throws {
        let channel = IPTVItem(id: "quality-hls", sourceID: UUID(), name: "Adaptive",
                               group: "Fixture", logoURL: nil, kind: .live, directURL: url, xtreamStreamID: nil, fileExtension: "m3u8")
        let tile = LiveTVPreviewController()
        defer { tile.stop() }
        tile.schedule(id: channel.id, urls: [url], delay: .one)
        try await wait("Preview did not play 720p", seconds: 15) {
            tile.phase == .playing && tile.player?.currentItem?.presentationSize.height == 720
        }
        guard let preview = tile.takePlayingPlayer(for: channel.id), let media = preview.currentItem,
              tile.player == nil, media.preferredMaximumResolution == CGSize(width: 1280, height: 720),
              media.preferredPeakBitRate == 2_000_000 else {
            throw SmokeFailure("Could not transfer the preview")
        }
        print("HLS tile size=\(media.presentationSize) maximum=\(media.preferredMaximumResolution) peak=\(media.preferredPeakBitRate)")
        let playback = PlaybackController()
        var settings = playback.settings
        settings.engine = .native
        settings.bitrateMbps = 0
        playback.saveSettings(settings, restart: false)
        window.mountPlayback(playback)
        defer { playback.stop(); window.unmountPlayback() }
        let start = ProcessInfo.processInfo.systemUptime
        playback.play(channel, urls: [url], preview: preview)
        guard media.preferredPeakBitRate == 0,
              media.preferredMaximumResolution == FluxDeviceClass.current.fullScreenVideoSize else {
            throw SmokeFailure("Full-screen playback kept preview limits")
        }
        #if compiler(>=6.2)
        if #available(tvOS 26.0, *), preview.networkResourcePriority != .high {
            throw SmokeFailure("Preview retained its network priority")
        }
        #endif
        print("HLS full screen=\(UIScreen.main.nativeBounds.size) maximum=\(media.preferredMaximumResolution) peak=\(media.preferredPeakBitRate)")
        let target = Bundle.main.url(forResource: "hls-2160", withExtension: "m3u8") == nil ? 1080 : 2160
        let output = AVPlayerItemVideoOutput(pixelBufferAttributes: nil)
        media.add(output)
        defer { media.remove(output) }
        var previousHeight = 0
        try await wait("No decoded \(target)p frames after the preview", seconds: 17, playback: playback) {
            let time = output.itemTime(forHostTime: CACurrentMediaTime())
            guard output.hasNewPixelBuffer(forItemTime: time),
                  let frame = output.copyPixelBuffer(forItemTime: time, itemTimeForDisplay: nil) else { return false }
            let h = CVPixelBufferGetHeight(frame)
            if h != previousHeight {
                print("HLS check decoded=\(CVPixelBufferGetWidth(frame))x\(h) presentation=\(media.presentationSize) elapsed=\(ProcessInfo.processInfo.systemUptime - start)")
                previousHeight = h
            }
            return playback.isPlaying && h == target && playback.diagnosticReport().height == target
        }
        guard playback.player === preview, playback.player.currentItem === media else {
            throw SmokeFailure("Changed player or lost the media item")
        }
        print("HLS check 720p → \(target)p in \(ProcessInfo.processInfo.systemUptime - start) s, same player and item")
        playback.stop()
        settings.bitrateMbps = 2
        playback.saveSettings(settings, restart: false)
        playback.play(channel, urls: [url])
        try await wait("Manual bitrate cap lost when opening directly", seconds: 15, playback: playback) {
            guard let direct = playback.player.currentItem else { return false }
            return direct !== media && direct.preferredPeakBitRate == 2_000_000 &&
                direct.preferredMaximumResolution == FluxDeviceClass.current.fullScreenVideoSize &&
                direct.currentTime().seconds > 2 && direct.presentationSize.height == 720
        }
        print("PASS: HLS \(target)p after a 720p preview, 720p with explicit 2 Mbit/s budget")
    }
    #endif

    @MainActor static func checkFullHDVideo(_ url: URL, window: SmokeWindow) async throws {
        let asset = AVURLAsset(url: url)
        guard let video = try await asset.loadTracks(withMediaType: .video).first,
              let sourceAudio = try await asset.loadTracks(withMediaType: .audio).first else {
            throw SmokeFailure("The Full HD qualification needs both video and audio tracks.")
        }
        let size = try await video.load(.naturalSize)
        let fps = try await video.load(.nominalFrameRate)
        let descriptions = try await sourceAudio.load(.formatDescriptions)
        guard size == CGSize(width: 1920, height: 1080), abs(fps - 50) < 0.1,
              let description = descriptions.first, let format = CMAudioFormatDescriptionGetStreamBasicDescription(description),
              format.pointee.mFormatID == kAudioFormatMPEG4AAC, format.pointee.mChannelsPerFrame == 2,
              format.pointee.mSampleRate == 48_000 else { throw SmokeFailure("Unexpected qualification media format.") }
        print("FULLHD source 1920x1080 50 fps, AAC stereo 48000 Hz")
        for engine in [PlaybackSettings.Engine.native, .vlc] {
            let item = IPTVItem(id: "quality-" + engine.rawValue, sourceID: UUID(), name: "Full HD",
                                group: "Fixture", logoURL: nil, kind: .movie, directURL: url, xtreamStreamID: nil, fileExtension: "mp4")
            let playback = PlaybackController()
            var settings = playback.settings
            settings.engine = engine
            settings.enhanceVideo = true
            playback.saveSettings(settings, restart: false)
            window.mountPlayback(playback)
            defer { playback.stop(); window.unmountPlayback() }
            playback.play(item, urls: [url], fromBeginning: true)
            try await wait("Full HD did not start on the requested decoder", playback: playback) {
                playback.engine == engine.preferred && playback.isPlaying && !playback.opening
            }
            if engine == .native {
                try await checkAV(playback, expected: 0)
                guard let item = playback.player.currentItem else { throw SmokeFailure("Missing AVPlayerItem") }
                try await wait("Full HD native video stopped advancing", seconds: 28, playback: playback) {
                    item.currentTime().seconds >= 16
                }
                try await checkAV(playback, expected: 16)
                guard item.presentationSize == size else { throw SmokeFailure("Unexpected AVPlayer presentation size") }
                let events = item.accessLog()?.events ?? []
                let lost = events.map(\.numberOfDroppedVideoFrames).filter { $0 >= 0 }
                let stalls = events.map(\.numberOfStalls).filter { $0 >= 0 }
                print("FULLHD AVPlayer size=\(item.presentationSize) seconds=\(item.currentTime().seconds) "
                      + "dropped=\(lost.isEmpty ? "unavailable" : String(lost.reduce(0, +))) "
                      + "stalls=\(stalls.isEmpty ? "unavailable" : String(stalls.reduce(0, +)))")
            } else {
                try await checkVLC(playback, expected: 0)
                guard let decoder = vlcDecoder(playback), let media = decoder.media else { throw SmokeFailure("Missing VLC media") }
                try await wait("Full HD VLC video stopped advancing", seconds: 28, playback: playback) {
                    (decoder.time.value?.doubleValue ?? 0) >= 16_000
                }
                try await checkVLC(playback, expected: 16)
                let stats = media.statistics
                guard decoder.videoSize == size else { throw SmokeFailure("Unexpected VLC presentation size: " + String(describing: decoder.videoSize)) }
                print("FULLHD VLC size=\(decoder.videoSize) seconds=\((decoder.time.value?.doubleValue ?? 0) / 1000) "
                      + "decoded=\(stats.decodedVideo) displayed=\(stats.displayedPictures) lost=\(stats.lostPictures) "
                      + "decodedAudio=\(stats.decodedAudio) playedAudio=\(stats.playedAudioBuffers) lostAudio=\(stats.lostAudioBuffers)")
            }
            let report = playback.diagnosticReport()
            print("FULLHD freezes=\(report.freezes ?? 0) resyncs=\(report.videoResyncs ?? 0)")
            guard report.videoResyncs ?? 0 == 0, report.videoEnhanced == false else {
                throw SmokeFailure("Unexpected resync or SD processing of Full HD video")
            }
        }
        print("PASS: Full HD 1080p50 with sound (AVPlayer + VLC)")
    }
    #endif

    @MainActor private static func checkSessionRecovery(_ engine: PlaybackSettings.Engine, mediaURL: URL, window: SmokeWindow) async throws {
        let id = "recovery-\(engine.rawValue)"
        let resumed = IPTVItem(id: id, sourceID: UUID(), name: id, group: "Integration", logoURL: nil,
                               kind: .movie, directURL: mediaURL, xtreamStreamID: nil, fileExtension: "mov")
        var history = ViewingHistory()
        history.record(id: id, seconds: 64, duration: 110)
        UserDefaults.standard.set(try JSONEncoder().encode(history), forKey: "fluxiptv.history.v1")
        let playback = PlaybackController()
        playback.setVolume(0)
        var settings = playback.settings
        settings.engine = engine
        playback.saveSettings(settings, restart: false)
        defer { playback.stop(); window.unmountPlayback() }

        // Keep the controller, but leave and re-enter its actual SwiftUI surface,
        // as returning to a fiche and opening another title does in the app.
        func mount() {
            window.unmountPlayback()
            window.mountPlayback(playback)
        }
        mount()
        playback.play(resumed, urls: [mediaURL])
        try await wait("The resumed movie never issued its seek", playback: playback) {
            let issued = Mirror(reflecting: playback).children.first(where: { $0.label == "resumeSeekIssued" })?.value as? Bool
            return issued == true || playback.playbackError != nil
        }
        guard playback.opening, playback.playbackError == nil else {
            throw SmokeFailure(playback.playbackError ?? "The resume was not interrupted while opening")
        }
        // Model two commands queued by the old sessions. The queue holds their
        // actual targets until the next film is playing, even on a fast Mac.
        let lateStops = OperationQueue()
        lateStops.isSuspended = true
        defer { lateStops.isSuspended = false }
        func queueStop() throws {
            guard let decoder = vlcDecoder(playback) else { throw SmokeFailure("Missing VLC target for a late stop") }
            lateStops.addOperation(LateVLCStop(decoder))
        }
        if engine == .vlc { try queueStop() }
        playback.stop()
        window.unmountPlayback()

        // A real HTTP failure, while trying the same saved bookmark. This tests
        // item/session recovery; it does not pretend to force AVPlayer.status.failed.
        let missingURL = mediaURL.deletingLastPathComponent().appendingPathComponent("missing-resume.mov")
        mount()
        playback.play(resumed, urls: [missingURL])
        if engine == .vlc {
            try await wait("Missing-media attempt did not start its VLC decoder", playback: playback) {
                vlcDecoder(playback) != nil || playback.playbackError != nil
            }
            try queueStop()
        }
        try await wait("The missing resumed media did not report a playback error", playback: playback) {
            return playback.playbackError != nil
        }
        guard !playback.opening, !playback.isPlaying, playback.playingItem?.id == id else {
            throw SmokeFailure("Failed resumed media left an active opening session")
        }
        print("\(engine.rawValue) · interrupted resume, then real missing-media error")

        if engine == .native {
            let alternative = IPTVItem(id: "qa-alternative", sourceID: resumed.sourceID, name: "Version HD", group: "Integration", logoURL: nil,
                                       kind: .movie, directURL: mediaURL, xtreamStreamID: nil, fileExtension: "mov")
            let unrelated = IPTVItem(id: "other-source", sourceID: UUID(), name: "Version HD", group: "Integration", logoURL: nil,
                                     kind: .movie, directURL: mediaURL, xtreamStreamID: nil, fileExtension: "mov")
            playback.historyIDForItem = { $0.id == alternative.id ? id : $0.id }
            playback.fallbackOptions = { _ in [resumed, alternative, unrelated] }
            playback.fallbackURLs = { item in item.id == alternative.id ? [mediaURL] : [] }
            guard playback.availableFallbacks.map(\.id) == [alternative.id] else { throw SmokeFailure("Fallback list crossed source or repeated the failed version") }
            playback.playFallback(unrelated.id)
            guard playback.playingItem?.id == id else { throw SmokeFailure("An unrelated version was opened") }
            playback.playFallback(alternative.id)
            try await wait("Explicit alternative did not resume the same work", playback: playback) {
                !playback.opening && playback.isPlaying && playback.playingItem?.id == alternative.id
            }
            try await checkAV(playback, expected: 64)
            playback.stop()
            playback.historyIDForItem = { $0.id }
            playback.fallbackOptions = { _ in [] }
            print("AVPlayer · explicit equivalent version and its actual frames at the shared bookmark")

            let channel = IPTVItem(id: "qa-live", sourceID: resumed.sourceID, name: "Chaîne", group: "TV", logoURL: nil,
                                   kind: .live, directURL: mediaURL, xtreamStreamID: nil, fileExtension: "mov",
                                   catchup: IPTVCatchup(kind: .template, days: 1, mode: "append", template: "?utc={utc}"))
            let now = Date()
            let show = EPGProgramme(channelID: "qa", title: "Programme passé", start: now.addingTimeInterval(-3600),
                                    end: now.addingTimeInterval(-1800))
            guard let replay = CatchupPlayback.item(channel: channel, programme: show, liveURL: mediaURL, now: now),
                  let address = replay.directURL else { throw SmokeFailure("Local archive fixture did not resolve") }
            playback.play(replay, urls: [address])
            try await wait("Archive fixture never played", playback: playback) {
                playback.isPlaying && !playback.opening && playback.playingItem?.id == replay.id
            }
            try await checkAV(playback, expected: 0)
            playback.replayChannel = { $0 == replay ? channel : nil }
            playback.fallbackURLs = { $0 == channel ? [mediaURL] : [] }
            playback.returnToLive()
            try await wait("Return to the archive's live channel did not open", playback: playback) {
                playback.playingItem?.id == channel.id && playback.isPlaying && !playback.opening
            }
            playback.stop()
            playback.replayChannel = { _ in nil }
            playback.fallbackURLs = { _ in [] }
            print("AVPlayer · supplier-template replay using loopback fixture, distinct media and return to live")
        }

        #if os(macOS)
        let windowProbe = FullScreenProbe()
        window.delegate = windowProbe
        defer { window.delegate = nil }
        #endif
        for kind in [IPTVMediaKind.movie, .series, .live] {
            let nextID = "\(id)-next-\(kind.rawValue)"
            let next = IPTVItem(id: nextID, sourceID: UUID(), name: nextID, group: "Integration", logoURL: nil,
                                kind: kind, directURL: mediaURL, xtreamStreamID: nil, fileExtension: "mov",
                                seasonNumber: kind == .series ? 1 : nil, episodeNumber: kind == .series ? 2 : nil)
            mount()
            playback.play(next, urls: [mediaURL])
            try await wait("A later \(kind.rawValue) stayed black after the failed resume", playback: playback) {
                !playback.opening && (playback.isPlaying || playback.playbackError != nil)
            }
            guard playback.playbackError == nil, playback.engine == engine.preferred, playback.playingItem?.id == nextID else {
                throw SmokeFailure(playback.playbackError ?? "Recovery changed the engine or selected media")
            }
            func decoderTime() -> Double {
                if engine == .native { return playback.player.currentTime().seconds }
                return (vlcDecoder(playback)?.time.value?.doubleValue ?? .nan) / 1000
            }
            // Record the start before AppKit takes the focus and animates the window. An
            // episode can be past ten seconds by the time the fullscreen picture is probed.
            let initialTime = decoderTime()
            guard initialTime.isFinite, initialTime >= -1, initialTime < 10 else {
                throw SmokeFailure("A fresh \(kind.rawValue) began at \(initialTime) s after the prior title")
            }
            if engine == .vlc, kind == .movie {
                lateStops.isSuspended = false
                try await wait("Late VLC stop commands did not finish") { lateStops.operationCount == 0 }
                print("VLC · delivered late stop to both retired decoders during the next film")
            }
            if engine == .native, kind == .movie {
                // A transport failure delivered by AVFoundation is reproducible with its
                // documented notification. The reopened asset, seek and frames are real.
                playback.seek(0.35)
                try await wait("VOD never reached the interruption bookmark", playback: playback) {
                    playback.isPlaying && playback.position > 0.34
                }
                try await Task.sleep(nanoseconds: 900_000_000)
                guard let interrupted = playback.player.currentItem else { throw SmokeFailure("Missing native item") }
                let previousTime = interrupted.currentTime().seconds
                let lost = NSError(domain: NSURLErrorDomain, code: NSURLErrorNetworkConnectionLost)
                NotificationCenter.default.post(name: AVPlayerItem.failedToPlayToEndTimeNotification, object: interrupted,
                                                userInfo: [AVPlayerItemFailedToPlayToEndTimeErrorKey: lost])
                try await wait("Interrupted VOD did not resume on a new item", playback: playback) {
                    playback.reconnectCount == 1 && !playback.opening && playback.isPlaying &&
                        playback.player.currentItem !== interrupted && playback.player.currentTime().seconds >= previousTime - 2
                }
                let report = playback.diagnosticReport()
                guard report.engine == .apple, report.reconnects == 1, report.firstPictureMS != nil,
                      report.width != nil, !report.json().contains(mediaURL.absoluteString) else { throw SmokeFailure("Missing or unsafe native diagnostic") }
                NotificationCenter.default.post(name: AVPlayerItem.didPlayToEndTimeNotification, object: interrupted)
                try await Task.sleep(nanoseconds: 120_000_000)
                guard playback.endedItemID == nil else { throw SmokeFailure("A retired VOD ended the new item") }
                print("AVPlayer · transport notification, reopened movie, bookmark, measured report and stale-end rejection")
            }
            func checkRecoveredOutput() async throws {
                let clock = decoderTime()
                guard clock.isFinite else { throw SmokeFailure("No decoder clock to verify \(kind.rawValue)") }
                if engine == .native { try await checkAV(playback, expected: max(0, clock)) }
                else { try await checkVLC(playback, expected: max(0, clock)) }
            }
            #if os(macOS)
            // No window gets the focus while the screen is locked:
            // FLUX_RESUME_SKIP_FULL_SCREEN=1 leaves that step out.
            if kind == .series, ProcessInfo.processInfo.environment["FLUX_RESUME_SKIP_FULL_SCREEN"] == nil {
                if engine == .native, let item = playback.player.currentItem {
                    _ = try AudioEvidence.observing(item)
                }
                // ContentView's cinema command operates on the app's key
                // window. A background accessory window can ignore the toggle.
                window.makeKeyAndOrderFront(nil)
                NSApp.activate(ignoringOtherApps: true)
                try await wait("Episode window did not receive focus for full screen") { window.isKeyWindow }
                window.toggleFullScreen(nil)
                try await wait("Episode window never entered full screen") { windowProbe.inFullScreen }
                try await checkRecoveredOutput()
                print("\(engine.rawValue) · episode has pictures and audio in full screen")
                window.toggleFullScreen(nil)
                try await wait("Episode window never returned from full screen") { !windowProbe.inFullScreen }
            }
            #endif
            try await checkRecoveredOutput()
            print("\(engine.rawValue) · recovered \(kind.rawValue) has new pictures and audio")
            if engine == .native, kind == .movie {
                // The remote preview reads the existing decoder output. Its label is tied
                // to the captured frame's timestamp, even when the slider moves rapidly.
                try await wait("No cached native thumbnail during seek", seconds: 14, playback: playback) {
                    playback.previewSeek(playback.position)
                    return playback.progress.seekPreview?.image != nil
                }
                playback.previewSeek(0.9)
                guard playback.progress.seekPreview?.image == nil else { throw SmokeFailure("Wrong-time thumbnail survived a seek") }
                playback.dismissSeekPreview()
                print("AVPlayer · cached thumbnail at the sampled time, no image at another position")
            }
            if engine == .native, kind == .series, let media = playback.player.currentItem {
                playback.setSleepEpisodes(1)
                NotificationCenter.default.post(name: AVPlayerItem.didPlayToEndTimeNotification, object: media)
                NotificationCenter.default.post(name: AVPlayerItem.didPlayToEndTimeNotification, object: media)
                try await wait("End-of-episode timer did not stop the decoder", playback: playback) { playback.sleepStopID != nil }
                guard playback.endedItemID == nil, !playback.sleepTimer.isActive, playback.playingItem == nil else {
                    throw SmokeFailure("Sleep timer allowed auto-next or kept a decoder")
                }
                print("AVPlayer · episode timer stopped on repeated end notification without auto-next")
            }
            playback.stop()
            window.unmountPlayback()
        }
        if engine == .vlc {
            // A VOD candidate carrying only audio must go through the real
            // missing-picture watchdog before the next video variant can open.
            mount()
            let audioOnly = mediaURL.deletingLastPathComponent().appendingPathComponent("tone.caf")
            playback.play(resumed, urls: [audioOnly, mediaURL])
            for software in [false, true] {
                try await wait("VLC did not decode the audio-only candidate (software=\(software))", playback: playback) {
                    let retry = Mirror(reflecting: playback).children.first { $0.label == "softwareVideoRetry" }?.value as? Bool
                    guard retry == software, let decoder = vlcDecoder(playback), decoder.isPlaying else { return false }
                    // Mobile VLC can report a video output on audio-only input.
                    guard let stats = decoder.media?.statistics else { return false }
                    return stats.decodedVideo == 0 && stats.displayedPictures == 0 && stats.decodedAudio > 0
                }
            }
            try await wait("VLC did not recover from the audio-only variant", playback: playback) {
                !playback.opening && (playback.isPlaying || playback.playbackError != nil)
            }
            guard playback.playbackError == nil, playback.engine == .vlc else {
                throw SmokeFailure(playback.playbackError ?? "VLC recovery changed engine")
            }
            try await checkVLC(playback, expected: 64)
            print("VLC · hardware and software attempts without picture, resumed on the next video variant")
        }
    }

    private static func checkLiveTimeline() throws {
        var window = LivePlaybackWindow()
        // The channel was joined at 100 on a playlist with a long provider DVR.
        window.update(current: 100, available: [0...120], uptime: 1, playing: true)
        window.update(current: 142, available: [76...148], uptime: 43, playing: true)
        guard window.start == 100, window.end == 142 else { throw SmokeFailure("DVR predates joining the channel") }
        window.update(current: 112, available: [82...154], uptime: 49, playing: true)
        guard window.start == 100, window.end == 148 else { throw SmokeFailure("Rewinding moved the live edge") }
        window.update(current: 130, available: [123...135, 160...183], uptime: 52, playing: true)
        guard window.duration < LivePlaybackWindow.minimumHistory, window.end == 135 else {
            throw SmokeFailure("Short or discontinuous media should not advertise rewind")
        }
        window.newAttempt()
        window.update(current: 78, available: [5...90], uptime: 55, playing: true)
        guard window.duration == 0 else { throw SmokeFailure("A new decoder advertised previous history") }
    }

    private static func checkRetention(_ fixture: URL) throws {
        let bytes = try Data(contentsOf: fixture)
        let capacity = bytes.count / 2
        let buffer = LiveTransportBuffer(capacity: capacity, retention: 600)
        defer { buffer.stop() }
        for start in stride(from: 0, to: bytes.count, by: 1_093) {
            buffer.append(bytes[start..<min(start + 1_093, bytes.count)])
        }
        guard let range = buffer.available, range.lowerBound > 0, range.upperBound > range.lowerBound,
              buffer.reader(at: 0).startTime == range.lowerBound else {
            throw SmokeFailure("A keyframe outside the retained TS bytes was still seekable")
        }
        print("TS retained \(range) s after \(bytes.count) bytes in a \(capacity)-byte ring")
    }

    #if os(macOS)
    @MainActor private static func checkNetworkOutage(server: URL, folder: URL, window: SmokeWindow) async throws {
        let domain = Bundle.main.bundleIdentifier!
        UserDefaults.standard.removePersistentDomain(forName: domain)
        defer { UserDefaults.standard.removePersistentDomain(forName: domain) }
        let stream = server.appendingPathComponent("outage.m3u8")
        let fixture = IPTVItem(id: "qa-outage", sourceID: UUID(), name: "VOD locale", group: "Fixture", logoURL: nil,
                               kind: .movie, directURL: stream, xtreamStreamID: nil, fileExtension: "m3u8")
        let playback = PlaybackController()
        var settings = PlaybackSettings(cacheMS: 500, timeout: 20, stallTimeout: 5, retries: 2)
        settings.engine = .native
        settings.nativeWait = false
        playback.setVolume(0)
        playback.saveSettings(settings, restart: false)
        playback.clearHistory()
        window.mountPlayback(playback)
        defer { playback.stop(); window.unmountPlayback() }
        playback.play(fixture, urls: [stream])
        try await wait("HLS did not play its first available segments", seconds: 45, playback: playback) {
            playback.isPlaying && !playback.opening && playback.player.currentTime().seconds > 1
        }
        try Data().write(to: folder.appendingPathComponent("armed"), options: .atomic)
        try await wait("No bounded reconnect after the server withheld HLS segments", seconds: 65, playback: playback) {
            FileManager.default.fileExists(atPath: folder.appendingPathComponent("cut").path) && playback.reconnectCount > 0
        }
        let bookmark = playback.history.entries[fixture.id]?.seconds ?? 0
        guard bookmark > 0 else { throw SmokeFailure("Outage lost the last reliable bookmark") }
        try Data().write(to: folder.appendingPathComponent("restored"), options: .atomic)
        try await wait("Restored HLS endpoint did not resume beyond the outage", seconds: 40, playback: playback) {
            playback.isPlaying && !playback.opening && playback.player.currentTime().seconds > max(13, bookmark)
        }
        let report = playback.diagnosticReport()
        guard report.reconnects > 0, report.reconnects <= settings.retries, playback.endedItemID == nil else {
            throw SmokeFailure("Outage used an invalid retry budget or reported a normal end")
        }
        print("PASS: real loopback HLS 503 outage, saved bookmark \(Int(bookmark)) s, resumed \(Int(playback.player.currentTime().seconds)) s, reconnects \(report.reconnects)")
    }

    @MainActor private static func run() async throws {
        let args = CommandLine.arguments
        guard args.count == 5 || (args.count == 7 && args[5] == "--engine"),
              let mediaURL = URL(string: args[3]) else { throw SmokeFailure("Invalid smoke fixture arguments") }
        let selection = args.count == 7 ? args[6] : "all"
        let engines: [PlaybackSettings.Engine]
        switch selection {
        case "all": engines = [.native, .vlc]
        case "native": engines = [.native]
        case "vlc": engines = [.vlc]
        default: throw SmokeFailure("Expected --engine all, native or vlc")
        }
        let window = NSWindow(contentRect: CGRect(x: 60, y: 60, width: 320, height: 180), styleMask: [.titled, .resizable], backing: .buffered, defer: false)
        window.collectionBehavior = [.fullScreenPrimary]
        window.orderFrontRegardless()
        defer { window.orderOut(nil) }

        if ProcessInfo.processInfo.environment["FLUX_RESUME_OUTAGE"] == "1" {
            try await checkNetworkOutage(server: mediaURL.deletingLastPathComponent(),
                                         folder: URL(fileURLWithPath: args[2]).deletingLastPathComponent(), window: window)
            return
        }
        try await writeMedia(video: URL(fileURLWithPath: args[1]), to: URL(fileURLWithPath: args[2]))
        try await run(engines: engines, mediaURL: mediaURL, transport: URL(fileURLWithPath: args[4]), window: window)
    }
    #endif

    @MainActor static func run(engines: [PlaybackSettings.Engine], mediaURL: URL, transport: URL, window: SmokeWindow) async throws {
        let scope = engines.map(\.title).joined(separator: " + ")
        let filtersOnly = ProcessInfo.processInfo.arguments.contains("--filters-only")
        print("Playback resume and recovery scope: \(scope)")
        try checkLiveTimeline()
        if engines.contains(.vlc) { try checkRetention(transport) }
        let defaults = UserDefaults.standard
        let domain = Bundle.main.bundleIdentifier!
        defaults.removePersistentDomain(forName: domain)
        defer { defaults.removePersistentDomain(forName: domain) }

        // Seed ordinary persisted history before constructing each fresh controller.
        // A previously completed title can be in the middle of a second viewing.
        for engine in engines {
            #if os(macOS)
            if engine == .vlc {
                checkVideoOutputEnvironment(window)
                VLCLibrary.shared().loggers = [VideoOutputDiagnostics()]
            }
            #endif
            for kind in [IPTVMediaKind.movie, .series] where !filtersOnly || kind == .movie {
                let id = "smoke-\(engine.rawValue)-\(kind.rawValue)"
                let item = IPTVItem(id: id, sourceID: UUID(), name: id, group: "Integration", logoURL: nil,
                                    kind: kind, directURL: mediaURL, xtreamStreamID: nil, fileExtension: "mov", isSeriesCollection: false,
                                    seasonNumber: kind == .series ? 1 : nil, episodeNumber: kind == .series ? 2 : nil)
                var history = ViewingHistory()
                history.record(id: id, seconds: 109, duration: 110)
                history.record(id: id, seconds: 64, duration: 110)
                UserDefaults.standard.set(try JSONEncoder().encode(history), forKey: "fluxiptv.history.v1")
                let playback = PlaybackController()
                playback.setVolume(0)
                var settings = playback.settings
                settings.engine = engine
                #if os(tvOS)
                settings.enhanceVideo = kind == .movie && (filtersOnly || ProcessInfo.processInfo.arguments.contains("--enhance-video"))
                #endif
                playback.saveSettings(settings, restart: false)
                window.mountPlayback(playback)
                defer { playback.stop() }
                for fromBeginning in [false, true] {
                    print("\(kind.rawValue) · \(engine.rawValue) · \(fromBeginning ? "restart" : "resume")")
                    playback.play(item, urls: [mediaURL], fromBeginning: fromBeginning)
                    if fromBeginning { playback.retry(preferred: engine.preferred) }
                    try await wait("Playback did not open", playback: playback) { !playback.opening && (playback.isPlaying || playback.playbackError != nil) }
                    guard playback.playbackError == nil, playback.engine == engine.preferred, playback.history.entries[id]?.completed == true
                    else { throw SmokeFailure(playback.playbackError ?? "Engine or watched state changed") }
                    if engine == .native { try await checkAV(playback, expected: fromBeginning ? 0 : 64) }
                    else { try await checkVLC(playback, expected: fromBeginning ? 0 : 64) }
                    #if os(tvOS)
                    if kind == .movie && !fromBeginning {
                        guard playback.canResyncVideo == (FluxDeviceClass.current == .appleTVHD) else {
                            throw SmokeFailure("Unexpected availability of manual resync")
                        }
                        if playback.canResyncVideo {
                            playback.resyncVideo()
                            if engine == .native { try await checkAV(playback, expected: 64) }
                            else { try await checkVLC(playback, expected: 64) }
                            guard playback.diagnosticReport().videoResyncs == 1,
                                  playback.diagnosticReport().videoEnhanced != true else {
                                throw SmokeFailure("Manual resync did not restore the original video")
                            }
                            print("PASS: resync at the bookmark on " + engine.rawValue)
                        }
                    }
                    if settings.enhanceVideo {
                        let report = playback.diagnosticReport()
                        print("SD \(engine.rawValue) thermal=\(ProcessInfo.processInfo.thermalState.rawValue) active=\(report.videoEnhanced == true) presentation=\(playback.player.currentItem?.presentationSize ?? .zero) resyncs=\(report.videoResyncs ?? 0)")
                    }
                    if settings.enhanceVideo && fromBeginning {
                        if engine == .native {
                            guard playback.player.currentItem?.videoComposition?.renderSize == CGSize(width: 320, height: 180)
                            else { throw SmokeFailure("The SD test movie was not scaled 2×") }
                        } else {
                            try await wait("VLC did not enable the SD filter", seconds: 12, playback: playback) {
                                vlcDecoder(playback)?.adjustFilter.isEnabled == true
                            }
                            try await checkVLC(playback, expected: 5)
                        }
                        guard playback.diagnosticReport().videoEnhanced == true,
                              playback.diagnosticReport().videoResyncs ?? 0 == 0 else {
                            throw SmokeFailure("Unexpected recovery while filtering healthy video")
                        }
                        print("PASS: enhancement on " + engine.rawValue)
                    }
                    if engine == .vlc && kind == .movie && fromBeginning &&
                        ProcessInfo.processInfo.arguments.contains("--subtitle-capture") {
                        try await showSubtitleFixture(playback)
                    }
                    #endif
                    playback.stop()
                }
            }
            if !filtersOnly { try await checkSessionRecovery(engine, mediaURL: mediaURL, window: window) }
        }
        if filtersOnly { print("PASS: movie filters and resume (\(scope))"); return }
        print("PASS: playback resume and recovery (\(scope))")
    }
}
#endif
