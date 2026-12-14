#if os(macOS) && FLUX_LIVE_PREVIEW_VLC_TESTING
import AppKit
import AVFoundation
import CoreVideo
import VLCKit

private enum PreviewVLCFailure: Error, CustomStringConvertible {
    case assertion(String)
    var description: String {switch self {case .assertion(let message):return message}}
}

/// The VLCKit preview fallback over a local MPEG-TS fixture and a fake local
/// provider: the stream the native reader is refused and VLCKit reads,
/// directly or after the short native wait. No provider account and no remote
/// stream is used; the 127.0.0.1 provider is stopped after the run. Selection,
/// timing, mute and decoder disposal are exercised.
@main private struct LiveTVPreviewVLCSmoke {
    @MainActor static func main() {
        let application=NSApplication.shared
        application.setActivationPolicy(.accessory)
        Task { @MainActor in
            do {
                guard CommandLine.arguments.count == 3, let guarded = URL(string: CommandLine.arguments[2]) else {
                    throw PreviewVLCFailure.assertion("Expected the local MPEG-TS fixture path and the guarded local provider URL.")
                }
                try await run(tsURL: URL(fileURLWithPath: CommandLine.arguments[1]), guarded: guarded)
                print("PASS: TV preview VLCKit fallback, direct .ts picture, refused-native handover, instant selection cut, mute, transfer and safe decoder release.")
                print("Local MPEG-TS fixture and fake 127.0.0.1 provider only; no remote IPTV stream was tested.")
                exit(0)
            } catch {
                fputs("FAIL: \(error)\n",stderr);exit(1)
            }
        }
        Task { @MainActor in
            try? await Task.sleep(nanoseconds:90_000_000_000)
            fputs("FAIL: TV preview VLC smoke exceeded its 90-second deadline.\n",stderr);exit(1)
        }
        application.run()
    }

    @MainActor private static func run(tsURL: URL, guarded: URL) async throws {
        // The fixture is served through a window so VLCKit has a real picture
        // surface, as the tile or the column provides it on tvOS and macOS.
        let window=NSWindow(contentRect:CGRect(x:60,y:60,width:320,height:180),styleMask:[.titled,.resizable],backing:.buffered,defer:false)
        window.orderFrontRegardless()
        defer {window.orderOut(nil)}
        let host=NSView(frame:NSRect(x:0,y:0,width:320,height:150))
        host.autoresizingMask=[.width,.height]
        window.contentView=host
        let output=VLCVideoView(frame:host.bounds)
        output.autoresizingMask=[.width,.height]
        host.addSubview(output)

        // Premise: the fixture is a bare MPEG-TS, the form of the Xtream
        // channels whose preview once stayed on the logo. On Apple TV the
        // native reader cannot read that form; on this bench the fake local
        // provider below refuses the native reader and serves VLCKit, which
        // is the same relation the fallback exists for.
        let sync=try Data(contentsOf:tsURL).prefix(188)
        try require(sync.count == 188 && sync[sync.startIndex] == 0x47,"The fixture is not an MPEG-TS packet chain.")

        let preview=LiveTVPreviewController()
        defer {preview.stop()}
        preview.attachVLCSurface(output)

        // A bare .ts address goes to VLCKit from the start and shows a real
        // picture: "EN DIRECT" over video, never over sound alone.
        preview.schedule(id:"direct",urls:[tsURL],delay:.one)
        try await eventually("The direct .ts preview did not reach its VLCKit decoder.") {preview.engine == .vlc}
        try require(preview.player == nil,"The direct .ts preview opened AVPlayer for a transport stream.")
        try await eventually("The direct .ts preview never showed a video picture.") {preview.phase == .playing}
        guard let decoder=preview.vlcPlayer else {throw PreviewVLCFailure.assertion("PLAYING without a VLCKit decoder.")}
        try require(decoder.hasVideoOut,"The VLCKit preview has no video output.")
        let firstPictures=decoder.media?.statistics.displayedPictures ?? 0
        try require(firstPictures > 0,"The VLCKit preview displayed no picture.")
        try await eventually("The VLCKit preview stopped advancing its pictures.") {
            (decoder.media?.statistics.displayedPictures ?? 0) > firstPictures
        }
        print("VLC .ts direct · \(firstPictures) pictures displayed, video output \(decoder.hasVideoOut).")

        // The preview starts muted and the sound command reaches VLCKit.
        try require(preview.isMuted,"The VLCKit preview did not start muted.")
        try require(decoder.audio?.isMuted == true,"The mute state did not reach the VLCKit decoder.")
        preview.toggleMuted()
        try require(!preview.isMuted && decoder.audio?.isMuted == false,"The sound command did not reach the VLCKit decoder.")
        preview.toggleMuted()
        try require(preview.isMuted && decoder.audio?.isMuted == true,"The mute command did not reach the VLCKit decoder.")

        // The full-size player cannot take a VLCKit decoder: it opens its own
        // session, and no decoder is transferred.
        try require(preview.takePlayingPlayer(for: "other") == nil,"A different channel received the VLCKit decoder.")
        try require(preview.takePlayingPlayer(for: "direct") == nil,"The VLCKit preview claimed a transfer it cannot make.")

        // A selection change cuts the connection at once: the retired decoder
        // stops without blocking the main thread, and the new channel plays.
        let retired=decoder
        let second=tsURL.deletingLastPathComponent().appendingPathComponent("second.ts")
        try FileManager.default.copyItem(at:tsURL,to:second)
        preview.schedule(id:"second",urls:[second],delay:.one)
        try require(preview.vlcPlayer == nil,"Changing selection left the VLCKit decoder connected.")
        try await eventually("The retired decoder was not stopped.") {retired.state == .stopped}
        try await eventually("The new selection did not reach its decoder.") {preview.engine == .vlc && preview.previewedItemID == "second"}
        try await eventually("The new selection never showed a video picture.") {preview.phase == .playing}
        print("VLC selection cut · the retired decoder stopped and the new channel plays.")

        // The address the native reader is refused falls over to VLCKit after
        // the short native wait. A refusal says nothing of the channel: the
        // full player still asks its native reader. An address its server does
        // not have is marked blind for it. The fake provider serves the same
        // transport stream to VLCKit only, as the channels that once stayed on
        // their logo.
        let missing=guarded.deletingLastPathComponent().appendingPathComponent("missing")
        preview.schedule(id:"missing",urls:[missing],delay:.one)
        try await eventually("The preview did not reach VLCKit after the native reader found nothing.") {
            preview.engine == .vlc && preview.phase == .playing
        }
        try require(preview.blindURLs(for:"missing").contains(missing),"The address the native reader could not show was not marked blind.")
        preview.schedule(id:"fallback",urls:[guarded],delay:.one)
        try await eventually("The fallback preview did not reach VLCKit after the native reader was refused.") {
            preview.engine == .vlc && preview.phase == .playing
        }
        try require(preview.blindURLs(for:"fallback").isEmpty,"An address refused for a moment was marked blind.")
        try require(preview.player == nil,"The fallback preview kept a native decoder beside VLCKit.")
        print("VLC refused-native handover · the stream fell over to VLCKit, and only a missing one was marked blind.")

        // The native reader still serves what it can read, and its decoder
        // transfers to the full player.
        let movie=tsURL.deletingLastPathComponent().appendingPathComponent("film.mp4")
        try await writeMovie(to:movie)
        preview.schedule(id:"native",urls:[movie],delay:.one)
        try await eventually("The native preview did not play its local film.") {preview.phase == .playing}
        try require(preview.engine == .native && preview.player != nil,"The local film did not stay with the native reader.")
        let nativePlayer=preview.player
        try require(preview.takePlayingPlayer(for:"native") === nativePlayer,"The native decoder could not transfer to the full player.")
        try require(preview.player == nil && preview.phase == .idle,"The transferred preview retained its decoder.")
        print("VLC native sanity · the local film played natively and transferred.")

        // Deinitializing the controller stops its VLCKit decoder at once.
        var disposable:LiveTVPreviewController?=LiveTVPreviewController()
        let secondOutput=VLCVideoView(frame:CGRect(x:0,y:0,width:160,height:90))
        secondOutput.autoresizingMask=[.width,.height]
        host.addSubview(secondOutput)
        disposable?.attachVLCSurface(secondOutput)
        disposable?.schedule(id:"deinit",urls:[tsURL],delay:.one)
        try await eventually("The disposable preview did not start its decoder.") {disposable?.vlcPlayer != nil}
        let abandoned=disposable?.vlcPlayer
        disposable=nil
        try await eventually("Deinitializing the controller left its VLCKit decoder running.") {abandoned?.state == .stopped}
        print("VLC deinit · the abandoned decoder was stopped.")
    }

    /// A short local film the native reader plays, so the fallback never
    /// takes a picture away from the reader that can read it.
    @MainActor private static func writeMovie(to url:URL) async throws {
        let width=160,height=90
        let writer=try AVAssetWriter(outputURL:url,fileType:.mp4)
        let input=AVAssetWriterInput(mediaType:.video,outputSettings:[AVVideoCodecKey:AVVideoCodecType.h264,AVVideoWidthKey:width,AVVideoHeightKey:height])
        let attributes:[String:Any]=[kCVPixelBufferPixelFormatTypeKey as String:kCVPixelFormatType_32ARGB,kCVPixelBufferWidthKey as String:width,kCVPixelBufferHeightKey as String:height,kCVPixelBufferCGImageCompatibilityKey as String:true,kCVPixelBufferCGBitmapContextCompatibilityKey as String:true]
        let adaptor=AVAssetWriterInputPixelBufferAdaptor(assetWriterInput:input,sourcePixelBufferAttributes:attributes)
        writer.add(input)
        try require(writer.startWriting(),"Cannot write the native fixture: \(writer.error?.localizedDescription ?? "unknown")")
        writer.startSession(atSourceTime:.zero)
        for frame in 0..<36 {
            while !input.isReadyForMoreMediaData {
                try require(writer.status == .writing,"Fixture writer failed.")
                try await Task.sleep(nanoseconds:10_000_000)
            }
            var buffer:CVPixelBuffer?
            CVPixelBufferCreate(kCFAllocatorDefault,width,height,kCVPixelFormatType_32ARGB,attributes as CFDictionary,&buffer)
            guard let buffer else {throw PreviewVLCFailure.assertion("Cannot allocate a fixture frame.")}
            CVPixelBufferLockBaseAddress(buffer,[])
            if let context=CGContext(data:CVPixelBufferGetBaseAddress(buffer),width:width,height:height,bitsPerComponent:8,bytesPerRow:CVPixelBufferGetBytesPerRow(buffer),space:CGColorSpaceCreateDeviceRGB(),bitmapInfo:CGImageAlphaInfo.noneSkipFirst.rawValue) {
                context.setFillColor(red:0.2,green:CGFloat(frame)/36,blue:0.6,alpha:1)
                context.fill(CGRect(x:0,y:0,width:CGFloat(width),height:CGFloat(height)))
            }
            CVPixelBufferUnlockBaseAddress(buffer,[])
            try require(adaptor.append(buffer,withPresentationTime:CMTime(value:Int64(frame),timescale:12)),"Cannot append the fixture frame.")
        }
        input.markAsFinished()
        await writer.finishWriting()
        try require(writer.status == .completed,"The fixture writer did not finish: \(writer.error?.localizedDescription ?? "unknown")")
    }

    private static func require(_ condition:Bool,_ message:String)throws {
        if !condition {throw PreviewVLCFailure.assertion(message)}
    }
    @MainActor private static func eventually(_ message:String,_ predicate:()->Bool)async throws {
        let deadline=Date().addingTimeInterval(12)
        while !predicate() {
            if Date()>deadline {throw PreviewVLCFailure.assertion(message)}
            try await Task.sleep(nanoseconds:50_000_000)
        }
    }
}
#endif