#if os(macOS) && FLUX_CATALOG_UI_TESTING
import AppKit
import AVFoundation
import CoreGraphics
import CoreText
import Darwin
import Foundation
import ImageIO
import QuartzCore
import SwiftUI
import UniformTypeIdentifiers
import WebKit

/// Measures actual production views without contributing accessibility/input.
struct CatalogDetailBoxFrameProbe: View {
    var body: some View { CatalogDetailControlFrameProbe(identifier: "media-detail-box") }
}

struct CatalogDetailControlFrameProbe: NSViewRepresentable {
    let identifier: String
    var selected = false
    var spokenText = ""
    var disabled = false
    func makeNSView(context: Context) -> CatalogDetailControlProbeView {
        let view = CatalogDetailControlProbeView(frame: .zero)
        view.controlIdentifier = identifier
        view.selectedControl = selected
        view.spokenText = spokenText
        view.disabledControl = disabled
        view.setAccessibilityElement(false)
        return view
    }
    func updateNSView(_ view: CatalogDetailControlProbeView, context: Context) {
        view.controlIdentifier = identifier
        view.selectedControl = selected
        view.spokenText = spokenText
        view.disabledControl = disabled
    }
    func sizeThatFits(_ proposal: ProposedViewSize, nsView: CatalogDetailControlProbeView, context: Context) -> CGSize? {
        guard let width = proposal.width, let height = proposal.height else { return nil }
        return CGSize(width: width, height: height)
    }
}

final class CatalogDetailControlProbeView: NSView {
    var controlIdentifier = ""
    var selectedControl = false
    var spokenText = ""
    var disabledControl = false
    override var acceptsFirstResponder: Bool { false }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

/// A local run can keep its windows off every display and leave the user's
/// foreground application alone. Hosted runs keep the activated, visible window.
private final class CatalogCaptureWindow: NSWindow {
    var staysOffscreen = false
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect {
        staysOffscreen ? frameRect : super.constrainFrameRect(frameRect, to: screen)
    }
}

/// An evening on a television, as Réglages › Diagnostic tells it: a channel whose server cuts on a
/// screen left at 60 Hz, another one without a fault, then a film.
private enum JournalFixture {
    static var data: Data {
        func report(_ hour: Double, _ seconds: Int, _ size: (Int, Int), rate: Double, screen: Int) -> PlaybackReport {
            var report = PlaybackReport()
            report.engine = .vlc; report.state = .playing; report.live = true
            report.openedAt = Date(timeIntervalSinceNow: -hour * 3600); report.openSeconds = seconds
            report.firstPictureMS = 2300; report.width = size.0; report.height = size.1
            report.frameRate = rate; report.screenRate = screen; report.observedBitrate = 5_640_000; report.bufferMS = 2950
            report.displayedFrames = Int(Double(seconds) * rate); report.droppedFrames = 12
            report.joins = 0; report.freezes = 0; report.frozenMS = 0
            return report
        }
        var film = report(5, 6480, (1920, 1080), rate: 23.976, screen: 60)
        film.engine = .apple; film.live = false; film.joins = nil; film.displayedFrames = nil
        var cut = report(0.3, 754, (1920, 1080), rate: 25, screen: 60)
        cut.joins = 3; cut.freezes = 2; cut.frozenMS = 14_200; cut.reconnects = 1
        var journal = PlaybackJournal()
        for report in [film, report(2, 3120, (1280, 720), rate: 50, screen: 50), cut] { journal.add(report) }
        return (try? JSONEncoder().encode(journal)) ?? Data()
    }
}

private enum CatalogCaptureOptions {
    static let environment = ProcessInfo.processInfo.environment
    /// FLUX_CATALOG_UI_BACKGROUND=1: no activation, off-screen windows, and no
    /// scenario that needs the key window's native focus.
    static let background = environment["FLUX_CATALOG_UI_BACKGROUND"] == "1"
    /// FLUX_CATALOG_UI_ONLY=catalog-tv.png,movie-detail.png keeps those captures.
    static let only: Set<String>? = environment["FLUX_CATALOG_UI_ONLY"].map {
        Set($0.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty })
    }
    /// FLUX_CATALOG_UI_SIZE=1728x1040 overrides the 1440 × 900 capture window.
    static let size: CGSize = {
        let parts = (environment["FLUX_CATALOG_UI_SIZE"] ?? "").lowercased().split(separator: "x").compactMap { Double($0) }
        guard parts.count == 2, parts[0] >= 860, parts[1] >= 540 else { return CGSize(width: 1440, height: 900) }
        return CGSize(width: parts[0], height: parts[1])
    }()
    static func window(title: String) -> CatalogCaptureWindow {
        let origin = background ? CGPoint(x: -12_000, y: -12_000) : CGPoint(x: 30, y: 30)
        let window = CatalogCaptureWindow(contentRect: CGRect(origin: origin, size: size),
                                          styleMask: [.titled], backing: .buffered, defer: false)
        window.staysOffscreen = background
        window.isReleasedWhenClosed = false
        window.title = title
        window.appearance = NSAppearance(named: .darkAqua)
        if background { window.setFrameOrigin(origin) }
        return window
    }
    static func show(_ window: NSWindow) {
        if background {
            let origin = window.frame.origin
            window.orderFrontRegardless()
            // Ordering a window in may bring it back to a display.
            window.setFrameOrigin(origin)
        } else { window.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true) }
    }
    /// FLUX_CATALOG_UI_GALLERY=1 adds the dock themes and positions.
    static let gallery = environment["FLUX_CATALOG_UI_GALLERY"] == "1"
    /// FLUX_CATALOG_UI_SCALE=1 stores point-sized images for a quick local look.
    static let nominalScale = environment["FLUX_CATALOG_UI_SCALE"] == "1"

    private typealias WindowImageFunction = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
    /// A process may read its own window from the WindowServer without the
    /// Screen Recording permission, including glass and materials that a view
    /// cache cannot draw. The entry point left the Swift SDK; resolve it at run
    /// time and fall back to the other capture paths when it is missing.
    @MainActor static func ownWindowImage(_ window: NSWindow) -> CGImage? {
        guard window.windowNumber > 0,
              let symbol = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage") else { return nil }
        let capture = unsafeBitCast(symbol, to: WindowImageFunction.self)
        let includingWindow: UInt32 = 1 << 3, ignoreFraming: UInt32 = 1
        let resolution: UInt32 = nominalScale ? 1 << 4 : 1 << 3
        return capture(.null, includingWindow, UInt32(window.windowNumber), ignoreFraming | resolution)?.takeRetainedValue()
    }
}

private enum CatalogUIFailure: Error, CustomStringConvertible {
    case assertion(String)
    var description: String { switch self { case .assertion(let message): return message } }
}

/// Captures the real ContentView in a native macOS window. The deterministic
/// fixture enters the production catalogue/cache; it does not replace any UI.
@main private struct CatalogUISmoke {
    private static let bundleID = "com.m4d135.FluxIPTV.CatalogUISmoke"
    /// Seconds between two keys of a scenario, read by the screen: apart
    /// by a pause, each key is a fresh press, which may cross an edge.
    private static let keyGap = "fluxiptv.fixture.keyGap"

    // The full gallery makes steady progress at different rates on hosted Macs.
    // Bound a single stalled screen, including a blocked main thread, and name it.
    @MainActor private static var stageTimeout: DispatchWorkItem?
    @MainActor private static func beginStage(_ name: String) {
        stageTimeout?.cancel()
        let timeout = DispatchWorkItem {
            fputs("FAIL: catalogue stage \(name) made no progress for 60 seconds.\n", stderr)
            exit(1)
        }
        stageTimeout = timeout
        DispatchQueue.global().asyncAfter(deadline: .now() + 60, execute: timeout)
        print("Catalogue stage: \(name)")
        fflush(stdout)
    }

    @MainActor static func main() {
        let application = NSApplication.shared
        application.setActivationPolicy(.accessory)
        Task { @MainActor in
            do {
                try require(Bundle.main.bundleIdentifier == bundleID,
                            "Run the harness from scripts/test-catalog-ui.sh.")
                try require(CommandLine.arguments.count == 2, "Pass the capture output directory.")
                let output = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
                try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
                configureDefaults()
                defer { UserDefaults.standard.removePersistentDomain(forName: bundleID) }
                print("System accessibility: reduced transparency=\(NSWorkspace.shared.accessibilityDisplayShouldReduceTransparency), reduced motion=\(NSWorkspace.shared.accessibilityDisplayShouldReduceMotion).")
                print("Native glass available=\(FluxAppearance.nativeAvailable). Hosted captures temporarily restore the normal system appearance before this process starts.")
                if ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true" {
                    try require(!NSWorkspace.shared.accessibilityDisplayShouldReduceTransparency,
                                "The CI process still sees Reduce Transparency; native glass cannot be assessed.")
                }
                try await ArtworkLoadingSmoke.verify()
                try verifyOnePictureAtATime()
                try await run(output: output)
                if CatalogCaptureOptions.only?.contains("loading-form.png") ?? CatalogCaptureOptions.gallery {
                    try await captureLoadingForm(output: output)
                }
                if CatalogCaptureOptions.only?.contains("guide-ondemand.png") ?? CatalogCaptureOptions.gallery {
                    try await captureOnDemandGuide(output: output)
                }
                if CatalogCaptureOptions.only?.contains("guide-room.png") ?? CatalogCaptureOptions.gallery {
                    try await captureLiveRoomGuide(output: output)
                }
                if !CatalogCaptureOptions.background, CatalogCaptureOptions.only?.contains("player-programmes.png") ?? true {
                    try await verifyLiveProgrammeKeyboard(output: output)
                }
                if CatalogCaptureOptions.only?.contains("guide-tv.png") ?? true {
                    if CatalogCaptureOptions.background {
                        try await verifyProgrammeGuide(output: output, controller: ProgrammeGuideController())
                    }
                    try await verifyProgrammeGuide(output: output, controller: nil)
                }
                if !CatalogCaptureOptions.background, CatalogCaptureOptions.only?.contains("country-search.png") ?? true {
                    try await verifyCountrySearch(output: output)
                }
                if CatalogCaptureOptions.background || CatalogCaptureOptions.only != nil {
                    print("PARTIAL: local captures only; run without FLUX_CATALOG_UI_BACKGROUND/ONLY for the complete check.")
                    exit(0)
                }
                print("PASS: real ContentView TV, DVD/VHS catalogue, twelve-season shelf and full-screen film/episode details rendered nonempty native captures.")
                print("Fixture artwork and catalogue only; no accounts, streams, remote images or video playback were used.")
                print("Review the PNGs for spacing, clipping and header appearance; this is not a pixel-perfect visual assertion.")
                exit(0)
            } catch {
                fputs("FAIL: \(error)\n", stderr)
                exit(1)
            }
        }
        application.run()
    }

    private static var fixtureLanguage: String {
        let env = ProcessInfo.processInfo.environment["FLUX_CATALOG_UI_LANGUAGE"]?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return env.isEmpty ? "fr" : env
    }

    /// `writable`: the values only stand in for what is saved, and what the
    /// app writes wins over them, as on a device. Otherwise they hold.
    @MainActor private static func configureDefaults(_ overrides: [String: Any] = [:], writable: Bool = false) {
        // This dedicated bundle has a separate preferences domain from FluxIPTV.
        UserDefaults.standard.removePersistentDomain(forName: bundleID)
        UserDefaults.standard.removeObject(forKey: RemoteKeyPreferences.storageKey)
        let base: [String: Any] = [
            InterfaceLanguage.preferenceKey: fixtureLanguage,
            FluxAppearance.glassKey: true,
            FluxAppearance.artworkKey: true,
            FluxAppearance.densityKey: "cinema",
            MediaThemePreferences.tvKey: VideoClubTheme.neo90.rawValue,
            MediaThemePreferences.cinemaKey: VideoClubTheme.neo90.rawValue,
            MediaThemePreferences.seriesKey: VideoClubTheme.neo90.rawValue,
            ClubInterfaceProfile.storageKey: ClubInterfaceProfile.neoVideoClub.rawValue,
            LiveTVPreviewDelay.automaticKey: false,
            LiveTVPreviewDelay.storageKey: LiveTVPreviewDelay.three.rawValue,
            TrailerPreviewDelay.automaticKey: false,
            CatalogScrollAxis.storageKey: CatalogScrollAxis.vertical.rawValue,
            // Writable axis scenarios register the plan behaviour. Registered
            // defaults survive removal of the persistent domain: the next
            // scenario must start with the application's actual Back default.
            DeskBackBehavior.storageKey: DeskBackBehavior.defaultValue.rawValue,
            // The original scenarios describe a bottom dock. Position-specific captures override both preferences.
            FluxDockPosition.storageKey: FluxDockPosition.bottom.rawValue,
            FluxDockVisibility.storageKey: true
        ]
        let values = base.merging(overrides) { _, scenario in scenario }
        if writable {
            // The argument domain comes before what the app saves: a value
            // left there would undo every change the keys make.
            UserDefaults.standard.setVolatileDomain([:], forName: UserDefaults.argumentDomain)
            UserDefaults.standard.register(defaults: values)
        } else {
            UserDefaults.standard.setVolatileDomain(values, forName: UserDefaults.argumentDomain)
        }
    }

    /// One capture of the real ContentView. Gallery scenarios are further
    /// looks of the same screens and are captured on request only.
    private struct Scenario {
        let kind: IPTVMediaKind
        let filename: String
        var season: Int? = nil
        var detail = false
        var settings: PlaybackSettingsView.Page? = nil
        var favorites = false
        /// The home screen, with its bar in the middle of the window.
        var home = false
        /// The settings asked for during playback, above a stand-in picture.
        var playerSettings = false
        /// The zones of the screen, as Back shows them, with this one chosen.
        var zone: DeskZone? = nil
        /// The channel list of the player, above a stand-in picture.
        var zapList = false
        /// The commands of the player on a media that plays, drawn without any
        /// stream: "live", "film", "tracks" for the languages of a film, or
        /// "banner" for the bare picture of a channel under its banner.
        var player: String? = nil
        /// Keys of a remote sent to the screen, and the control that must
        /// hold the selection after them.
        var actions: [RemoteAction] = []
        var expectedFocus: String? = nil
        /// The channel those keys must leave on screen.
        var expectedPlaying: String? = nil
        /// What those keys must leave saved. Such a scenario starts from
        /// settings the app may change.
        var expectedDefaults: [String: Any] = [:]
        /// The catalogue of a real subscription: tens of thousands of films,
        /// and so the pages of the catalogue on the line of the search.
        var manyFilms = false
        /// Titles relabelled the way playlists mark a language, with the
        /// language list open in the navigation column.
        var languages = false
        /// What the user keeps in the dock: "light" a few shortcuts, a
        /// video in progress and a folder; "full" two sections, a season,
        /// an episode and a recent as well; "many" more than the bar holds.
        var dock: String? = nil
        /// The lists of the selected title, with its place in the dock.
        var lists = false
        var defaults: [String: Any] = [:]
        /// The studio of the appearance over the settings, its cursor on
        /// the item of that key.
        var studio: StudioShelf? = nil
        var studioStart: String? = nil
        /// The panel of a list that its provider is giving, as it stands then.
        var loading: ListLoading? = nil
        var liveGuide = false
        var gallery = false
        /// How the column gathers the films, chosen once the list is in
        /// (Réglages › Bibliothèque, 15/12/2026), and its first group then.
        var grouping: (way: CatalogGrouping, first: String?)? = nil

        var measuredDockEdge: FluxDockPosition? {
            guard let raw = defaults[FluxDockPosition.storageKey] as? String, let edge = FluxDockPosition(rawValue: raw),
                  edge != .top, filename == "catalog-navigation-\(raw).png" || filename == "dock-\(raw).png" else { return nil }
            return edge
        }
    }

    /// Sample the actual composed bitmap, including the poster fallback without a wide image.
    private static func checkSelectionContrast() throws {
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let ctx = CGContext(data: nil, width: 48, height: 72, bitsPerComponent: 8, bytesPerRow: 0,
                                  space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
        else { throw CatalogUIFailure.assertion("Missing contrast fixture context") }
        for rgb: [CGFloat] in [[1, 1, 1], [0.4, 1, 0], [0.75, 0.9, 1], [0.03, 0.03, 0.03]] {
            ctx.setFillColor(red: rgb[0], green: rgb[1], blue: rgb[2], alpha: 1)
            ctx.fill(CGRect(x: 0, y: 0, width: 48, height: 72))
            for style in [SelectionBackdropComposer.Style.soft, .wide] {
                for shade in SelectionShade.allCases {
                    guard let source = ctx.makeImage(),
                          let image = SelectionBackdropComposer.draw(source, style: style, width: 400, shade: shade),
                          let data = image.dataProvider?.data, let pixels = CFDataGetBytePtr(data)
                    else { throw CatalogUIFailure.assertion("Missing selection background") }
                    if style == .soft && shade == .none {
                        let ink = SelectionInk(image)
                        let screen = CGRect(x: 0, y: 0, width: 400, height: 225)
                        let letter = CGRect(x: 164, y: 50, width: 12, height: 16)
                        try require(ink?.darkLetter(in: letter, wall: screen) == (rgb[1] > 0.1), "Incorrect letter colour on \(rgb)")
                    }
                    for (x,y) in [(0.1,0.55), (0.93,0.07), (0.5,0.94), (0.82,0.60)] {
                        let i = Int(y * Double(image.height)) * image.bytesPerRow + Int(x * Double(image.width)) * 4
                        let peak = max(pixels[i], pixels[i+1], pixels[i+2])
                        try require(peak <= (y == 0.60 ? 101 : 88), "Bright background under text at (\(x), \(y)) for \(style), \(shade): \(peak)")
                        if rgb[0] < 0.04, style == .soft, shade == .none {
                            try require(peak >= 6, "Automatic contrast crushed the shadows")
                        }
                    }
                }
            }
        }
        // An edge bisects a word. Read both sides after the square viewport crops the image.
        let screen = CGRect(x: 5, y: 9, width: 200, height: 200)
        for left in [CGFloat(0), CGFloat(1)] {
            ctx.setFillColor(gray: left, alpha: 1)
            ctx.fill(CGRect(x: 0, y: 0, width: 24, height: 72))
            ctx.setFillColor(gray: 1 - left, alpha: 1)
            ctx.fill(CGRect(x: 24, y: 0, width: 24, height: 72))
            guard let source = ctx.makeImage(),
                  let image = SelectionBackdropComposer.draw(source, style: .soft, width: 400, shade: .none),
                  let ink = SelectionInk(image) else { throw CatalogUIFailure.assertion("Missing split artwork") }
            let cells = (0..<8).map { CGRect(x: 65 + $0 * 10, y: 51, width: 10, height: 16) }
            let dark = cells.map { ink.darkLetter(in: $0, wall: screen) }
            try require(dark.first == (left == 1) && dark.last == (left == 0), "Letter colours did not flip across the word")
        }
        print("Contrast: light, dark and split artwork passed, including opposite letters in one word.")
    }

    @MainActor private static func run(output: URL) async throws {
        beginStage("catalogue and artwork fixtures")
        try checkSelectionContrast()
        try await CatalogCountsSmoke.run()
        try await ListLoadingSmoke.run()
        for picture in FluxBackdropLibrary.all {
            let resource = picture.resource
            guard let url = Bundle.main.url(forResource: resource.name, withExtension: "jpg", subdirectory: resource.folder),
                  let source = CGImageSourceCreateWithURL(url as CFURL, nil),
                  let metadata = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
                  let width = metadata[kCGImagePropertyPixelWidth] as? Int,
                  let height = metadata[kCGImagePropertyPixelHeight] as? Int else {
                throw CatalogUIFailure.assertion("Missing or unreadable production backdrop: \(resource.name).")
            }
            try require((width == 3840 && height == 2160) || (width == 1920 && height == 1080), "Unexpected backdrop dimensions for \(resource.name).")
        }
        print("Bundled backdrops: \(FluxBackdropLibrary.all.count) Full HD or 4K landscape pictures.")
        let source = IPTVSource(id: UUID(uuidString: "00000000-0000-0000-0000-000000000002")!,
                                name: "Catalogue local de démonstration", kind: .m3uFile)
        let artworkRoot = FileManager.default.temporaryDirectory.appendingPathComponent("FluxCatalogFixtures-\(UUID().uuidString)")
        let categories = ["Actualités", "Cinéma", "Culture et découverte", "Jeunesse", "Musique", "Sports"]
        var items: [IPTVItem] = []
        for index in 0..<24 {
            let number = index + 1
            let url = artworkRoot.appendingPathComponent("tv-\(index).png")
            let image = try fixtureArtwork(width: 240, height: 160, index: index, title: "TV \(number)", subtitle: "DÉMO LOCALE")
            cache(image, at: url)
            items.append(IPTVItem(id: "fixture-live-\(index)", sourceID: source.id,
                                  name: ["Horizon", "Panorama", "Grand écran", "Découverte", "Évasion", "Scène"][index % 6] + " \(number)",
                                  group: categories[index % categories.count], logoURL: url, kind: .live,
                                  directURL: nil, xtreamStreamID: nil, fileExtension: nil))
        }
        let titles = ["La dernière séance", "Au-delà des dunes", "Les lumières du port", "L’été suspendu", "Les passagers du ciel", "La ville endormie",
                      "Sur la route du nord", "Le jardin des possibles", "Un monde à part", "Les jours bleus", "La mémoire des vagues", "Le grand départ"]
        for index in titles.indices {
            let url = artworkRoot.appendingPathComponent("film-\(index).png")
            let year = index % 4 == 1 ? "1994" : "2011"
            let image = try fixtureArtwork(width: 360, height: 540, index: index + 2, title: titles[index].uppercased(), subtitle: "JAQUETTE LOCALE · \(year)")
            cache(image, at: url)
            // The wide picture that stands behind the screen while the film
            // is selected; the others spread their poster behind it.
            var wide: URL? = nil
            if index < 4 {
                let file = artworkRoot.appendingPathComponent("film-\(index)-wide.png")
                cache(try fixtureScenery(width: 640, height: 360, palette: index), at: file)
                wide = file
            }
            items.append(IPTVItem(id: "fixture-movie-\(index)", sourceID: source.id, name: titles[index],
                                  group: index % 2 == 0 ? "Cinéma · Aventure" : "Cinéma · Classiques", logoURL: url,
                                  kind: .movie, directURL: nil, xtreamStreamID: nil, fileExtension: nil, backdropURL: wide,
                                  details: IPTVDetails(synopsis: "Une équipe rejoint un observatoire isolé pour une dernière nuit sous les étoiles. Les souvenirs des voyageurs se croisent et font naître une nouvelle aventure. Le synopsis reste lisible à distance dans cette fiche plein écran.", year: year, duration: "1 h 48", genre: "Aventure · Drame")))
        }
        let seriesArtwork = artworkRoot.appendingPathComponent("series.png")
        cache(try fixtureArtwork(width: 360, height: 540, index: 7, title: "LES SAISONS", subtitle: "JAQUETTE LOCALE · 2014"), at: seriesArtwork)
        let seriesWide = artworkRoot.appendingPathComponent("series-wide.png")
        cache(try fixtureScenery(width: 640, height: 360, palette: 2), at: seriesWide)
        let collection = IPTVItem(id: "fixture-series", sourceID: source.id, name: "Les saisons", group: "Séries · Drame",
                                  logoURL: seriesArtwork, kind: .series, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                                  isSeriesCollection: true, backdropURL: seriesWide,
                                  details: IPTVDetails(synopsis: "Une description IPTV locale accompagne cette série de douze saisons. Chaque saison ouvre une fiche plein écran avec son boîtier et ses épisodes.", year: "2014", genre: "Drame"))
        items.append(collection)
        // An episode has a picture of its own, as a provider gives one: the
        // rail of a series is judged with pictures that differ.
        let stills = try (0..<3).map { index in
            let still = artworkRoot.appendingPathComponent("episode-\(index).png")
            cache(try fixtureScenery(width: 480, height: 270, palette: index), at: still)
            return still
        }
        let seasons = (1...12).map { (number: Int) in
            IPTVSeason(number: number, episodes: (1...16).map { (episode: Int) in
                IPTVItem(id: "fixture-series-s\(number)-e\(episode)", sourceID: source.id,
                         name: "Épisode \(episode)", group: collection.group, logoURL: stills[(number + episode) % stills.count],
                         kind: .series, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                         details: IPTVDetails(synopsis: "Épisode de démonstration locale.", year: "2014", duration: "42 min"),
                         seasonNumber: number, episodeNumber: episode)
            })
        }
        let restoredEpisodeID = "fixture-series-s12-e15"
        try require(seasons.first(where: { $0.number == 12 })?.episodes.contains(where: { $0.id == restoredEpisodeID }) == true,
                    "The requested S12/E15 restoration fixture is missing or has an unexpected identifier.")
        defer { ArtworkLoader.cache.removeAllObjects(); ArtworkLoader.largeCache.removeAllObjects(); ArtworkLoader.logoCache.removeAllObjects() }
        // The first Right enters the language row. At the reference window
        // size, the 26th Down reaches the last control of Appearance (since the
        // 0.9.71, the presentation and the spacing of the catalogue are two
        // rows more, and since the 0.9.72 the names under the sleeves one).
        let appearanceToReset: [RemoteAction] = [.up, .right] + Array(repeating: .down, count: 26)
        var scenarios = [
            Scenario(kind: .live, filename: "home.png", home: true),
            Scenario(kind: .live, filename: "catalog-tv.png"),
            Scenario(kind: .movie, filename: "catalog-dvd-vhs.png"),
            Scenario(kind: .movie, filename: "catalog-films-pages.png", manyFilms: true),
            // Automatic contrast alone, then with the strongest optional shade.
            Scenario(kind: .movie, filename: "catalog-dvd-vhs-shade-none.png",
                     defaults: [SelectionShade.storageKey: SelectionShade.none.rawValue]),
            Scenario(kind: .movie, filename: "catalog-dvd-vhs-shade-strong.png",
                     defaults: [SelectionShade.storageKey: SelectionShade.strong.rawValue]),
            // The other ways the films stand in their catalogue (David, 14/12).
            Scenario(kind: .movie, filename: "catalog-look-large.png", manyFilms: true, defaults: [CatalogLook.storageKey: CatalogLook.large.rawValue]),
            Scenario(kind: .movie, filename: "catalog-look-wide.png", manyFilms: true, defaults: [CatalogLook.storageKey: CatalogLook.wide.rawValue]),
            Scenario(kind: .movie, filename: "catalog-look-wide-compact.png", manyFilms: true,
                     defaults: [CatalogLook.storageKey: CatalogLook.wide.rawValue, FluxAppearance.densityKey: "compact"]),
            Scenario(kind: .movie, filename: "catalog-look-list.png", manyFilms: true, defaults: [CatalogLook.storageKey: CatalogLook.list.rawValue]),
            Scenario(kind: .movie, filename: "catalog-look-list-compact.png", manyFilms: true,
                     defaults: [CatalogLook.storageKey: CatalogLook.list.rawValue, FluxAppearance.densityKey: "compact"]),
            Scenario(kind: .movie, filename: "catalog-look-airy.png", manyFilms: true, defaults: [CatalogSpacing.storageKey: CatalogSpacing.airy.rawValue]),
            // The column gathers the films by their year, the most recent
            // first, or by the first letter of their name without the label
            // of its language; the names under the sleeves when asked for.
            Scenario(kind: .movie, filename: "catalog-grouping-year.png", manyFilms: true, grouping: (.year, "2026")),
            Scenario(kind: .movie, filename: "catalog-grouping-letter.png", manyFilms: true, grouping: (.letter, nil)),
            Scenario(kind: .movie, filename: "catalog-sleeve-names.png", manyFilms: true,
                     defaults: [CatalogSleeveNames.storageKey: CatalogSleeveNames.shown.rawValue]),
            Scenario(kind: .movie, filename: "catalog-look-spaced.png", manyFilms: true, defaults: [CatalogSpacing.storageKey: CatalogSpacing.wide.rawValue]),
            Scenario(kind: .movie, filename: "movie-detail.png", detail: true),
            Scenario(kind: .series, filename: "series-seasons.png"),
            Scenario(kind: .series, filename: "series-episode-detail.png", season: 12, detail: true),
            Scenario(kind: .live, filename: "favorites.png", favorites: true),
            Scenario(kind: .live, filename: "settings-sources.png", settings: .sources),
            Scenario(kind: .live, filename: "settings-appearance.png", settings: .appearance),
            Scenario(kind: .live, filename: "settings-dock.png", settings: .dock),
            Scenario(kind: .live, filename: "settings-graphics.png", settings: .graphics),
            Scenario(kind: .live, filename: "settings-keyboard.png", settings: .remote),
            Scenario(kind: .live, filename: "settings-diagnostic.png", settings: .diagnostic, defaults: [PlaybackJournal.storageKey: JournalFixture.data]),
            Scenario(kind: .live, filename: "player-live.png", player: "live"),
            Scenario(kind: .movie, filename: "player-film.png", player: "film"),
            Scenario(kind: .series, filename: "player-episode-paused.png", player: "episode-paused"),
            Scenario(kind: .movie, filename: "player-languages.png", player: "tracks"),
            Scenario(kind: .live, filename: "player-settings.png", playerSettings: true, player: "live"),
            Scenario(kind: .live, filename: "player-zapping.png", zapList: true),
            Scenario(kind: .live, filename: "player-banner.png", player: "banner"),
            Scenario(kind: .live, filename: "zones-tv.png", zone: .content),
            Scenario(kind: .movie, filename: "zones-dock.png", zone: .dock),
            // Back shows the compass of the zones: one arrow then jumps into
            // the dock under a list or to the controls above it, the arrows
            // walk the bar down to Back, and a second Back shows the home screen.
            Scenario(kind: .live, filename: "keys-dock.png", actions: [.back, .down],
                     expectedFocus: FluxDockItem.live.focusID, defaults: [DeskBackBehavior.storageKey: DeskBackBehavior.plan.rawValue]),
            // Right from search reaches the axis control, then Reload.
            Scenario(kind: .movie, filename: "keys-top.png", actions: [.back, .up, .right, .right],
                     expectedFocus: "reload", defaults: [DeskBackBehavior.storageKey: DeskBackBehavior.plan.rawValue]),
            Scenario(kind: .movie, filename: "keys-axis-horizontal.png", actions: [.back, .up, .right, .select],
                     expectedFocus: "catalog-axis", expectedDefaults: [CatalogScrollAxis.storageKey: CatalogScrollAxis.horizontal.rawValue],
                     defaults: [DeskBackBehavior.storageKey: DeskBackBehavior.plan.rawValue,
                                CatalogScrollAxis.storageKey: CatalogScrollAxis.vertical.rawValue]),
            Scenario(kind: .movie, filename: "keys-axis-vertical.png", actions: [.back, .up, .right, .select],
                     expectedFocus: "catalog-axis", expectedDefaults: [CatalogScrollAxis.storageKey: CatalogScrollAxis.vertical.rawValue],
                     defaults: [DeskBackBehavior.storageKey: DeskBackBehavior.plan.rawValue,
                                CatalogScrollAxis.storageKey: CatalogScrollAxis.horizontal.rawValue]),
            Scenario(kind: .movie, filename: "keys-bar.png", actions: [.back, .right],
                     expectedFocus: DeskZone.homeID),
            Scenario(kind: .movie, filename: "keys-home.png", actions: [.back, .back],
                     expectedFocus: FluxDockItem.movie.focusID, defaults: [DeskBackBehavior.storageKey: DeskBackBehavior.plan.rawValue]),
            // As the application starts: Back first leaves the titles for the
            // Back of the bar ("sors de la grille … vers contrôles bouton
            // précédent", David, 26/11), and Back again shows the home screen,
            // on the section that was left.
            Scenario(kind: .movie, filename: "keys-back.png", actions: [.back],
                     expectedFocus: DeskZone.backID),
            Scenario(kind: .movie, filename: "keys-back-twice.png", actions: [.back, .back],
                     expectedFocus: FluxDockItem.movie.focusID),
            // Without the dock ("faut donner le choix d'afficher ou non la
            // barre dans les options", David, 27/11), Back stands at the top
            // of the column: Back leaves the titles for it, and Back again
            // shows the home screen, which keeps its bar.
            Scenario(kind: .movie, filename: "keys-no-dock-back.png", actions: [.back],
                     expectedFocus: DeskZone.backID, defaults: [FluxDockVisibility.storageKey: false]),
            Scenario(kind: .movie, filename: "keys-no-dock-home.png", actions: [.back, .back],
                     expectedFocus: FluxDockItem.movie.focusID, defaults: [FluxDockVisibility.storageKey: false]),
            // Back that leaves at once, as up to the 0.9.3.
            Scenario(kind: .movie, filename: "keys-back-leave.png", actions: [.back],
                     expectedFocus: FluxDockItem.movie.focusID,
                     defaults: [DeskBackBehavior.storageKey: DeskBackBehavior.leave.rawValue]),
            // The Home key of a remote, which a held Back stands for, shows
            // the home screen from wherever one is.
            Scenario(kind: .movie, filename: "keys-back-held.png", actions: [.home],
                     expectedFocus: FluxDockItem.movie.focusID),
            // The bar of the player: three keys to the right is Langues, OK
            // opens its panel on the audio in use, Down moves in it, and Back
            // closes it on the key that opened it.
            Scenario(kind: .movie, filename: "keys-player.png", player: "film",
                     actions: [.right, .right, .right, .select, .down, .back],
                     expectedFocus: PlayerTracks.buttonID),
            // From Pause to Episodes, then across the cards and up to the seasons.
            Scenario(kind: .series, filename: "keys-episode-banner.png", player: "episode-paused",
                     actions: [.left, .left, .left, .select, .right],
                     expectedFocus: "zap-episode-fixture-series-s12-e2"),
            Scenario(kind: .series, filename: "keys-episode-season.png", player: "episode-paused",
                     actions: [.left, .left, .left, .select, .up, .left, .down, .right],
                     expectedFocus: "zap-episode-fixture-series-s11-e2"),
            // The bare picture of a channel: Up and Down change channel under
            // its banner, the commands stay away and the picture keeps the keys.
            Scenario(kind: .live, filename: "keys-zap.png", player: "banner",
                     actions: [.up, .up, .down],
                     expectedFocus: "cinema-controls", expectedPlaying: "fixture-live-1"),
            // The settings at the keyboard of a Mac, as at the remote: Up
            // from the dock enters the column on the page shown, Right
            // enters the page on its first tile, Automatique, Right again is
            // Fluide, and OK does what a click does: the display turns
            // « Fluide », the glass and the movements go, the pictures behind
            // the screens stay (0.9.11), and Automatique lets go.
            Scenario(kind: .movie, filename: "keys-settings.png", settings: .graphics,
                     actions: [.up, .right, .right, .select], expectedFocus: "preset-fluid",
                     expectedDefaults: [FluxAppearance.glassKey: false, FluxAppearance.motionKey: false,
                                        "fluxiptv.appearance.stage": ProceduralCinema.Style.orbit.rawValue,
                                        FluxQualityPreset.automaticKey: false]),
            // Walking the column shows each page: four rows down from
            // Apparence is Vidéo, past Graphismes, Dock and Clavier, and
            // Right lands on its first setting.
            Scenario(kind: .movie, filename: "keys-settings-pages.png", settings: .appearance,
                     actions: [.up, .down, .down, .down, .down, .right], expectedFocus: "choice-Saut avant / arrière-0"),
            // On Apparence, the arrows walk Langue (compact rows for 33 languages),
            // Couleur de la sélection, Thème › Essayer en plein écran, Le thème
            // habille, into the theme tiles, and OK applies the chosen theme.
            Scenario(kind: .movie, filename: "keys-settings-themes.png", settings: .appearance,
                     actions: [.up, .right, .down, .down, .down, .down, .down, .down, .down, .right, .select], expectedFocus: "dock-theme-*"),
            Scenario(kind: .movie, filename: "keys-settings-appearance-bottom.png", settings: .appearance,
                     actions: appearanceToReset, expectedFocus: "appearance-reset"),
            Scenario(kind: .movie, filename: "keys-settings-appearance-exit.png", settings: .appearance,
                     actions: appearanceToReset + [.down], expectedFocus: FluxDockItem.settings.focusID),
            // Past the last row of the column the keyboard returns to the dock.
            Scenario(kind: .movie, filename: "keys-settings-dock.png", settings: .appearance,
                     actions: [.up] + Array(repeating: .down, count: 9), expectedFocus: FluxDockItem.settings.focusID),
            // "ne pas laisser de fonctionnalité vide": keys a pause apart, each
            // a fresh press. The television starts on its first channel, as
            // the screen asks since the 0.9.12 (up to the 0.9.11 the first
            // focus of the window put it in the column): Left goes to the
            // column, then the pinned guide, then Back. Down from Back
            // returns to the top of the column.
            // Past one end of the bar comes the other, both ways. Right past
            // the actions of a channel and Up past the line of the search go
            // to the icon of the screen; Down from the bar leads to the
            // search, and Left from the column of the settings to Back.
            Scenario(kind: .live, filename: "keys-edge-back.png", actions: [.left, .left, .left],
                     expectedFocus: DeskZone.backID, defaults: [Self.keyGap: 0.6]),
            Scenario(kind: .live, filename: "keys-edge-back-down.png", actions: [.left, .left, .left, .down],
                     expectedFocus: "live-guide", defaults: [Self.keyGap: 0.6]),
            Scenario(kind: .live, filename: "keys-edge-ring.png", zone: .content, actions: [.down, .left],
                     expectedFocus: FluxDockItem.settings.focusID, defaults: [Self.keyGap: 0.6]),
            Scenario(kind: .live, filename: "keys-edge-ring-back.png", zone: .content, actions: [.down, .left, .right],
                     expectedFocus: FluxDockItem.live.focusID, defaults: [Self.keyGap: 0.6]),
            // Two distinct presses work even in quick succession.
            Scenario(kind: .live, filename: "keys-edge-run.png", actions: [.left, .left],
                     expectedFocus: "live-guide"),
            Scenario(kind: .live, filename: "keys-guide-cancel.png", actions: [.left, .left, .right],
                     expectedFocus: "group-all"),
            Scenario(kind: .live, filename: "keys-guide-return.png", actions: [.left, .left, .select, .back],
                     expectedFocus: "group-all", defaults: [Self.keyGap: 0.6]),
            // The channels stand in tiles since the 0.9.18, without the
            // preview beside them and its key that folded it: Right walks a
            // row, then goes on to the first tile of the next one, however
            // many a row holds.
            Scenario(kind: .live, filename: "keys-edge-right.png", actions: Array(repeating: .right, count: 5),
                     expectedFocus: "fixture-live-5", defaults: [Self.keyGap: 0.6]),
            // Up from the first row of the column reaches the key that folds
            // it, at the top of the column; OK folds it, and the table has
            // the remote on its first channel. Up from that channel reaches
            // the catalogue axis; Search is one Left away on the same row.
            Scenario(kind: .live, filename: "keys-fold-column.png", actions: [.left, .up, .up, .right, .right, .select],
                     expectedFocus: "fixture-live-0", expectedDefaults: [DeskFolds.storageKey: "column-live"]),
            Scenario(kind: .live, filename: "keys-up-axis.png", actions: [.up],
                     expectedFocus: "catalog-axis"),
            Scenario(kind: .live, filename: "keys-up-search.png", actions: [.up, .left],
                     expectedFocus: DeskZone.searchID),
            // Start from the second film so a fallback to the first title
            // cannot pass: Down must restore it after the axis changes.
            Scenario(kind: .movie, filename: "keys-axis-return.png", actions: [.right, .up, .select, .down],
                     expectedFocus: "fixture-movie-1",
                     expectedDefaults: [CatalogScrollAxis.storageKey: CatalogScrollAxis.horizontal.rawValue],
                     defaults: [CatalogScrollAxis.storageKey: CatalogScrollAxis.vertical.rawValue]),
            Scenario(kind: .movie, filename: "keys-edge-top.png", actions: [.up, .up],
                     expectedFocus: FluxDockItem.movie.focusID, defaults: [Self.keyGap: 0.6]),
            // From the compass of the zones, Down enters the bar; the next
            // Down, away from the screen, leads to its search.
            Scenario(kind: .movie, filename: "keys-edge-down.png", zone: .content, actions: [.down, .down],
                     expectedFocus: DeskZone.searchID, defaults: [Self.keyGap: 0.6]),
            Scenario(kind: .movie, filename: "keys-settings-edge.png", settings: .appearance, actions: [.up, .left],
                     expectedFocus: DeskZone.backID, defaults: [Self.keyGap: 0.6])
        ]
        // A list that loads: the home screen and its panel, without the bar.
        // The channels came and the films are on their way; then the guide,
        // its last step, is on its way.
        var partway = ListLoading()
        partway.begin(.live)
        partway.end(.live, count: 24_665)
        partway.begin(.movie)
        scenarios.append(Scenario(kind: .live, filename: "loading.png", home: true, loading: partway))
        // Asked for from the films, the same screen: the arrows stay on the
        // panel, its one key is « Annuler », and Back gives the films back as
        // they were. OK gives the load up too.
        scenarios.append(Scenario(kind: .movie, filename: "loading-catalog.png", loading: partway))
        scenarios.append(Scenario(kind: .movie, filename: "keys-loading-ok.png", actions: [.select],
                                  expectedFocus: "fixture-movie-0", loading: partway))
        scenarios.append(Scenario(kind: .movie, filename: "keys-loading-cancel.png", actions: [.down, .right, .back],
                                  expectedFocus: "fixture-movie-0", loading: partway))
        scenarios.append(Scenario(kind: .live, filename: "loading-settings.png", settings: .sources, loading: partway, gallery: true))
        partway.end(.movie, count: 58_093)
        partway.begin(.series)
        partway.end(.series, count: 6_512)
        partway.install()
        partway.begin(.guide)
        scenarios.append(Scenario(kind: .live, filename: "loading-guide.png", home: true, loading: partway))
        var onDemandLoading = ListLoading(guideOnDemand: true)
        onDemandLoading.begin(.live)
        onDemandLoading.end(.live, count: 24_665)
        onDemandLoading.begin(.movie)
        scenarios.append(Scenario(kind: .live, filename: "loading-ondemand.png", home: true, loading: onDemandLoading))
        // The colours its user chose, without a theme on the windows.
        scenarios.append(Scenario(kind: .live, filename: "loading-colours.png", home: true,
                                  defaults: [MediaThemePreferences.tvKey: VideoClubTheme.vintage70.rawValue,
                                             MediaThemePreferences.cinemaKey: VideoClubTheme.vintage70.rawValue,
                                             MediaThemePreferences.seriesKey: VideoClubTheme.vintage70.rawValue], loading: partway))
        for theme in FluxDockTheme.allCases {
            scenarios.append(Scenario(kind: .live, filename: "loading-theme-\(theme.rawValue).png", home: true,
                                      defaults: [FluxDockTheme.storageKey: theme.rawValue], loading: partway, gallery: true))
        }
        for theme in FluxDockTheme.allCases {
            scenarios.append(Scenario(kind: .live, filename: "dock-theme-\(theme.rawValue).png",
                                      defaults: [FluxDockTheme.storageKey: theme.rawValue, FluxDockPosition.storageKey: FluxDockPosition.bottom.rawValue,
                                                 "fluxiptv.fixture.dockPointer": 1], gallery: true))
        }
        scenarios.append(Scenario(kind: .movie, filename: "languages.png", languages: true, gallery: true))
        // The panels folded away to their strips (0.9.12): the table of the
        // channels without its preview, then without its column as well,
        // and the films without their column. The preview no longer stands
        // beside the tiles of the 0.9.18: its fold, kept by an earlier
        // version, is forgotten, and the tiles take the width either way.
        scenarios.append(Scenario(kind: .live, filename: "catalog-tv-folded.png", defaults: [DeskFolds.storageKey: "preview-live"]))
        scenarios.append(Scenario(kind: .live, filename: "catalog-tv-folded-both.png",
                                  defaults: [DeskFolds.storageKey: "column-live,preview-live"]))
        scenarios.append(Scenario(kind: .movie, filename: "catalog-films-folded.png", manyFilms: true,
                                  defaults: [DeskFolds.storageKey: "column-movie"]))
        // The studio of the appearance: a picture drawn for the television
        // tried behind it, and a theme of the dock tried on its dock.
        // It opens on its shop window: the pictures of the boutique.
        scenarios.append(Scenario(kind: .live, filename: "studio-vitrine.png", studio: .backdrops))
        scenarios.append(Scenario(kind: .live, filename: "studio-fonds.png", studio: .backdrops, studioStart: "art:tv-2"))
        scenarios.append(Scenario(kind: .live, filename: "studio-dock.png", studio: .dock, studioStart: "theme-bevel"))
        scenarios.append(Scenario(kind: .live, filename: "studio-dock-phosphore.png", studio: .dock, studioStart: "theme-phosphor",
                                  gallery: true))
        // The dock as a user fills it. A few shortcuts keep their full
        // size; the pointer on one of them shows its whole name.
        let folder = DockEntry.stack(listID: FavoritePresets.defaultID(for: .movie)).id
        scenarios.append(Scenario(kind: .movie, filename: "dock-shortcuts.png", dock: "light",
                                  defaults: ["fluxiptv.fixture.dockPointer": 7]))
        for position in FluxDockPosition.allCases {
            scenarios.append(Scenario(kind: .live, filename: "catalog-navigation-\(position.rawValue).png",
                                      defaults: [FluxDockPosition.storageKey: position.rawValue]))
        }
        scenarios.append(Scenario(kind: .movie, filename: "catalog-navigation-folded.png",
                                  defaults: [FluxDockPosition.storageKey: FluxDockPosition.trailing.rawValue, DeskFolds.storageKey: "column-movie"]))
        scenarios.append(Scenario(kind: .movie, filename: "dock-full.png", dock: "full"))
        scenarios.append(Scenario(kind: .movie, filename: "dock-folder.png", dock: "light",
                                  defaults: ["fluxiptv.fixture.dockFan": folder]))
        scenarios.append(Scenario(kind: .movie, filename: "dock-overflow.png", dock: "many",
                                  defaults: ["fluxiptv.fixture.dockFan": DockEntry.moreID], gallery: true))
        scenarios.append(Scenario(kind: .live, filename: "home-dock.png", home: true, dock: "full"))
        // A title kept in the bar of the home screen, pointed at: its name
        // stands in large above the bar, with no bubble over it.
        scenarios.append(Scenario(kind: .live, filename: "home-dock-title.png", home: true, dock: "light",
                                  defaults: ["fluxiptv.fixture.dockPointer": 7]))
        // One bar at the foot of the home screen: a list kept in it opens
        // above it, and what it cannot hold opens from Autres, under the
        // name of the application and the time.
        scenarios.append(Scenario(kind: .live, filename: "home-fan.png", home: true, dock: "light",
                                  defaults: ["fluxiptv.fixture.dockFan": folder]))
        scenarios.append(Scenario(kind: .live, filename: "home-more.png", home: true, dock: "many",
                                  defaults: ["fluxiptv.fixture.dockFan": DockEntry.moreID]))
        // Without the dock a screen takes the whole window, Back and Home at
        // the top of its column.
        scenarios.append(Scenario(kind: .movie, filename: "dock-hidden.png", dock: "light",
                                  defaults: [FluxDockVisibility.storageKey: false, FluxDockPosition.storageKey: FluxDockPosition.trailing.rawValue]))
        scenarios.append(Scenario(kind: .live, filename: "dock-hidden-live.png",
                                  defaults: [FluxDockVisibility.storageKey: false], gallery: true))
        // On another edge the dock keeps the same things, and its folder
        // opens away from that edge.
        for position in [FluxDockPosition.top, .leading, .trailing] {
            scenarios.append(Scenario(kind: .movie, filename: "dock-folder-\(position.rawValue).png", dock: "light",
                                      defaults: [FluxDockPosition.storageKey: position.rawValue, "fluxiptv.fixture.dockFan": folder],
                                      gallery: true))
        }
        scenarios.append(Scenario(kind: .series, filename: "lists-dock.png", dock: "full", lists: true))
        // From the films, Down reaches the dock on Films; the arrows walk
        // it to the folder, OK opens it on its first title — the titles of
        // a list stand in the order of their names —, Up goes to the next
        // one, and Back closes it on its icon.
        scenarios.append(Scenario(kind: .movie, filename: "keys-folder.png",
                                  actions: [.down, .down, .down] + Array(repeating: .right, count: 9) + [.select, .up],
                                  expectedFocus: DockEntry.fanPrefix + "fixture-movie-0", dock: "light"))
        scenarios.append(Scenario(kind: .movie, filename: "keys-folder-back.png",
                                  actions: [.down, .down, .down] + Array(repeating: .right, count: 9) + [.select, .up, .back],
                                  expectedFocus: folder, dock: "light", gallery: true))
        // A folder made in the dock, with the icon chosen for it and a
        // folder inside it: open as a fan, then walked with the keys — OK
        // on the folder inside shows its titles, and Back returns to its row.
        scenarios.append(Scenario(kind: .movie, filename: "dock-dossier.png", dock: "folders",
                                  defaults: ["fluxiptv.fixture.dockFan": "dock-folder-first"]))
        let openDockFolder: [RemoteAction] = [.down, .down, .down] + Array(repeating: .right, count: 9) + [.select]
        scenarios.append(Scenario(kind: .movie, filename: "keys-dossier.png",
                                  actions: openDockFolder + [.select],
                                  expectedFocus: DockEntry.fanPrefix + "fixture-movie-7", dock: "folders",
                                  defaults: ["fluxiptv.fixture.lateDockIconFocus": true]))
        // From the fan's nearest row, Down intentionally returns to its icon.
        // OK closes it and the next OK reopens it on the nested folder.
        scenarios.append(Scenario(kind: .movie, filename: "keys-dossier-reopen.png",
                                  actions: openDockFolder + [.down, .select, .select],
                                  expectedFocus: DockEntry.fanFolderPrefix + "*", dock: "folders"))
        scenarios.append(Scenario(kind: .movie, filename: "keys-dossier-back.png",
                                  actions: openDockFolder + [.select, .back],
                                  expectedFocus: DockEntry.fanFolderPrefix + "*", dock: "folders", gallery: true))
        // The top row of a folder fan: the folder opens among the favourites,
        // on the detail of all that it keeps at any depth, and the remote
        // rests on the favourites of the bar (David, 6/12).
        scenarios.append(Scenario(kind: .movie, filename: "dock-dossier-favoris.png",
                                  actions: [.up, .up, .select],
                                  expectedFocus: FluxDockItem.favorites.focusID, dock: "folders",
                                  defaults: ["fluxiptv.fixture.dockFan": "dock-folder-first"]))
        // All eighteen folders are usable even when just a few fit beside the
        // destinations. Select from Autres, then Back restores that hidden row.
        let overflowStart = ["fluxiptv.fixture.dockFan": DockEntry.moreID]
        scenarios.append(Scenario(kind: .movie, filename: "keys-overflow-folder.png",
                                  actions: [.select], expectedFocus: DockEntry.fanPrefix + "fixture-movie-7",
                                  dock: "overflow-folders", defaults: overflowStart))
        // Exercise a later page, which must also be restored on Back.
        scenarios.append(Scenario(kind: .movie, filename: "keys-overflow-folder-back.png",
                                  actions: Array(repeating: .up, count: 9) + [.select, .select, .back], expectedFocus: DockEntry.fanPrefix + DockEntry.folderPrefix + "*",
                                  dock: "overflow-folders", defaults: overflowStart))
        // The favourites hold what the bar keeps too: under each kind,
        // after its lists, the sections and the folders of the dock.
        scenarios.append(Scenario(kind: .movie, filename: "favorites-dock.png", favorites: true, dock: "folders"))
        scenarios.append(Scenario(kind: .live, filename: "zones-top.png", zone: .top, gallery: true))
        // The pointer on Films and on Séries: each brings its own pictures forward.
        scenarios.append(Scenario(kind: .live, filename: "home-films.png", home: true,
                                  defaults: ["fluxiptv.fixture.dockPointer": 1], gallery: true))
        scenarios.append(Scenario(kind: .live, filename: "home-series.png", home: true,
                                  defaults: ["fluxiptv.fixture.dockPointer": 2], gallery: true))
        let labelled = items.enumerated().map { offset, item in
            item.kind == .live ? item : IPTVItem(id: item.id, sourceID: item.sourceID,
                name: (offset.isMultiple(of: 3) ? "EN - " : "FR - ") + item.name, group: item.group, logoURL: item.logoURL,
                kind: item.kind, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                isSeriesCollection: item.isSeriesCollection, details: item.details)
        }
        for position in FluxDockPosition.allCases {
            scenarios.append(Scenario(kind: .movie, filename: "dock-\(position.rawValue).png", manyFilms: position != .top,
                                      defaults: [FluxDockPosition.storageKey: position.rawValue], gallery: true))
        }
        // Titles that carry their language and their year, categories by
        // language, and no jacket: only the first films have one.
        let manyFilms: [IPTVItem] = (titles.count..<58_093).map { (index: Int) in
            let groups = ["FR - LES DERNIERS AJOUTS", "FR - HORREUR", "FR - DRAME", "FR - ACTION", "FR - COMÉDIE", "FR - THRILLER",
                          "EN - ACTION", "EN - DRAMA", "EN - HORROR", "ES - ACCIÓN", "ES - DRAMA", "IT - AZIONE"]
            let group = groups[index % groups.count]
            return IPTVItem(id: "fixture-movie-\(index)", sourceID: source.id,
                            name: "\(group.prefix(2)) - \(titles[index % titles.count]) \(index / titles.count + 1) (\(1990 + index % 37))",
                            group: group, logoURL: nil, kind: .movie, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                            details: IPTVDetails(synopsis: "Un film local de démonstration, sans adresse de flux.", year: "\(1990 + index % 37)"))
        }
        // A compact window can fit more live rows than the original 24-channel artwork set fills.
        let layoutChannels = (24..<60).map { index in
            IPTVItem(id: "fixture-layout-live-\(index)", sourceID: source.id, name: "Chaîne \(index + 1)",
                     group: categories[index % categories.count], logoURL: items[index % 24].logoURL, kind: .live,
                     directURL: nil, xtreamStreamID: nil, fileExtension: nil)
        }
        var captureFailures: [String] = []
        for scenario in scenarios where CatalogCaptureOptions.only?.contains(scenario.filename) ?? (!scenario.gallery || CatalogCaptureOptions.gallery) {
            beginStage(scenario.filename)
            let start = ProcessInfo.processInfo.systemUptime
            let kind = scenario.kind
            let exerciseFilmRoute = kind == .movie && scenario.measuredDockEdge != nil && !CatalogCaptureOptions.background
            let playback = PlaybackController()
            defer { playback.stop() }
            if exerciseFilmRoute { playback.simulateFixturePlayback() }
            configureDefaults(scenario.defaults, writable: !scenario.expectedDefaults.isEmpty)
            let sourceItems: [IPTVItem]
            if scenario.languages { sourceItems = labelled }
            else if scenario.manyFilms { sourceItems = items + manyFilms }
            else if kind == .live && scenario.measuredDockEdge != nil { sourceItems = items + layoutChannels }
            else { sourceItems = items }
            let library = IPTVLibrary(catalogFixture: source, items: sourceItems, kind: kind)
            try require(library.catalogResults.all.items.first != nil && !library.isLoading && !library.isFiltering, "Fixture catalogue was not installed synchronously.")
            if scenario.languages {
                try require(library.mediaLanguages.map(\.code) == ["en", "fr"], "The labelled fixture did not yield its two languages: \(library.mediaLanguages.map(\.code)).")
                library.countryCode = "fr"
                for _ in 0..<100 where library.isFiltering { try await Task.sleep(nanoseconds: 20_000_000) }
                try require(library.catalogResults.all.items.allSatisfy { $0.name.hasPrefix("FR - ") } && !library.catalogResults.all.items.isEmpty,
                            "The language filter did not keep the French titles only.")
            }
            if let grouping = scenario.grouping {
                let before = library.catalogResults.all.items.count
                UserDefaults.standard.set(grouping.way.rawValue, forKey: CatalogGrouping.storageKey)
                library.regroupCatalog()
                for _ in 0..<500 where library.isFiltering || library.scopeGrouping != grouping.way || library.scopeGroups.isEmpty {
                    try await Task.sleep(nanoseconds: 20_000_000)
                }
                try require(library.scopeGrouping == grouping.way && !library.scopeGroups.isEmpty && !library.isFiltering,
                            "The column did not gather the films by \(grouping.way): \(library.scopeGroups.prefix(5)).")
                if let first = grouping.first {
                    try require(library.scopeGroups.first == first, "The first group is \(library.scopeGroups.first ?? "none"), not \(first).")
                }
                try require(library.catalogResults.all.items.count == before, "Gathered, the films are no longer all there.")
            }
            if scenario.favorites {
                // A favourites list with content, through the production model.
                for item in library.catalogResults.all.items.prefix(5) { library.toggleFavorite(item) }
                library.selectedPresetID = FavoritePresets.defaultID(for: kind)
                for _ in 0..<100 where library.isFiltering { try await Task.sleep(nanoseconds: 20_000_000) }
                try require(library.catalogResults.all.items.count == 5, "The favourites fixture did not filter the catalogue.")
            }
            if scenario.dock == "overflow-folders" {
                guard let item = library.catalogItem(id: "fixture-movie-7") else {
                    throw CatalogUIFailure.assertion("Missing film for the overflow folders.")
                }
                let ids = (1...18).compactMap { library.createDockSection(name: "Dossier \($0)", folded: true) }
                try require(ids.count == 18 && library.assignDock(DockShortcut(item: item), to: Set(ids)),
                            "All overflow folders must contain the film reached by the keyboard.")
            } else if let dock = scenario.dock {
                // What a user keeps in the dock, through the production model:
                // shortcuts in two sections, a film left unfinished, a
                // channel watched, and a list of favourites as a folder.
                func title(_ id: String) throws -> IPTVItem {
                    guard let item = library.catalogItem(id: id) else { throw CatalogUIFailure.assertion("Missing fixture title \(id).") }
                    return item
                }
                let series = try title("fixture-series")
                let general: Set<String> = [DockShelf.defaultSectionID]
                try require(library.assignDock(DockShortcut(item: try title("fixture-live-0")), to: general)
                            && library.assignDock(DockShortcut(item: try title("fixture-movie-1")), to: general),
                            "The dock fixture could not keep its first shortcuts.")
                let light = dock == "light" || dock == "folders"
                if !light {
                    try require(library.assignDock(DockShortcut(item: series), to: [], creating: "Le soir"), "The dock fixture could not create its section.")
                    let evening: Set<String> = [library.dockShelf.sections[1].id]
                    try require(library.assignDock(DockShortcut(series: series, season: 3), to: evening)
                                && library.assignDock(DockShortcut(series: series, episode: seasons[11].episodes[14]), to: evening),
                                "The dock fixture could not keep a season and an episode.")
                } else {
                    try require(library.assignDock(DockShortcut(item: series), to: general), "The dock fixture could not keep its series.")
                }
                if dock == "many" {
                    for index in 6...11 {
                        try require(library.assignDock(DockShortcut(item: try title("fixture-movie-\(index)")), to: general),
                                    "The dock fixture could not keep its many shortcuts.")
                    }
                }
                let list = FavoritePresets.defaultID(for: .movie)
                for id in ["fixture-movie-0", "fixture-movie-2", "fixture-movie-3", "fixture-movie-5", "fixture-movie-8"] {
                    library.toggleFavorite(try title(id), in: list)
                }
                library.setDockStack(list, shown: true)
                if dock == "folders" {
                    // A folder of the dock with its own icon and a film, and
                    // inside it a folder that holds two films and a series.
                    func keep(_ shortcut: DockShortcut, in folder: String) -> Bool {
                        library.assignDock(shortcut, to: library.dockShelf.sections(holding: shortcut.id).union([folder]))
                    }
                    guard let evening = library.createDockSection(name: "Soirée", folded: true),
                          let classics = library.createDockSection(name: "Classiques", folded: true, in: evening) else {
                        throw CatalogUIFailure.assertion("The dock fixture could not make its folders.")
                    }
                    library.setDockSymbol(evening, "popcorn.fill")
                    try require(keep(DockShortcut(item: try title("fixture-movie-6")), in: evening)
                                && keep(DockShortcut(item: try title("fixture-movie-7")), in: classics)
                                && keep(DockShortcut(item: try title("fixture-movie-9")), in: classics)
                                && keep(DockShortcut(item: series), in: classics),
                                "The dock fixture could not fill its folders.")
                }
                if !light { library.visitDock(DockShortcut(item: try title("fixture-live-5"))) }
                library.visitDock(DockShortcut(item: try title("fixture-movie-4")))
                playback.recordFixtureProgress(id: "fixture-movie-4", seconds: 2_520, duration: 6_480)
                try require(library.dockShelf.contains("fixture-live-0") && library.dockShelf.showsStack(list)
                            && library.dockShelf.recents.first?.id == "fixture-movie-4", "The dock fixture is not what the scenario expects.")
            }
            if kind == .series {
                playback.recordFixtureProgress(id: "fixture-series-s12-e13", seconds: 2510, duration: 2520)
                playback.recordFixtureProgress(id: "fixture-series-s12-e14", seconds: 900, duration: 2520)
                playback.recordFixtureProgress(id: "fixture-series-s1-e1", seconds: 2510, duration: 2520)
                playback.recordFixtureProgress(id: "fixture-series-s1-e2", seconds: 900, duration: 2520)
            }
            defer { playback.clearFixtureProgress() }
            let selected = library.catalogResults.all.items.first
            // Keep the dock contents identical while comparing a film the viewer has previously visited.
            if exerciseFilmRoute, let selected { library.visitDock(DockShortcut(item: selected)) }
            if scenario.detail, kind == .movie, let selected {
                let portrait = artworkRoot.appendingPathComponent("fixture-person-camille.png")
                cache(try fixtureArtwork(width: 120, height: 180, index: 1,
                                         title: "CAMILLE", subtitle: "PORTRAIT LOCAL"), at: portrait)
                let credits = IPTVTitleCredits(
                    cast: [IPTVPersonCredit(name: "Camille Morel", role: "La projectionniste", portraitURL: portrait),
                           IPTVPersonCredit(name: "Gabriel Martin", role: "Le musicien"),
                           IPTVPersonCredit(name: "Louise Perrin", role: "L’ancienne comédienne")],
                    directors: [IPTVPersonCredit(name: "Alexandre Laurent")],
                    producers: [IPTVPersonCredit(name: "Marion Dumas")])
                library.cacheFixtureInfo(IPTVTitleInfo(details: selected.details, backdropURL: selected.backdropURL,
                                                       credits: credits), for: selected)
            }
            let playerItem = scenario.player == "episode-paused" ? seasons.last?.episodes.first : selected
            if let mode = scenario.player, let item = playerItem {
                // The published state of a media that plays, and nothing else:
                // no engine starts and no connection opens.
                if mode == "live" || mode == "banner" {
                    playback.showFixture(item, playing: true,
                                         audio: [PlaybackTrack(id: "a1", title: "Français", selected: true),
                                                 PlaybackTrack(id: "a2", title: "Audiodescription", selected: false)])
                } else {
                    playback.showFixture(item, playing: mode != "episode-paused", fraction: 0.357, elapsed: "42:10", duration: "1:58:00",
                                         audio: [PlaybackTrack(id: "a1", title: "Français", selected: true),
                                                 PlaybackTrack(id: "a2", title: "Anglais (version originale)", selected: false),
                                                 PlaybackTrack(id: "a3", title: "Espagnol", selected: false)],
                                         subtitles: [PlaybackTrack(id: "s1", title: "Français", selected: false),
                                                     PlaybackTrack(id: "s2", title: "Français (malentendants)", selected: false),
                                                     PlaybackTrack(id: "s3", title: "Anglais", selected: false)])
                }
            }
            // With keys to play, the panel stands before the first of them;
            // otherwise it comes over the screen, as when a list is asked for again.
            if let loading = scenario.loading, !scenario.actions.isEmpty { library.showLoadingFixture(loading) }
            var observedFocus: String?
            var keysPlayed = false
            let root = ContentView(fixtureSelection: selected, fixtureSeasons: kind == .series ? seasons : [],
                                   fixtureOpenSeason: scenario.season, fixtureEpisodeID: scenario.season == nil ? nil : restoredEpisodeID, fixtureOpenItem: scenario.detail,
                                   fixtureSearchObservation: scenario.expectedFocus == nil && scenario.actions.isEmpty ? nil : {
                                       observedFocus = $0.focusID
                                       if $0.keysPlayed { keysPlayed = true }
                                   },
                                   fixtureOpenCountries: scenario.languages,
                                   fixtureSettingsPage: scenario.settings, fixtureFavorites: scenario.favorites,
                                   fixtureHome: scenario.home, fixturePlayerSettings: scenario.playerSettings,
                                   fixtureZone: scenario.zone, fixtureActions: scenario.actions,
                                   fixtureZapList: scenario.zapList, fixtureLists: scenario.lists,
                                   fixturePlayer: scenario.player != nil, fixtureHoldsControls: scenario.player != nil,
                                   fixtureTracksPanel: scenario.player == "tracks",
                                   fixtureBanner: scenario.player == "banner",
                                   fixtureStudio: scenario.studio, fixtureStudioStart: scenario.studioStart,
                                   fixtureLiveGuide: scenario.liveGuide)
                .environmentObject(library).environmentObject(playback)
                .environment(\.locale, Locale(identifier: InterfaceLanguage.resolve(fixtureLanguage)))
                .environment(\.layoutDirection, InterfaceLanguage.rightToLeft.contains(InterfaceLanguage.resolve(fixtureLanguage)) ? .rightToLeft : .leftToRight)
                .preferredColorScheme(.dark)
                .environment(\.scenePhase, .active)
            // The picture of the previous scenario's window says nothing of
            // this one's.
            SelectionStage.benchPictureID = nil
            let host = NSHostingView(rootView: root)
            let size = CatalogCaptureOptions.size
            let window = CatalogCaptureOptions.window(title: "FluxIPTV — \(scenario.filename.replacingOccurrences(of: ".png", with: ""))")
            window.contentView = host
            host.frame = CGRect(origin: .zero, size: size)
            CatalogCaptureOptions.show(window)
            // Let actual SwiftUI tasks fill artwork and the bundled backdrop,
            // then let the native compositor settle before caching the view.
            try await Task.sleep(nanoseconds: 1_500_000_000)
            if scenario.season != nil {try await Task.sleep(nanoseconds: 1_500_000_000)}
            if let loading = scenario.loading, scenario.actions.isEmpty {
                library.showLoadingFixture(loading)
                try await Task.sleep(nanoseconds: 900_000_000)
            }
            if !scenario.actions.isEmpty {
                // The keys are played one after the other from half a second
                // after the window shows. Fourteen of them took longer than
                // the delay above on a hosted machine, and the selection was
                // read on the way, four icons short of the folder: the
                // screen says when the last key has been played, and what
                // that key started is then given the time to settle.
                var waited = false
                for _ in 0..<400 where !keysPlayed {
                    waited = true
                    try await Task.sleep(nanoseconds: 50_000_000)
                }
                if waited { try await Task.sleep(nanoseconds: 400_000_000) }
            }
            // The picture of the selected film or series comes once the
            // selection has rested: the capture waits for it, and for its fade.
            if scenario.kind != .live, !scenario.home, scenario.settings == nil, scenario.player == nil, library.synchronization == nil {
                var waited = false
                for _ in 0..<60 where SelectionStage.benchPictureID == nil {
                    waited = true
                    try await Task.sleep(nanoseconds: 50_000_000)
                }
                if waited { try await Task.sleep(nanoseconds: 600_000_000) }
            }
            host.layoutSubtreeIfNeeded()
            window.displayIfNeeded()
            CATransaction.flush()
            try await Task.sleep(nanoseconds: 300_000_000)
            try require((playback.playingItem == nil || scenario.player != nil) && playback.player.currentItem == nil,
                        "\(scenario.filename) unexpectedly started main playback (item=\(playback.playingItem?.id ?? "none"), native=\(playback.player.currentItem != nil)).")
            let filename = scenario.filename
            if !scenario.actions.isEmpty {
                try require(keysPlayed, "\(filename): the keys \(scenario.actions) had not all been played after twenty seconds; the selection was on \(observedFocus ?? "nothing").")
            }
            if let expected = scenario.expectedFocus {
                // "…*": an identifier that is made when the scenario is, known by how it begins.
                let reached = expected.hasSuffix("*") ? observedFocus?.hasPrefix(String(expected.dropLast())) == true : observedFocus == expected
                try require(reached,
                            "\(filename): the keys \(scenario.actions) left the selection on \(observedFocus ?? "nothing"), not on \(expected).")
                print("Keys \(scenario.actions.map { "\($0)" }.joined(separator: " ")) → \(expected).")
            }
            if let expected = scenario.expectedPlaying {
                try require(playback.playingItem?.id == expected && playback.isPlaying,
                            "\(filename): the keys \(scenario.actions) left \(playback.playingItem?.id ?? "nothing") on screen, not \(expected).")
            }
            if scenario.loading != nil {
                // The panel has the one control « Annuler »: OK on it, or Back,
                // gives the load up; no other key touches the screen behind.
                let givesUp = scenario.actions.contains(.back) || scenario.actions.contains(.select)
                try require((library.synchronization == nil) == givesUp,
                            "\(filename): only OK on « Annuler » or Back gives the screen back, the keys were \(scenario.actions).")
            }
            for (key, expected) in scenario.expectedDefaults.sorted(by: { $0.key < $1.key }) {
                let saved = UserDefaults.standard.object(forKey: key)
                try require((saved as AnyObject?)?.isEqual(expected) == true,
                            "\(filename): the keys \(scenario.actions) left \(key) at \(saved.map { "\($0)" } ?? "nothing"), not \(expected).")
            }
            do {
                if ["catalog-tv.png", "catalog-films-pages.png"].contains(filename) {
                    try await verifyCatalogPointer(in: host, window: window, live: kind == .live)
                }
                try await capture(host, window: window, to: output.appendingPathComponent(filename))
                if scenario.player != nil && !scenario.playerSettings {
                    try require(mountedZoneControls(in: host).isEmpty, "Zone controls appeared over video in " + filename)
                    if scenario.player == "episode-paused" {
                        try require(playback.playingItem?.id == playerItem?.id && !playback.isPlaying, "Expected the paused episode.")
                    }
                }
                // A screen that is one part has no plan of its parts: the home
                // screen, the sheet of a series ("si on a qu'une zone tu peux
                // le virer l'indicateur c inutile", David, 2/12). The sheet of
                // a film keeps its catalogue behind it, whole and out of sight.
                if ["home.png", "series-episode-detail.png"].contains(filename) {
                    try require(mountedZoneControls(in: host).isEmpty, "The plan of the parts shows on a screen that is one part: " + filename)
                }
                if scenario.measuredDockEdge != nil || ["catalog-navigation-top.png", "settings-sources.png",
                                                       "dock-hidden.png"].contains(filename) {
                    let zones = try verifyZonePlace(in: host, place: filename == "settings-sources.png" ? .heading : .searchRow,
                                                    besideRightDock: scenario.measuredDockEdge == .trailing)
                    let encoder = JSONEncoder()
                    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
                    let path = output.appendingPathComponent(filename.replacingOccurrences(of: ".png", with: "-zones.json"))
                    try encoder.encode(zones).write(to: path, options: .atomic)
                }
                if let edge = scenario.measuredDockEdge, let selected {
                    _ = try await verifyDockLayout(in: host, window: window, edge: edge, selected: selected,
                                                   filmPlayback: exerciseFilmRoute ? playback : nil,
                                                   report: output.appendingPathComponent(filename.replacingOccurrences(of: ".png", with: "-layout.json")))
                }
                if filename.hasPrefix("catalog-navigation-") {
                    try verifyCatalogNavigation(in: host)
                }
                if filename == "dock-dossier-favoris.png" {
                    try await verifyFolderFanFavorites(library: library)
                }
                if filename == "dock-overflow.png" || filename == "dock-full.png" {
                    try verifyDockClearance(in: host)
                }
                if scenario.detail {
                    try verifyDetailBox(in: host, requireFullScreen: true, expectsTrailerKey: filename == "movie-detail.png",
                                        reportURL: output.appendingPathComponent(filename.replacingOccurrences(of: ".png", with: "-box.json")))
                }
                if ["catalog-films-pages.png", "catalog-tv.png", "keys-axis-horizontal.png"].contains(filename) {
                    try verifyWholeCatalogRows(in: host, kind: kind, selectedID: selected?.id,
                                               reportURL: output.appendingPathComponent(filename.replacingOccurrences(of: ".png", with: "-rows.json")))
                }
            }
            catch {
                let message = "\(filename): \(error)"
                fputs("FAIL: \(message)\n", stderr)
                captureFailures.append(message)
            }
            window.orderOut(nil)
            window.contentView = nil
            window.close()
            print(String(format: "Catalogue stage %@ finished in %.2f s", filename, ProcessInfo.processInfo.systemUptime - start))
            await Task.yield()
        }
        try require(captureFailures.isEmpty, captureFailures.joined(separator: "\n"))
        if CatalogCaptureOptions.only?.contains("loading-keys") ?? true {
            try await verifyLoadingKeys(source: source, items: items)
        }
        if CatalogCaptureOptions.background || CatalogCaptureOptions.only != nil {
            print("Local capture run: skipping the catalogue search submission scenarios.")
            return
        }
        let playback = PlaybackController()
        defer { playback.stop() }
        try await verifySearchSubmission(source: source, items: items, playback: playback)
    }

    @MainActor private static func nativeKey(_ character: String, code: UInt16, in window: NSWindow, modifiers: NSEvent.ModifierFlags = [],
                                             routeBackgroundWindow: Bool = false) throws {
        for type in [NSEvent.EventType.keyDown, .keyUp] {
            guard let event = NSEvent.keyEvent(with: type, location: .zero, modifierFlags: modifiers,
                                               timestamp: ProcessInfo.processInfo.systemUptime,
                                               windowNumber: window.windowNumber, context: nil,
                                               characters: character, charactersIgnoringModifiers: character,
                                               isARepeat: false, keyCode: code) else {
                throw CatalogUIFailure.assertion("AppKit could not create the fixture keystroke.")
            }
            if CatalogCaptureOptions.background {
                // NSApp delivers keyboard events to its key window. A background
                // capture has none; address the fixture window's responder chain.
                if !routeBackgroundWindow || !FluxRemoteKeys.routeBackgroundFixtureKey(event, in: window) {
                    window.sendEvent(event)
                }
            } else {
                NSApp.sendEvent(event)
            }
        }
    }

    @MainActor private static func verifyLiveProgrammeKeyboard(output: URL) async throws {
        beginStage("player-programmes.png")
        let source = IPTVSource(id: UUID(), name: "Guide local", kind: .m3uFile)
        let item = IPTVItem(id: "guide-keyboard-channel", sourceID: source.id, name: "Canal Horizon", group: "Culture",
                            logoURL: nil, kind: .live, directURL: nil, xtreamStreamID: nil, fileExtension: nil, epgChannelID: "horizon")
        let library = IPTVLibrary(catalogFixture: source, items: [item], kind: .live)
        let now = Date()
        let stamp = DateFormatter()
        stamp.locale = Locale(identifier: "en_US_POSIX")
        stamp.timeZone = TimeZone(secondsFromGMT: 0)
        stamp.dateFormat = "yyyyMMddHHmmss Z"
        func time(_ seconds: TimeInterval) -> String { stamp.string(from: now.addingTimeInterval(seconds)) }
        let xml = """
        <tv><channel id="horizon"><display-name>Canal Horizon</display-name></channel>
        <programme channel="horizon" start="\(time(-600))" stop="\(time(1200))"><title>Les phares</title><desc>Visite du phare.</desc></programme>
        <programme channel="horizon" start="\(time(1200))" stop="\(time(4800))"><title>La traversée</title><desc>Le carnet de bord.</desc></programme>
        </tv>
        """
        try await library.installGuideFixture(Data(xml.utf8), sourceID: source.id)
        let playback = PlaybackController()
        playback.showFixture(item, playing: true)
        defer { playback.stop() }
        let root = ContentView(fixtureSelection: item, fixturePlayer: true, fixtureBanner: true)
            .environmentObject(library).environmentObject(playback).environment(\.scenePhase, .active)
            .preferredColorScheme(.dark)
        let host = NSHostingView(rootView: root)
        let window = CatalogCaptureOptions.window(title: "FLUX — Programmes")
        window.contentView = host
        CatalogCaptureOptions.show(window)
        defer { window.close() }

        func control(_ view: NSView, _ identifier: String = "programme-card") -> CatalogDetailControlProbeView? {
            guard !view.isHidden else { return nil }
            if let probe = view as? CatalogDetailControlProbeView,
               probe.controlIdentifier == identifier, probe.visibleRect.intersects(probe.bounds) { return probe }
            for child in view.subviews { if let found = control(child, identifier) { return found } }
            return nil
        }
        func expect(_ title: String, contains text: String) async throws {
            for _ in 0..<120 {
                if let value = control(host)?.spokenText, value.hasPrefix(title + "\n"), value.contains(text) { return }
                try await Task.sleep(nanoseconds: 25_000_000)
            }
            throw CatalogUIFailure.assertion("Expected native programme \(title) containing \(text), got \(control(host)?.spokenText ?? "no card").")
        }
        for _ in 0..<100 where window.firstResponder == nil || !window.isKeyWindow {
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        // The player's first focus arrives after its SwiftUI view is mounted.
        try await Task.sleep(nanoseconds: 300_000_000)
        let right = "\u{f703}"
        try nativeKey(right, code: 124, in: window, modifiers: [.function, .numericPad])
        try await expect("Les phares", contains: "La traversée")
        guard let initialCard = control(host)?.bounds.size, let initialPanel = control(host, "programme-panel")?.bounds.size else {
            throw CatalogUIFailure.assertion("Missing mounted programme card or panel for geometry comparison.")
        }
        func verifyDimensions(_ state: String) throws {
            try require(control(host)?.bounds.size == initialCard && control(host, "programme-panel")?.bounds.size == initialPanel,
                        "The native Mac programme card or panel changed size for \(state).")
        }
        try nativeKey(right, code: 124, in: window, modifiers: [.function, .numericPad])
        try await expect("La traversée", contains: "Canal Horizon")
        try verifyDimensions("upcoming programme")
        try nativeKey("\r", code: 36, in: window)
        try await expect("La traversée", contains: "Le carnet de bord.")
        try verifyDimensions("detail")
        print("Mac EPG dimensions: panel \(initialPanel), card \(initialCard).")
        try await capture(host, window: window, to: output.appendingPathComponent("player-programmes.png"))
        try nativeKey("\u{1b}", code: 53, in: window)
        try nativeKey("\u{f702}", code: 123, in: window, modifiers: [.function, .numericPad])
        try await expect("Les phares", contains: "La traversée")
        try nativeKey("\u{1b}", code: 53, in: window)
        for _ in 0..<100 where control(host) != nil { try await Task.sleep(nanoseconds: 20_000_000) }
        try require(control(host) == nil && playback.isPlaying && playback.playingItem?.id == item.id,
                    "Closing the programme browser must keep its live channel playing.")
        print("PASS: AppKit arrow, Return and Escape keys browsed listings and details and restored the live picture.")
    }

    /// Navigate the programme grid in a real window. Only the XML listings and channels are fixtures.
    @MainActor private static func verifyProgrammeGuide(output: URL, controller: ProgrammeGuideController?) async throws {
        beginStage(controller == nil ? "guide-tv.png" : "off-screen guide controller")
        let source = IPTVSource(id: UUID(), name: "Guide local", kind: .m3uFile)
        let names = ["Horizon", "Studio Cinéma", "Panorama", "Grand Sport", "Ondes", "Canal sans guide"]
        let titles = [["Le large", "Les gardiens du phare", "Traversée de nuit", "Carnet des îles"],
                      ["Travelling", "Le grand atelier", "Première séance", "La relève"],
                      ["Panorama matin", "Le journal", "Regards croisés", "Le grand reportage"],
                      ["Avant-match", "En piste", "Chrono", "Retour au stade"],
                      ["À l’affiche", "Sessions acoustiques", "Jazz en scène", "Ondes de nuit"]]
        let fixtures: [(symbol: String, background: NSColor)] = [
            ("sun.horizon.fill", .systemTeal), ("film.fill", .systemPink), ("mountain.2.fill", .systemIndigo),
            ("figure.run", .systemOrange), ("waveform", .systemPurple)
        ]
        let pictures = FileManager.default.temporaryDirectory.appendingPathComponent("FluxGuideLogos-" + UUID().uuidString)
        let channels = try names.enumerated().map { index, name in
            var url: URL?
            if fixtures.indices.contains(index) {
                let fixture = fixtures[index]
                let local = pictures.appendingPathComponent("channel-\(index).png")
                cache(try guideLogo(symbol: fixture.symbol, background: fixture.background), at: local)
                url = local
            }
            return IPTVItem(id: "guide-\(index)", sourceID: source.id, name: name, group: "Démo", logoURL: url,
                            kind: .live, directURL: nil, xtreamStreamID: nil, fileExtension: nil, epgChannelID: "tv.\(index)")
        }
        let library = IPTVLibrary(catalogFixture: source, items: channels, kind: .live)
        let now = Date()
        let clock = DateFormatter()
        clock.locale = Locale(identifier: "en_US_POSIX")
        clock.timeZone = TimeZone(secondsFromGMT: 0)
        clock.dateFormat = "yyyyMMddHHmmss Z"
        var xml = "<tv>"
        for (index, row) in titles.enumerated() {
            xml += "<channel id=\"tv.\(index)\"><display-name>\(names[index])</display-name></channel>"
            let offsets = [-66, -8, 24 + index * 3, 73 + index, 143]
            for (slot, title) in row.enumerated() {
                let start = clock.string(from: now.addingTimeInterval(Double(offsets[slot]) * 60))
                let stop = clock.string(from: now.addingTimeInterval(Double(offsets[slot+1]) * 60))
                let summary = index == 0 ? "Sur le littoral, une équipe veille sur le phare et accompagne les navires au passage de la marée." : "Une émission de démonstration du guide FLUX."
                xml += "<programme channel=\"tv.\(index)\" start=\"\(start)\" stop=\"\(stop)\"><title>\(title)</title><desc>\(summary)</desc></programme>"
            }
        }
        try await library.installGuideFixture(Data((xml + "</tv>").utf8), sourceID: source.id)
        var closed = false
        var keyTrace = [String]()
        var playerFocus: CatalogSearchFocusSnapshot?
        let playback = PlaybackController()
        defer { playback.stop() }
        let screen: AnyView
        if let controller {
            screen = AnyView(ProgrammeGuideView(progress: library.guideProgress, channels: library.guideChannels.all, initial: channels[0], mode: .playerOverlay,
                                                controller: controller, watch: { _ in }, close: { closed = true }))
        } else {
            playback.showFixture(channels[0], playing: true)
            screen = AnyView(ContentView(fixtureSelection: channels[0], fixtureSearchObservation: { playerFocus = $0 },
                                         fixturePlayer: true, fixtureBanner: true))
        }
        let host = NSHostingView(rootView: screen.environmentObject(library).environmentObject(playback)
            .environment(\.locale, Locale(identifier: "fr_FR")).environment(\.scenePhase, .active)
            .environment(\.guideKeyTrace, { keyTrace.append($0) }).preferredColorScheme(.dark))
        let window = CatalogCaptureOptions.window(title: "FLUX — Guide TV")
        window.contentView = host
        CatalogCaptureOptions.show(window)
        defer { window.close() }

        func observation(_ view: NSView) -> CatalogDetailControlProbeView? {
            if let probe = view as? CatalogDetailControlProbeView, probe.controlIdentifier.hasPrefix("guide-view-") { return probe }
            return view.subviews.lazy.compactMap(observation).first
        }
        func expect(_ title: String, detail: Bool = false, requireGridFocus: Bool = false, after step: String) async throws {
            var enteredFromHeader = false
            for _ in 0..<120 {
                if let probe = observation(host), probe.controlIdentifier == "guide-view-" + title,
                   probe.selectedControl == detail {
                    if !requireGridFocus || probe.spokenText.hasPrefix("focus=\(title),") { return }
                    if CatalogCaptureOptions.background, !enteredFromHeader, probe.spokenText.hasPrefix("focus=close,") {
                        // An inactive host can start on the header's Back button.
                        // Its real Down action must enter the highlighted listing.
                        enteredFromHeader = true
                        try press(.down)
                        print("Background guide entered the current programme from the Back button with Down.")
                    }
                }
                try await Task.sleep(nanoseconds: 25_000_000)
            }
            let responder = window.firstResponder.map { String(describing: type(of: $0)) } ?? "none"
            let probe = observation(host)
            throw CatalogUIFailure.assertion("Guide after \(step) expected \(title), detail=\(detail); selection=\(probe?.controlIdentifier ?? "none"), \(probe?.spokenText ?? ""), keyWindow=\(window.isKeyWindow), firstResponder=\(responder). Trace: \(keyTrace.suffix(24).joined(separator: " | ")).")
        }
        let suspendedKeys = FluxRemoteKeys(defaults: UserDefaults(suiteName: "DockIPTV.Smoke.remote-keys")!)
        suspendedKeys.suspended = true
        func restoringDirection(_ action: RemoteKeyAction) -> Bool {
            guard let direction = RemoteAction(rawValue: action.rawValue) else { return false }
            return controller?.returningDirection?(direction) ?? false
        }
        func press(_ action: RemoteAction) throws {
            keyTrace.append("\(controller == nil ? "NSEvent" : "controller") \(action)")
            if let controller {
                try require(controller.handle(action), "Guide ignored \(action) in its window.")
                return
            }
            let arrows: NSEvent.ModifierFlags = [.numericPad, .function]
            switch action {
            case .left: try nativeKey("\u{F702}", code: 123, in: window, modifiers: arrows, routeBackgroundWindow: true)
            case .right: try nativeKey("\u{F703}", code: 124, in: window, modifiers: arrows, routeBackgroundWindow: true)
            case .down: try nativeKey("\u{F701}", code: 125, in: window, modifiers: arrows, routeBackgroundWindow: true)
            case .up: try nativeKey("\u{F700}", code: 126, in: window, modifiers: arrows, routeBackgroundWindow: true)
            case .select: try nativeKey("\r", code: 36, in: window, routeBackgroundWindow: true)
            case .back: try nativeKey("\u{1B}", code: 53, in: window, routeBackgroundWindow: true)
            default: throw CatalogUIFailure.assertion("Unexpected guide fixture command \(action).")
            }
        }
        if controller == nil {
            func expectPlayerFocus(_ id: String) async throws {
                for _ in 0..<120 where playerFocus?.focusID != id || (!CatalogCaptureOptions.background && !window.isKeyWindow) {
                    try await Task.sleep(nanoseconds: 25_000_000)
                }
                try require((CatalogCaptureOptions.background || window.isKeyWindow) && playerFocus?.focusID == id,
                            "Expected player control \(id), got \(playerFocus?.focusID ?? "none").")
            }
            try await expectPlayerFocus("cinema-controls")
            try press(.right)
            try await expectPlayerFocus(PlayerProgrammeBrowser.card)
            try press(.down)
            try await expectPlayerFocus(PlayerProgrammeBrowser.guide)
            try press(.select)
        }
        try await expect("Les gardiens du phare", requireGridFocus: true, after: "opening on the first programme")
        if controller == nil {
            try await capture(host, window: window, to: output.appendingPathComponent("guide-tv.png"))
        }
        // A key-down can arrive before AppKit publishes the preceding focus
        // change. Send the real commands in one main-actor turn.
        let burstStart = keyTrace.count
        for action in [RemoteAction.right, .right, .left, .left, .down, .up, .right, .select] {
            try press(action)
        }
        let expectedMoves = [
            "Les gardiens du phare → Traversée de nuit", "Traversée de nuit → Carnet des îles",
            "Carnet des îles → Traversée de nuit", "Traversée de nuit → Les gardiens du phare",
            "Les gardiens du phare → Le grand atelier", "Le grand atelier → Les gardiens du phare",
            "Les gardiens du phare → Traversée de nuit"
        ].map { "move " + $0 }
        let actualMoves = keyTrace.dropFirst(burstStart).filter { $0.hasPrefix("move ") }
        try require(Array(actualMoves) == expectedMoves,
                    "Rapid guide keys took the wrong path: " + actualMoves.joined(separator: " | "))
        try await expect("Traversée de nuit", detail: true, after: "seven rapid arrows and Return")
        try press(.back)
        try press(.left)
        try await expect("Les gardiens du phare", after: "returning from the rapid navigation")
        print("PASS: Seven consecutive arrows reached seven ordered destinations and Return opened the last programme.")
        try press(.right)
        try await expect("Traversée de nuit", after: "Right")
        try press(.left)
        try await expect("Les gardiens du phare", after: "Left")
        try press(.down)
        try await expect("Le grand atelier", after: "Down")
        try press(.up)
        try await expect("Les gardiens du phare", after: "Up")
        for pass in 1...8 {
            try press(.right)
            try await expect("Traversée de nuit", after: "Right before details #\(pass)")
            try press(.select)
            try await expect("Traversée de nuit", detail: true, after: "Return #\(pass)")
            try press(.back)
            // Alternate a mounted grid and consecutive keys before the responder updates.
            if !pass.isMultiple(of: 2) {
                try await expect("Traversée de nuit", after: "Escape from details #\(pass)")
            }
            try require(!closed && observation(host) != nil, "Escape closed the guide before returning from details.")
            let previousEvents = keyTrace.count
            if controller != nil && pass.isMultiple(of: 2) {
                let left = RemoteKeyStroke("key.arrowLeft")
                try require(!suspendedKeys.began(left, editingText: true, responderDirection: restoringDirection)
                            && !suspendedKeys.began(.init(left.code, systemModifier: true), responderDirection: restoringDirection),
                            "The pending guide took a text or system shortcut.")
                try require(suspendedKeys.began(left, responderDirection: restoringDirection), "The window router lost the first arrow while the detail responder was leaving.")
                try require(!suspendedKeys.began(left, repeating: true, responderDirection: restoringDirection) && !suspendedKeys.ended(left) && !suspendedKeys.began(left, responderDirection: restoringDirection),
                            "The restored guide still intercepted a repeat, release or subsequent press.")
            } else {
                try press(.left)
            }
            try await expect("Les gardiens du phare", after: "Left after details #\(pass)")
            let handled = keyTrace.dropFirst(previousEvents).filter { $0.hasPrefix("handle left from ") }
            try require(handled.count == 1, "Left after details #\(pass) reached the guide \(handled.count) times.")
        }
        let intercepted = keyTrace.filter { $0 == "window left while restoring" }.count
        print("PASS: Eight detail returns received exactly one Left each; the window routed \(intercepted) during focus restoration.")
        try press(.back)
        if controller == nil {
            for _ in 0..<120 where observation(host) != nil { try await Task.sleep(nanoseconds: 25_000_000) }
            try require(observation(host) == nil && playback.playingItem?.id == channels[0].id,
                        "Escape did not return from the programme guide to the original live channel.")
        } else {
            try require(closed, "Escape did not leave the programme guide.")
        }
        print("PASS: \(controller == nil ? "AppKit" : "Off-screen controller") programme grid, four directions across programmes and channels, full details and restored grid navigation.")
        window.orderOut(nil)
        if !CatalogCaptureOptions.background { try await verifyHomeAndSearchAndTVGuide(library: library) }
    }

    /// On-demand Xtream guide fixture: current programmes, short & long shows,
    /// accented titles, a channel without programme, and a programme crossing midnight.
    static func onDemandGuideProgrammes(for item: IPTVItem, now: Date = Date(), calendar: Calendar = .current) -> [EPGProgramme] {
        let id = item.xtreamStreamID ?? item.id
        let dayStart = calendar.startOfDay(for: now)
        let midnightStart = dayStart.addingTimeInterval(23 * 3600 + 15 * 60)
        let midnightEnd = dayStart.addingTimeInterval(25 * 3600 + 5 * 60)
        func show(_ title: String, _ startMin: Double, _ endMin: Double, _ summary: String? = nil, _ category: String? = nil) -> EPGProgramme {
            EPGProgramme(channelID: id, title: title,
                         start: now.addingTimeInterval(startMin * 60),
                         end: now.addingTimeInterval(endMin * 60),
                         summary: summary, category: category)
        }
        switch id {
        case "101":
            return [
                show("Édition spéciale", -45, -10, "Retour sur l’actualité régionale.", "Information"),
                show("Les gardiens du phare", -10, 35, "Sur le littoral, une équipe veille sur le phare et accompagne les navires au passage de la marée.", "Documentaire"),
                show("Météo côtière", 35, 45, "Prévisions maritimes et marées.", "Météo"),
                show("Cinéma d’été : L’œil du crépuscule", 45, 180, "Long métrage restauré en version originale sous-titrée.", "Cinéma"),
                EPGProgramme(channelID: id, title: "Nuit étoilée", start: midnightStart, end: midnightEnd,
                             summary: "Concert acoustique enregistré en direct jusqu’après minuit.", category: "Musique")
            ]
        case "102":
            return [
                show("Les Enfants du Paradis", -30, 110, "Chef-d’œuvre restauré en deux époques.", "Cinéma"),
                show("Court-métrage : Le quai", 110, 125, "Un instantané de quinze minutes.", "Cinéma"),
                EPGProgramme(channelID: id, title: "Séance de minuit", start: midnightStart.addingTimeInterval(15 * 60),
                             end: midnightEnd.addingTimeInterval(20 * 60),
                             summary: "Cinéma de répertoire à cheval sur minuit.", category: "Cinéma")
            ]
        case "103":
            return [
                show("Flash éco", -5, 7, "Les marchés en douze minutes.", "Économie"),
                show("Journal télévisé", 7, 37, "Toute l’actualité nationale et internationale.", "Information"),
                show("Débat d’été", 37, 82, "Invités et analyses en direct.", "Débat"),
                show("Météo des régions", 82, 92, "Tendances pour demain.", "Météo")
            ]
        case "104":
            return [
                show("Avant-match", -25, -5, "Compositions et dernières nouvelles.", "Sport"),
                show("Tournoi d’été — Finale", -5, 130, "Retransmission intégrale en direct.", "Sport"),
                EPGProgramme(channelID: id, title: "Résumé de la nuit", start: midnightStart.addingTimeInterval(20 * 60),
                             end: midnightEnd.addingTimeInterval(-10 * 60),
                             summary: "Les meilleurs moments de la journée sportive.", category: "Sport")
            ]
        case "105":
            return [
                show("À l’affiche", -15, 25, "Rencontre autour des sorties de la semaine.", "Culture"),
                show("Théâtre d’aujourd’hui", 25, 125, "Captation intégrale au festival.", "Spectacle"),
                EPGProgramme(channelID: id, title: "Jazz après minuit", start: midnightStart, end: midnightEnd,
                             summary: "Archives sonores et créations contemporaines.", category: "Musique")
            ]
        default:
            // Channel without programme ("Canal sans guide")
            return []
        }
    }

    /// Captures the programme guide driven by an Xtream-like on-demand fixture source.
    @MainActor private static func captureOnDemandGuide(output: URL) async throws {
        beginStage("guide-ondemand.png")
        configureDefaults()
        let source = IPTVSource(id: UUID(), name: "Fournisseur Xtream démo", kind: .xtream)
        let specs: [(id: String, name: String, symbol: String, color: NSColor)?] = [
            ("101", "Horizon", "sun.horizon.fill", .systemTeal),
            ("102", "Studio Cinéma", "film.fill", .systemPink),
            ("103", "Panorama Info", "mountain.2.fill", .systemIndigo),
            ("104", "Grand Sport", "figure.run", .systemOrange),
            ("105", "Ondes Culture", "waveform", .systemPurple),
            nil
        ]
        let pictures = FileManager.default.temporaryDirectory.appendingPathComponent("FluxOnDemandGuideLogos-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: pictures) }
        let channels: [IPTVItem] = try specs.enumerated().map { index, spec in
            if let spec {
                let local = pictures.appendingPathComponent("xtream-\(spec.id).png")
                cache(try guideLogo(symbol: spec.symbol, background: spec.color), at: local)
                return IPTVItem(id: "xtream-guide-\(spec.id)", sourceID: source.id, name: spec.name, group: "Démo Xtream",
                                logoURL: local, kind: .live, directURL: nil, xtreamStreamID: spec.id, fileExtension: nil,
                                epgChannelID: "xt.\(spec.id)")
            }
            return IPTVItem(id: "xtream-guide-106", sourceID: source.id, name: "Canal sans guide", group: "Démo Xtream",
                            logoURL: nil, kind: .live, directURL: nil, xtreamStreamID: "106", fileExtension: nil,
                            epgChannelID: nil)
        }
        let library = IPTVLibrary(xtreamGuideFixture: source, items: channels, kind: .live)
        let now = Date()
        library.installOnDemandGuideFixture(sourceID: source.id) { item in
            Self.onDemandGuideProgrammes(for: item, now: now)
        }
        let guide = ProgrammeGuideView(progress: library.guideProgress, channels: library.guideChannels.all, initial: channels[0], mode: .embedded,
                                       watch: { _ in }, close: {})
            .environmentObject(library).environment(\.locale, Locale(identifier: "fr_FR"))
            .padding(24).background(FluxBackdrop())
        let host = NSHostingView(rootView: guide)
        let window = CatalogCaptureOptions.window(title: "FLUX — Guide TV à la demande")
        window.contentView = host
        CatalogCaptureOptions.show(window)
        defer { window.close() }
        for _ in 0..<120 {
            if library.currentProgramme(for: channels[0], at: now) != nil && library.guideStatus == .ready { break }
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        try require(library.isGuideOnDemand, "Expected Xtream fixture source to use on-demand guide.")
        try require(library.guideStatus == .ready, "Expected on-demand guide status .ready, got \(library.guideStatus).")
        try require(library.currentProgramme(for: channels[0], at: now)?.title == "Les gardiens du phare",
                    "Expected current programme for Horizon via on-demand path.")
        try require(library.currentProgramme(for: channels[5], at: now) == nil,
                    "Expected channel without programme to remain empty.")
        try await Task.sleep(nanoseconds: 400_000_000)
        try await capture(host, window: window, to: output.appendingPathComponent("guide-ondemand.png"))
        print("PASS: on-demand Xtream guide fixture rendered current, short, long, accented, midnight-crossing and empty channels.")
    }

    /// Captures the TV room with the new embedded Guide TV (two themes: default red selection
    /// and Neon theme) plus a programme detail view, using the on-demand Xtream guide fixture.
    @MainActor private static func captureLiveRoomGuide(output: URL) async throws {
        beginStage("guide-room.png")
        configureDefaults()
        let source = IPTVSource(id: UUID(), name: "Fournisseur Xtream démo", kind: .xtream)
        let specs: [(id: String, name: String, group: String, symbol: String, color: NSColor)?] = [
            ("101", "Horizon", "Documentaires", "sun.horizon.fill", .systemTeal),
            ("102", "Studio Cinéma", "Cinéma", "film.fill", .systemPink),
            ("103", "Panorama Info", "Actualités", "mountain.2.fill", .systemIndigo),
            ("104", "Grand Sport", "Sports", "figure.run", .systemOrange),
            ("105", "Ondes Culture", "Culture", "waveform", .systemPurple),
            nil
        ]
        let pictures = FileManager.default.temporaryDirectory.appendingPathComponent("FluxLiveRoomGuideLogos-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: pictures) }
        let channels: [IPTVItem] = try specs.map { spec in
            if let spec {
                let local = pictures.appendingPathComponent("room-\(spec.id).png")
                cache(try guideLogo(symbol: spec.symbol, background: spec.color), at: local)
                return IPTVItem(id: "xtream-guide-\(spec.id)", sourceID: source.id, name: spec.name, group: spec.group,
                                logoURL: local, kind: .live, directURL: nil, xtreamStreamID: spec.id, fileExtension: nil,
                                epgChannelID: "xt.\(spec.id)")
            }
            return IPTVItem(id: "xtream-guide-106", sourceID: source.id, name: "Canal sans guide", group: "Divers",
                            logoURL: nil, kind: .live, directURL: nil, xtreamStreamID: "106", fileExtension: nil,
                            epgChannelID: nil)
        }
        let library = IPTVLibrary(xtreamGuideFixture: source, items: channels, kind: .live)
        let now = Date()
        library.installOnDemandGuideFixture(sourceID: source.id) { item in
            Self.onDemandGuideProgrammes(for: item, now: now)
        }
        let playback = PlaybackController()

        func renderRoom(theme: FluxDockTheme, filename: String, actions: [RemoteAction] = []) async throws {
            UserDefaults.standard.set(theme.rawValue, forKey: FluxDockTheme.storageKey)
            UserDefaults.standard.set(SelectionColor.red.rawValue, forKey: SelectionColor.storageKey)
            let resolvedLanguage = InterfaceLanguage.resolve(fixtureLanguage)
            let root = ContentView(fixtureSelection: channels[0], fixtureActions: actions, fixtureLiveGuide: true)
                .environmentObject(library).environmentObject(playback)
                .environment(\.locale, Locale(identifier: resolvedLanguage))
                .environment(\.layoutDirection, InterfaceLanguage.rightToLeft.contains(resolvedLanguage) ? .rightToLeft : .leftToRight)
                .environment(\.scenePhase, .active).preferredColorScheme(.dark)
            let host = NSHostingView(rootView: root)
            let window = CatalogCaptureOptions.window(title: "FLUX — Guide TV")
            window.contentView = host
            CatalogCaptureOptions.show(window)
            defer { window.close() }
            for _ in 0..<120 {
                if library.currentProgramme(for: channels[0], at: now) != nil && library.guideStatus == .ready { break }
                try await Task.sleep(nanoseconds: 25_000_000)
            }
            try await Task.sleep(nanoseconds: actions.isEmpty ? 450_000_000 : 1_200_000_000)
            try await capture(host, window: window, to: output.appendingPathComponent(filename))
        }

        try await renderRoom(theme: .glass, filename: "guide-room-default.png")
        try await renderRoom(theme: .neon, filename: "guide-room-neon.png")
        try await renderRoom(theme: .glass, filename: "guide-room-detail.png", actions: [.select])
        print("PASS: TV room embedded Guide TV captured in default red selection, Neon theme, and programme detail.")
    }

    /// The panel where the form of a source shows it, at the size of that form.
    @MainActor private static func captureLoadingForm(output: URL) async throws {
        beginStage("loading-form.png")
        configureDefaults()
        let library = IPTVLibrary(unavailableCatalogFixture: IPTVSource(id: UUID(), name: "Source", kind: .xtream), kind: .live)
        var loading = ListLoading()
        loading.begin(.live)
        library.showLoadingFixture(loading, hasList: false)
        let window = CatalogCaptureOptions.window(title: "FLUX — Source")
        let host = NSHostingView(rootView: ListLoadingScreen(cancel: {}).frame(width: 680, height: 650)
            .clipShape(RoundedRectangle(cornerRadius: 12))
            .frame(maxWidth: .infinity, maxHeight: .infinity).background(Color(white: 0.16))
            .environmentObject(library).preferredColorScheme(.dark))
        window.contentView = host
        CatalogCaptureOptions.show(window)
        defer { window.close() }
        try await Task.sleep(nanoseconds: 1_200_000_000)
        try await capture(host, window: window, to: output.appendingPathComponent("loading-form.png"))
    }

    /// The keys of a Mac on the panel of a load and after it, as a keyboard
    /// sends them. The panel has the focus of the window and goes with it:
    /// whatever the load ends on, a key must still be heard.
    @MainActor private static func verifyLoadingKeys(source: IPTVSource, items: [IPTVItem]) async throws {
        func key(_ character: String, code: UInt16, in window: NSWindow, repeats: Int = 0, arrow: Bool = false) throws {
            for step in 0...(repeats + 1) {
                guard let event = NSEvent.keyEvent(with: step > repeats ? .keyUp : .keyDown, location: .zero,
                                                   modifierFlags: arrow ? [.numericPad, .function] : [],
                                                   timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                                                   context: nil, characters: character, charactersIgnoringModifiers: character,
                                                   isARepeat: step > 0 && step <= repeats, keyCode: code) else {
                    throw CatalogUIFailure.assertion("AppKit could not create the fixture keystroke.")
                }
                // Straight to the window, which is not the key one in the background.
                window.sendEvent(event)
            }
        }
        var partway = ListLoading()
        partway.begin(.live)
        for place in ["home", "settings", "catalogue"] {
            beginStage("loading keys, " + place)
            configureDefaults()
            let library = IPTVLibrary(catalogFixture: source, items: items, kind: .movie)
            let playback = PlaybackController()
            defer { playback.stop() }
            var seen: CatalogSearchFocusSnapshot?
            let root = ContentView(fixtureSelection: place == "catalogue" ? library.catalogResults.all.items.first : nil,
                                   fixtureSearchObservation: { seen = $0 },
                                   fixtureSettingsPage: place == "settings" ? .sources : nil, fixtureHome: place == "home")
                .environmentObject(library).environmentObject(playback)
                .environment(\.scenePhase, .active).preferredColorScheme(.dark)
            let host = NSHostingView(rootView: root)
            let window = CatalogCaptureOptions.window(title: "FLUX — Touches du chargement")
            window.contentView = host
            CatalogCaptureOptions.show(window)
            defer { window.close() }
            func pause(_ seconds: Double = 0.7) async throws { try await Task.sleep(nanoseconds: UInt64(seconds * 1_000_000_000)) }
            func at() -> String { "logical=\(seen?.focusID ?? "nil"), native=\(seen?.nativeFocusID ?? "nil")" }
            func until(_ what: String, _ condition: () -> Bool) async throws {
                for _ in 0..<80 { if condition() { return }; try await Task.sleep(nanoseconds: 25_000_000) }
                throw CatalogUIFailure.assertion("Loading keys, \(place): \(what); \(at()).")
            }
            try await pause(1.2)
            if place == "settings" {
                // From the dock into the column, as with the keys of a keyboard.
                try key("\u{F700}", code: 126, in: window, arrow: true)
                try await until("Up did not enter the settings") { seen?.focusID?.hasPrefix(DeskKeys.pagePrefix) == true }
            }
            for ending in ["list", "message", "Escape"] {
                let before = seen?.focusID
                library.showLoadingFixture(partway)
                try await pause()
                // The arrows do nothing on the panel: its one key keeps them,
                // and no key goes past it.
                let arrows: [UInt16: String] = [123: "\u{F702}", 124: "\u{F703}", 125: "\u{F701}", 126: "\u{F700}"]
                for code in [UInt16(123), 124, 125, 126] {
                    try key(arrows[code]!, code: code, in: window, arrow: true)
                }
                try await pause(0.2)
                try require(library.synchronization != nil && seen?.focusID == before, "Loading keys, \(place): an arrow went past the panel; \(at()).")
                switch ending {
                case "Escape":
                    // Held, it gives the load up once and goes no further.
                    try key("\u{1B}", code: 53, in: window, repeats: 4)
                    try await until("Escape did not give the load up") { library.synchronization == nil }
                    try await pause()
                    try require(seen?.focusID == before, "Loading keys, \(place): Escape held went past the panel; \(at()).")
                case "message":
                    library.endLoadingFixture(message: "Message de la fixture")
                    try await pause()
                    try require(library.alertMessage != nil, "Loading keys, \(place): no message to read.")
                    try key("\u{F703}", code: 124, in: window, arrow: true)
                    try await pause(0.2)
                    try require(seen?.focusID == before && library.alertMessage != nil, "Loading keys, \(place): an arrow moved under the message; \(at()).")
                    try key("\r", code: 36, in: window)
                    try await until("Return did not close the message") { library.alertMessage == nil }
                default:
                    library.endLoadingFixture()
                }
                try await pause()
                try require(seen?.focusID == before, "Loading keys, \(place): the selection was on \(before ?? "nil") before the load (\(ending)); \(at()).")
                // The next arrow moves the selection again, and the next one brings it back.
                let (away, back): (UInt16, UInt16) = place == "settings" ? (125, 126) : (124, 123)
                try key(arrows[away]!, code: away, in: window, arrow: true)
                try await until("no arrow is heard after the load (\(ending))") { seen?.focusID != before }
                try key(arrows[back]!, code: back, in: window, arrow: true)
                try await until("the arrow back is not heard after the load (\(ending))") { seen?.focusID == before }
                try await pause(0.3)
            }
            print("Loading keys, \(place): \(at()).")
        }
        print("PASS: keys of the loading panel: arrows stay on it, Escape held gives the load up once, message and list give the keys back on home, settings and catalogue.")
    }

    /// Verifies (1) Home has no Guide TV pill and Up stops on the dock, (2) Home → Recherche → Escape
    /// returns to Home on Recherche, and (3) TV room → Guide TV → grid → detail → Escape chain → column.
    @MainActor private static func verifyHomeAndSearchAndTVGuide(library: IPTVLibrary) async throws {
        beginStage("tv-guide and search-back keyboard")
        var observed: CatalogSearchFocusSnapshot?
        let root = ContentView(fixtureSearchObservation: { observed = $0 }, fixtureHome: true)
            .environmentObject(library).environmentObject(PlaybackController())
            .environment(\.scenePhase, .active).preferredColorScheme(.dark)
        let host = NSHostingView(rootView: root)
        let window = CatalogCaptureOptions.window(title: "FLUX — Accueil, recherche et guide TV")
        window.contentView = host
        CatalogCaptureOptions.show(window)
        defer { window.close() }

        func guideProbe(_ view: NSView) -> CatalogDetailControlProbeView? {
            if let probe = view as? CatalogDetailControlProbeView, probe.controlIdentifier.hasPrefix("guide-view-") { return probe }
            return view.subviews.lazy.compactMap(guideProbe).first
        }
        func expectFocus(_ expected: String, after action: String) async throws {
            for _ in 0..<120 {
                if window.isKeyWindow, observed?.focusID == expected, guideProbe(host) == nil { return }
                try await Task.sleep(nanoseconds: 25_000_000)
            }
            throw CatalogUIFailure.assertion("After \(action), expected \(expected), logical=\(observed?.focusID ?? "nil"), native=\(observed?.nativeFocusID ?? "nil"), guide=\(guideProbe(host)?.controlIdentifier ?? "closed").")
        }
        let liveDock = FluxDockItem.live.focusID
        let searchDock = FluxDockItem.search.focusID
        let arrow: NSEvent.ModifierFlags = [.numericPad, .function]
        try await expectFocus(liveDock, after: "home appearance")
        try require(mountedZoneControls(in: host).isEmpty, "The home screen is one part: no plan of the parts stands in its corner.")
        // Up from the home dock: no hidden home-guide target stands behind it.
        // The live shelf of this fixture stands above the bar: Up reaches its
        // first tile, and Back brings the remote down to the bar before the walk.
        try nativeKey("\u{F700}", code: 126, in: window, modifiers: arrow)
        try await Task.sleep(nanoseconds: 150_000_000)
        try require(observed?.focusID != "home-guide", "Home bar must not expose home-guide.")
        if observed?.focusID?.hasPrefix("home-tile-") == true {
            try nativeKey("\u{1B}", code: 53, in: window)
            try await Task.sleep(nanoseconds: 150_000_000)
        }

        // Home → Recherche → Escape → Home with focus on Recherche.
        for _ in 0..<6 where observed?.focusID != searchDock {
            try nativeKey("\u{F703}", code: 124, in: window, modifiers: arrow)
            try await Task.sleep(nanoseconds: 60_000_000)
        }
        try await expectFocus(searchDock, after: "walking home dock to Recherche")
        try nativeKey("\r", code: 36, in: window)
        try await Task.sleep(nanoseconds: 250_000_000)
        try nativeKey("\u{1B}", code: 53, in: window)
        try await Task.sleep(nanoseconds: 250_000_000)
        // The first Escape releases the field and gives the keys back; the
        // next one is Back, which closes the search on the icon of the bar.
        // A key sent while the field still holds the window is not heard, so
        // Back is offered again until the focus stands on Recherche.
        for _ in 0..<3 where observed?.focusID != searchDock {
            try nativeKey("\u{1B}", code: 53, in: window)
            try await Task.sleep(nanoseconds: 300_000_000)
        }
        try await expectFocus(searchDock, after: "Escape from Recherche back to Home")
        print("PASS: Home has no Guide TV pill; Home → Recherche → Escape returned to Home on Recherche.")
    }

    /// Small channel identities carry a simple silhouette that remains legible at guide-row size.
    @MainActor private static func guideLogo(symbol: String, background: NSColor) throws -> CGImage {
        let w = 144, h = 88
        guard let context = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
              let image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?
                .withSymbolConfiguration(NSImage.SymbolConfiguration(pointSize: 64, weight: .bold)),
              let glyph = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
            throw CatalogUIFailure.assertion("Unable to draw guide logo " + symbol)
        }
        let bounds = CGRect(x: 0, y: 0, width: w, height: h)
        let scale = min(112 / CGFloat(glyph.width), 66 / CGFloat(glyph.height))
        let size = CGSize(width: CGFloat(glyph.width) * scale, height: CGFloat(glyph.height) * scale)
        context.setFillColor(background.cgColor)
        context.fill(bounds)
        context.clip(to: CGRect(x: (bounds.width - size.width) / 2, y: (bounds.height - size.height) / 2,
                                width: size.width, height: size.height), mask: glyph)
        context.setFillColor(NSColor.white.cgColor)
        context.fill(bounds)
        guard let logo = context.makeImage() else { throw CatalogUIFailure.assertion("Unable to finish guide logo.") }
        return logo
    }

    /// Send keys to the native search field and inspect the picker as displayed.
    @MainActor private static func verifyCountrySearch(output: URL) async throws {
        beginStage("country-search.png")
        let entries = [("DE", "Allemagne", 1), ("ES", "Espagne", 2), ("FR", "France", 3), ("US", "États-Unis", 4)]
        var selectionChanges = 0
        let picker = LiveCountryPicker(entries: entries, live: true, selection: ["FR"], select: { _ in selectionChanges += 1 }, close: {})
            .preferredColorScheme(.dark)
        let host = NSHostingView(rootView: picker.frame(maxWidth: .infinity, maxHeight: .infinity))
        let window = CatalogCaptureOptions.window(title: "FLUX — Pays")
        window.contentView = host
        CatalogCaptureOptions.show(window)
        defer { window.close() }

        func visibleControls(_ view: NSView) -> [CatalogDetailControlProbeView] {
            // LazyVStack retains the NSViews for old results, hidden and clipped.
            guard !view.isHidden else { return [] }
            if let row = view as? CatalogDetailControlProbeView {
                return row.visibleRect.intersects(row.bounds) ? [row] : []
            }
            return view.subviews.flatMap(visibleControls)
        }
        func visibleIDs() -> Set<String> {
            Set(visibleControls(host).map(\.controlIdentifier))
        }
        for _ in 0..<100 where !(window.firstResponder is NSTextView) {
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        guard let editor = window.firstResponder as? NSTextView else {
            throw CatalogUIFailure.assertion("Country search did not focus its native text field.")
        }
        let keyCodes: [Character: UInt16] = ["a": 0, "s": 1, "d": 2, "g": 5, "z": 6, "e": 14, "t": 17, "p": 35, "n": 45]
        for (query, expected) in [("de", ["DE"]), ("pagne", ["ES"]), ("etats", ["US"]), ("zz", []), ("", ["all", "DE", "ES", "FR", "US"])] {
            editor.selectAll(nil)
            if query.isEmpty { try nativeKey("\u{7f}", code: 51, in: window) }
            for character in query {
                guard let keyCode = keyCodes[character] else { throw CatalogUIFailure.assertion("Missing fixture key for \(character).") }
                try nativeKey(String(character), code: keyCode, in: window)
            }
            let expectedIDs: Set<String> = expected.isEmpty ? ["country-search-empty"] : Set(expected.map { "country-search-result-\($0)" })
            for _ in 0..<100 where visibleIDs() != expectedIDs { try await Task.sleep(nanoseconds: 20_000_000) }
            try require(editor.string == query, "The native country search field received \(editor.string) instead of \(query).")
            try require(visibleIDs() == expectedIDs, "Country search for \(query) displayed \(visibleIDs().sorted()), expected \(expectedIDs.sorted()).")
        }
        try require(selectionChanges == 0 && visibleControls(host).filter(\.selectedControl).map(\.controlIdentifier) == ["country-search-result-FR"],
                    "Typing and clearing a country search lost the selected country.")
        try await capture(host, window: window, to: output.appendingPathComponent("country-search.png"))
        print("PASS: native country search matches ISO code, country name and unaccented input, shows its empty state, and retains the selected country.")
    }

    /// Exercise the production submit handler against the real 150 ms filter,
    /// including an immediate second OK while old matches are still visible.
    @MainActor private static func verifySearchSubmission(source: IPTVSource, items: [IPTVItem], playback: PlaybackController) async throws {
        let scenarios: [(query: String, expected: String?, replacement: String?)] = [
            ("dunes", "fixture-movie-1", nil),
            // Nothing found: the remote stays in the column of the search.
            ("no-matching-flux-title", "search-kind-movie", nil),
            ("dunes", nil, "port")
        ]
        for scenario in scenarios {
            beginStage("search \(scenario.query) → \(scenario.replacement ?? scenario.query)")
            let library = IPTVLibrary(catalogFixture: source, items: items, kind: .movie)
            let original = library.catalogResults.all.items.first
            try require(original?.id != "fixture-movie-1", "The search fixture needs a different old first item.")
            var observations: [CatalogSearchFocusSnapshot] = []
            let root = ContentView(fixtureSelection: original, fixtureSearchSubmission: scenario.query,
                                   fixtureSearchObservation: { observations.append($0) })
                .environmentObject(library).environmentObject(playback)
                .preferredColorScheme(.dark).environment(\.scenePhase, .active)
            let host = NSHostingView(rootView: root)
            let window = NSWindow(contentRect: CGRect(x: 30, y: 30, width: 1440, height: 900),
                                  styleMask: [.titled], backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false
            window.contentView = host
            window.makeKeyAndOrderFront(nil)
            defer { window.orderOut(nil); window.close() }

            for _ in 0..<100 {
                if observations.contains(where: { $0.query == scenario.query && $0.filtering && $0.pending }) { break }
                try await Task.sleep(nanoseconds: 10_000_000)
            }
            try require(observations.contains(where: { $0.query == scenario.query && $0.filtering && $0.pending }),
                        "Search submission did not defer focus while the real filter was running.")
            if let replacement = scenario.replacement { library.search = replacement }
            let finalQuery = scenario.replacement ?? scenario.query
            var stableSamples = 0
            for _ in 0..<160 {
                if let last = observations.last, last.query == finalQuery, !last.filtering, !last.pending,
                   scenario.expected == nil || (last.focusID == scenario.expected && last.nativeFocusID == scenario.expected) {
                    stableSamples += 1
                    if stableSamples >= 4 { break }
                } else { stableSamples = 0 }
                try await Task.sleep(nanoseconds: 25_000_000)
            }
            guard let final = observations.last else { throw CatalogUIFailure.assertion("No search focus observation arrived.") }
            let trace = observations.map {
                "query=\($0.query), filtering=\($0.filtering), pending=\($0.pending), focus=\($0.focusID ?? "nil"), native=\($0.nativeFocusID ?? "nil")"
            }.joined(separator: " | ")
            print("SEARCH_FOCUS_TRACE: \(trace)")
            try require(final.query == finalQuery && !final.filtering && !final.pending && stableSamples >= 4,
                        "Search focus did not settle or cancel within the bounded deadline.")
            if let expected = scenario.expected {
                try require(final.focusID == expected && final.nativeFocusID == expected,
                            "Submit focused logical=\(final.focusID ?? "nil"), native=\(final.nativeFocusID ?? "nil") instead of the current result \(expected).")
            } else {
                try require(library.catalogResults.all.items.map(\.id) == ["fixture-movie-2"],
                            "The replacement query did not supply the current catalogue.")
                try require(!observations.contains(where: { $0.query == finalQuery && $0.focusID == "fixture-movie-1" }),
                            "A superseded search stole focus after its query changed.")
            }
            try require(observations.allSatisfy { $0.heldItemID == nil } && library.selectedItemID == nil && playback.playingItem == nil,
                        "The early OK opened an old search result while filtering.")
            print("PASS: debounced search '\(scenario.query)'\(scenario.replacement.map { " → '\($0)'" } ?? "") deferred/cancelled focus and rejected stale OK.")
        }
    }

    /// Measure the mounted cards against the actual clipped scroll frame.
    /// No layout formula or assumed inset belongs here: a sliver of the next
    /// row must fail even when the core layout calculations agree with each other.
    @MainActor private static func verifyCatalogPointer(in host: NSView, window: NSWindow, live: Bool) async throws {
        let liftPrefix = live ? "live-lift-" : "sleeve-lift-"
        let cellPrefix = live ? "live-channel-" : "catalog-card-"
        func descendants(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(descendants) }
        func lifts() -> [String] {
            descendants(host).compactMap { $0 as? CatalogDetailControlProbeView }
                .map(\.controlIdentifier).filter { $0.hasPrefix(liftPrefix) }
        }
        let views = descendants(host)
        let cells = views.compactMap { $0 as? CatalogDetailControlProbeView }
        let receivers = views.compactMap { $0 as? CatalogCellPointerView }
        // This fixture calls mouseMoved directly. AppKit can defer installing
        // tracking areas even after a visible window has laid out its cells.
        receivers.forEach { $0.updateTrackingAreas() }
        var previous: CatalogCellPointerView?
        var move: NSEvent?
        let ids = cells.map(\.controlIdentifier).filter { $0.hasPrefix(cellPrefix) }.prefix(2)
        try require(ids.count == 2, "Missing pointer test cells")
        for id in ids.map({ String($0.dropFirst(cellPrefix.count)) }) {
            guard let cell = cells.first(where: { $0.controlIdentifier == cellPrefix + id }) else {
                throw CatalogUIFailure.assertion("Missing fixed cell " + id)
            }
            let bounds = cell.convert(cell.bounds, to: nil)
            let point = CGPoint(x: bounds.midX, y: bounds.midY)
            let targets = receivers.filter { view in
                view.window === window && view.trackingAreas.contains {
                    ($0.owner as? NSView) === view && $0.options.contains([.activeInKeyWindow, .mouseEnteredAndExited, .mouseMoved])
                        && ($0.options.contains(.inVisibleRect) ? view.visibleRect : $0.rect).contains(view.convert(point, from: nil))
                }
            }
            guard targets.count == 1, let target = targets.first,
                  let event = NSEvent.mouseEvent(with: .mouseMoved, location: point, modifierFlags: [],
                                                 timestamp: 0, windowNumber: window.windowNumber, context: nil,
                                                 eventNumber: 1, clickCount: 0, pressure: 0) else {
                throw CatalogUIFailure.assertion("Expected one active AppKit tracking area at the center of \(id), found \(targets.count).")
            }
            target.mouseMoved(with: event)
            previous?.mouseExited(with: event)
            try await Task.sleep(nanoseconds: 450_000_000)
            let enlarged = lifts()
            let selected = descendants(host).compactMap { $0 as? CatalogDetailControlProbeView }.filter(\.selectedControl).map(\.controlIdentifier)
            try require(enlarged == [liftPrefix + id], "Pointer movement on \(id) produced enlarged=\(enlarged), selected=\(selected)")
            previous = target
            move = event
        }
        if let move { previous?.mouseExited(with: move) }
        try await Task.sleep(nanoseconds: 450_000_000)
        try require(lifts().isEmpty, "Leaving the grid kept the last tile enlarged.")
        print("PASS: two fixed AppKit hit areas selected their \(live ? "TV" : "film") tiles and leaving the grid cleared the zoom.")
    }

    @MainActor private static func verifyCatalogNavigation(in host: NSView) throws {
        func views(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(views) }
        let probes = views(host).compactMap { $0 as? CatalogDetailControlProbeView }
            .filter { !$0.isHiddenOrHasHiddenAncestor && $0.window === host.window }
        func frame(_ id: String) throws -> CGRect {
            let matches = probes.filter { $0.controlIdentifier == id }
            guard matches.count == 1, let view = matches.first else { throw CatalogUIFailure.assertion("Expected one " + id) }
            return view.convert(view.bounds, to: host)
        }
        let back = try frame(DeskZone.backID), home = try frame(DeskZone.homeID)
        let map = try frame("desk-zone-hint"), grid = try frame("catalog-grid-viewport")
        func above(_ a: CGRect, _ b: CGRect) -> Bool { host.isFlipped ? a.maxY <= b.minY : a.minY >= b.maxY }
        let headerContainsBack = above(back, grid)
        try require(headerContainsBack && abs(back.midY - home.midY) < 1
                    && home.minX >= back.maxX && home.minX - back.maxX < back.width,
                    "Back and Home must be adjacent in the header.")
        let icons = probes.filter { $0.controlIdentifier.hasPrefix("navigation-") }
        let overlaps = icons.compactMap { probe -> String? in
            let icon = probe.convert(probe.bounds, to: host)
            guard [grid, map].contains(where: { box in
                let area = icon.intersection(box)
                return !area.isNull && area.width > 1 && area.height > 1
            }) else { return nil }
            return "\(probe.controlIdentifier) \(icon)"
        }
        try require(!icons.isEmpty && overlaps.isEmpty, "Dock icons overlap grid \(grid) or zone indicator \(map): \(overlaps)")
    }

    private struct ZoneCornerSample: Codable {
        let group: CGRect, map: CGRect, key: CGRect
    }

    @MainActor private static func mountedZoneControls(in view: NSView) -> [String] {
        let ids = ["desk-zone-hint", "desk-zone-map", "desk-zone-key"]
        if let probe = view as? CatalogDetailControlProbeView, ids.contains(probe.controlIdentifier) { return [probe.controlIdentifier] }
        return view.subviews.flatMap { mountedZoneControls(in: $0) }
    }

    /// Where the plan of the parts stands: it closes the row of the search
    /// in a catalogue, or the heading of the page in the settings.
    private enum ZonePlace { case searchRow, heading }

    @MainActor private static func verifyZonePlace(in host: NSView, place: ZonePlace, besideRightDock: Bool) throws -> ZoneCornerSample {
        func views(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(views) }
        let probes = views(host).compactMap { $0 as? CatalogDetailControlProbeView }
            .filter { !$0.isHiddenOrHasHiddenAncestor && $0.window === host.window }
        func frame(_ id: String) throws -> CGRect {
            guard let probe = probes.first(where: { $0.controlIdentifier == id }),
                  probe.visibleRect.intersects(probe.bounds) else { throw CatalogUIFailure.assertion("Missing visible " + id) }
            let box = probe.convert(probe.bounds, to: host)
            return host.isFlipped ? box : CGRect(x: box.minX, y: host.bounds.maxY - box.maxY, width: box.width, height: box.height)
        }
        let zones = try ZoneCornerSample(group: frame("desk-zone-hint"), map: frame("desk-zone-map"), key: frame("desk-zone-key"))
        let group = zones.group.insetBy(dx: -1, dy: -1)
        let gap = max(zones.map.minX, zones.key.minX) - min(zones.map.maxX, zones.key.maxX)
        try require(group.contains(zones.map) && group.contains(zones.key) && abs(zones.key.midY-zones.map.midY) <= 1
                    && (-1...max(12, zones.key.width / 2)).contains(gap), "The zone key and map must stay side by side: \(zones)")
        try require(host.bounds.insetBy(dx: -1, dy: -1).contains(zones.group), "The plan of the parts leaves the window: \(zones)")
        switch place {
        case .searchRow:
            let panel = try frame("catalog-main-panel"), search = try frame("catalog-search-field")
            try require(abs(zones.group.maxX - panel.maxX) <= 1.5 && abs(zones.group.midY - search.midY) <= 1.5
                        && zones.group.minX >= search.maxX + 6,
                        "The plan of the parts must close the row of the search, at its height and on the edge of the panel: \(zones), panel=\(panel), search=\(search)")
            if besideRightDock {
                try require(zones.group.maxX < (try frame("catalog-dock")).minX, "The plan of the parts stands on the dock: \(zones)")
            }
        case .heading:
            // Inside the window of the page, not astride its edge.
            let right = host.bounds.maxX - zones.group.maxX
            try require(right >= 20 && zones.group.minY >= 12,
                        "The plan of the parts stands astride the window of the settings: \(zones)")
        }
        return zones
    }

    private struct DockLayoutSample: Codable {
        let window: CGRect
        let panel: CGRect?
        let sidebar: CGRect?
        let dock: CGRect?
        let viewport: CGRect?
        let search: CGRect?, topBand: CGRect?
        let zones: ZoneCornerSample?
        let cell: CGRect?
        let finalRow: CGRect?
        let fullRows: Int
        let partialCards: Int
        let detail: Bool
    }

    /// All rectangles are in window points with the origin at the top left.
    @MainActor private static func dockLayoutSample(in host: NSView, selected: IPTVItem) -> DockLayoutSample {
        func views(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(views) }
        let probes = views(host).compactMap { $0 as? CatalogDetailControlProbeView }
            .filter { !$0.isHiddenOrHasHiddenAncestor && $0.window === host.window }
        func rectangle(_ box: CGRect) -> CGRect {
            host.isFlipped ? box : CGRect(x: box.minX, y: host.bounds.maxY - box.maxY, width: box.width, height: box.height)
        }
        func frame(_ id: String) -> CGRect? {
            guard let probe = probes.first(where: { $0.controlIdentifier == id }) else { return nil }
            return rectangle(probe.convert(probe.bounds, to: host))
        }
        let viewport = frame("catalog-grid-viewport")
        let prefix = selected.kind == .live ? "live-channel-" : "catalog-card-"
        var full: [CGRect] = []
        var partial = 0
        if let viewport {
            for probe in probes where probe.controlIdentifier.hasPrefix(prefix) && !probe.selectedControl {
                let box = rectangle(probe.convert(probe.bounds, to: host))
                let inside = box.intersection(viewport)
                guard !inside.isNull, inside.height > 1, inside.width > 1 else { continue }
                if box.minY < viewport.minY - 1 || box.maxY > viewport.maxY + 1 { partial += 1 }
                else { full.append(box) }
            }
        }
        var centers: [CGFloat] = []
        for box in full where !centers.contains(where: { abs($0 - box.midY) <= 1 }) { centers.append(box.midY) }
        let finalRow = centers.max().map { y in
            full.filter { abs($0.midY - y) <= 1 }.reduce(CGRect.null) { $0.union($1) }
        }
        var zones: ZoneCornerSample?
        if let group = frame("desk-zone-hint"), let map = frame("desk-zone-map"), let key = frame("desk-zone-key") {
            zones = ZoneCornerSample(group: group, map: map, key: key)
        }
        return DockLayoutSample(window: host.bounds, panel: frame("catalog-main-panel"), sidebar: frame("catalog-sidebar"),
                                dock: frame("catalog-dock"), viewport: viewport, search: frame("catalog-search-field"), topBand: frame("catalog-top-band"), zones: zones,
                                cell: frame(prefix + selected.id),
                                finalRow: finalRow, fullRows: centers.count, partialCards: partial,
                                detail: frame("media-detail-fullscreen") != nil)
    }

    @MainActor private static func verifyDockLayout(in host: NSView, window: NSWindow, edge: FluxDockPosition,
                                                     selected: IPTVItem, filmPlayback: PlaybackController?, report: URL) async throws -> CGRect {
        func click(_ id: String) throws {
            func control(_ view: NSView) -> CatalogDetailControlProbeView? {
                guard !view.isHidden else { return nil }
                if let probe = view as? CatalogDetailControlProbeView, probe.controlIdentifier == id { return probe }
                return view.subviews.lazy.compactMap(control).first
            }
            guard let probe = control(host), probe.visibleRect.intersects(probe.bounds) else {
                throw CatalogUIFailure.assertion("Missing visible movie control " + id)
            }
            let point = probe.convert(CGPoint(x: probe.bounds.midX, y: probe.bounds.midY), to: nil)
            func event(_ type: NSEvent.EventType) throws -> NSEvent {
                guard let event = NSEvent.mouseEvent(with: type, location: point, modifierFlags: [],
                                                     timestamp: ProcessInfo.processInfo.systemUptime,
                                                     windowNumber: window.windowNumber, context: nil,
                                                     eventNumber: 1, clickCount: 1, pressure: type == .leftMouseDown ? 1 : 0) else {
                    throw CatalogUIFailure.assertion("AppKit could not create a movie click.")
                }
                return event
            }
            // AppKit controls can enter a tracking loop on mouseDown; have the matching release available.
            NSApp.postEvent(try event(.leftMouseUp), atStart: true)
            NSApp.sendEvent(try event(.leftMouseDown))
        }
        let before = dockLayoutSample(in: host, selected: selected)
        var samples = ["catalogue": before]
        if let filmPlayback {
            defer { filmPlayback.stop() }
            try click("catalog-card-" + selected.id)
            for _ in 0..<100 where !dockLayoutSample(in: host, selected: selected).detail {
                try await Task.sleep(nanoseconds: 25_000_000)
            }
            try await Task.sleep(nanoseconds: 450_000_000)
            samples["detail"] = dockLayoutSample(in: host, selected: selected)
            if samples["detail"]?.detail == true {
                try click("media-detail-play")
                for _ in 0..<120 where filmPlayback.playingItem?.id != selected.id || !filmPlayback.isPlaying {
                    try await Task.sleep(nanoseconds: 25_000_000)
                }
                if filmPlayback.playingItem?.id != selected.id || !filmPlayback.isPlaying {
                    print("Movie fixture expected \(selected.id), player=\(filmPlayback.playingItem?.id ?? "none"), opening=\(filmPlayback.opening), playing=\(filmPlayback.isPlaying)")
                }
                if filmPlayback.playingItem?.id == selected.id && filmPlayback.isPlaying {
                    for _ in 0..<80 where !mountedZoneControls(in: host).isEmpty { try await Task.sleep(nanoseconds: 25_000_000) }
                    try require(mountedZoneControls(in: host).isEmpty, "A zone indicator remained over the playing film.")
                    samples["player"] = dockLayoutSample(in: host, selected: selected)
                    try nativeKey("\u{1B}", code: 53, in: window)
                    for _ in 0..<120 where !dockLayoutSample(in: host, selected: selected).detail {
                        try await Task.sleep(nanoseconds: 25_000_000)
                    }
                    samples["detailAfterPlayback"] = dockLayoutSample(in: host, selected: selected)
                }
            }
            try nativeKey("\u{1B}", code: 53, in: window)
            for _ in 0..<100 where dockLayoutSample(in: host, selected: selected).detail {
                try await Task.sleep(nanoseconds: 25_000_000)
            }
            try await Task.sleep(nanoseconds: 450_000_000)
            samples["return"] = dockLayoutSample(in: host, selected: selected)
        }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(samples).write(to: report, options: .atomic)
        guard let panel = before.panel, let rail = before.dock, let column = before.sidebar,
              let viewport = before.viewport, let row = before.finalRow, before.cell != nil else {
            throw CatalogUIFailure.assertion("Missing native dock, panel, column or cards in " + report.lastPathComponent)
        }
        let tolerance: CGFloat = 1
        let fits = host.bounds.insetBy(dx: -tolerance, dy: -tolerance)
        let overlap = panel.intersection(rail)
        try require(fits.contains(panel) && fits.contains(rail) && fits.contains(row)
                    && (overlap.isNull || overlap.width <= tolerance || overlap.height <= tolerance),
                    "The catalogue, dock and last row must fit separately in the window. See " + report.lastPathComponent)
        switch edge {
        case .leading:
            try require(rail.maxX <= panel.minX + tolerance && rail.maxX <= column.minX + tolerance,
                        "The leading dock must sit left of the column and the catalogue.")
        case .trailing:
            try require(rail.minX >= panel.maxX - tolerance, "The trailing dock must sit right of the catalogue.")
        case .bottom:
            try require(panel.maxY <= rail.minY + tolerance, "The bottom dock needs its own row below the catalogue.")
        case .top: break
        }
        if edge != .bottom {
            try require(host.bounds.height - panel.maxY < 40, "The catalogue reserves a bottom strip with a side dock.")
        }
        try require(before.partialCards == 0 && before.fullRows > 0 && row.maxY <= viewport.maxY + tolerance
                    && viewport.maxY - row.maxY < row.height + 12,
                    "The last catalogue row must fit completely and use its viewport. See " + report.lastPathComponent)
        if let detail = samples["detail"], let after = samples["return"] {
            try require(!before.detail && detail.detail && !after.detail && samples["player"]?.detail == false
                        && samples["detailAfterPlayback"]?.detail == true,
                        "Expected catalogue → film details → playback → same details → catalogue. See " + report.lastPathComponent)
            func stable(_ a: CGRect?, _ b: CGRect?) -> Bool {
                guard let a, let b else { return false }
                return abs(a.minX-b.minX) <= tolerance && abs(a.minY-b.minY) <= tolerance
                    && abs(a.width-b.width) <= tolerance && abs(a.height-b.height) <= tolerance
            }
            guard let initialZones = before.zones else { throw CatalogUIFailure.assertion("Missing zone controls before opening the film.") }
            // The plan of the parts closes the row of the search: it keeps
            // its place with the catalogue, behind the sheet of a film too.
            for (stage, sample) in samples where stage != "player" {
                guard let zones = sample.zones else { throw CatalogUIFailure.assertion("Zone controls missing during " + stage) }
                try require(stable(initialZones.group, zones.group) && stable(initialZones.map, zones.map)
                            && stable(initialZones.key, zones.key), "Zone controls shifted during " + stage)
            }
            try require(stable(before.cell, after.cell) && stable(before.dock, after.dock)
                        && stable(before.panel, after.panel)
                        && samples.values.allSatisfy { sample in
                            (sample.cell == nil || stable(before.cell, sample.cell))
                                && (sample.dock == nil || stable(before.dock, sample.dock))
                        },
                        "The film cell or dock shifted across the detail presentation. See " + report.lastPathComponent)
        }
        print("PASS: \(report.lastPathComponent), \(before.fullRows) complete catalogue rows.")
        return panel
    }

    /// The top row of the fan of a folder opened the folder among the
    /// favourites: the column keeps it, selected, and its detail shows all
    /// that the folder holds at any depth — its own film and the films of
    /// the folder inside it, and never the settings (David, 6/12).
    @MainActor private static func verifyFolderFanFavorites(library: IPTVLibrary) async throws {
        guard let evening = library.dockShelf.sections.first(where: { $0.name == "Soirée" }) else {
            throw CatalogUIFailure.assertion("The folder fixture is gone.")
        }
        var items: [IPTVItem] = []
        for _ in 0..<100 {
            items = Array(library.catalogResults.all.items)
            if library.favoriteDockSectionID == evening.id,
               Set(items.map(\.id)).isSuperset(of: ["fixture-movie-6", "fixture-movie-7", "fixture-movie-9"]) { break }
            try await Task.sleep(nanoseconds: 100_000_000)
        }
        try require(library.favoriteDockSectionID == evening.id,
                    "The favourites do not show the folder of the fan: \(library.favoriteDockSectionID ?? "nothing").")
        try require(Set(items.map(\.id)) == Set(["fixture-movie-6", "fixture-movie-7", "fixture-movie-9"]),
                    "The detail of the folder shows \(items.map(\.id).sorted()), not all of what Soirée keeps at any depth.")
        print("PASS: the folder of the fan opened among the favourites, on the detail of all that it keeps")
    }

    @MainActor private static func verifyDockClearance(in host: NSView) throws {
        func views(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(views) }
        let probes = views(host).compactMap { $0 as? CatalogDetailControlProbeView }
            .filter { !$0.isHiddenOrHasHiddenAncestor && $0.window === host.window }
        guard let map = probes.first(where: { $0.controlIdentifier == "desk-zone-hint" }) else {
            throw CatalogUIFailure.assertion("Zone indicator missing from the dock fixture.")
        }
        let icons = probes.filter { $0.controlIdentifier.hasPrefix("navigation-") }
        try require((1...12).contains(icons.count), "Visible dock icons: \(icons.count)")
        let cluster = map.convert(map.bounds, to: host)
        let collisions = icons.filter { probe in
            let overlap = probe.convert(probe.bounds, to: host).intersection(cluster)
            return !overlap.isNull && overlap.width > 1 && overlap.height > 1
        }
        try require(collisions.isEmpty, "Dock icons touch the zone controls: " + collisions.map(\.controlIdentifier).joined(separator: ", "))

    }

    @MainActor private static func verifyWholeCatalogRows(in host: NSView, kind: IPTVMediaKind,
                                                          selectedID: String?, reportURL: URL) throws {
        func views(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(views) }
        func coordinates(_ frame: CGRect) -> [CGFloat] {
            guard !frame.isNull, !frame.isInfinite else { return [] }
            return [frame.minX, frame.minY, frame.width, frame.height]
        }
        let probes = views(host).compactMap { $0 as? CatalogDetailControlProbeView }
            .filter { !$0.isHiddenOrHasHiddenAncestor && $0.window === host.window }
        let viewports = probes.filter { $0.controlIdentifier == "catalog-grid-viewport" }
        let viewportFrame = viewports.count == 1 ? viewports[0].convert(viewports[0].bounds, to: host) : CGRect.zero
        let viewportVisible = viewports.count == 1 ? viewports[0].convert(viewports[0].visibleRect, to: host) : CGRect.zero
        let viewport = viewportFrame.intersection(viewportVisible).intersection(host.bounds)
        let prefix = kind == .live ? "live-channel-" : "catalog-card-"
        let cards = probes.filter { $0.controlIdentifier.hasPrefix(prefix) }
        var rectangles: [[String: Any]] = []
        var partial: [String] = []
        var wholeRows: [CGFloat] = []
        for card in cards {
            let frame = card.convert(card.bounds, to: host)
            let intersection = frame.intersection(viewport)
            let visible = !intersection.isNull && intersection.width > 1 && intersection.height > 1
            let selected = card.selectedControl || card.controlIdentifier == prefix + (selectedID ?? "")
            let whole = visible && frame.minY >= viewport.minY - 1 && frame.maxY <= viewport.maxY + 1
            if visible && !selected {
                if !whole { partial.append(card.controlIdentifier) }
                else if !wholeRows.contains(where: { abs($0 - frame.midY) <= 1 }) { wholeRows.append(frame.midY) }
            }
            rectangles.append([
                "identifier": card.controlIdentifier, "frame": coordinates(frame),
                "visibleIntersection": coordinates(intersection), "selectedExcluded": selected,
                "visibleMoreThanOnePoint": visible, "verticallyWhole": whole
            ])
        }
        let standardSize = abs(host.bounds.width - 1440) <= 1 && abs(host.bounds.height - 900) <= 1
        let minimumRows = standardSize ? (kind == .live ? 4 : 2) : 1
        let uniqueCards = Set(cards.map(\.controlIdentifier)).count == cards.count
        let passed = viewports.count == 1 && !viewport.isEmpty && !cards.isEmpty && uniqueCards
            && partial.isEmpty && wholeRows.count >= minimumRows
        let report: [String: Any] = [
            "status": passed ? "passed" : "failed", "kind": kind.rawValue,
            "observationMethod": "Noninteractive AppKit probes in the actual cards and clipped scroll frame; one-point coordinate tolerance, no inferred layout insets.",
            "hostFrame": coordinates(host.bounds), "viewportProbeCount": viewports.count,
            "viewportFrame": coordinates(viewportFrame), "viewportVisibleRect": coordinates(viewportVisible),
            "effectiveViewport": coordinates(viewport), "mountedCardCount": cards.count,
            "uniqueCardIdentifiers": uniqueCards, "completeRowCenters": wholeRows.sorted(),
            "minimumCompleteRows": minimumRows, "standardCaptureSize": standardSize,
            "partiallyVisibleUnselectedCards": partial.sorted(), "cards": rectangles
        ]
        try JSONSerialization.data(withJSONObject: report, options: [.prettyPrinted, .sortedKeys]).write(to: reportURL, options: .atomic)
        try require(passed, "The native catalogue must show at least \(minimumRows) complete rows and no partially visible unselected card. See \(reportURL.lastPathComponent); PNG retained.")
        print("PASS: \(reportURL.lastPathComponent): \(wholeRows.count) complete native rows, no partial next-row cards.")
    }

    /// « il sort que le son » (David, 14/12): two layers never hold one player, and the picture
    /// comes back to the tile when the screen that took it leaves first.
    @MainActor private static func verifyOnePictureAtATime() throws {
        let player = AVPlayer(), other = AVPlayer()
        let tile = PlayerPicture(AVPlayerLayer()), screen = PlayerPicture(AVPlayerLayer())
        func shown() -> String { (tile.layer.player === player ? "tile" : "") + (screen.layer.player === player ? "screen" : "") }
        func seenIn(_ picture: PlayerPicture) -> Bool { PlayerPicture.layer(showing: player) === picture.layer }
        tile.show(player)
        try require(shown() == "tile" && seenIn(tile), "A tile must show the player it is given.")
        screen.show(player)
        try require(shown() == "screen" && seenIn(screen), "The full-size player must take the picture from the tile.")
        tile.show(player)
        try require(shown() == "screen", "A tile drawn again on its way out must not take the picture back.")
        screen.show(nil)
        try require(shown() == "tile" && seenIn(tile), "The tile still there must have its picture back.")
        screen.show(player); tile.show(nil)
        try require(shown() == "screen" && seenIn(screen), "A tile that leaves must not take the picture with it.")
        screen.show(other)
        try require(shown() == "" && screen.layer.player === other && PlayerPicture.layer(showing: player) == nil,
                    "A screen given another player must let the first one go.")
        var passing: PlayerPicture? = PlayerPicture(AVPlayerLayer())
        tile.show(player); passing?.show(player); passing = nil
        screen.show(player)
        try require(shown() == "screen" && seenIn(screen), "A view gone without a word must not keep the picture.")
        tile.show(nil); screen.show(nil)
        try require(shown() == "" && PlayerPicture.layer(showing: player) == nil, "Nothing must be left of a picture nobody shows.")
    }

    @MainActor private static func verifyDetailBox(in host: NSView, requireFullScreen: Bool, expectsTrailerKey: Bool, reportURL: URL) throws {
        func views(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(views) }
        func playerLayers(_ layer: CALayer?) -> Int {
            guard let layer else { return 0 }
            return (layer is AVPlayerLayer ? 1 : 0) + (layer.sublayers ?? []).reduce(0) { $0 + playerLayers($1) }
        }
        let nativeViews = views(host)
        let probes = nativeViews.compactMap { $0 as? CatalogDetailControlProbeView }
            .filter { !$0.isHiddenOrHasHiddenAncestor && $0.window === host.window }
        let boxes = probes.filter { $0.controlIdentifier == "media-detail-box" }
        let frame = boxes.count == 1 ? boxes[0].convert(boxes[0].bounds, to: host) : CGRect.zero
        let visible = boxes.count == 1 ? boxes[0].convert(boxes[0].visibleRect, to: host) : CGRect.zero
        let large = frame.width >= 200 && frame.height >= 280 && frame.width < frame.height
        let fullyVisible = !frame.isEmpty && visible.insetBy(dx: -1, dy: -1).contains(frame) && host.bounds.insetBy(dx: -1, dy: -1).contains(frame)
        let playControls = probes.filter { $0.controlIdentifier == "media-detail-play" }
        let playFrame = playControls.count == 1 ? playControls[0].convert(playControls[0].bounds, to: host) : CGRect.zero
        let playViewport = playControls.count == 1 ? playControls[0].convert(playControls[0].visibleRect, to: host) : CGRect.zero
        // Play wears its sign only since the 19/12 (« juste des logos ») : a square key, no longer a long one.
        let playLarge = playFrame.width >= 40 && playFrame.height >= 40
        let playVisible = !playFrame.isEmpty && playViewport.insetBy(dx: -1, dy: -1).contains(playFrame) && host.bounds.insetBy(dx: -1, dy: -1).contains(playFrame)
        // The trailer key of a film keeps its place in the row, dimmed and
        // disabled when the film has none to play (David, 4/12); a series
        // fiche holds no such key, and no sheet ever mounts a player here.
        let trailers = probes.filter { $0.controlIdentifier == "media-detail-trailer" }
        let muting = probes.filter { $0.controlIdentifier == "media-detail-mute" }
        let trailerKeyWell = expectsTrailerKey ? trailers.count == 1 && trailers[0].disabledControl : trailers.isEmpty
        let players = playerLayers(host.layer), webViews = nativeViews.filter { $0 is WKWebView }.count
        let screens = probes.filter { $0.controlIdentifier == "media-detail-fullscreen" }
        let screenFrame = screens.count == 1 ? screens[0].convert(screens[0].bounds, to: host) : CGRect.zero
        let screenViewport = screens.count == 1 ? screens[0].convert(screens[0].visibleRect, to: host) : CGRect.zero
        let screenLarge = screenFrame.width >= host.bounds.width * 0.9 && screenFrame.height >= host.bounds.height * 0.8
        let screenVisible = !screenFrame.isEmpty && screenViewport.insetBy(dx: -1, dy: -1).contains(screenFrame)
            && host.bounds.insetBy(dx: -1, dy: -1).contains(screenFrame)
        let fullscreen = !requireFullScreen || (screens.count == 1 && screenLarge && screenVisible)
        let report: [String: Any] = [
            "detailBoxTested": true, "detailBoxProbeCount": boxes.count,
            "detailBoxFrame": [frame.minX, frame.minY, frame.width, frame.height],
            "detailBoxLargeEnough": large, "detailBoxFullyVisible": fullyVisible,
            "detailControlObservationMethod": "Noninteractive AppKit probes behind the actual box and controls; no accessibility-tree assertion.",
            "detailPlayControlProbeCount": playControls.count,
            "detailPlayControlFrame": [playFrame.minX, playFrame.minY, playFrame.width, playFrame.height],
            "detailPlayControlLargeEnough": playLarge, "detailPlayControlFullyVisible": playVisible,
            "detailTrailerKeyExpected": expectsTrailerKey, "detailTrailerKeyWell": trailerKeyWell,
            "detailTrailerControlIDs": trailers.map(\.controlIdentifier),
            "detailTrailerControlDisabled": trailers.first?.disabledControl ?? false,
            "detailMuteControlIDs": muting.map(\.controlIdentifier),
            "detailPlayerLayerCount": players, "detailWebViewCount": webViews,
            "detailFullScreenProbeCount": screens.count, "detailFullScreenLargeEnough": screenLarge,
            "detailFullScreenFullyVisible": screenVisible,
            "detailFullScreenFrame": [screenFrame.minX, screenFrame.minY, screenFrame.width, screenFrame.height]
        ]
        try JSONSerialization.data(withJSONObject: report, options: [.prettyPrinted, .sortedKeys]).write(to: reportURL, options: .atomic)
        try require(boxes.count == 1 && large && fullyVisible && playControls.count == 1 && playLarge && playVisible && trailerKeyWell && muting.isEmpty && players == 0 && webViews == 0 && fullscreen,
                    "The detail must contain one large visible box and Play, the film's trailer key alone and disabled where the film has none, without a web player or video layer. See \(reportURL.lastPathComponent).")
        print("PASS: \(reportURL.lastPathComponent): large visible native box, Play present, trailer key as the film asks, no web player/video layer.")
    }

    private static func cache(_ image: CGImage, at url: URL) {
        for cache in [ArtworkLoader.cache, ArtworkLoader.largeCache, ArtworkLoader.logoCache] {
            cache.setObject(FluxBitmap(image), forKey: url.absoluteString as NSString, cost: image.bytesPerRow * image.height)
        }
    }

    @MainActor private static func capture(_ view: NSView, window: NSWindow, to url: URL) async throws {
        // The application draws its own window: no Screen Recording permission
        // is asked for, and the materials render into the cache. Measured 6/12:
        // a regularMaterial plate keeps the blur of the content behind it —
        // smooth variation, five times smoother than the sharp control beside
        // it, never a flat or empty plate. David, 5/12 23 h 40: « remplacer la
        // capture par WindowServer par une capture faite par l'appli elle-même
        // (cacheDisplay(in:to:) ou ImageRenderer) ». The PNG is written before
        // any assertion reads it: evidence is never discarded.
        var image: CGImage?
        var method = "NSView cacheDisplay"
        if let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
            view.cacheDisplay(in: view.bounds, to: bitmap)
            image = bitmap.cgImage
            if let png = bitmap.representation(using: .png, properties: [:]) {
                try? FileManager.default.removeItem(at: url)
                try png.write(to: url, options: .atomic)
            }
        }
        // The floating theme draws its selected tile with the system's tinted
        // interactive glass, which empties the whole view-cache pass (measured
        // 6/12: a 99.8 % transparent bitmap, reproduced in a probe; the 0.9.57
        // cache diagnostic stood empty the same way). The process may still
        // read its own window from the WindowServer: no permission is asked,
        // and the glass draws — faithful when the session is awake and
        // unlocked, black otherwise, and the assertion then says so.
        func stands(_ candidate: CGImage?) -> Bool {
            guard let candidate else { return false }
            let header = hasDetail(candidate, region: CGRect(x: 0, y: 0, width: candidate.width, height: max(100, candidate.height / 6)))
            let catalogue = hasDetail(candidate, region: CGRect(x: 0, y: candidate.height / 3, width: candidate.width, height: candidate.height / 2))
            return header && catalogue
        }
        if !stands(image), let own = CatalogCaptureOptions.ownWindowImage(window) {
            image = own
            method = "own-window WindowServer image"
            try? FileManager.default.removeItem(at: url)
            if let destination = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) {
                CGImageDestinationAddImage(destination, own, nil)
                CGImageDestinationFinalize(destination)
            }
            print("View cache stood empty; the own-window WindowServer image drew the stage instead.")
        }
        guard let image else { throw CatalogUIFailure.assertion("Native ContentView capture is missing.") }
        print("Capture: \(url.path) (\(image.width)×\(image.height), \(method))")
        try require(image.width >= Int(CatalogCaptureOptions.size.width) - 40 && image.height >= Int(CatalogCaptureOptions.size.height) - 50, "Native ContentView capture is too small.")
        print("Capture window frame: \(window.frame)")
        let headerHasDetail = hasDetail(image, region: CGRect(x: 0, y: 0, width: image.width, height: max(100, image.height / 6)))
        let catalogueHasDetail = hasDetail(image, region: CGRect(x: 0, y: image.height / 3, width: image.width, height: image.height / 2))
        print("Capture detail: header=\(headerHasDetail), catalogue=\(catalogueHasDetail). PNG retained regardless of result.")
        try require(headerHasDetail, "Native header capture is empty or uniform.")
        try require(catalogueHasDetail, "Native catalogue capture is empty or uniform.")
    }

    private static func hasDetail(_ image: CGImage, region: CGRect) -> Bool {
        guard let crop = image.cropping(to: region),
              let context = CGContext(data: nil, width: 64, height: 24, bitsPerComponent: 8, bytesPerRow: 64 * 4,
                                      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
              let bytes = context.data?.assumingMemoryBound(to: UInt8.self) else { return false }
        context.draw(crop, in: CGRect(x: 0, y: 0, width: 64, height: 24))
        var lowest = 255, highest = 0, visible = 0
        for index in 0..<(64 * 24) where bytes[index * 4 + 3] > 20 {
            visible += 1
            let luminance = (3 * Int(bytes[index * 4]) + 6 * Int(bytes[index * 4 + 1]) + Int(bytes[index * 4 + 2])) / 10
            lowest = min(lowest, luminance)
            highest = max(highest, luminance)
        }
        return visible > 200 && highest - lowest > 30
    }

    private static func fixtureArtwork(width: Int, height: Int, index: Int, title: String, subtitle: String) throws -> CGImage {
        guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw CatalogUIFailure.assertion("Unable to create deterministic local artwork.")
        }
        let colors: [(CGFloat, CGFloat, CGFloat)] = [(0.15, 0.47, 0.68), (0.77, 0.25, 0.16), (0.25, 0.50, 0.32), (0.48, 0.29, 0.62), (0.67, 0.48, 0.12), (0.13, 0.53, 0.52)]
        let color = colors[index % colors.count]
        context.setFillColor(CGColor(red: color.0 * 0.28, green: color.1 * 0.28, blue: color.2 * 0.28, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        context.setFillColor(CGColor(red: color.0, green: color.1, blue: color.2, alpha: 1))
        let w = CGFloat(width), h = CGFloat(height)
        context.fillEllipse(in: CGRect(x: -w * 0.18, y: h * 0.27, width: w * 1.3, height: w * 1.3))
        context.setFillColor(CGColor(gray: 0, alpha: 0.45))
        context.fill(CGRect(x: 0, y: 0, width: w, height: h * 0.32))
        let words = title.split(separator: " ")
        let split = words.count > 3 ? words.count / 2 : words.count
        let lines = split < words.count ? [words[..<split].joined(separator: " "), words[split...].joined(separator: " ")] : [title]
        for (line, text) in lines.enumerated() {
            drawText(text, size: min(w * 0.075, w * 1.35 / CGFloat(max(1, text.count))),
                     at: CGPoint(x: w / 2, y: h * 0.18 - CGFloat(line) * h * 0.045), in: context)
        }
        drawText(subtitle, size: w * 0.027, at: CGPoint(x: w / 2, y: h * 0.055), in: context)
        guard let image = context.makeImage() else { throw CatalogUIFailure.assertion("Unable to finish fixture artwork.") }
        return image
    }

    /// A landscape without words, like the still of a film that a source
    /// gives as its wide picture: 0 at dusk, 1 by day, the brightest and
    /// the hardest under white text, 2 by the sea.
    private static func fixtureScenery(width: Int, height: Int, palette: Int) throws -> CGImage {
        let space = CGColorSpaceCreateDeviceRGB()
        guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                      space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw CatalogUIFailure.assertion("Cannot create a deterministic local landscape.")
        }
        typealias Shade = (CGFloat, CGFloat, CGFloat)
        let palettes: [(top: Shade, horizon: Shade, sun: Shade, far: Shade, near: Shade)] = [
            ((0.10, 0.08, 0.26), (0.96, 0.52, 0.30), (1.00, 0.80, 0.52), (0.32, 0.20, 0.32), (0.09, 0.06, 0.11)),
            ((0.34, 0.60, 0.92), (0.99, 0.94, 0.80), (1.00, 0.98, 0.90), (0.44, 0.58, 0.66), (0.20, 0.34, 0.28)),
            ((0.18, 0.40, 0.62), (0.82, 0.90, 0.94), (1.00, 1.00, 0.95), (0.26, 0.42, 0.54), (0.05, 0.22, 0.32)),
        ]
        let shades = palettes[palette % palettes.count]
        func color(_ shade: Shade, _ alpha: CGFloat = 1) -> CGColor {
            CGColor(red: shade.0, green: shade.1, blue: shade.2, alpha: alpha)
        }
        let w = CGFloat(width), h = CGFloat(height)
        // The sky, from the horizon to its top.
        if let sky = CGGradient(colorsSpace: space, colors: [color(shades.horizon), color(shades.top)] as CFArray, locations: [0, 1]) {
            context.drawLinearGradient(sky, start: CGPoint(x: 0, y: h * 0.36), end: CGPoint(x: 0, y: h),
                                       options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        }
        // The sun and its glow, right of the middle.
        let sun = CGPoint(x: w * 0.66, y: h * 0.50)
        if let glow = CGGradient(colorsSpace: space, colors: [color(shades.sun, 0.95), color(shades.sun, 0)] as CFArray,
                                 locations: [0, 1]) {
            context.drawRadialGradient(glow, startCenter: sun, startRadius: h * 0.05, endCenter: sun, endRadius: h * 0.55, options: [])
        }
        context.setFillColor(color(shades.sun))
        context.fillEllipse(in: CGRect(x: sun.x - h * 0.06, y: sun.y - h * 0.06, width: h * 0.12, height: h * 0.12))
        // Two lines of hills, the nearer the darker.
        func hills(base: CGFloat, amplitude: CGFloat, waves: Double, phase: Double, shade: Shade) {
            let path = CGMutablePath()
            path.move(to: .zero)
            for step in 0...48 {
                let along = Double(step) / 48
                path.addLine(to: CGPoint(x: w * CGFloat(along), y: h * (base + amplitude * CGFloat(sin(along * .pi * waves + phase)))))
            }
            path.addLine(to: CGPoint(x: w, y: 0))
            path.closeSubpath()
            context.addPath(path)
            context.setFillColor(color(shade))
            context.fillPath()
        }
        hills(base: 0.40, amplitude: 0.06, waves: 3, phase: 0.6, shade: shades.far)
        hills(base: 0.24, amplitude: 0.08, waves: 2, phase: 2.1, shade: shades.near)
        guard let image = context.makeImage() else { throw CatalogUIFailure.assertion("Cannot finish a local landscape.") }
        return image
    }

    private static func drawText(_ text: String, size: CGFloat, at point: CGPoint, in context: CGContext) {
        let font = CTFontCreateWithName("HelveticaNeue-Bold" as CFString, size, nil)
        let value = NSAttributedString(string: text, attributes: [
            NSAttributedString.Key(kCTFontAttributeName as String): font,
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): CGColor(gray: 1, alpha: 1)
        ])
        let line = CTLineCreateWithAttributedString(value)
        context.textPosition = CGPoint(x: point.x - CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil)) / 2, y: point.y)
        CTLineDraw(line, context)
    }

    private static func require(_ value: Bool, _ message: String) throws {
        if !value { throw CatalogUIFailure.assertion(message) }
    }
}
#endif
