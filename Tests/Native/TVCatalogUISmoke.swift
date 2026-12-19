#if os(tvOS) && FLUX_CATALOG_UI_TESTING
import AVFoundation
import notify
import CoreGraphics
import CoreText
import Darwin
import Foundation
import ImageIO
import SceneKit
import SwiftUI
import UIKit

#if FLUX_DISPLAY_PERFORMANCE
/// The runner signals phase boundaries outside the app. No accessibility
/// snapshots or file I/O occur while the timed remote commands are executing.
@MainActor private final class TVDisplayPhases: ObservableObject {
    @Published private(set) var status = "waiting"
    private var tokens: [Int32] = []

    func observe(_ connection: String, playback: PlaybackController) {
        guard tokens.isEmpty, UUID(uuidString: connection) != nil else { return }
        let phases = ["rest", "grid", "detail", "video", "return", "settled",
                      "detail-cold", "detail-warm", "detail-next", "detail-previous", "detail-repeat", "detail-settled"]
        for phase in phases {
            for event in ["begin", "end"] {
                var token: Int32 = 0
                let name = "com.m4d135.FluxIPTV.pacing." + connection + "." + phase + "." + event
                let result = notify_register_dispatch(name, &token, .main) { [weak self] _ in
                    MainActor.assumeIsolated {
                        guard let self else { return }
                        if event == "begin" {
                            TVDisplayPerformance.shared.start(phase)
                        } else {
                            let report = TVDisplayPerformance.shared.finish(player: playback.player)
                            do {
                                let folder = try FileManager.default.url(for: .cachesDirectory, in: .userDomainMask,
                                                                         appropriateFor: nil, create: true)
                                try Data(report.utf8).write(to: folder.appendingPathComponent("pacing-" + phase + ".json"),
                                                            options: .atomic)
                                self.status = "done-" + phase
                            } catch { self.status = error.localizedDescription }
                        }
                    }
                }
                guard result == NOTIFY_STATUS_OK else {
                    status = "notify-error-" + String(result)
                    return
                }
                tokens.append(token)
            }
        }
        status = "ready"
    }
}

@MainActor private struct TVDisplayPhaseReadout: View {
    let connection: String
    let playback: PlaybackController
    @StateObject private var phases = TVDisplayPhases()
    var body: some View {
        Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
            .accessibilityElement().accessibilityLabel("Mesure de fluidité")
            .accessibilityIdentifier("catalog-fixture-pacing")
            .accessibilityValue(Text(verbatim: phases.status))
            .onAppear { phases.observe(connection, playback: playback) }
    }
}
#endif

private enum TVCatalogUIFailure: Error, CustomStringConvertible {
    case assertion(String)
    var description: String { switch self { case .assertion(let message): return message } }
}

/// Installed behind the actual production control only in this fixture build.
/// Its bounds are laid out by SwiftUI, then read back from UIKit in the same
/// window as the real focused item. It never takes focus or handles input.
struct TVCatalogControlFrameProbe: UIViewRepresentable {
    let identifier: String
    var reportsGeometry = false
    var disabled = false

    func makeUIView(context: Context) -> TVCatalogControlProbeView {
        let view = TVCatalogControlProbeView()
        view.controlIdentifier = identifier
        view.reportsGeometry = reportsGeometry
        view.disabledControl = disabled
        view.backgroundColor = .clear
        view.isOpaque = false
        view.isUserInteractionEnabled = false
        view.isAccessibilityElement = reportsGeometry
        view.accessibilityElementsHidden = !reportsGeometry
        view.accessibilityIdentifier = reportsGeometry ? "\(identifier)-native-frame" : nil
        view.accessibilityLabel = reportsGeometry ? "Cadre natif de \(identifier)" : nil
        return view
    }

    func updateUIView(_ view: TVCatalogControlProbeView, context: Context) {
        view.controlIdentifier = identifier
        view.reportsGeometry = reportsGeometry
        view.disabledControl = disabled
        view.isAccessibilityElement = reportsGeometry
        view.accessibilityElementsHidden = !reportsGeometry
        view.accessibilityIdentifier = reportsGeometry ? "\(identifier)-native-frame" : nil
        view.accessibilityLabel = reportsGeometry ? "Cadre natif de \(identifier)" : nil
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: TVCatalogControlProbeView, context: Context) -> CGSize? {
        guard let width = proposal.width, let height = proposal.height else { return nil }
        return CGSize(width: width, height: height)
    }
}

final class TVCatalogControlProbeView: UIView {
    var controlIdentifier = ""
    var reportsGeometry = false
    var disabledControl = false
    override var canBecomeFocused: Bool { false }

    /// A SwiftUI accessibility container can union descendants beyond a
    /// scroll viewport. Read the actual laid-out UIKit bounds instead; this
    /// transparent probe still never takes focus or intercepts the remote.
    override var accessibilityValue: String? {
        get {
            guard reportsGeometry, let window else { return super.accessibilityValue }
            let frame = convert(bounds, to: window)
            return [frame.minX, frame.minY, frame.width, frame.height]
                .map { String(Double($0)) }.joined(separator: ";")
        }
        set { super.accessibilityValue = newValue }
    }
}

/// The exact string given to the production Text, exposed only in the test
/// build. XCTest's tvOS snapshots returned just the first 512 characters of
/// each long value; smaller fragments let a remote flow read every character
/// without shortening the story or moving its final paragraph in the fixture.
struct TVCatalogSynopsisProbe: UIViewRepresentable {
    let identifier: String
    let text: String
    let page: Int
    let count: Int

    func makeUIView(context: Context) -> TVCatalogSynopsisProbeView {
        let view = TVCatalogSynopsisProbeView()
        view.backgroundColor = .clear
        view.isOpaque = false
        view.isUserInteractionEnabled = false
        view.isAccessibilityElement = false
        view.accessibilityElementsHidden = false
        return view
    }

    func updateUIView(_ view: TVCatalogSynopsisProbeView, context: Context) {
        view.update(identifier: identifier, text: text, page: page, count: count)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: TVCatalogSynopsisProbeView, context: Context) -> CGSize? {
        guard let width = proposal.width, let height = proposal.height else { return nil }
        return CGSize(width: width, height: height)
    }
}

final class TVCatalogSynopsisProbeView: UIView {
    private var readingID = ""
    private var readingText = ""
    private var readingPage = -1
    private var readingCount = 0
    private var readings: [UIAccessibilityElement] = []
    override var canBecomeFocused: Bool { false }

    func update(identifier: String, text: String, page: Int, count: Int) {
        guard identifier != readingID || text != readingText || page != readingPage || count != readingCount else { return }
        readingID = identifier
        readingText = text
        readingPage = page
        readingCount = count
        var fragments: [String] = []
        var fragment = ""
        var units = 0
        // Bound UTF-16 units, including emoji and composed graphemes, while
        // preserving every Unicode scalar when the pieces are joined again.
        for scalar in text.unicodeScalars {
            let width = scalar.value > 0xFFFF ? 2 : 1
            if units + width > 256 {
                fragments.append(fragment)
                fragment = ""
                units = 0
            }
            fragment.unicodeScalars.append(scalar)
            units += width
        }
        if !fragment.isEmpty { fragments.append(fragment) }
        let summary = UIAccessibilityElement(accessibilityContainer: self)
        summary.accessibilityIdentifier = "\(identifier)-rendered"
        summary.accessibilityLabel = "\(page + 1)/\(count)"
        summary.accessibilityValue = "\(text.utf16.count)|\(fragments.count)"
        summary.accessibilityTraits = .staticText
        readings = [summary]
        for (index, fragment) in fragments.enumerated() {
            let part = UIAccessibilityElement(accessibilityContainer: self)
            part.accessibilityIdentifier = "\(identifier)-rendered-part-\(index)"
            part.accessibilityLabel = "Fragment \(index + 1)"
            part.accessibilityValue = fragment
            part.accessibilityTraits = .staticText
            readings.append(part)
        }
        accessibilityElements = readings
        updateFrames()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        updateFrames()
    }

    private func updateFrames() {
        for reading in readings { reading.accessibilityFrameInContainerSpace = bounds }
    }
}

/// What the screen has rebuilt since it started, as the value of an element
/// that a remote flow reads before and after a move. It is drawn outside
/// the screen it counts, and refreshes by itself.
private struct TVProbeReadout: View {
    var body: some View {
        TimelineView(.periodic(from: .now, by: 0.2)) { _ in
            Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
                .accessibilityElement().accessibilityLabel("Compteurs")
                .accessibilityIdentifier("flux-probe")
                .accessibilityValue(FluxProbe.counts.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" }.joined(separator: " "))
        }
    }
}

/// The sidebar regression reads UIKit's actual viewport and scroll state;
/// this one-point readout neither joins the layout nor handles remote input.
@MainActor private struct TVCatalogGridGeometryReadout: View {
    var body: some View {
        TimelineView(.periodic(from: .now, by: 0.2)) { _ in
            Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
                .accessibilityElement().accessibilityLabel("Géométrie native de la grille")
                .accessibilityIdentifier("flux-catalog-grid-geometry")
                .accessibilityValue(TVCatalogCapture.gridGeometryJSON())
        }
    }
}

@MainActor private final class TVCatalogSearchObservations: ObservableObject {
    var snapshots: [CatalogSearchFocusSnapshot] = []
}

/// How deep the main thread's stack went while a screen came. The free part
/// of the stack is painted at launch; what the screens overwrote of the paint
/// is the deepest they went. An Apple TV gives its main thread 1 MB of stack
/// and a simulator the Mac's 8 MB: 0.9.14 went 934 KB deep here, passed every
/// bench, and stopped on Chambre as its list came (28/11).
/// scripts/test-tvos-stack.sh reads it from an optimised build, which is what
/// runs on a television.
enum MainStackWatermark {
    private static let paint: UInt64 = 0x5EED_F1A5_5EED_F1A5
    nonisolated(unsafe) private static var low: UInt = 0
    nonisolated(unsafe) private static var high: UInt = 0

    /// Paints the stack under the caller as far as the television's 1 MB
    /// reaches, keeping 64 KB off that end and 16 KB under the caller. The
    /// size the system tells for a main thread is not always the one it has.
    @inline(never) static func paintFreeStack() {
        var marker: UInt64 = 0
        let here = withUnsafeMutablePointer(to: &marker) { UInt(bitPattern: $0) }
        let top = UInt(bitPattern: pthread_get_stackaddr_np(pthread_self()))
        let size = min(UInt(pthread_get_stacksize_np(pthread_self())), 1 << 20)
        low = top - size + (64 << 10)
        high = here - (16 << 10)
        guard here <= top, high > low, let start = UnsafeMutablePointer<UInt64>(bitPattern: low) else { high = 0; return }
        start.initialize(repeating: paint, count: Int((high - low) / 8))
    }

    /// The deepest point reached, in KB under the top of the stack; nil when
    /// nothing was painted. All the paint overwritten reads as its depth.
    static var peakKB: Int? {
        guard high > low, let words = UnsafeMutablePointer<UInt64>(bitPattern: low) else { return nil }
        let count = Int((high - low) / 8)
        var index = 0
        while index < count && words[index] == paint { index += 1 }
        let top = UInt(bitPattern: pthread_get_stackaddr_np(pthread_self()))
        return Int((top - (low + UInt(index * 8))) / 1024)
    }

    /// How deep the paint went: a deeper peak is not seen.
    static var paintedKB: Int {
        high > low ? Int((UInt(bitPattern: pthread_get_stackaddr_np(pthread_self())) - low) / 1024) : 0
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

/// The script substitutes this entry point in a temporary repository copy. It
/// hosts the real application views in a booted tvOS Simulator, including the
/// system focus engine. It never loads saved accounts or remote media.
@main @MainActor private struct TVCatalogUISmoke: App {
    @StateObject private var library: IPTVLibrary
    @StateObject private var playback: PlaybackController
    @StateObject private var searchObservations = TVCatalogSearchObservations()
    private let fixture: TVCatalogFixture
    private let restoredDefaultsSuite: String?

    init() {
        if ProcessInfo.processInfo.environment["FLUX_UI_MEASURE_STACK"] == "1" {
            MainStackWatermark.paintFreeStack()
        }
        let fixtureStart = ProcessInfo.processInfo.systemUptime
        do {
            try TVCatalogCapture.require(Bundle.main.bundleIdentifier == TVCatalogCapture.bundleID,
                                         "Run this fixture through scripts/test-tvos-catalog-ui.sh.")
            TVCatalogCapture.configureDefaults()
            let fixture = try TVCatalogFixture.make()
            let library: IPTVLibrary
            var restoredDefaultsSuite: String?
            if fixture.scenario == "welcome" || fixture.scenario == "add-source" {
                library = IPTVLibrary(emptyCatalogFixture: .live)
                try TVCatalogCapture.require(library.sources.isEmpty, "The welcome fixture unexpectedly contains a source.")
            } else if fixture.scenario == "live-error" {
                library = IPTVLibrary(unavailableCatalogFixture: fixture.source, kind: .live)
                try TVCatalogCapture.require(!library.sources.isEmpty && !library.isLoading &&
                                             !library.browsingCatalogReady && library.credentialIssue != nil,
                                             "The failed-source fixture must have no loaded catalogue and require reconnection.")
            } else if fixture.usesPersistedSelection {
                let restored = try TVCatalogCapture.makeRestoredBrowsingLibrary(fixture: fixture)
                library = restored.library
                restoredDefaultsSuite = restored.suiteName
                // Saved country/search filters run asynchronously. Restore
                // their selection through production after results mount,
                // rather than seeding focus before a channel exists.
                try TVCatalogCapture.require(!library.isLoading &&
                                             library.catalogItem(id: fixture.selection?.id) != nil,
                                             "The restored library did not install its complete local catalogue.")
            } else if fixture.scenario == "live-guide-xtream" {
                library = IPTVLibrary(xtreamGuideFixture: fixture.source, items: fixture.items, kind: fixture.kind)
                let now = Date()
                library.installOnDemandGuideFixture(sourceID: fixture.source.id) { item in
                    await MainActor.run { TVCatalogFixture.onDemandGuideProgrammes(for: item, now: now) }
                }
                try TVCatalogCapture.require(!library.isLoading && !library.isFiltering &&
                                             library.catalogItem(id: fixture.selection?.id) != nil,
                                             "The on-demand Xtream catalogue was not installed synchronously.")
            } else {
                library = IPTVLibrary(catalogFixture: fixture.source, items: fixture.items, kind: fixture.kind)
                try TVCatalogCapture.require(!library.isLoading && !library.isFiltering &&
                                             library.catalogItem(id: fixture.selection?.id) != nil,
                                             "The local catalogue was not installed synchronously.")
                // Use the actual library filter, not a prefiltered fixture.
                // Its asynchronous result is checked before capture readiness.
                if let countryCode = fixture.countryCode { library.countryCode = countryCode }
                if fixture.furnishesHome { try TVCatalogCapture.furnishHome(of: library) }
                if fixture.favoritesUnderLanguageFilter { try TVCatalogCapture.favoritesKeptForLanguage(of: library) }
                if let loading = fixture.loading {
                    library.showLoadingFixture(loading, hasList: ProcessInfo.processInfo.environment["FLUX_UI_FIRST_LOAD"] != "1")
                }
                if fixture.fillsDock {
                    try TVCatalogCapture.fillDock(of: library, source: fixture.source)
                    if let series = library.catalogItem(id: "fixture-series") {
                        library.cacheFixtureSeasons(fixture.dockSeasons, for: series)
                    }
                }
            }
            // A second profile to choose: a name cannot be typed on a piloted television.
            if ProcessInfo.processInfo.environment["FLUX_UI_SECOND_PROFILE"] == "1" {
                try library.modifyProfiles { $0.profiles.append(PersonalProfile(id: "second", name: "Second profil")) }
            }
            // « Actualiser » asks nothing of anybody: its load stays where it starts.
            library.fixtureHoldsLoading = ProcessInfo.processInfo.environment["FLUX_UI_HOLD_LOADING"] == "1"
            // The series of a long list open on seasons, as a provider gives them.
            if fixture.scenario == "series-many", ProcessInfo.processInfo.environment["FLUX_UI_PLAYS"] == "1" {
                for id in (0..<12).map({ "fixture-show-\($0)" }) {
                    if let series = library.catalogItem(id: id) { library.cacheFixtureSeasons(fixture.dockSeasons, for: series) }
                }
            }
            library.fixtureLoadMessage = ProcessInfo.processInfo.environment["FLUX_UI_LOAD_MESSAGE"]
            if ProcessInfo.processInfo.environment["FLUX_UI_CREDITS"] == "1",
               let film = library.catalogItem(id: "fixture-movie-1") {
                library.cacheFixtureInfo(try TVCatalogFixture.creditedInfo(for: film), for: film)
            } else if fixture.scenario == "movie" {
                // The fiche of a film with what its provider says of its stream, its country and its day.
                for id in ["fixture-movie-0", "fixture-movie-1"] {
                    if let film = library.catalogItem(id: id) { library.cacheFixtureInfo(TVCatalogFixture.describedInfo(for: film), for: film) }
                }
            }
            fputs(String(format: "Catalogue fixture %@: %d items prepared in %.2f s\n", fixture.scenario, fixture.items.count, ProcessInfo.processInfo.systemUptime - fixtureStart), stderr)
            self.fixture = fixture
            self.restoredDefaultsSuite = restoredDefaultsSuite
            _library = StateObject(wrappedValue: library)
            let playback = PlaybackController()
            // The mark and the offer tests both begin with an unwatched season.
            if ProcessInfo.processInfo.environment["FLUX_UI_UNWATCHED_SEASON"] == "1",
               let season = fixture.seasons.first(where: { $0.number == fixture.openSeason }) {
                playback.restoreHistoryEntries(Set(season.episodes.map(\.id)), from: ViewingHistory())
            }
            if fixture.measuresDock, let film = fixture.items.last, let clip = film.directURL {
                playback.bundledFixtureMovie = clip
                library.visitDock(DockShortcut(item: film))
            }
            if ProcessInfo.processInfo.environment["FLUX_UI_RESUME_CHOICE"] == "1" {
                playback.recordFixtureProgress(id: "fixture-movie-1", seconds: 64, duration: 3600)
                playback.simulateFixturePlayback()
            }
            // The film that the dock offers to go on with.
            if fixture.fillsDock {
                playback.recordFixtureProgress(id: "fixture-movie-2", seconds: 2_520, duration: 6_480)
                // The shortcut of a channel plays it: shown as playing, without a connection.
                playback.simulateFixturePlayback()
            }
            if fixture.furnishesHome {
                playback.recordFixtureProgress(id: "home-movie-3", seconds: 4_100, duration: 6_900)
                playback.recordFixtureProgress(id: "home-movie-8", seconds: 1_450, duration: 7_200)
                if ProcessInfo.processInfo.environment["FLUX_UI_EPISODE_BEGUN"] == "1" {
                    playback.recordFixtureProgress(id: "home-series-0-s1-e2", seconds: 600, duration: 2_880)
                }
            }
            // The click of the pointer watches the channel under it, as above.
            if fixture.scenario == "pointer" || fixture.scenario == "pointer-list" || ProcessInfo.processInfo.environment["FLUX_UI_PLAYS"] == "1" {
                playback.simulateFixturePlayback()
            }
            if fixture.showsPlayer, let item = fixture.playerItem ?? fixture.selection {
                // A media that plays, without any connection: the commands
                // hide and the remote behaves as during a stream.
                if fixture.scenario == "live-guide" || fixture.scenario == "live-guide-xtream", let url = item.directURL {
                    playback.bundledFixtureMovie = url
                    playback.play(item, urls: [url])
                } else if fixture.playsFilm {
                    playback.showFixture(item, playing: true, fraction: 0.357, elapsed: "42:10", duration: "1:58:00",
                                         audio: [PlaybackTrack(id: "a1", title: "Français", selected: true),
                                                 PlaybackTrack(id: "a2", title: "Anglais (version originale)", selected: false),
                                                 PlaybackTrack(id: "a3", title: "Espagnol", selected: false)],
                                         subtitles: [PlaybackTrack(id: "s1", title: "Français", selected: false),
                                                     PlaybackTrack(id: "s2", title: "Français (malentendants)", selected: false),
                                                     PlaybackTrack(id: "s3", title: "Anglais", selected: false)])
                    // FLUX_UI_TICK=1: the film goes on, as a stream tells it.
                    if ProcessInfo.processInfo.environment["FLUX_UI_TICK"] == "1" { playback.tickFixture() }
                } else {
                    // "player-episode": an episode beside the one that plays
                    // keeps a part of what was watched of it, so the rail of
                    // the banner shows a progress; the episode that plays
                    // keeps none, and no resume is ever asked of the test.
                    if fixture.scenario == "player-episode" {
                        playback.recordFixtureProgress(id: "fixture-series-s12-e14", seconds: 600, duration: 2_520)
                    }
                    // "player-banner-opening": the channel has just changed
                    // and its stream is still opening.
                    let opening = fixture.scenario == "player-banner-opening"
                    playback.showFixture(item, playing: !opening, opening: opening,
                                         audio: [PlaybackTrack(id: "a1", title: "Français", selected: true),
                                                 PlaybackTrack(id: "a2", title: "Audiodescription", selected: false)])
                    // The simulated playback changes channel as an engine
                    // would. One channel cannot be shown: it takes the
                    // ordinary path, which fails for a catalogue without
                    // addresses and raises its message.
                    playback.fixtureUnplayable = ["fixture-live-59"]
                    // And one is a dead channel: its stream opens, then fails.
                    playback.fixtureFailing = ["fixture-live-55"]
                }
            }
            // FLUX_UI_END=1: the episode that plays is told read to its end a
            // moment later, as an engine tells it (lot F, mission 0.9.64): the
            // countdown of the next episode stands as at a television.
            if ProcessInfo.processInfo.environment["FLUX_UI_END"] == "1" {
                Task { @MainActor in
                    var waited = 0
                    while playback.playingItem == nil, waited < 60 {
                        try? await Task.sleep(nanoseconds: 500_000_000)
                        waited += 1
                    }
                    guard playback.playingItem != nil else { return }
                    try? await Task.sleep(nanoseconds: 600_000_000)
                    playback.endFixturePlayback()
                }
            }
            // FLUX_UI_FRESH_OFFERS=1: the offer of the earlier episodes is asked
            // again, as on a television that never answered it (lot F).
            if ProcessInfo.processInfo.environment["FLUX_UI_FRESH_OFFERS"] == "1" {
                for key in UserDefaults.standard.dictionaryRepresentation().keys
                where key.hasPrefix("fluxiptv.earlierEpisodes.") {
                    UserDefaults.standard.removeObject(forKey: key)
                }
            }
            _playback = StateObject(wrappedValue: playback)
        } catch {
            TVCatalogCapture.fail(error)
        }
    }

    @State private var showsStudio = ProcessInfo.processInfo.environment["FLUX_UI_STUDIO_START"] != nil

    var body: some Scene {
        WindowGroup {
            // As the application: the screens stand under the controller of
            // the pointer of the remote.
            FluxRemoteHost {
            ContentView(fixtureSelection: fixture.usesPersistedSelection ? nil : fixture.selection, fixtureSeasons: fixture.seasons,
                        fixtureOpenSeason: fixture.openSeason, fixtureEpisodeID: fixture.episodeID,
                        fixtureOpenItem: fixture.scenario == "movie",
                        // FLUX_UI_SEARCH: the search of any scenario, where nothing can be typed.
                        fixtureSearchSubmission: fixture.searchQuery ?? ProcessInfo.processInfo.environment["FLUX_UI_SEARCH"],
                        fixtureSearchObservation: { searchObservations.snapshots.append($0) },
                        fixtureOpenCountries: fixture.opensCountryPicker,
                        fixtureRestoreBrowsing: fixture.usesPersistedSelection || fixture.scenario == "live-error",
                        fixtureSettingsPage: fixture.settingsPage,
                        fixtureHome: fixture.scenario == "home" || fixture.scenario == "dock-home" || fixture.furnishesHome || fixture.loading != nil,
                        fixturePlayerSettings: fixture.scenario == "player-settings",
                        fixtureActions: (ProcessInfo.processInfo.environment["FLUX_UI_KEYS"] ?? "").split(separator: ",").compactMap { RemoteAction(rawValue: $0.trimmingCharacters(in: .whitespaces)) },
                        fixtureZapList: fixture.scenario == "zapping",
                        fixtureAddSource: fixture.scenario == "add-source",
                        fixtureLists: fixture.scenario == "lists" || fixture.scenario == "dock-lists",
                        fixturePlayer: fixture.showsPlayer,
                        fixtureHoldsControls: fixture.holdsPlayerControls,
                        fixtureTracksPanel: fixture.scenario == "player-tracks",
                        fixtureBanner: fixture.showsBanner, fixtureUsesRealVideo: fixture.scenario == "live-guide" || fixture.scenario == "live-guide-xtream",
                        fixtureLiveGuide: ProcessInfo.processInfo.environment["FLUX_UI_LIVE_GUIDE"] == "1")
                .overlay(alignment: .topLeading) {
                    if (fixture.scenario == "live-guide" || fixture.scenario == "live-guide-xtream" || fixture.measuresDock) && !fixture.measuresPerformance {
                        TimelineView(.periodic(from: .now, by: 0.5)) { _ in
                            let nativeItem = playback.player.currentItem
                            let seconds = nativeItem?.currentTime().seconds ?? 0
                            let identity = nativeItem.map { String(describing: ObjectIdentifier($0)) } ?? "none"
                            let advancing = seconds.isFinite && seconds > 0 && playback.player.rate > 0 &&
                                nativeItem?.status == .readyToPlay && (nativeItem?.asset as? AVURLAsset)?.url == playback.bundledFixtureMovie
                            let proof = "channel=\(playback.playingItem?.id ?? "")|playing=\(playback.isPlaying ? 1 : 0)|item=\(identity)|seconds=\(seconds.isFinite ? Int(seconds) : 0)|advancing=\(advancing ? 1 : 0)"
                            Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
                                .accessibilityElement().accessibilityLabel("Mire de qualification")
                                .accessibilityIdentifier(fixture.measuresDock ? "catalog-fixture-playback" : "guide-fixture-playback")
                                .accessibilityValue(Text(verbatim: proof))
                        }
                    }
                }
                .fullScreenCover(isPresented: $showsStudio) {
                    FluxRemoteHost {
                        AppearanceStudio(shelf: .dock, kind: fixture.kind, start: ProcessInfo.processInfo.environment["FLUX_UI_STUDIO_START"]) {
                            showsStudio = false
                        }
                    }
                }
                // As the application: its screens follow the profile; the
                // language and the colour come from the host.
                .modifier(FluxProfileSettings(systemTypeSize: .large, systemReduceMotion: false))
                .environmentObject(library)
                .environmentObject(playback)
                .preferredColorScheme(.dark)
                .task {
                    if fixture.scenario == "live-guide" || fixture.furnishesHome {
                        do {
                            if let arrival = ProcessInfo.processInfo.environment["FLUX_UI_GUIDE_ARRIVAL"] {
                                try await TVCatalogCapture.waitForGuideArrival(arrival)
                            }
                            try await library.installGuideFixture(fixture.guideXML(), sourceID: fixture.source.id)
                        } catch is CancellationError {
                            return
                        } catch {
                            TVCatalogCapture.fail(error)
                        }
                    }
                    // Synthetic preview pose for screenshots only: "x,y"
                    // selects its tilt. Physical tvOS focus projection uses
                    // the native hover highlight, not this fixture injection.
                    // "movies-many-lean" previews a pose up and to the right.
                    let lean = ProcessInfo.processInfo.environment["FLUX_UI_LEAN"]
                        ?? (fixture.scenario == "movies-many-lean" ? "0.9,-0.6" : "")
                    let parts = lean.split(separator: ",").compactMap { Double($0) }
                    guard parts.count == 2 else { return }
                    for _ in 0..<40 {
                        try? await Task.sleep(nanoseconds: 250_000_000)
                        RemoteTouch.shared.place(CGSize(width: parts[0], height: parts[1]))
                    }
                }
                // What the screen rebuilds, for the flow that counts it.
                .overlay(alignment: .topLeading) {
                    if ProcessInfo.processInfo.environment["FLUX_UI_PROBE"] == "1" { TVProbeReadout() }
                    #if FLUX_DISPLAY_PERFORMANCE
                    if let connection = ProcessInfo.processInfo.environment["FLUX_UI_PERFORMANCE"] {
                        TVDisplayPhaseReadout(connection: connection, playback: playback)
                    }
                    #endif
                    if ProcessInfo.processInfo.environment["FLUX_UI_SIDEBAR_FIXTURE"] == "1" && !fixture.measuresPerformance {
                        TVCatalogGridGeometryReadout()
                    }
                    if fixture.measuresDock && !fixture.measuresPerformance {
                        TimelineView(.periodic(from: .now, by: 0.2)) { _ in
                            Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
                                .accessibilityElement().accessibilityLabel("Géométrie du catalogue")
                                .accessibilityIdentifier("catalog-fixture-layout")
                                .accessibilityValue(TVCatalogCapture.dockLayoutJSON())
                        }
                    }
                }
                .task {
                    // XCUIRemote owns readiness and subsequent input during
                    // interaction tests. The initial-capture observer must not
                    // keep asserting an old destination while the user moves.
                    if ProcessInfo.processInfo.environment["FLUX_UI_REMOTE_TESTING"] == "1" { return }
                    await TVCatalogCapture.awaitInitialFocus(fixture: fixture, library: library,
                                                             playback: playback, searches: searchObservations)
                    if let restoredDefaultsSuite {
                        library.flushBrowsingPreferences()
                        UserDefaults(suiteName: restoredDefaultsSuite)?.removePersistentDomain(forName: restoredDefaultsSuite)
                    }
                }
            }
        }
    }
}

@MainActor private struct TVCatalogFixture {
    let scenario: String
    let source: IPTVSource
    let items: [IPTVItem]
    let kind: IPTVMediaKind
    let selection: IPTVItem?
    let seasons: [IPTVSeason]
    let openSeason: Int?
    let episodeID: String?
    /// The seasons that the shortcuts of the dock lead to: the library
    /// serves them, and the screen does not start on them.
    var dockSeasons: [IPTVSeason] = []

    /// The episode the player shows in a series scenario: the selection
    /// stays on the series, whose seasons the banner of the player reads.
    var playerItem: IPTVItem? {
        guard scenario == "player-episode" else { return nil }
        return seasons.first { $0.number == (openSeason ?? 12) }?.episodes.first { $0.id == episodeID }
    }

    var expectedInitialControl: String {
        switch scenario {
        case "live", "live-many", "live-many-light": return "live-channel-fixture-live-0"
        case "live-fr": return "live-channel-fixture-country-fr-0"
        case "live-es": return "live-channel-fixture-country-es-0"
        case "live-restored": return "live-channel-fixture-country-fr-1"
        case "country-picker": return "live-country-option-FR"
        case "movies", "movies-many", "movies-many-lean", "dock", "dock-folders": return "catalog-card-fixture-movie-1"
        case "series-many": return "catalog-card-fixture-show-1"
        // The bar of the home screen with what the user keeps in it; a
        // folder of the dock open on its first title.
        case "dock-home": return "navigation-tab-movie"
        case "dock-folder": return DockEntry.fanPrefix + "fixture-movie-0"
        // Nothing found: the row of the column where the search looked.
        case "search-empty": return "search-kind-movie"
        case "search-result": return "catalog-card-fixture-movie-0"
        case "welcome": return "welcome-load-source"
        case "add-source": return "source-server"
        // Both series entry paths open the fiche on Play: the restored
        // S12/E15 selection, or the first episode of the first season.
        case "series", "seasons": return "media-detail-play"
        // The lists of a title open on the first of them.
        case "lists", "dock-lists": return "favorite-list-0"
        // The commands of the player open on play and pause; its languages
        // on the audio in use.
        case "player", "player-film", "player-flow", "player-film-flow", "player-deep", "player-episode": return "player-playpause"
        // Under the banner of a channel the picture itself holds the remote.
        case "player-banner", "player-banner-opening", "live-guide", "live-guide-xtream": return "player-catcher"
        case "player-tracks": return "track-audio-a1"
        // The desk: the bar of the home screen, the destination of the
        // settings, the channel on screen in the list of the player.
        case "home", "home-full", "home-full-dock", "home-kept": return "navigation-tab-live"
        // The list is being asked of its provider: the panel over the home screen.
        case "loading", "loading-guide", "loading-ondemand": return ListLoadingPanel.cancelID
        // Without a catalogue the remote starts on the first control of the column.
        case "live-error": return "navigation-countries"
        // Réglages opens with the remote on the page it shows.
        case "settings", "settings-list": return "settings-page-sources"
        case "settings-appearance": return "settings-page-appearance"
        case "settings-graphics", "settings-graphics-light": return "settings-page-graphics"
        case "settings-remote": return "settings-page-remote"
        case "settings-diagnostic": return "settings-page-diagnostic"
        case "pointer", "pointer-list": return "live-channel-fixture-live-0"
        case "player-settings": return "settings-page-video"
        case "zapping": return "zap-channel-fixture-live-0"
        default: return "media-detail-play"
        }
    }

    var minimumFocusSize: CGSize {
        switch scenario {
        // A channel is a tile since the 0.9.18, its picture in 16:9 and its
        // name beneath, 255 points wide at the least (`DeskChannelTiles`).
        case "live", "live-many", "live-many-light", "live-fr", "live-es", "live-restored": return CGSize(width: 250, height: 180)
        // The channels of the list of the player.
        case "zapping": return CGSize(width: 300, height: 60)
        case "home", "home-full": return CGSize(width: 150, height: 150)
        // Its key of Annuler wears its sign only since the 19/12, at the least 70 points square.
        case "loading", "loading-guide", "loading-ondemand": return CGSize(width: 66, height: 60)
        // Its one full bar keeps icons larger than those of the dock.
        case "dock-home", "home-full-dock", "home-kept": return CGSize(width: 100, height: 100)
        // A title of the open folder: the size of an icon of the dock.
        case "dock-folder": return CGSize(width: 76, height: 48)
        case "settings", "settings-list", "settings-appearance", "settings-graphics", "settings-graphics-light", "settings-remote", "settings-diagnostic", "player-settings": return CGSize(width: 240, height: 48)
        case "live-error": return CGSize(width: 150, height: 50)
        // A row of the column, 50 points high since the 0.9.18 ("barre gauche
        // … moins epais", David, 28/11), 56 before.
        case "country-picker": return CGSize(width: 240, height: 48)
        // Two whole rows of films under their banner since the 0.9.17 ("au
        // moins deux lignes de film", David, 28/11): seven a row without the
        // dock, as on the television of the bedroom ("mieux"), nine with it.
        case "movies", "movies-many", "movies-many-lean", "search-result", "dock", "series-many":
            return ProcessInfo.processInfo.environment["FLUX_UI_DOCK_HIDDEN"] == "1"
                ? CGSize(width: 170, height: 255) : CGSize(width: 130, height: 195)
        // Play is the same native action in both series fixtures. The
        // portrait itself is measured separately by detailBoxEvidence. It
        // wears its sign only since the 19/12 (« juste des logos »): a square.
        case "series", "seasons": return CGSize(width: 64, height: 64)
        case "search-empty": return CGSize(width: 240, height: 48)
        // A sign in the key, the name beside it since the 19/12: both are the key.
        case "welcome": return CGSize(width: 250, height: 72)
        case "add-source": return CGSize(width: 500, height: 50)
        case "lists", "dock-lists": return CGSize(width: 400, height: 48)
        case "player", "player-film", "player-flow", "player-film-flow", "player-episode": return CGSize(width: 70, height: 70)
        case "player-tracks": return CGSize(width: 300, height: 44)
        // The Play of a film, a square of its sign only since the 19/12.
        default: return CGSize(width: 64, height: 64)
        }
    }

    var searchQuery: String? {
        switch scenario {
        case "search-empty": return "no-matching-flux-title"
        case "search-result": return "dunes"
        default: return nil
        }
    }

    var expectedSearchFocus: String? {
        switch scenario {
        case "search-empty": return "search-kind-movie"
        case "search-result": return "fixture-movie-0"
        default: return nil
        }
    }

    var expectedSearchResults: [String] {
        scenario == "search-result" ? ["fixture-movie-0"] : []
    }

    var usesPortraitControl: Bool {
        scenario == "movies" || scenario.hasPrefix("movies-many") || scenario == "series-many" || scenario == "search-result" || scenario == "dock"
    }
    /// The film whose picture must stand behind the screen before the
    /// capture: the one selected in a catalogue of films (0.9.14).
    var expectedBackdrop: String? {
        switch scenario {
        case "movies", "movies-many", "movies-many-lean", "dock": return "fixture-movie-1"
        case "series-many": return "fixture-show-1"
        case "search-result": return "fixture-movie-0"
        default: return nil
        }
    }
    /// The films with what a user keeps in the dock: shortcuts in two
    /// sections, a film left unfinished, and a list as a folder.
    /// "dock-folders": the same dock with a folder of shortcuts that holds another.
    static let dockScenarios = ["dock", "dock-home", "dock-folder", "dock-lists", "dock-folders"]
    var fillsDock: Bool { Self.dockScenarios.contains(scenario) }
    /// "home-full": the home screen of somebody who uses the application,
    /// with the programmes of its channels, films and series that have
    /// covers, lists, searches, and films left unfinished.
    /// "home-kept": the same, with a folder in its bar that holds another, a
    /// library that fills itself, and what was watched last of each kind.
    static let homeScenarios = ["home-full", "home-full-dock", "home-kept"]
    var furnishesHome: Bool { Self.homeScenarios.contains(scenario) }

    var countryCode: String? {
        switch scenario {
        case "live-fr", "country-picker", "live-restored": return "FR"
        case "live-es": return "ES"
        default: return nil
        }
    }

    /// Screens of the desk shown over the catalogue of the live scenario.
    /// "pointer": the live catalogue under the pointer of the remote;
    /// "pointer-list": the same, the pointer riding the list of the channels.
    /// "settings-graphics-light": the settings as an Apple TV HD shows them,
    /// in Fluide, their page cut at the edge of its window (0.9.11).
    /// "settings-list": the sources of the settings as a source that has a provider shows them,
    /// with the card of the list kept on the device (0.9.51). The catalogue of the bench stays
    /// a file: the settings draw that card for this scenario alone.
    static let deskScenarios = ["home", "settings", "settings-list", "settings-appearance", "settings-dock", "settings-graphics", "settings-graphics-light", "settings-remote", "settings-diagnostic", "zapping", "player-settings",
                                "player", "player-flow", "player-deep", "player-banner", "player-banner-opening", "pointer", "pointer-list",
                                "loading", "loading-guide", "loading-ondemand"]
    /// What the loading panel shows: in the middle of a list, at its last
    /// step, and on-demand ("À la demande").
    var loading: ListLoading? {
        guard scenario.hasPrefix("loading") else { return nil }
        var list = ListLoading(guideOnDemand: scenario == "loading-ondemand")
        func came(_ step: ListLoading.Step, _ count: Int) { list.begin(step); list.end(step, count: count) }
        came(.live, 24_665)
        if scenario == "loading-guide" {
            came(.movie, 58_093)
            came(.series, 6_512)
            list.install()
            list.begin(.guide)
        } else {
            list.begin(.movie)
        }
        return list
    }
    /// The bare picture just after a change of channel, under its banner.
    var showsBanner: Bool { scenario.hasPrefix("player-banner") || scenario == "live-guide" || scenario == "live-guide-xtream" }
    /// The commands of a film: its timeline, its languages.
    static let filmPlayerScenarios = ["player-film", "player-film-flow", "player-tracks"]
    var showsPlayer: Bool { scenario.hasPrefix("player") || scenario == "live-guide" || scenario == "live-guide-xtream" }
    var playsFilm: Bool { Self.filmPlayerScenarios.contains(scenario) }
    /// A capture keeps the commands on a media that plays; a remote flow lets
    /// them hide, as they do during a stream.
    var holdsPlayerControls: Bool { ["player", "player-film", "player-tracks"].contains(scenario) }
    var settingsPage: PlaybackSettingsView.Page? {
        switch scenario {
        case "settings", "settings-list": return .sources
        case "settings-appearance": return .appearance
        case "settings-dock": return .dock
        case "settings-graphics", "settings-graphics-light": return .graphics
        case "settings-remote": return .remote
        case "settings-diagnostic": return .diagnostic
        default: return nil
        }
    }

    var opensCountryPicker: Bool { scenario == "country-picker" }
    /// Lot F4, mission 0.9.64: two French films kept in the favourites of
    /// films, in the catalogue of movies-many whose titles carry their
    /// language, under a language filter that sorts them away.
    var favoritesUnderLanguageFilter: Bool {
        scenario == "movies-many" && ProcessInfo.processInfo.environment["FLUX_UI_LANGUAGES"] == "1"
    }
    var measuresPerformance: Bool { ProcessInfo.processInfo.environment["FLUX_UI_PERFORMANCE"] != nil }
    var measuresDock: Bool { ProcessInfo.processInfo.environment["FLUX_UI_DOCK_POSITION"] != nil }
    var restoresBrowsing: Bool { scenario == "live-restored" }
    var usesPersistedSelection: Bool { restoresBrowsing || scenario == "live-fr" || scenario == "live-es" }

    var expectedCountryResults: [String] {
        // The restored group is a part of these: no query narrows them.
        switch countryCode {
        case "FR": return ["fixture-country-fr-0", "fixture-country-fr-1", "fixture-country-fr-2"]
        case "ES": return ["fixture-country-es-0", "fixture-country-es-1"]
        default: return []
        }
    }

    private static let extraGuideChannels: [(name: String, key: String, symbol: String, color: UIColor, titles: [String])] = [
        ("Studio Jazz", "jazz", "music.note", .systemPurple, ["Le club du matin", "Sur un air de cuivre", "Quartet en scène"]),
        ("Courtside", "sport", "sportscourt.fill", .systemPink, ["Le rebond", "Au bord du terrain", "Le match du jour"]),
        ("Jardin public", "jardin", "leaf.fill", .systemGreen, ["À fleur de terre", "Graines de saison", "Les serres ouvertes"]),
        ("Table ronde", "cuisine", "fork.knife", .systemRed, ["Le marché", "À table", "Recettes de villages"]),
        ("Objectif", "cinema", "film.fill", .systemBlue, ["Avant la séance", "Un cadre sur la ville", "Regards de cinéastes"]),
        ("Grand Nord", "nord", "snowflake", .systemCyan, ["La banquise", "Les sentiers blancs", "Les lumières du nord"]),
        ("Observatoire", "ciel", "moon.stars.fill", .systemIndigo, ["Cartes du ciel", "Autour de Saturne", "La nuit des étoiles"]),
        ("Le Sillon", "sillon", "tram.fill", .systemBrown, ["Voies anciennes", "Le train des lacs", "Dernier wagon"]),
        ("Galerie", "galerie", "paintpalette.fill", .systemPurple, ["L’atelier", "Lignes et couleurs", "La salle des portraits"]),
        ("Rivages", "rivages", "sailboat.fill", .systemTeal, ["Les petites criques", "Pêche du jour", "Au large"])
    ]

    func guideXML(now: Date = Date()) -> Data {
        let clock = DateFormatter()
        clock.locale = Locale(identifier: "en_US_POSIX")
        clock.timeZone = TimeZone(secondsFromGMT: 0)
        clock.dateFormat = "yyyyMMddHHmmss Z"
        let islandStory = [
            "Du premier départ des pêcheurs au retour du courrier, trois habitants racontent les gestes qui règlent la journée de leur île.",
            "Sur la côte est, un charpentier remet à flot un canot centenaire avec les enfants du village.",
            "Plus loin, une botaniste suit le sentier des dunes pour relever les plantes qui résistent au vent du large.",
            "Au milieu de la baie, la passe découvre d’anciens murets lorsque la mer se retire.",
            "À la tombée du jour, la photographe du journal rassemble les portraits pris sur les pontons et les confie au gardien du phare.",
            "Les habitants se retrouvent alors près de la jetée pour partager une soupe de poissons et écouter les nouvelles du continent.",
            "Le dernier bateau rentre au port."
        ].joined(separator: " ")
        var shows = [
            ("guide.horizon", -10, 20, "Fenêtre sur le littoral", "Les gardiens du phare observent la marée."),
            ("guide.horizon", 20, 50, "Traversée nocturne", "Une traversée sous les étoiles."),
            ("guide.horizon", 50, 80, "Carnet des îles", islandStory),
            ("guide.atlas", -15, 25, "Voyages en altitude", "Randonnée sur les crêtes."),
            ("guide.atlas", 25, 70, "La route des cols", "Les vallées se dévoilent au fil de la route.")
        ]
        for (index, station) in Self.extraGuideChannels.enumerated() {
            var start = -8 - index % 12
            for (position, title) in station.titles.enumerated() {
                let end = start + 30 + (index + position) % 4 * 5
                shows.append(("guide." + station.key, start, end, title, "Un rendez-vous de la rédaction de " + station.name + "."))
                start = end
            }
        }
        if ProcessInfo.processInfo.environment["FLUX_UI_GUIDE_DAYS"] == "1" {
            for day in 1...2 {
                guard let date = Calendar.current.date(byAdding: .day, value: day, to: now) else { continue }
                let offset = Int(date.timeIntervalSince(now) / 60)
                shows.append(("guide.horizon", offset - 30, offset + 90,
                              day == 1 ? "Traversée du lendemain" : "Escales", "Guide de la semaine."))
            }
        }
        let programmes = shows.map { channel, start, end, title, summary in
            let from = clock.string(from: now.addingTimeInterval(Double(start * 60)))
            let until = clock.string(from: now.addingTimeInterval(Double(end * 60)))
            return """
            <programme channel="\(channel)" start="\(from)" stop="\(until)">
              <title>\(title)</title><desc>\(summary)</desc><category>Documentaire</category>
            </programme>
            """
        }.joined()
        let channels = items.compactMap { channel in
            channel.epgChannelID.map { "<channel id=\"\($0)\"><display-name>\(channel.name)</display-name></channel>" }
        }.joined()
        return Data("<tv>\(channels)\(programmes)</tv>".utf8)
    }

    /// Per-channel programmes for the on-demand Xtream fixture (`live-guide-xtream`):
    /// current programmes, short & long ones, accented titles, a channel without
    /// programme, and programmes crossing midnight.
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
        case "100":
            return []
        case "101":
            return [
                show("Édition spéciale", -45, -10, "Retour sur l’actualité du littoral.", "Information"),
                show("Fenêtre sur le littoral", -10, 20, "Les gardiens du phare observent la marée.", "Documentaire"),
                show("Météo côtière", 20, 32, "Bulletin maritime express de douze minutes.", "Météo"),
                show("Cinéma d’été : L’œil du crépuscule", 32, 165, "Long métrage restauré en version originale sous-titrée.", "Cinéma"),
                EPGProgramme(channelID: id, title: "Nuit étoilée", start: midnightStart, end: midnightEnd,
                             summary: "Concert acoustique jusqu’après minuit.", category: "Musique")
            ]
        case "102":
            return [
                show("Voyages en altitude", -15, 115, "Grand documentaire sur les crêtes alpines.", "Documentaire"),
                show("Flash météo montagne", 115, 127, "Prévisions des cols.", "Météo"),
                EPGProgramme(channelID: id, title: "La route de minuit", start: midnightStart.addingTimeInterval(15 * 60),
                             end: midnightEnd.addingTimeInterval(20 * 60),
                             summary: "Traversée nocturne à cheval sur minuit.", category: "Documentaire")
            ]
        default:
            let index = (Int(id) ?? 103) - 103
            guard Self.extraGuideChannels.indices.contains(index) else { return [] }
            let station = Self.extraGuideChannels[index]
            var shows: [EPGProgramme] = []
            var start = Double(-8 - index % 12)
            for (position, title) in station.titles.enumerated() {
                let end = start + Double(30 + (index + position) % 4 * 5)
                shows.append(show(title, start, end, "Un rendez-vous de la rédaction de " + station.name + ".", "Documentaire"))
                start = end
            }
            shows.append(EPGProgramme(channelID: id, title: "Séance nocturne — " + station.name,
                                      start: midnightStart, end: midnightEnd,
                                      summary: "Émission tardive franchissant minuit.", category: "Culture"))
            return shows
        }
    }

    static func make() throws -> TVCatalogFixture {
        let scenario = ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] ?? ""
        // A screen of the desk reuses the catalogue of the live scenario.
        let content = deskScenarios.contains(scenario) || scenario.hasPrefix("live-many") ? "live" : scenario
        try TVCatalogCapture.require((["movie", "movies", "movies-many", "movies-many-lean", "series-many", "lists", "series", "seasons", "player-episode", "live", "live-many", "live-many-light", "welcome", "add-source", "search-empty", "search-result",
                                       "live-fr", "live-es", "country-picker", "live-restored", "live-error", "live-guide", "live-guide-xtream"] + deskScenarios + filmPlayerScenarios + dockScenarios + homeScenarios).contains(scenario),
                                     "FLUX_UI_SCENARIO must name a supported catalogue, detail, welcome or search scenario.")
        var described = IPTVSource(id: UUID(uuidString: "00000000-0000-0000-0000-000000000003")!,
                                   name: scenario == "live-guide-xtream" ? "Fournisseur Xtream de démonstration" : "Catalogue local de démonstration",
                                   kind: scenario == "live-error" || scenario == "live-guide-xtream" ? .xtream : .m3uFile)
        // What a provider says of its subscription, shown in Réglages › Sources (0.9.64).
        described.subscription = IPTVSubscription(expires: Date(timeIntervalSince1970: 1_893_456_000), connections: 2)
        let source = described
        let artworkRoot = FileManager.default.temporaryDirectory.appendingPathComponent("FluxTVUIArtwork", isDirectory: true)
        if scenario == "live-guide" || scenario == "live-guide-xtream" || homeScenarios.contains(scenario) {
            guard let pattern = Bundle.main.url(forResource: "fixture-trailer", withExtension: "mp4", subdirectory: "Backdrops") else {
                throw TVCatalogUIFailure.assertion("The generated local video pattern is missing.")
            }
            try FileManager.default.createDirectory(at: artworkRoot, withIntermediateDirectories: true)
            var brands: [(name: String, key: String, symbol: String, color: UIColor)] = [
                ("Canal sans guide", "guide.sans", "antenna.radiowaves.left.and.right", .systemOrange),
                ("Canal Horizon", "guide.horizon", "sun.horizon.fill", .systemTeal),
                ("Canal Atlas", "guide.atlas", "mountain.2.fill", .systemIndigo)
            ]
            brands += extraGuideChannels.map { ($0.name, "guide." + $0.key, $0.symbol, $0.color) }
            let channels: [IPTVItem] = try brands.enumerated().map { index, channel in
                let logo = artworkRoot.appendingPathComponent(channel.key + ".png")
                try saveGuideLogo(symbol: channel.symbol, color: channel.color, at: logo)
                let guideGroup: String = (scenario == "live-guide" || scenario == "live-guide-xtream") && index >= 3
                    ? (index % 2 == 0 ? "Cinéma" : "Documentaires") : "Chaînes de démonstration"
                return IPTVItem(id: "fixture-guide-\(index)", sourceID: source.id, name: channel.name, group: guideGroup,
                                logoURL: logo, kind: .live, directURL: pattern,
                                xtreamStreamID: scenario == "live-guide-xtream" ? String(100 + index) : nil, fileExtension: nil,
                                epgChannelID: channel.key)
            }
            return TVCatalogFixture(scenario: scenario, source: source, items: channels + (homeScenarios.contains(scenario) ? try homeTitles(source: source, root: artworkRoot) : []),
                                    kind: .live, selection: channels[1], seasons: [], openSeason: nil, episodeID: nil)
        }
        if scenario == "welcome" || scenario == "live-error" || scenario == "add-source" {
            return TVCatalogFixture(scenario: scenario, source: source, items: [], kind: .live,
                                    selection: nil, seasons: [], openSeason: nil, episodeID: nil)
        }
        if scenario == "movies", let directory = ProcessInfo.processInfo.environment["FLUX_PERF_LISTE"], !directory.isEmpty {
            // The bench (P6, mission 0.9.64) measures with the great list of
            // P1: its films — the part the movies scenario shows. The remote
            // pictures of the list (covers through stream_icon, backdrops
            // through backdrop_path) are dropped: a fixture keeps local
            // pictures, the library refuses a remote address, and these films
            // carry none. The local video of the fixture stands in for the
            // stream the provider never gave. The decoded titles wear the
            // names the tests know, so a run measures the same cards before
            // and after a change.
            let folder = URL(fileURLWithPath: directory, isDirectory: true)
            func rows(_ name: String) throws -> Any {
                let data = try Data(contentsOf: folder.appendingPathComponent(name))
                guard let list = try JSONSerialization.jsonObject(with: data) as? [[String: Any]] else {
                    throw TVCatalogUIFailure.assertion("\(name) is not a list of rows")
                }
                return list
            }
            guard let clip = Bundle.main.url(forResource: "fixture-trailer", withExtension: "mp4", subdirectory: "Backdrops") else {
                throw TVCatalogUIFailure.assertion("The bench video is missing from the fixture bundle.")
            }
            let decoded = XtreamClient.decodeItems(try rows("vod-streams.json"), categories: try rows("vod-categories.json"),
                                                   sourceID: source.id, kind: .movie)
            guard decoded.count > 1 else {
                throw TVCatalogUIFailure.assertion("The great list of P1 is missing or empty in \(directory)")
            }
            let items = decoded.enumerated().map { index, film in
                // No stream ID: a fixture catalogue holds no provider address,
                // and the library answers a local clip only to a title that
                // carries none (playbackURLs). The clip of the fixture plays.
                IPTVItem(id: "fixture-movie-\(index)", sourceID: source.id, name: film.name, group: film.group,
                         logoURL: nil, kind: film.kind, directURL: clip,
                         xtreamStreamID: nil, fileExtension: film.fileExtension,
                         details: film.details, epgChannelID: film.epgChannelID)
            }
            return TVCatalogFixture(scenario: scenario, source: source, items: items, kind: .movie,
                                    selection: items[1], seasons: [], openSeason: nil, episodeID: nil)
        }
        if ProcessInfo.processInfo.environment["FLUX_UI_SIDEBAR_FIXTURE"] == "1" {
            // Enough whole rows to measure a grid with its column shown and
            // hidden, without making three more large-subscription fixtures.
            // Even and odd titles belong to different categories, so the
            // remote flow can distinguish selection from merely highlighting.
            let kind: IPTVMediaKind
            let prefix: String
            let categories: [String]
            switch scenario {
            case "live":
                kind = .live; prefix = "live"
                categories = ProcessInfo.processInfo.environment["FLUX_UI_LONG_COLUMN"] == "1"
                    ? (1...40).map { String(format: "Groupe %02d", $0) } : ["Actualités", "Sports"]
            case "movies": kind = .movie; prefix = "movie"; categories = ["Aventure", "Drame"]
            case "series-many": kind = .series; prefix = "show"; categories = ["Comédie", "Drame"]
            default: throw TVCatalogUIFailure.assertion("The sidebar fixture requires live, movies or series-many.")
            }
            let wide = artworkRoot.appendingPathComponent("sidebar-\(prefix)-wide.png")
            cache(try scenery(width: 640, height: 360, palette: 1), at: wide)
            let dockTest = ProcessInfo.processInfo.environment["FLUX_UI_DOCK_POSITION"] != nil
            let posters = [
                ("Les projecteurs", "films-2"), ("Dernière séance", "films-nocturne"), ("La traversée", "films-nocturne"),
                ("En régie", "direct-regie"), ("Le signal", "reglages-patch"), ("La réserve", "favoris-bibliotheque"),
                ("À ciel ouvert", "direct-stade"), ("Sur la piste", "series-enquete"), ("Le point de fuite", "recherche-1"),
                ("Le collectionneur", "favoris-vinyles"), ("Dans l’atelier", "series-enquete"), ("Les coulisses", "direct-studio"),
                ("Contrechamp", "films-1"), ("La nuit bleue", "films-2"), ("Hors saison", "store-1"),
                ("L’œil du cadreur", "reglages-patch"), ("En orbite", "series-cosmos"), ("Le dernier rang", "favoris-bibliotheque"),
                ("Les passagers", "series-2"), ("Un jour de fête", "favoris-festival"), ("L’appel du large", "tv-2"),
                ("À la recherche", "recherche-3"), ("Après la lumière", "favoris-festival"), ("Les archives", "films-2")
            ]
            let count = dockTest ? posters.count : 120
            let clip = dockTest ? Bundle.main.url(forResource: "fixture-trailer", withExtension: "mp4", subdirectory: "Backdrops") : nil
            if dockTest, clip == nil { throw TVCatalogUIFailure.assertion("The dock's bundled video is missing.") }
            let items: [IPTVItem] = try (0..<count).map { (index: Int) in
                let category = categories[index % categories.count]
                let name = dockTest ? posters[index].0 : "\(category) · titre \(index + 1)"
                var logo: URL?
                var backdrop = kind == .live ? nil : wide
                if index < 48 {
                    let url = artworkRoot.appendingPathComponent("sidebar-\(prefix)-\(index).png")
                    var photo: CGImage?
                    if dockTest {
                        guard let resource = Bundle.main.url(forResource: posters[index].1, withExtension: "jpg", subdirectory: "Backdrops"),
                              let source = CGImageSourceCreateWithURL(resource as CFURL, nil),
                              let image = CGImageSourceCreateThumbnailAtIndex(source, 0, [
                                kCGImageSourceCreateThumbnailFromImageAlways: true,
                                kCGImageSourceThumbnailMaxPixelSize: 900
                              ] as CFDictionary) else { throw TVCatalogUIFailure.assertion("Missing local illustration for " + name) }
                        cache(image, at: resource)
                        backdrop = resource
                        photo = image
                    }
                    cache(try artwork(width: kind == .live ? 240 : 180,
                                      height: kind == .live ? 135 : 270, index: index,
                                      title: name.uppercased(), subtitle: dockTest ? category.uppercased() : "CATALOGUE LOCAL", photo: photo), at: url)
                    logo = url
                }
                return IPTVItem(id: "fixture-\(prefix)-\(index)", sourceID: source.id,
                                name: name, group: category, logoURL: logo, kind: kind,
                                directURL: dockTest ? clip : nil, xtreamStreamID: nil, fileExtension: nil,
                                isSeriesCollection: kind == .series,
                                backdropURL: backdrop,
                                details: IPTVDetails(synopsis: "Un titre local destiné au parcours des catégories.",
                                                     year: "2024", genre: category))
            }
            return TVCatalogFixture(scenario: scenario, source: source, items: items, kind: kind,
                                    selection: items[kind == .live ? 0 : 1],
                                    seasons: [], openSeason: nil, episodeID: nil)
        }
        if ["live-fr", "live-es", "country-picker", "live-restored"].contains(scenario) {
            // Mixed provider prefixes share one catalogue. Unclassified rows
            // must remain selectable through the country picker, and must not
            // leak into FR or ES. The old live fixture stays unchanged.
            let entries: [(id: String, name: String, group: String)] = [
                ("fr-0", "Horizon France", "FR | Généralistes"),
                ("fr-1", "Grand écran France", "[FR] Cinéma"),
                ("fr-2", "Découverte France", "FR - Documentaires"),
                ("es-0", "Deporte España", "ES - Deportes"),
                ("es-1", "Noticias España", "[ES] Noticias"),
                ("gb-0", "World News UK", "UK | News"),
                ("gb-1", "Discover UK", "[UK] Documentary"),
                ("unknown-0", "Canal local", "Généralistes"),
                ("unknown-1", "Monde partagé", "International")
            ]
            let channels = try entries.enumerated().map { index, entry in
                let url = artworkRoot.appendingPathComponent("country-\(entry.id).png")
                cache(try artwork(width: 480, height: 270, index: index, title: entry.name.uppercased(),
                                  subtitle: entry.group.uppercased()), at: url)
                return IPTVItem(id: "fixture-country-\(entry.id)", sourceID: source.id, name: entry.name,
                                group: entry.group, logoURL: url, kind: .live,
                                directURL: nil, xtreamStreamID: nil, fileExtension: nil)
            }
            let selectedID = scenario == "live-es" ? "fixture-country-es-0"
                : scenario == "live-restored" ? "fixture-country-fr-1" : "fixture-country-fr-0"
            guard let selected = channels.first(where: { $0.id == selectedID }) else {
                throw TVCatalogUIFailure.assertion("The expected country channel is absent from the mixed fixture.")
            }
            return TVCatalogFixture(scenario: scenario, source: source, items: channels, kind: .live,
                                    selection: selected, seasons: [], openSeason: nil, episodeID: nil)
        }
        func films() throws -> [IPTVItem] {
            let titles = ["Au-delà des dunes", "La dernière séance", "Les lumières du port"]
            let synopsis = "À la veille de la fermeture de son cinéma, une projectionniste retrouve une bobine oubliée. Les images la conduisent vers une petite ville du littoral, où personne ne semble se souvenir du tournage. Avec un jeune musicien et une ancienne comédienne, elle remonte le fil d’une histoire qui relie trois générations. Un voyage entre mémoire, transmission et promesses, porté par les paysages de la côte et les lumières de la dernière séance."
            let longSynopsis = (1...8).map { "Chapitre \($0). " + synopsis }.joined(separator: "\n\n")
                + "\n\nLes voyageurs retrouvent enfin le cinéma. FIN_SYNOPSIS_COMPLET"
            var trailerURL: URL?
            // A film whose source names a video of YouTube and nothing else.
            let youtubeOnly = ProcessInfo.processInfo.environment["FLUX_UI_YOUTUBE_ONLY"] == "1"
            if youtubeOnly || ProcessInfo.processInfo.environment["FLUX_UI_TRAILER"] == "1" {
                guard let local = Bundle.main.url(forResource: "fixture-trailer", withExtension: "mp4", subdirectory: "Backdrops") else {
                    throw TVCatalogUIFailure.assertion("The local trailer video is missing from the fixture bundle.")
                }
                trailerURL = local
            }
            let resumeClip = ProcessInfo.processInfo.environment["FLUX_UI_RESUME_CHOICE"] == "1"
                ? Bundle.main.url(forResource: "fixture-trailer", withExtension: "mp4", subdirectory: "Backdrops") : nil
            var items: [IPTVItem] = []
            for (index, title) in titles.enumerated() {
                let url = artworkRoot.appendingPathComponent("movie-\(index).png")
                cache(try artwork(index: index, title: title.uppercased(), subtitle: "JAQUETTE LOCALE · 2024"), at: url)
                // The wide picture that stands behind the screen while the
                // film is selected; the third film has none, and its poster
                // is spread behind the screen instead.
                var wide: URL? = nil
                if index < 2 {
                    let file = artworkRoot.appendingPathComponent("movie-\(index)-wide.png")
                    cache(try scenery(width: 640, height: 360, palette: index), at: file)
                    wide = file
                }
                items.append(IPTVItem(id: "fixture-movie-\(index)", sourceID: source.id, name: title,
                                      group: "Cinéma · Aventure", logoURL: url, kind: .movie,
                                      directURL: index == 1 ? (youtubeOnly ? trailerURL : resumeClip) : nil, xtreamStreamID: nil, fileExtension: nil, backdropURL: wide,
                                      details: IPTVDetails(
                                        synopsis: index == 1 && ProcessInfo.processInfo.environment["FLUX_UI_LONG_SYNOPSIS"] == "1" ? longSynopsis : synopsis,
                                        year: "2024", duration: "1 h 58 min", rating: "8.4", genre: "Aventure · Drame",
                                        cast: "Camille Morel, Gabriel Martin, Louise Perrin", director: "Alexandre Laurent",
                                        trailerURL: index == 1 ? (youtubeOnly ? URL(string: "https://youtu.be/abcdefghijk") : trailerURL) : nil)))
            }
            if ProcessInfo.processInfo.environment["FLUX_UI_PERSONAL_VERSIONS"] == "1", let base = items.first(where: { $0.id == "fixture-movie-1" }) {
                items.append(IPTVItem(id: "fixture-variant-4k", sourceID: source.id, name: base.name + " 4K", group: base.group,
                                      logoURL: base.logoURL, kind: .movie, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                                      backdropURL: base.backdropURL, details: base.details))
            }
            return items
        }
        if content == "live" {
            let categories = ["Généralistes", "Cinéma", "Documentaires", "Jeunesse", "Musique", "Sports"]
            let channelNames = ["Horizon", "Panorama", "Grand écran", "Découverte", "Évasion", "Scène"]
            // "player-deep" has more channels than the sixty its list builds
            // at a time, and than a page of the catalogue. Their logos are
            // smaller, so that the cache of the application keeps them all.
            let deep = scenario == "player-deep"
            // "pointer-list" rides a whole page of the table of the channels
            // (0.9.12): eighteen channels make nine rows, and the list would
            // stop scrolling under the thumb before the scroll pointer is seen
            // to keep its height.
            let page = scenario == "pointer-list"
            // The banner is read on the catalogue of a real subscription:
            // tens of thousands of channels, so a number of five digits.
            let banner = scenario.hasPrefix("player-banner")
            // "live-many": the same catalogue on the page of the channels,
            // with the categories of several countries.
            let many = scenario.hasPrefix("live-many")
            let countries = ["FR", "UK", "ES", "IT", "DE", "PT", "BE", "CH"]
            let watched = banner ? 24_013 : deep ? 58 : 0
            // What is drawn over the picture is read with names shaped like
            // those of a real playlist: a prefix, a long title, a mark of
            // quality, and categories that carry their country.
            let real = scenario.hasPrefix("player") || scenario == "zapping" || many
            let realNames = ["FR: HORIZON INFO", "PRISME: GRAND ÉCRAN FESTIVAL", "FR| DÉCOUVERTE NATURE & VOYAGES",
                             "PRISME: PANORAMA JEUNESSE", "ÉVASION MUSIQUE HITS", "FR: SCÈNE SPORT 360"]
            let marks = ["ᴴᴰ", "ᴿᴬᵂ", "ᶠᴴᴰ", "⁴ᴷ", "ᴴᴰ", "ᴿᴬᵂ"]
            let channels = try (0..<(banner || many ? 24_665 : deep || page ? 110 : 18)).map { (index: Int) in
                let kind = index % channelNames.count
                let name: String
                if real {
                    // The first of each keeps its bare title; the others are numbered.
                    name = index < realNames.count || index == watched && banner
                        ? "\(realNames[kind]) \(marks[kind])" : "\(realNames[kind]) \(index / realNames.count + 1) \(marks[kind])"
                } else { name = "\(channelNames[kind]) \(index + 1)" }
                // A logo for what can come on screen: the cache of the
                // application would not keep thousands of them.
                var url: URL? = nil
                if !(banner || many) || abs(index - watched) < (many ? 84 : 40) {
                    let file = artworkRoot.appendingPathComponent("live-\(index).png")
                    let small = deep || page || banner || many
                    cache(try artwork(width: small ? 240 : 480, height: small ? 135 : 270, index: index,
                                      title: (real ? realNames[kind] : name).uppercased(), subtitle: "CHAÎNE LOCALE"), at: file)
                    url = file
                }
                return IPTVItem(id: "fixture-live-\(index)", sourceID: source.id, name: name,
                                group: many ? "DIRECT - \(countries[index / 420 % countries.count])| " + categories[kind].uppercased()
                                    : real ? "DIRECT - FR| " + categories[kind].uppercased() : categories[kind],
                                logoURL: url, kind: .live,
                                directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                                // Some channels carry the number of their provider and days to watch again (0.9.64).
                                channelNumber: index % 3 == 1 ? 101 + index : nil, catchupDays: index % 4 == 1 ? 7 : nil)
            }
            // The home screen leads to every section: its catalogue has films too.
            // "player-deep": a channel far down the list, whose row the
            // channel list has to scroll to before it can take the remote,
            // one row before the end of the sixty it builds.
            return TVCatalogFixture(scenario: scenario, source: source,
                                    items: channels + (scenario == "home" || scenario.hasPrefix("loading") ? try films() : []), kind: .live,
                                    selection: channels[watched], seasons: [], openSeason: nil, episodeID: nil)
        }
        var items = try films()
        if dockScenarios.contains(scenario) {
            // Channels for the shortcuts of the dock, beside the films and the series.
            for (index, name) in ["Horizon", "Panorama", "Grand écran"].enumerated() {
                let url = artworkRoot.appendingPathComponent("dock-live-\(index).png")
                cache(try artwork(width: 240, height: 135, index: index + 1, title: name.uppercased(), subtitle: "CHAÎNE LOCALE"), at: url)
                items.append(IPTVItem(id: "fixture-live-\(index)", sourceID: source.id, name: "\(name) \(index + 1)",
                                      group: "Généralistes", logoURL: url, kind: .live,
                                      directURL: nil, xtreamStreamID: nil, fileExtension: nil))
            }
        }
        if scenario.hasPrefix("movies-many") {
            // The catalogue of a real subscription: tens of thousands of films,
            // titles that carry their language and their year, categories by
            // language. The first page alone has jackets, small enough for
            // the cache of the application to keep them all.
            let titles = ["La colline aux secrets", "Le dernier rivage", "Les ombres du fleuve", "Un hiver à Trieste", "La nuit des cerfs-volants",
                          "Le chant des dunes", "Les portes du soir", "Minuit sur la baie", "La maison des vents", "Le passager du nord",
                          "Trois jours en mer", "Les jardins suspendus", "Le silence des marées", "La route des orages"]
            let categories = ["FR - LES DERNIERS AJOUTS", "FR - HORREUR", "FR - DRAME", "FR - ACTION", "FR - COMÉDIE", "FR - THRILLER",
                              "FR - SCIENCE-FICTION", "FR - ANIMATION", "FR - FAMILLE", "FR - DOCUMENTAIRE", "FR - WESTERN", "FR - GUERRE",
                              "FR - ROMANCE", "FR - POLICIER", "FR - FANTASTIQUE", "FR - AVENTURE", "FR - HISTOIRE", "FR - CLASSIQUES",
                              "EN - ACTION", "EN - DRAMA", "EN - HORROR", "EN - COMEDY", "EN - THRILLER", "EN - FAMILY",
                              "ES - ACCIÓN", "ES - DRAMA", "ES - COMEDIA", "IT - AZIONE", "IT - DRAMMA", "IT - COMMEDIA"]
            for index in items.count..<58_093 {
                let group = categories[index % categories.count]
                let language = String(group.prefix(2))
                // Geometry tests walk distinct works by provider position. Cycling four suffixes
                // would repeat the title and year and correctly collapse cards into versions.
                let sequel = index / titles.count
                let name = "\(language) - \(titles[index % titles.count])\(sequel == 0 ? "" : " \(sequel + 1)") (\(1990 + index % 37))"
                var url: URL? = nil
                if index < 84 {
                    let file = artworkRoot.appendingPathComponent("movie-many-\(index).png")
                    cache(try artwork(width: 180, height: 270, index: index, title: titles[index % titles.count].uppercased(),
                                      subtitle: "JAQUETTE LOCALE"), at: file)
                    url = file
                }
                items.append(IPTVItem(id: "fixture-movie-\(index)", sourceID: source.id, name: name, group: group,
                                      logoURL: url, kind: .movie, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                                      details: IPTVDetails(synopsis: "Un film local de démonstration, sans adresse de flux.",
                                                           year: "\(1990 + index % 37)", duration: "1 h 4\(index % 10) min")))
            }
        }
        if scenario == "series-many" {
            // A catalogue of series as a subscription gives it, under the
            // banner of the selected one: "pareil serie, ca depasse et c
            // light une seule ligne" (David, 28/11, photo of the television).
            // The first page alone has jackets.
            let titles = ["Les gardiens du phare", "La vallée des brumes", "Les héritiers", "Rive gauche", "Le dernier comptoir",
                          "Nuits de garde", "La brigade du port", "Les voisins du dessus", "Haute montagne", "Le cercle des anciens",
                          "Les années vagabondes", "Station polaire", "La ferme du bout du monde", "Les chroniques du canal"]
            let categories = ["FR - SÉRIES DRAME", "FR - SÉRIES COMÉDIE", "FR - SÉRIES POLICIÈRES", "FR - SÉRIES JEUNESSE",
                              "FR - DOCUMENTAIRES", "FR - SÉRIES 4K", "EN - DRAMA SERIES", "EN - COMEDY SERIES", "EN - KIDS"]
            for index in 0..<15_796 {
                let group = categories[index % categories.count]
                let seriesNumber = index / titles.count + 1
                let title = titles[index % titles.count] + (seriesNumber == 1 ? "" : " \(seriesNumber)")
                var url: URL? = nil
                if index < 84 {
                    let file = artworkRoot.appendingPathComponent("show-many-\(index).png")
                    cache(try artwork(width: 180, height: 270, index: index, title: title.uppercased(), subtitle: "SÉRIE LOCALE"), at: file)
                    url = file
                }
                items.append(IPTVItem(id: "fixture-show-\(index)", sourceID: source.id,
                                      name: "\(group.prefix(2)) - \(title) (\(1998 + index % 28))", group: group,
                                      logoURL: url, kind: .series, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                                      isSeriesCollection: true,
                                      details: IPTVDetails(
                                        synopsis: "Dans une petite ville de la côte, trois générations d’une même famille tiennent le phare et le café du port. Chaque saison ramène un secret enfoui, un amour perdu ou un naufrage oublié, et la ville entière finit par s’en mêler, jusqu’au soir où le phare s’éteint.",
                                        year: "\(1998 + index % 28)", duration: "52 min", genre: "Drame",
                                        cast: "Claire Fontaine, Hugo Marchal, Léa Dumont", director: "Marc Vidal")))
            }
        }
        let seriesURL = artworkRoot.appendingPathComponent("series.png")
        cache(try artwork(index: 3, title: "LES SAISONS", subtitle: "JAQUETTE LOCALE · 2014"), at: seriesURL)
        let seriesWide = artworkRoot.appendingPathComponent("series-wide.png")
        cache(try scenery(width: 640, height: 360, palette: 2), at: seriesWide)
        // The series of the fixture carries its own trailer when the bench
        // asks for one (FLUX_UI_TRAILER=1, lot F2, mission 0.9.64), as the
        // film above does: the fiche of a series shows it and plays it by
        // itself after its countdown.
        var seriesTrailerURL: URL? = nil
        if ProcessInfo.processInfo.environment["FLUX_UI_TRAILER"] == "1" {
            guard let local = Bundle.main.url(forResource: "fixture-trailer", withExtension: "mp4", subdirectory: "Backdrops") else {
                throw TVCatalogUIFailure.assertion("The local trailer video is missing from the fixture bundle.")
            }
            seriesTrailerURL = local
        }
        let collection = IPTVItem(id: "fixture-series", sourceID: source.id, name: "Les saisons",
                                  group: "Séries · Drame", logoURL: seriesURL, kind: .series,
                                  directURL: nil, xtreamStreamID: nil, fileExtension: nil, isSeriesCollection: true,
                                  backdropURL: seriesWide,
                                  details: IPTVDetails(
                                    synopsis: "Dans une maison ouverte sur les montagnes, les membres d’une famille se retrouvent chaque année à la même date. Les retrouvailles font émerger des souvenirs, des secrets et de nouveaux départs. Douze saisons racontent les liens qui les unissent, au fil des paysages et des générations. Cette fiche conserve la saison 12 et l’épisode 15 sélectionnés lorsque l’on revient du lecteur.",
                                    year: "2014", duration: "42 min", genre: "Drame · Famille",
                                    cast: "Sarah Valette, Julien Roche, Anaïs Mercier", director: "Émilie Bernard",
                                    trailerURL: seriesTrailerURL))
        items.append(collection)
        // An episode has a picture of its own, as a provider gives one: the
        // rail of a series is judged with pictures that differ.
        let stills = try (0..<3).map { index in
            let still = artworkRoot.appendingPathComponent("episode-\(index).png")
            cache(try scenery(width: 480, height: 270, palette: index), at: still)
            return still
        }
        // Explicit Int types prevent Optional interpolation in fixture IDs.
        let seasons = (1...12).map { (number: Int) -> IPTVSeason in
            var season = IPTVSeason(number: number, episodes: (1...16).map { (episode: Int) in
                IPTVItem(id: "fixture-series-s\(number)-e\(episode)", sourceID: source.id,
                         name: episode == 15 ? "Le chemin du retour" : "Les retrouvailles — chapitre \(episode)",
                         group: collection.group, logoURL: stills[(number + episode) % stills.count], kind: .series,
                         directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                         details: IPTVDetails(synopsis: "Un épisode local de démonstration, sans adresse de flux.", year: "2025", duration: "42 min"),
                         seasonNumber: number, episodeNumber: episode)
            })
            // What a provider may say of a season and of the stream of its episodes (0.9.64).
            if number == 1 || number == 12 {
                season.name = number == 1 ? "Le retour au village" : "La dernière tournée"
                season.overview = "La troupe revient jouer là où tout a commencé, vingt ans après."
            } else if number == 2 {
                season.name = "Saison 2"
            }
            season.technical = Dictionary(uniqueKeysWithValues: season.episodes.map { ($0.id, ["1080p", "H.264", "Dolby Digital", "5.1"]) })
            // The season's own picture for the even numbers (lot D, mission
            // 0.9.64): half of the tabs carry a cover and half do not, so one
            // run walks both paths of the shelf.
            if number % 2 == 0 { season.coverURL = stills[number % stills.count] }
            return season
        }
        let episodeID = "fixture-series-s12-e15"
        try TVCatalogCapture.require(seasons.first(where: { $0.number == 12 })?.episodes.contains(where: { $0.id == episodeID }) == true,
                                     "The exact requested S12/E15 fixture identifier is absent.")
        let isMovie = scenario == "movie" || scenario == "movies" || scenario.hasPrefix("movies-many") || scenario == "lists" || scenario.hasPrefix("search-")
            || filmPlayerScenarios.contains(scenario) || dockScenarios.contains(scenario)
        return TVCatalogFixture(scenario: scenario, source: source, items: items,
                                kind: isMovie ? .movie : .series,
                                selection: isMovie ? items[1]
                                    : scenario == "series-many" ? items.first(where: { $0.id == "fixture-show-1" }) ?? collection : collection,
                                seasons: scenario == "series" || scenario == "seasons" || scenario == "player-episode" ? seasons : [],
                                openSeason: scenario == "series" || scenario == "player-episode" ? 12 : nil,
                                episodeID: scenario == "series" || scenario == "player-episode" ? episodeID : nil,
                                dockSeasons: dockScenarios.contains(scenario) || scenario == "series-many" ? seasons : [])
    }

    /// Explicit local metadata exercises rich credits and the absence of a
    /// portrait independently. The coloured portrait is a deterministic
    /// fixture image; no actor photograph or provider address is downloaded.
    /// What a provider says of the stream of a film, of its country and of
    /// the day it came out (0.9.64), without credits.
    static func describedInfo(for item: IPTVItem) -> IPTVTitleInfo {
        var info = IPTVTitleInfo(item: item)
        info.technical = ["4K", "Dolby Vision", "HEVC", "Dolby Digital Plus Atmos", "5.1"]
        info.country = "France"
        info.released = "2026-03-18"
        return info
    }

    static func creditedInfo(for item: IPTVItem) throws -> IPTVTitleInfo {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("FluxTVUIArtwork", isDirectory: true)
        let portrait = root.appendingPathComponent("fixture-person-camille.png")
        cache(try artwork(width: 120, height: 180, index: 1, title: "CAMILLE", subtitle: "PORTRAIT LOCAL"), at: portrait)
        var cast = [
            IPTVPersonCredit(name: "Camille Morel", role: "La projectionniste", portraitURL: portrait),
            IPTVPersonCredit(name: "Gabriel Martin", role: "Le musicien"),
            IPTVPersonCredit(name: "Louise Perrin", role: "L’ancienne comédienne")
        ]
        for index in 4...12 {
            cast.append(IPTVPersonCredit(name: "Artiste local \(index)", role: "Personnage \(index)"))
        }
        return IPTVTitleInfo(details: item.details, backdropURL: item.backdropURL,
                             credits: IPTVTitleCredits(cast: cast,
                                                      directors: [IPTVPersonCredit(name: "Alexandre Laurent")],
                                                      producers: [IPTVPersonCredit(name: "Marion Dumas")]))
    }

    /// Films and series with covers and wide pictures made from those of the
    /// application, and what a provider says of them.
    private static func homeTitles(source: IPTVSource, root: URL) throws -> [IPTVItem] {
        let films: [(name: String, picture: String, year: String, length: String, genre: String, rating: String, story: String)] = [
            ("Les projecteurs", "films-2", "2026", "1 h 52 min", "Drame", "7.4", "Dans un studio promis à la démolition, une cheffe opératrice tourne une dernière scène avec l’équipe qui l’a vue débuter."),
            ("Dernière séance", "films-nocturne", "2026", "2 h 04 min", "Thriller", "7.9", "Un projectionniste reconnaît, sur une bobine anonyme, le visage d’une disparue. La séance de minuit devient une enquête."),
            ("La traversée", "films-nocturne", "2025", "2 h 18 min", "Aventure", "8.1", "Trois convoyeurs traversent le désert avec un chargement dont aucun ne connaît la nature."),
            ("Le point de fuite", "recherche-1", "2025", "1 h 46 min", "Policier", "7.0", "Une archiviste découvre qu’un plan de la ville a été redessiné pour cacher une rue."),
            ("À la recherche", "recherche-3", "2026", "1 h 59 min", "Aventure", "7.6", "Vingt ans après, une exploratrice reprend la carte inachevée de son père."),
            ("Contrechamp", "films-1", "2024", "1 h 38 min", "Comédie dramatique", "7.2", "Deux comédiens que tout oppose partagent l’affiche, la loge, et un secret."),
            ("La nuit bleue", "films-2", "2025", "1 h 55 min", "Science-fiction", "8.3", "La lumière s’éteint sur la côte. Au matin, une seule maison est encore habitée."),
            ("Hors saison", "store-1", "2024", "1 h 41 min", "Romance", "6.9", "L’hiver, dans un vidéoclub de bord de mer, deux habitués finissent par se parler."),
            ("Le dernier rang", "favoris-bibliotheque", "2025", "2 h 01 min", "Drame", "7.7", "Une ouvreuse garde depuis trente ans la même place au dernier rang. Un soir, quelqu’un s’y assoit."),
            ("Après la lumière", "favoris-festival", "2026", "1 h 49 min", "Fantastique", "7.8", "Quand l’enseigne du vieux cinéma se rallume seule, le quartier retrouve ce qu’il avait perdu."),
            ("Le collectionneur", "favoris-vinyles", "2023", "1 h 57 min", "Musique", "7.3", "Un disque sans pochette fait le tour de la ville et change la vie de qui l’écoute."),
            ("À ciel ouvert", "direct-stade", "2026", "1 h 44 min", "Sport", "7.1", "Une équipe promise à la relégation dispute la saison dans un stade sans toit."),
            ("Un jour de fête", "favoris-festival", "2025", "1 h 36 min", "Comédie", "6.8", "La veille d’un festival, tous les invités d’honneur annulent. Reste le voisinage."),
            ("L’appel du large", "tv-2", "2024", "2 h 11 min", "Aventure", "8.0", "Un gardien de phare capte un appel parti quarante ans plus tôt.")
        ]
        let shows: [(name: String, picture: String, year: String, genre: String, rating: String, story: String)] = [
            ("Sur la piste", "series-enquete", "2026", "Policier", "8.2", "Chaque saison, une affaire classée revient sur le même bureau."),
            ("En orbite", "series-cosmos", "2025", "Science-fiction", "8.6", "Six mois à bord d’une station où l’équipage compte une personne de trop."),
            ("Dans l’atelier", "series-enquete", "2024", "Drame", "7.5", "Une dynastie d’ébénistes, trois générations, un seul établi."),
            ("Les coulisses", "direct-studio", "2026", "Comédie", "7.7", "Le quotidien d’une matinale, de l’autre côté des caméras."),
            ("Les passagers", "series-2", "2025", "Thriller", "7.9", "Un train de nuit, douze compartiments, douze versions de la même nuit."),
            ("La réserve", "favoris-bibliotheque", "2023", "Mystère", "7.8", "Dans les sous-sols d’une bibliothèque, un livre change chaque soir de rayon."),
            ("En régie", "direct-regie", "2024", "Drame", "7.2", "Une réalisatrice, un direct, et tout ce qui ne doit pas passer à l’antenne."),
            ("Le signal", "reglages-patch", "2026", "Science-fiction", "8.0", "Un poste de radio répond avant qu’on ne l’interroge.")
        ]
        func picture(_ name: String) throws -> (url: URL, image: CGImage) {
            guard let url = Bundle.main.url(forResource: name, withExtension: "jpg", subdirectory: "Backdrops"),
                  let file = CGImageSourceCreateWithURL(url as CFURL, nil),
                  let image = CGImageSourceCreateThumbnailAtIndex(file, 0, [kCGImageSourceCreateThumbnailFromImageAlways: true,
                                                                            kCGImageSourceThumbnailMaxPixelSize: 1_400] as CFDictionary) else {
                throw TVCatalogUIFailure.assertion("Missing local illustration " + name)
            }
            return (url, image)
        }
        func title(_ index: Int, _ kind: IPTVMediaKind, name: String, art: String, details: IPTVDetails) throws -> IPTVItem {
            let wide = try picture(art)
            cache(wide.image, at: wide.url)
            let cover = root.appendingPathComponent("home-\(kind.rawValue)-\(index).png")
            cache(try poster(title: name.uppercased(), line: (details.genre ?? "").uppercased(), photo: wide.image), at: cover)
            return IPTVItem(id: "home-\(kind.rawValue)-\(index)", sourceID: source.id, name: "FR - \(name) (\(details.year ?? ""))",
                            group: kind == .movie ? "FR | DERNIERS AJOUTS" : "FR | SÉRIES", logoURL: cover, kind: kind,
                            directURL: nil, xtreamStreamID: String(9_000 - index), fileExtension: nil, isSeriesCollection: kind == .series,
                            backdropURL: wide.url, details: details, addedOn: 20_600 - index)
        }
        return try films.enumerated().map { index, film in
            try title(index, .movie, name: film.name, art: film.picture,
                      details: IPTVDetails(synopsis: film.story, year: film.year, duration: film.length, rating: film.rating, genre: film.genre))
        } + shows.enumerated().map { index, show in
            try title(index, .series, name: show.name, art: show.picture,
                      details: IPTVDetails(synopsis: show.story, year: show.year, rating: show.rating, genre: show.genre))
        }
    }

    /// A cover: a picture from edge to edge and its title over its foot.
    private static func poster(title: String, line: String, photo: CGImage) throws -> CGImage {
        let width = 400, height = 600, space = CGColorSpaceCreateDeviceRGB()
        guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                      space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
              let shade = CGGradient(colorsSpace: space, colors: [CGColor(gray: 0, alpha: 0.94), CGColor(gray: 0, alpha: 0)] as CFArray, locations: [0.15, 1]) else {
            throw TVCatalogUIFailure.assertion("Cannot create a local cover.")
        }
        let w = CGFloat(width), h = CGFloat(height), scale = max(w / CGFloat(photo.width), h / CGFloat(photo.height))
        let drawn = CGSize(width: CGFloat(photo.width) * scale, height: CGFloat(photo.height) * scale)
        context.draw(photo, in: CGRect(x: (w - drawn.width) / 2, y: (h - drawn.height) / 2, width: drawn.width, height: drawn.height))
        context.drawLinearGradient(shade, start: .zero, end: CGPoint(x: 0, y: h * 0.52), options: [])
        drawText(title, size: min(44, w * 1.45 / CGFloat(max(1, title.count))), y: h * 0.13, width: w, in: context)
        drawText(line, size: 17, y: h * 0.07, width: w, in: context)
        guard let image = context.makeImage() else { throw TVCatalogUIFailure.assertion("Cannot finish a local cover.") }
        return image
    }

    private static func saveGuideLogo(symbol: String, color: UIColor, at url: URL) throws {
        guard let mark = UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: 64, weight: .bold)) else {
            throw TVCatalogUIFailure.assertion("The channel brand symbol is missing.")
        }
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let canvas = CGSize(width: 144, height: 100)
        let logo = UIGraphicsImageRenderer(size: canvas, format: format).image { _ in
            color.setFill()
            UIBezierPath(roundedRect: CGRect(origin: .zero, size: canvas), cornerRadius: 22).fill()
            let scale = min(106 / mark.size.width, 72 / mark.size.height)
            let size = CGSize(width: mark.size.width * scale, height: mark.size.height * scale)
            mark.withTintColor(.white, renderingMode: .alwaysOriginal).draw(in: CGRect(
                x: (canvas.width - size.width) / 2, y: (canvas.height - size.height) / 2,
                width: size.width, height: size.height))
        }
        guard let png = logo.pngData(), let bitmap = logo.cgImage else {
            throw TVCatalogUIFailure.assertion("Cannot encode the channel logo.")
        }
        try png.write(to: url, options: .atomic)
        cache(bitmap, at: url)
    }

    private static func cache(_ image: CGImage, at url: URL) {
        let bitmap = FluxBitmap(image)
        let cost = image.bytesPerRow * image.height
        ArtworkLoader.cache.setObject(bitmap, forKey: url.absoluteString as NSString, cost: cost)
        ArtworkLoader.largeCache.setObject(bitmap, forKey: url.absoluteString as NSString, cost: cost)
        ArtworkLoader.logoCache.setObject(bitmap, forKey: url.absoluteString as NSString, cost: cost)
    }

    private static func artwork(width: Int = 480, height: Int = 720, index: Int, title: String, subtitle: String, photo: CGImage? = nil) throws -> CGImage {
        guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw TVCatalogUIFailure.assertion("Cannot create deterministic local artwork.")
        }
        let colors: [(CGFloat, CGFloat, CGFloat)] = [(0.76, 0.44, 0.19), (0.15, 0.47, 0.68), (0.13, 0.53, 0.42), (0.48, 0.29, 0.62)]
        let color = colors[index % colors.count]
        let w = CGFloat(width), h = CGFloat(height)
        context.setFillColor(CGColor(red: color.0 * 0.2, green: color.1 * 0.2, blue: color.2 * 0.2, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: w, height: h))
        context.setFillColor(CGColor(red: color.0, green: color.1, blue: color.2, alpha: 1))
        context.fillEllipse(in: CGRect(x: -w * 0.25, y: h * 0.26, width: w * 1.5, height: w * 1.5))
        if let photo {
            let scale = max(w / CGFloat(photo.width), h / CGFloat(photo.height))
            let pw = CGFloat(photo.width) * scale, ph = CGFloat(photo.height) * scale
            context.draw(photo, in: CGRect(x: (w - pw) / 2, y: (h - ph) / 2, width: pw, height: ph))
        }
        context.setFillColor(CGColor(gray: 0.03, alpha: 0.82))
        context.fill(CGRect(x: 0, y: 0, width: w, height: h * 0.3))
        drawText(title, size: min(34, w * 1.4 / CGFloat(max(1, title.count))), y: h * 0.18, width: w, in: context)
        drawText(subtitle, size: 14, y: h * 0.075, width: w, in: context)
        guard let image = context.makeImage() else { throw TVCatalogUIFailure.assertion("Cannot finish local artwork.") }
        return image
    }

    /// A landscape without words, like the still of a film that a source
    /// gives as its wide picture: 0 at dusk, 1 by day, the brightest and
    /// the hardest under white text, 2 by the sea.
    private static func scenery(width: Int, height: Int, palette: Int) throws -> CGImage {
        let space = CGColorSpaceCreateDeviceRGB()
        guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                      space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw TVCatalogUIFailure.assertion("Cannot create a deterministic local landscape.")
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
        guard let image = context.makeImage() else { throw TVCatalogUIFailure.assertion("Cannot finish a local landscape.") }
        return image
    }

    private static func drawText(_ text: String, size: CGFloat, y: CGFloat, width: CGFloat, in context: CGContext) {
        let attributes: [NSAttributedString.Key: Any] = [
            NSAttributedString.Key(kCTFontAttributeName as String): CTFontCreateWithName("HelveticaNeue-Bold" as CFString, size, nil),
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): CGColor(gray: 1, alpha: 1)
        ]
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attributes))
        context.textPosition = CGPoint(x: (width - CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))) / 2, y: y)
        CTLineDraw(line, context)
    }
}

@MainActor private enum TVCatalogCapture {
    /// The controller releases this fixture's EPG after observing real video
    /// on the same channel. A per-test notification state survives launch.
    static func waitForGuideArrival(_ identifier: String) async throws {
        try require(UUID(uuidString: identifier) != nil, "Invalid guide fixture identifier.")
        var token: Int32 = 0
        let status = notify_register_check("com.m4d135.FluxIPTV.guide." + identifier, &token)
        try require(status == UInt32(NOTIFY_STATUS_OK), "Could not register the guide fixture signal.")
        defer { notify_cancel(token) }
        while true {
            var state: UInt64 = 0
            try require(notify_get_state(token, &state) == UInt32(NOTIFY_STATUS_OK), "Could not read the guide fixture signal.")
            if state == 1 { return }
            try await Task.sleep(nanoseconds: 50_000_000)
        }
    }


    static let bundleID = "com.m4d135.FluxIPTV.TVCatalogUISmoke"
    private static var reportURL: URL {
        let launch = ProcessInfo.processInfo.environment["FLUX_UI_CAPTURE_ID"].flatMap(UUID.init(uuidString:))
        let filename = launch.map { "FluxTVCatalogUI-\($0.uuidString)-ready.json" } ?? "FluxTVCatalogUI-ready.json"
        return FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent(filename)
    }

    /// What a user keeps of a catalogue whose titles carry their language:
    /// two French films in the favourites of films. Whatever language the
    /// catalogue is filtered on, the list keeps them whole (lot F4, mission
    /// 0.9.64).
    static func favoritesKeptForLanguage(of library: IPTVLibrary) throws {
        for id in ["fixture-movie-0", "fixture-movie-1"] {
            guard let item = library.catalogItem(id: id) else { throw TVCatalogUIFailure.assertion("Missing fixture title \(id).") }
            library.toggleFavorite(item, in: FavoritePresets.defaultID(for: .movie))
        }
    }

    /// What a user keeps in the dock, through the production model: two
    /// shortcuts, a section named for a series with one of its seasons
    /// and one of its episodes, a film watched, and the favourite films
    /// as a folder.
    /// What somebody who uses the application has kept in it.
    static func furnishHome(of library: IPTVLibrary) throws {
        func title(_ id: String) throws -> IPTVItem {
            guard let item = library.catalogItem(id: id) else { throw TVCatalogUIFailure.assertion("Missing fixture title \(id).") }
            return item
        }
        for id in ["fixture-guide-5", "fixture-guide-9", "fixture-guide-2"] { library.toggleFavorite(try title(id), in: FavoritePresets.defaultID(for: .live)) }
        for id in ["home-movie-2", "home-movie-6"] { library.toggleFavorite(try title(id), in: FavoritePresets.defaultID(for: .movie)) }
        for id in ["home-series-0", "home-series-1"] { library.toggleFavorite(try title(id), in: FavoritePresets.defaultID(for: .series)) }
        try require(library.createPreset(name: "Soirée cinéma", kind: .movie, initialItem: try title("home-movie-9")), "The fixture could not make its list.")
        if let evening = library.presets.lists(for: .movie).first(where: { $0.name == "Soirée cinéma" }) {
            for id in ["home-movie-1", "home-movie-4", "home-movie-13"] { library.toggleFavorite(try title(id), in: evening.id) }
        }
        library.rememberFixtureSearches(["désert", "orbite", "nuit bleue"])
        let series = try title("home-series-0")
        library.cacheFixtureSeasons((1...2).map { (number: Int) in
            IPTVSeason(number: number, episodes: (1...6).map { (episode: Int) in
                IPTVItem(id: "home-series-0-s\(number)-e\(episode)", sourceID: series.sourceID, name: "Chapitre \(episode)", group: series.group,
                         logoURL: series.backdropURL, kind: .series, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                         details: IPTVDetails(synopsis: "Un épisode local de démonstration.", year: "2026", duration: "48 min"),
                         seasonNumber: number, episodeNumber: episode)
            })
        }, for: series)
        if ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] == "home-kept" {
            guard let evening = library.createDockSection(name: "Soirée", folded: true),
                  let classics = library.createDockSection(name: "Classiques", folded: true, in: evening) else {
                throw TVCatalogUIFailure.assertion("The home fixture could not make its folders.")
            }
            try require(library.assignDock(DockShortcut(item: try title("home-movie-4")), to: [evening])
                        && library.assignDock(DockShortcut(series: series, season: 2), to: [evening])
                        && library.assignDock(DockShortcut(item: try title("fixture-guide-5")), to: [evening])
                        && library.assignDock(DockShortcut(item: try title("home-movie-13")), to: [classics])
                        && library.assignDock(DockShortcut(item: try title("home-series-1")), to: [classics]),
                        "The home fixture could not fill its folders.")
            let episode = IPTVItem(id: "home-series-0-s1-e2", sourceID: series.sourceID, name: "Chapitre 2", group: series.group, logoURL: nil, kind: .series,
                                   directURL: nil, xtreamStreamID: nil, fileExtension: nil, seasonNumber: 1, episodeNumber: 2)
            for shortcut in [DockShortcut(item: try title("home-movie-2")), DockShortcut(item: try title("fixture-guide-2")),
                             DockShortcut(series: series, episode: episode), DockShortcut(item: try title("fixture-guide-9")),
                             DockShortcut(item: try title("home-movie-6"))] { library.visitDock(shortcut) }
            return
        }
        guard ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] == "home-full-dock" else { return }
        try require(library.assignDock(DockShortcut(item: try title("fixture-guide-5")), to: [DockShelf.defaultSectionID])
                    && library.assignDock(DockShortcut(item: try title("home-movie-6")), to: [DockShelf.defaultSectionID])
                    && library.assignDock(DockShortcut(item: try title("home-series-1")), to: [DockShelf.defaultSectionID]),
                    "The fixture could not keep its shortcuts.")
        library.setDockStack(FavoritePresets.defaultID(for: .movie), shown: true)
        for id in ["fixture-guide-2", "fixture-guide-9", "home-movie-3"] { library.visitDock(DockShortcut(item: try title(id))) }
    }

    static func fillDock(of library: IPTVLibrary, source: IPTVSource) throws {
        func title(_ id: String) throws -> IPTVItem {
            guard let item = library.catalogItem(id: id) else { throw TVCatalogUIFailure.assertion("Missing fixture title \(id).") }
            return item
        }
        if ProcessInfo.processInfo.environment["FLUX_UI_RECENT_CHANNEL"] == "1" {
            library.visitDock(DockShortcut(item: try title("fixture-live-0")))
            return
        }
        let series = try title("fixture-series")
        let episode = IPTVItem(id: "fixture-series-s12-e15", sourceID: source.id, name: "Le chemin du retour", group: series.group,
                               logoURL: nil, kind: .series, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                               seasonNumber: 12, episodeNumber: 15)
        let general: Set<String> = [DockShelf.defaultSectionID]
        try require(library.assignDock(DockShortcut(item: try title("fixture-live-0")), to: general)
                    && library.assignDock(DockShortcut(item: try title("fixture-movie-1")), to: general)
                    && library.assignDock(DockShortcut(item: series), to: [], creating: "Le soir"),
                    "The dock fixture could not keep its shortcuts.")
        let evening: Set<String> = [library.dockShelf.sections[1].id]
        try require(library.assignDock(DockShortcut(series: series, season: 3), to: evening)
                    && library.assignDock(DockShortcut(series: series, episode: episode), to: evening),
                    "The dock fixture could not keep a season and an episode.")
        let list = FavoritePresets.defaultID(for: .movie)
        for id in ["fixture-movie-0", "fixture-movie-2"] { library.toggleFavorite(try title(id), in: list) }
        library.setDockStack(list, shown: true)
        library.visitDock(DockShortcut(item: try title("fixture-live-2")))
        library.visitDock(DockShortcut(item: try title("fixture-movie-2")))
        try require(library.dockShelf.showsStack(list) && library.dockShelf.recents.first?.id == "fixture-movie-2",
                    "The dock fixture is not what its scenarios expect.")
        guard ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] == "dock-folders" else { return }
        // A folder made in the dock, with an icon of its own, a film, and a
        // folder inside it that holds a film and a series.
        func keep(_ shortcut: DockShortcut, in folder: String) -> Bool {
            library.assignDock(shortcut, to: library.dockShelf.sections(holding: shortcut.id).union([folder]))
        }
        guard let evening = library.createDockSection(name: "Soirée", folded: true),
              let classics = library.createDockSection(name: "Classiques", folded: true, in: evening) else {
            throw TVCatalogUIFailure.assertion("The dock fixture could not make its folders.")
        }
        library.setDockSymbol(evening, "popcorn.fill")
        try require(keep(DockShortcut(item: try title("fixture-movie-0")), in: evening)
                    && keep(DockShortcut(item: try title("fixture-movie-2")), in: classics)
                    && keep(DockShortcut(item: series), in: classics),
                    "The dock fixture could not fill its folders.")
        try require(library.dockShelf.topFolders.map(\.name) == ["Soirée"]
                    && library.dockShelf.titles(under: evening, sourceID: source.id).count == 3,
                    "The folders of the dock fixture are not what the flow expects.")
        if ProcessInfo.processInfo.environment["FLUX_UI_FOLDER_ONLY_FAVORITE"] == "1" {
            // The selected film belongs only to a nested folder, with no
            // ordinary favourite list or top-level shortcut to mask its state.
            let film = try title("fixture-movie-1")
            try require(library.assignDock(DockShortcut(item: film), to: [classics]),
                        "The nested-only favourite fixture could not be installed.")
            try require(library.dockShelf.sections(holding: film.id) == [classics]
                        && !library.presets.lists(for: .movie).contains(where: { $0.itemIDs.contains(film.id) }),
                        "The nested-only fixture must not also belong to a list or another section.")
        }
    }

    /// The glass and the movements, unless the scenario or the bench asks
    /// for the lightest screen.
    private static var fullEffects: Bool {
        ProcessInfo.processInfo.environment["FLUX_UI_EFFECTS"] != "light"
            && !(ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] ?? "").hasSuffix("-light")
    }

    static var language: String {
        let env = ProcessInfo.processInfo.environment["FLUX_UI_LANGUAGE"]?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return env.isEmpty ? "fr" : env
    }

    static func configureDefaults() {
        // A separate bundle in a newly created simulator has no user profiles.
        // Volatile overrides leave even that disposable persistent domain alone.
        var folder: [String: Any] = [InterfaceLanguage.preferenceKey: language]
        // "dock-folder": the folder of the favourite films, open above the dock.
        if ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] == "dock-folder" {
            folder["fluxiptv.fixture.dockFan"] = DockEntry.stack(listID: FavoritePresets.defaultID(for: .movie)).id
        }
        // The dock is hidden by default since the 0.9.17: the screens and
        // the flows of the bench were drawn with it, and keep it.
        // FLUX_UI_DOCK_HIDDEN=1: the dock hidden under the screens, as the
        // app shows them by default.
        folder[FluxDockVisibility.storageKey] = ProcessInfo.processInfo.environment["FLUX_UI_DOCK_HIDDEN"] != "1"
        let dockPosition = ProcessInfo.processInfo.environment["FLUX_UI_DOCK_POSITION"].flatMap(FluxDockPosition.init(rawValue:)) ?? .bottom
        folder[FluxDockPosition.storageKey] = dockPosition.rawValue
        // Each UI flow starts from its requested axis. This dedicated fixture
        // bundle is separate from production, and the value stays writable so
        // the real axis control can persist a change during the flow.
        // FLUX_UI_CATALOG_AXIS=standard: no axis chosen, the one of the dock,
        // as the app starts.
        if ProcessInfo.processInfo.environment["FLUX_UI_CATALOG_AXIS"] == "standard" {
            UserDefaults.standard.removeObject(forKey: CatalogScrollAxis.storageKey)
        } else {
            let axis = ProcessInfo.processInfo.environment["FLUX_UI_CATALOG_AXIS"]
                .flatMap(CatalogScrollAxis.init(rawValue:)) ?? .vertical
            UserDefaults.standard.set(axis.rawValue, forKey: CatalogScrollAxis.storageKey)
        }
        // The player-settings flow changes this switch. Each launch starts
        // from the normal enabled default and can still toggle it.
        UserDefaults.standard.removeObject(forKey: "fluxiptv.resumeEnabled")
        // So do the flows that choose how many of the titles watched last the
        // bar shows, and where the libraries that fill themselves stand.
        if ProcessInfo.processInfo.environment["FLUX_UI_KEEP_DOCK_ORDER"] != "1" {
            UserDefaults.standard.removeObject(forKey: DockArrangement.tvOrderKey)
            UserDefaults.standard.removeObject(forKey: FluxDockItem.orderKey)
        }
        UserDefaults.standard.set(ProcessInfo.processInfo.environment["FLUX_UI_NO_POINTER_HOLD"] != "1", forKey: FluxRemoteMode.toggleKey)
        UserDefaults.standard.removeObject(forKey: DockShelf.recentCountKey)
        UserDefaults.standard.set(ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] == "home-kept" ? "15;newFilms=dock;newSeries=dock;resumeFilms=dock" : nil,
                                  forKey: AutoShelves.storageKey)
        // And those that choose how the titles of the catalogue stand, unless
        // the launch asks for a look: FLUX_UI_LOOK, FLUX_UI_SPACING, and
        // the names under the sleeves. The column starts with the categories:
        // the scenarios are ready as soon as they are built, and a way of
        // gathering is read away from the screen (chosen at the remote instead).
        for (key, name) in [(CatalogLook.storageKey, "FLUX_UI_LOOK"), (CatalogSpacing.storageKey, "FLUX_UI_SPACING"), (CatalogOrder.storageKey, ""),
                            (CatalogGrouping.storageKey, ""), (CatalogGroupOrder.storageKey, ""),
                            (CatalogSleeveNames.storageKey, "FLUX_UI_SLEEVE_NAMES")] {
            UserDefaults.standard.set(ProcessInfo.processInfo.environment[name], forKey: key)
        }
        UserDefaults.standard.removeObject(forKey: RemoteKeyPreferences.storageKey)
        // Exercise saved custom bindings through real XCUIRemote events.
        // This is the isolated fixture bundle, before the production router
        // is created; no focus or activation is injected by this preference.
        let environment = ProcessInfo.processInfo.environment
        let mappedAction: RemoteKeyAction? = environment["FLUX_UI_SELECT_KEY"] == "playPause" ? .select
            : environment["FLUX_UI_BACK_KEY"] == "playPause" ? .back
            : environment["FLUX_UI_RIGHT_KEY"] == "playPause" ? .right : nil
        if let mappedAction {
            var preferences = RemoteKeyPreferences(profile: .appleClickpad)
            let assigned = preferences.assign(.init("remote.playPause"), to: mappedAction,
                                              on: .tvOS, replacingConflict: true)
            guard assigned == .assigned else {
                fail(TVCatalogUIFailure.assertion("Could not prepare the custom \(mappedAction) binding."))
            }
            do { try preferences.save(to: .standard) }
            catch { fail(error) }
        }
        // The mode of the remote is saved by Play/Pause held down: each
        // launch starts from the classic one, or from the pointer it asks
        // for: "pointer", or any screen with FLUX_UI_POINTER=1.
        UserDefaults.standard.removeObject(forKey: FluxRemoteMode.storageKey)
        if ["pointer", "pointer-list"].contains(ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] ?? "")
            || ProcessInfo.processInfo.environment["FLUX_UI_POINTER"] == "1" {
            UserDefaults.standard.set(FluxRemoteMode.pointer.rawValue, forKey: FluxRemoteMode.storageKey)
        }
        // The look of the pointer is chosen in a flow of the settings, and
        // the theme of the dock in a flow of the studio: each launch starts
        // from the ones by default.
        for key in [FluxPointerShape.storageKey, FluxPointerColor.storageKey, FluxPointerSize.storageKey,
                    FluxPointerSpeed.storageKey, FluxPointerAcceleration.storageKey] {
            UserDefaults.standard.removeObject(forKey: key)
        }
        UserDefaults.standard.removeObject(forKey: FluxDockTheme.storageKey)
        UserDefaults.standard.removeObject(forKey: FluxDockThemeChoices.storageKey)
        UserDefaults.standard.removeObject(forKey: FluxThemeScope.storageKey)
        // The panels that a flow folds stay folded at the next launch: each
        // one starts with them open, or folded as FLUX_UI_FOLDS says
        // ("folds-column-live:live-many" in the script, 0.9.12).
        UserDefaults.standard.removeObject(forKey: DeskFolds.storageKey)
        if let folds = ProcessInfo.processInfo.environment["FLUX_UI_FOLDS"].flatMap(DeskFolds.init(rawValue:)),
           folds != DeskFolds() {
            UserDefaults.standard.set(folds.rawValue, forKey: DeskFolds.storageKey)
        }
        // FLUX_UI_THEME: a screen of the bench drawn again in a theme of the
        // app, on its dock and its windows (`theme-neon:live` in the script).
        var themed = folder
        if let theme = ProcessInfo.processInfo.environment["FLUX_UI_THEME"].flatMap(FluxDockTheme.init(rawValue:)) {
            themed[FluxDockTheme.storageKey] = theme.rawValue
        }
        if let look = ProcessInfo.processInfo.environment["FLUX_UI_DOCK_LOOK"].flatMap(FluxDockSelectionLook.init(rawValue:)) {
            themed[FluxDockSelectionLook.storageKey] = look.rawValue
        }
        if ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] == "settings-diagnostic" {
            themed[PlaybackJournal.storageKey] = JournalFixture.data
        }
        if ProcessInfo.processInfo.environment["FLUX_UI_PERFORMANCE"] != nil {
            themed[FluxQualityPreset.automaticKey] = false
            themed[FluxPanelGlint.storageKey] = FluxQualityPreset.quality.glint.rawValue
            themed[FluxGraphics.stageKey] = ProceduralCinema.Style.orbit.rawValue
        }

        UserDefaults.standard.setVolatileDomain(themed.merging([
            // Liquid Glass is what the application shows by default: the
            // captures and the focus checks run on it.
            // "…-light", or the bench asking for it: the dark surfaces and
            // the immediate focus, the lightest that a television can show.
            // "material" keeps the glass and draws it as an Apple TV HD
            // does, from the blur of the system.
            FluxAppearance.glassKey: Self.fullEffects,
            FluxAppearance.motionKey: Self.fullEffects,
            FluxAppearance.artworkKey: true,
            FluxAppearance.densityKey: "cinema",
            MediaThemePreferences.tvKey: VideoClubTheme.neo90.rawValue,
            MediaThemePreferences.cinemaKey: VideoClubTheme.neo90.rawValue,
            MediaThemePreferences.seriesKey: VideoClubTheme.neo90.rawValue,
            // FLUX_UI_PROFILE: the appearance concept the bench draws with
            // (« Épurée » asked of the catalogue, David, 10/12); without it
            // the default of the application. Fixture only, never delivered.
            ClubInterfaceProfile.storageKey: (environment["FLUX_UI_PROFILE"]
                .flatMap(ClubInterfaceProfile.init(rawValue:)) ?? ClubInterfaceProfile.neoVideoClub).rawValue,
            // The furnished home screen plays the channel it stands on.
            LiveTVPreviewDelay.automaticKey: environment["FLUX_UI_PERFORMANCE"] != nil
                || (environment["FLUX_UI_SCENARIO"] ?? "").hasPrefix("home-full"),
            TrailerPreviewDelay.automaticKey: false
        ]) { _, base in base }, forName: UserDefaults.argumentDomain)
        // FLUX_UI_LANGUAGE_FREE=1: the language is the one written by default, under what the
        // settings write; held above them, a choice of language is never seen (15/12).
        if environment["FLUX_UI_LANGUAGE_FREE"] == "1" {
            var held = UserDefaults.standard.volatileDomain(forName: UserDefaults.argumentDomain)
            held.removeValue(forKey: InterfaceLanguage.preferenceKey)
            UserDefaults.standard.setVolatileDomain(held, forName: UserDefaults.argumentDomain)
            UserDefaults.standard.removeObject(forKey: InterfaceLanguage.preferenceKey)
            UserDefaults.standard.register(defaults: [InterfaceLanguage.preferenceKey: language])
        }
    }

    /// Write with one real library, then recreate another from the same
    /// isolated preferences. ContentView receives no selected-item fixture;
    /// its production restore path must recover the intended native focus.
    static func makeRestoredBrowsingLibrary(fixture: TVCatalogFixture) throws
        -> (library: IPTVLibrary, suiteName: String) {
        guard fixture.usesPersistedSelection, let countryCode = fixture.countryCode,
              let selectedID = fixture.selection?.id else {
            throw TVCatalogUIFailure.assertion("The restoration fixture needs its expected country and channel.")
        }
        let expectedGroup: String? = fixture.restoresBrowsing ? "[FR] Cinéma" : nil
        // What 0.9.6 kept with a section, and 0.9.7 no longer shows: the
        // series of David showed the pictures of the search because of it.
        let oldSearch = fixture.restoresBrowsing ? "Grand écran" : ""
        let expectedGroupSearch = fixture.restoresBrowsing ? "Cin" : ""
        let suiteName = "\(bundleID).RestoredUI.\(UUID().uuidString)"
        guard let storedDefaults = UserDefaults(suiteName: suiteName) else {
            throw TVCatalogUIFailure.assertion("Cannot create the isolated UI restoration suite.")
        }
        do {
            let original = IPTVLibrary(catalogFixture: fixture.source, items: fixture.items, kind: .live,
                                       browsingDefaults: storedDefaults)
            original.countryCode = countryCode
            original.group = expectedGroup
            original.groupSearch = expectedGroupSearch
            original.browseItemID = selectedID
            original.flushBrowsingPreferences()
            guard let data = storedDefaults.data(forKey: CatalogBrowsingPreferences.storageKey), !data.isEmpty else {
                throw TVCatalogUIFailure.assertion("UI restoration has no persisted browsing state to read.")
            }
            var preferences = CatalogBrowsingPreferences.decoded(data)
            var saved = preferences.state(for: fixture.source.id, kind: .live)
            try require(saved.countryCode == countryCode && saved.group == expectedGroup && saved.search.isEmpty &&
                        saved.groupSearch == expectedGroupSearch && saved.browseItemID == selectedID,
                        "The initial library did not persist the exact UI restoration fixture.")
            if !oldSearch.isEmpty {
                saved.search = oldSearch
                preferences.remember(saved, sourceID: fixture.source.id, kind: .live)
                storedDefaults.set(try JSONEncoder().encode(preferences), forKey: CatalogBrowsingPreferences.storageKey)
            }
            guard let reopenedDefaults = UserDefaults(suiteName: suiteName) else {
                throw TVCatalogUIFailure.assertion("Cannot reopen the isolated UI restoration suite.")
            }
            let reopened = IPTVLibrary(catalogFixture: fixture.source, items: fixture.items, kind: .live,
                                       browsingDefaults: reopenedDefaults)
            return (reopened, suiteName)
        } catch {
            storedDefaults.removePersistentDomain(forName: suiteName)
            throw error
        }
    }

    static func awaitInitialFocus(fixture: TVCatalogFixture, library: IPTVLibrary,
                                  playback: PlaybackController, searches: TVCatalogSearchObservations) async {
        do {
            fputs("FLUX_UI_OBSERVING \(fixture.scenario)\n", stderr)
            let persistence: [String: Any]
            if fixture.opensCountryPicker {
                persistence = try await verifyBrowsingPersistence(fixture: fixture)
            } else {
                persistence = ["browsingPersistenceTested": false]
            }
            // Wait for real SwiftUI tasks and the native compositor, not a
            // synthetic scenePhase override or an image-renderer snapshot.
            try await Task.sleep(nanoseconds: 2_000_000_000)
            var previousFocus = "", stableSamples = 0
            var lastObservation: [String: Any] = [:]
            for _ in 0..<80 {
                try Task.checkCancellation()
                let precedingFocus = previousFocus
                previousFocus = ""
                if fixture.scenario == "live-guide" || fixture.scenario == "live-guide-xtream" {
                    try require(playback.playingItem?.id == fixture.selection?.id,
                                "The guide did not open on its fixture channel.")
                } else {
                    try require((playback.playingItem == nil || (fixture.showsPlayer && playback.showsFixture))
                                && playback.player.currentItem == nil,
                                "The visual fixture unexpectedly started main playback.")
                }
                let search = searchEvidence(fixture: fixture, library: library, observations: searches.snapshots)
                lastObservation = search.report
                let country = countryEvidence(fixture: fixture, library: library)
                lastObservation.merge(country.report) { _, new in new }
                lastObservation.merge(persistence) { _, new in new }
                let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
                    .filter { $0.activationState == .foregroundActive }.flatMap(\.windows)
                if let window = windows.first(where: { $0.isKeyWindow && !$0.isHidden }),
                   window.bounds.width > 800, window.bounds.height > 400 {
                    try require(!containsSceneKit(window), "A SceneKit view is still mounted in the full-screen detail hierarchy.")
                    let detail = detailBoxEvidence(fixture: fixture, window: window)
                    lastObservation.merge(detail.report) { _, new in new }
                    let form = sourceFormEvidence(fixture: fixture, window: window)
                    lastObservation.merge(form.report) { _, new in new }
                    let banner = bannerEvidence(fixture: fixture, playback: playback, window: window)
                    lastObservation.merge(banner.report) { _, new in new }
                    if let focused = UIFocusSystem.focusSystem(for: window)?.focusedItem {
                        let native = nativeFrame(focused, in: window)
                        let frame = native.frame
                        let measuredProbes = controlProbes(in: window).filter {
                            $0.controlIdentifier == fixture.expectedInitialControl && $0.window === window
                        }
                        // ViewThatFits may measure a fallback before choosing
                        // its visible child. A zero-sized/offscreen probe is
                        // not a second mounted control; two visible probes
                        // remain ambiguous and must fail.
                        let probes = measuredProbes.filter {
                            let bounds = $0.convert($0.bounds, to: window)
                            return valid(bounds) && valid(bounds.intersection(window.bounds))
                        }
                        let expectedFrame = probes.count == 1 ? probes[0].convert(probes[0].bounds, to: window) : CGRect.null
                        let viewport = probes.count == 1 ? visibleViewport(from: probes[0].superview, in: window) : CGRect.null
                        let comparison = compareFocus(frame, with: expectedFrame, in: window.bounds)
                        let windowArea = window.bounds.width * window.bounds.height
                        let fraction = area(frame) / windowArea
                        // A portrait catalogue card includes its 2:3 artwork
                        // and labels. Keep the tighter bound for all controls
                        // and landscape tiles in the other scenarios.
                        let maximumHeightFraction: CGFloat = fixture.usesPortraitControl ? 0.60 : 0.45
                        // Under the banner of a channel the picture itself
                        // holds the remote: what waits for it covers the
                        // screen by design, and is not a control to bound.
                        let bounded = valid(frame) && fraction.isFinite && (fixture.showsBanner ||
                            fraction < 0.18 && frame.width < window.bounds.width * 0.75 && frame.height < window.bounds.height * maximumHeightFraction)
                        let identity = focusIdentity(focused)
                        // An empty accessibility identifier supplies no proof.
                        // Every pass requires the native focused item's real
                        // geometry to match one unique measured control.
                        let identifierConflict = !identity.identifier.isEmpty && identity.identifier != fixture.expectedInitialControl
                        let expectedFocus = probes.count == 1 && comparison.matches && !identifierConflict
                        let largeEnough = frame.width >= fixture.minimumFocusSize.width && frame.height >= fixture.minimumFocusSize.height
                        // A small enough card can still extend below its grid.
                        // The actual control probe supplies the clipping chain,
                        // while the native focused item's frame is independently
                        // converted through its verified focus container.
                        let fullyVisible = valid(frame) && valid(expectedFrame) && valid(viewport) &&
                            viewport.insetBy(dx: -1, dy: -1).contains(frame) &&
                            viewport.insetBy(dx: -1, dy: -1).contains(expectedFrame)
                        let visibilityAccepted = !(fixture.usesPortraitControl || fixture.countryCode != nil
                                                   || fixture.scenario == "add-source" || fixture.scenario == "seasons") || fullyVisible
                        let nativeReport: [String: Any] = [
                            "windowPoints": [window.bounds.width, window.bounds.height],
                            "focusedType": String(describing: type(of: focused)),
                            "focusedIdentifier": identity.identifier,
                            "focusedLabel": identity.label,
                            "focusFrame": coordinates(frame),
                            "focusFrameInWindow": coordinates(frame),
                            "focusViewportInWindow": coordinates(viewport),
                            "fullyVisibleNativeFocus": fullyVisible,
                            "rawFocusFrame": coordinates(focused.frame),
                            "focusFrameConversion": native.method,
                            "focusContainerTrace": native.trace,
                            "focusAreaFraction": fraction.isFinite ? Double(fraction) : -1,
                            "boundedNativeFocus": bounded,
                            "largeEnoughNativeControl": largeEnough,
                            "minimumFocusPoints": [fixture.minimumFocusSize.width, fixture.minimumFocusSize.height],
                            "maximumFocusHeightFraction": maximumHeightFraction,
                            "expectedInitialControlIdentifier": fixture.expectedInitialControl,
                            "expectedControlIdentifierObserved": identity.identifier == fixture.expectedInitialControl,
                            "expectedControlProbeCount": probes.count,
                            "measuredControlProbeCount": measuredProbes.count,
                            "expectedControlFrameObserved": probes.count == 1 && valid(expectedFrame),
                            "expectedControlFrame": coordinates(expectedFrame),
                            "nativeFocusMatchesExpectedControl": expectedFocus,
                            "focusCoveredByExpectedControl": comparison.focusCoverage,
                            "expectedControlCoveredByFocus": comparison.controlCoverage,
                            "focusCenterDistance": comparison.centerDistance,
                            "expectedControlVisibleFraction": comparison.visibleFraction,
                            "focusProof": "UIFocusSystem.focusedItem geometry compared with a noninteractive UIKit probe laid out behind the actual control",
                            "sceneKitViewMounted": false
                        ]
                        lastObservation.merge(nativeReport) { _, new in new }
                        // The picture of the selected film comes once the
                        // selection has rested: the screen is ready with it.
                        let backdropShown = fixture.expectedBackdrop.map { SelectionStage.benchPictureID == $0 } ?? true
                        lastObservation["selectionBackdropExpected"] = fixture.expectedBackdrop ?? ""
                        lastObservation["selectionBackdropShown"] = SelectionStage.benchPictureID ?? ""
                        let key = "\(identity.identifier)|\(frame)|\(expectedFrame)|\(viewport)"
                        stableSamples = bounded && expectedFocus && largeEnough && visibilityAccepted && backdropShown && search.passed && country.passed && detail.passed && form.passed && banner.passed && key == precedingFocus ? stableSamples + 1 : 0
                        previousFocus = key
                        if stableSamples >= 4 {
                            var report = lastObservation
                            report["status"] = "ready"
                            report["mainStackPeakKB"] = MainStackWatermark.peakKB ?? -1
                            report["mainStackPaintedKB"] = MainStackWatermark.paintedKB
                            report["scenario"] = fixture.scenario
                            report["selectedItemID"] = fixture.selection?.id ?? ""
                            report["requestedSeason"] = fixture.openSeason ?? 0
                            report["requestedEpisodeID"] = fixture.episodeID ?? ""
                            if fixture.usesPersistedSelection {
                                report["captureMode"] = "native tvOS Simulator; recreated library and production browsing restoration with no initial UI selection fixture"
                            } else {
                                report["captureMode"] = fixture.searchQuery == nil
                                    ? "native tvOS Simulator; measured actual initial focus"
                                    : "native tvOS Simulator; production search-submit hook and measured actual resulting focus"
                            }
                            report["physicalRemoteNavigationTested"] = false
                            report["mediaPlaybackTested"] = false
                            report["mediaFixture"] = "Local artwork only; no playable URL. Trailer and live playback are not exercised."
                            try write(report)
                            print("FLUX_TV_UI_READY \(fixture.scenario): native focus=\(identity.identifier), frame=\(frame), measured control=\(expectedFrame).")
                            print("No account, credential, network media, SceneKit surface or remote input injection was used.")
                            return
                        }
                    }
                }
                try await Task.sleep(nanoseconds: 250_000_000)
            }
            var report = lastObservation
            report["status"] = "failed"
            report["scenario"] = fixture.scenario
            report["error"] = "No stable native focus matching the measured expected control, fully visible portrait viewport and scenario assertions within 22 seconds."
            try write(report)
            fputs("FAIL: tvOS UI did not reach the expected stable bounded native focus.\n", stderr)
        } catch is CancellationError {
            // The script treats a cancelled/unmounted screen without a ready
            // marker as failure and preserves its compositor screenshot.
            fputs("FAIL: tvOS capture task was cancelled before readiness.\n", stderr)
        } catch {
            try? write(["status": "failed", "scenario": fixture.scenario, "error": String(describing: error)])
            fputs("FAIL: \(error)\n", stderr)
        }
    }

    private static func searchEvidence(fixture: TVCatalogFixture, library: IPTVLibrary,
                                       observations: [CatalogSearchFocusSnapshot]) -> (passed: Bool, report: [String: Any]) {
        guard let query = fixture.searchQuery, let expectedFocus = fixture.expectedSearchFocus else {
            return (true, ["searchSubmissionTested": false])
        }
        let deferred = observations.contains { $0.query == query && $0.filtering && $0.pending }
        let last = observations.last
        let settled = last?.query == query && last?.filtering == false && last?.pending == false && last?.focusID == expectedFocus
        let resultIDs = library.catalogResults.all.items.map(\.id)
        let resultsMatch = library.search == query && !library.isFiltering && resultIDs == fixture.expectedSearchResults
        let rejectedEarlyOK = !observations.isEmpty && observations.allSatisfy { $0.heldItemID == nil } && library.selectedItemID == nil
        let trace: [[String: Any]] = observations.map {
            ["query": $0.query, "focusID": $0.focusID ?? "", "filtering": $0.filtering,
             "pending": $0.pending, "heldItemID": $0.heldItemID ?? ""]
        }
        return (deferred && settled && resultsMatch && rejectedEarlyOK, [
            "searchSubmissionTested": true,
            "searchQuery": query,
            "searchDeferredDuringFiltering": deferred,
            "searchSettledOnExpectedTarget": settled,
            "searchResultsMatch": resultsMatch,
            "searchExpectedFocusID": expectedFocus,
            "searchResultIDs": resultIDs,
            "searchRejectedStaleActivation": rejectedEarlyOK,
            "searchObservations": trace,
            "searchSubmissionMethod": "Existing fixture hook invokes the production submit handler and immediate activation while the real debounced filter runs; no Siri Remote input is injected"
        ])
    }

    private static func countryEvidence(fixture: TVCatalogFixture, library: IPTVLibrary)
        -> (passed: Bool, report: [String: Any]) {
        guard let expectedCode = fixture.countryCode else { return (true, ["countryFilterTested": false]) }
        let resultIDs = library.catalogResults.all.items.map(\.id)
        let counts = Dictionary(uniqueKeysWithValues: library.liveCountries.map { ($0.code, $0.channelCount) })
        let expectedCounts = ["FR": 3, "ES": 2, "GB": 2, LiveCountry.unknownCode: 2]
        let countryMatches = library.contentKind == .live && library.countryCode == expectedCode
        let resultsMatch = !library.isFiltering && resultIDs == fixture.expectedCountryResults
        let countriesMatch = counts == expectedCounts
        let expectedGroup: String? = fixture.restoresBrowsing ? "[FR] Cinéma" : nil
        let expectedGroupSearch = fixture.restoresBrowsing ? "Cin" : ""
        // A section keeps no query, even one an older version saved with it.
        let restorationMatches = !fixture.usesPersistedSelection ||
            (library.group == expectedGroup && library.search.isEmpty && !library.searchScreen &&
             library.groupSearch == expectedGroupSearch &&
             library.browseItemID == fixture.selection?.id && library.catalogPage == 0)
        return (countryMatches && resultsMatch && countriesMatch && restorationMatches, [
            "countryFilterTested": true,
            "countryExpectedCode": expectedCode,
            "countryCode": library.countryCode ?? "",
            "countrySelectionMatches": countryMatches,
            "countryFilteringSettled": !library.isFiltering,
            "countryResultIDs": resultIDs,
            "countryExpectedResultIDs": fixture.expectedCountryResults,
            "countryResultsMatch": resultsMatch,
            "countryAvailableCounts": counts,
            "countryAvailableCountsMatch": countriesMatch,
            "countryUnclassifiedRetained": counts[LiveCountry.unknownCode] == 2,
            "countryPickerRequested": fixture.opensCountryPicker,
            "browsingUIRestorationTested": fixture.usesPersistedSelection,
            "browsingUIRestorationMatches": fixture.usesPersistedSelection && restorationMatches,
            "browsingUISelectionSeeded": !fixture.usesPersistedSelection && fixture.selection != nil,
            "browsingRestoredGroup": library.group ?? "",
            "browsingRestoredSearch": library.search,
            "browsingRestoredGroupSearch": library.groupSearch,
            "browsingRestoredItemID": library.browseItemID ?? "",
            "countryFilterMethod": "A single mixed catalogue is filtered by the production IPTVLibrary.countryCode; expected IDs are checked after asynchronous filtering."
        ])
    }

    /// Exercise storage and restoration through the real library in a second,
    /// isolated fixture. The on-screen country picker remains untouched. A
    /// section keeps its country, its group, the search among its groups and
    /// its title. A query is a screen of its own, over the whole kind: it
    /// leaves the section as it found it, and no section keeps it.
    private static func verifyBrowsingPersistence(fixture: TVCatalogFixture) async throws -> [String: Any] {
        let suiteName = "\(bundleID).BrowsingPersistence.\(UUID().uuidString)"
        guard let defaults = UserDefaults(suiteName: suiteName) else {
            throw TVCatalogUIFailure.assertion("Cannot create an isolated browsing preferences suite.")
        }
        defer { defaults.removePersistentDomain(forName: suiteName) }
        let original = IPTVLibrary(catalogFixture: fixture.source, items: fixture.items, kind: .live,
                                   browsingDefaults: defaults)
        original.countryCode = "FR"
        original.group = "[FR] Cinéma"
        original.groupSearch = "Cin"
        try await awaitFilter(original, stage: "initial country/category selection")
        original.browseItemID = "fixture-country-fr-1"

        let french = ["fixture-country-fr-0", "fixture-country-fr-1", "fixture-country-fr-2"]
        func requireRestored(_ candidate: IPTVLibrary, stage: String) throws {
            try require(candidate.contentKind == .live && candidate.countryCode == "FR" &&
                        candidate.group == "[FR] Cinéma" && candidate.search.isEmpty && !candidate.searchScreen &&
                        candidate.groupSearch == "Cin" && candidate.browseItemID == "fixture-country-fr-1" &&
                        candidate.catalogPage == 0 && !candidate.isFiltering,
                        "Browsing preferences were not restored after \(stage).")
            try require(candidate.catalogResults.all.items.map(\.id) == french,
                        "The restored filters produced the wrong channels after \(stage).")
        }
        try requireRestored(original, stage: "initial selection")

        // A query opens the screen of the search, over all the channels: the
        // country of the section does not narrow it, and stays the section's.
        original.search = "UK"
        try await awaitFilter(original, stage: "search over the television")
        try require(original.searchScreen && original.countryCode == "FR" &&
                    original.catalogResults.all.items.map(\.id) == ["fixture-country-gb-0", "fixture-country-gb-1"],
                    "The search did not look through the whole television.")
        // Leaving it gives the section back as it was, without the query.
        original.leaveSearchScreen()
        try await awaitFilter(original, stage: "leaving the search")
        try requireRestored(original, stage: "leaving the search")

        original.contentKind = .movie
        try await awaitFilter(original, stage: "switch to Films")
        try require(original.countryCode == nil && original.group == nil && original.search.isEmpty,
                    "TV filters leaked into a previously unused Films context.")
        original.contentKind = .live
        try await awaitFilter(original, stage: "return from Films")
        try requireRestored(original, stage: "return from Films")

        original.flushBrowsingPreferences()
        try require(defaults.data(forKey: CatalogBrowsingPreferences.storageKey)?.isEmpty == false,
                    "No browsing preferences were written to the isolated persistent suite.")
        guard let reopenedDefaults = UserDefaults(suiteName: suiteName) else {
            throw TVCatalogUIFailure.assertion("Cannot reopen the isolated preferences suite.")
        }
        let reopened = IPTVLibrary(catalogFixture: fixture.source, items: fixture.items, kind: .live,
                                   browsingDefaults: reopenedDefaults)
        try await awaitFilter(reopened, stage: "new library instance")
        try requireRestored(reopened, stage: "new library instance reading persisted preferences")
        reopened.reloadCatalogFixture(fixture.items)
        try await awaitFilter(reopened, stage: "catalogue refresh")
        try requireRestored(reopened, stage: "catalogue refresh")
        reopened.contentKind = .movie
        try await awaitFilter(reopened, stage: "restored Films context")
        try require(reopened.search.isEmpty && reopened.countryCode == nil && !reopened.searchScreen,
                    "The Films context did not open without a query across recreation and refresh.")
        reopened.flushBrowsingPreferences()
        return [
            "browsingPersistenceTested": true,
            "browsingSectionRoundTripPassed": true,
            "browsingStoredDataObserved": true,
            "browsingRecreationPassed": true,
            "browsingRefreshPassed": true,
            "browsingMediaContextsIndependent": true,
            "browsingSearchScreenPassed": true,
            "browsingPersistenceMethod": "Separate IPTVLibrary instances share one disposable UserDefaults suite; TV country/category/category-search/item survive a search over all the channels, a Films round-trip, persisted preferences recreation and the production catalogue-install path, and no section keeps a query. No account or real source is read."
        ]
    }

    private static func awaitFilter(_ library: IPTVLibrary, stage: String) async throws {
        let deadline = Date().addingTimeInterval(4)
        while library.isFiltering {
            try Task.checkCancellation()
            try require(Date() < deadline, "Catalogue filtering did not settle during \(stage).")
            try await Task.sleep(nanoseconds: 50_000_000)
        }
    }

    /// The form of a source fills the screen: its last control, the button
    /// that submits it, is inside the safe area and no scroll view holds it.
    private static func sourceFormEvidence(fixture: TVCatalogFixture, window: UIWindow) -> (passed: Bool, report: [String: Any]) {
        guard fixture.scenario == "add-source" else { return (true, ["sourceFormTested": false]) }
        let probes = controlProbes(in: window).filter { $0.controlIdentifier == "source-submit" && $0.window === window }
        let frames = probes.map { $0.convert($0.bounds, to: window) }.filter { $0.width > 1 && $0.height > 1 }
        let safe = appSafeFrame(in: window).insetBy(dx: -1, dy: -1)
        let visible = frames.count == 1 && safe.contains(frames[0])
        let scrolls = probes.contains { probe in
            var view = probe.superview
            while let current = view {
                if current is UIScrollView { return true }
                view = current.superview
            }
            return false
        }
        return (visible && !scrolls, [
            "sourceFormTested": true,
            "sourceFormSubmitProbeCount": frames.count,
            "sourceFormSubmitVisible": visible,
            "sourceFormScrolls": scrolls,
            "sourceFormSubmitFrame": frames.first.map(coordinates) ?? [],
            "sourceFormSafeArea": coordinates(safe)
        ])
    }

    /// The banner of a channel stands alone at the foot of the picture, wide
    /// enough for a name that is not cut, inside the safe area, and nothing
    /// else is drawn over the picture: no command, no card in its middle.
    private static func bannerEvidence(fixture: TVCatalogFixture, playback: PlaybackController, window: UIWindow)
        -> (passed: Bool, report: [String: Any]) {
        guard fixture.showsBanner else { return (true, ["channelBannerTested": false]) }
        let probes = controlProbes(in: window).filter { $0.window === window }
        let frames = probes.filter { $0.controlIdentifier == "player-banner" }
            .map { $0.convert($0.bounds, to: window) }.filter { $0.width > 1 && $0.height > 1 }
        let safe = appSafeFrame(in: window).insetBy(dx: -1, dy: -1)
        let frame = frames.first ?? .null
        let guide = fixture.scenario == "live-guide" || fixture.scenario == "live-guide-xtream"
        let maximumHeight = window.bounds.height * (guide ? 0.25 : 0.16)
        let placed = frames.count == 1 && safe.contains(frame)
            && frame.width >= window.bounds.width * 0.5 && frame.height <= maximumHeight
            && frame.minY >= window.bounds.height * 0.7
        // The commands of the player have probes of their own.
        let commands = probes.map(\.controlIdentifier).filter { $0.hasPrefix("player-") && $0 != "player-banner" && $0 != "player-catcher" }
        let state = fixture.scenario == "player-banner-opening" ? playback.opening && !playback.isPlaying : playback.isPlaying && !playback.opening
        let media = playback.player.currentItem
        let mediaReady = !guide || (media?.status == .readyToPlay && playback.player.rate > 0
                                     && (media?.asset as? AVURLAsset)?.url == playback.bundledFixtureMovie)
        return (placed && commands.isEmpty && state && mediaReady, [
            "channelBannerTested": true,
            "channelBannerProbeCount": frames.count,
            "channelBannerFrame": frames.first.map(coordinates) ?? [],
            "channelBannerInsideSafeArea": frames.count == 1 && safe.contains(frame),
            "channelBannerPlaced": placed,
            "channelBannerCommandsOnScreen": commands,
            "channelBannerPlaybackStateMatches": state,
            "bundledMoviePlaying": guide && mediaReady
        ])
    }

    private static func detailBoxEvidence(fixture: TVCatalogFixture, window: UIWindow)
        -> (passed: Bool, report: [String: Any]) {
        guard ["movie", "series", "seasons"].contains(fixture.scenario) else { return (true, ["detailBoxTested": false]) }
        let probes = controlProbes(in: window)
        let boxes = probes.filter { $0.controlIdentifier == "media-detail-box" && $0.window === window }
        let frame = boxes.count == 1 ? boxes[0].convert(boxes[0].bounds, to: window) : CGRect.null
        let viewport = boxes.count == 1 ? visibleViewport(from: boxes[0].superview, in: window) : CGRect.null
        let large = valid(frame) && frame.width >= 200 && frame.height >= 280 && frame.width < frame.height
        let visible = valid(frame) && valid(viewport) && viewport.insetBy(dx: -1, dy: -1).contains(frame)
        // The trailer key of a film keeps its place in the row, dimmed and
        // disabled when the film has none to play (David, 4/12); a series
        // fiche holds no such key, and no sheet ever mounts a player here.
        let trailers = probes.filter { $0.controlIdentifier == "media-detail-trailer" }
        let muting = probes.filter { $0.controlIdentifier == "media-detail-mute" }
        let trailerKeyWell = fixture.scenario == "movie" ? trailers.count == 1 && trailers[0].disabledControl : trailers.isEmpty
        func playerLayers(_ layer: CALayer) -> Int {
            (layer is AVPlayerLayer ? 1 : 0) + (layer.sublayers ?? []).reduce(0) { $0 + playerLayers($1) }
        }
        func webViews(_ view: UIView) -> Int {
            (String(describing: type(of: view)).contains("WKWebView") ? 1 : 0) + view.subviews.reduce(0) { $0 + webViews($1) }
        }
        let players = playerLayers(window.layer), web = webViews(window)
        let screens = probes.filter { $0.controlIdentifier == "media-detail-fullscreen" && $0.window === window }
        let screenFrame = screens.count == 1 ? screens[0].convert(screens[0].bounds, to: window) : CGRect.null
        let screenViewport = screens.count == 1 ? visibleViewport(from: screens[0].superview, in: window) : CGRect.null
        let safe = appSafeFrame(in: window)
        let screenLarge = valid(screenFrame) && screenFrame.width >= safe.width * 0.9 && screenFrame.height >= safe.height * 0.8
        let screenVisible = valid(screenFrame) && valid(screenViewport) && screenViewport.insetBy(dx: -1, dy: -1).contains(screenFrame)
        let fullscreen = fixture.scenario != "movie" || (screens.count == 1 && screenLarge && screenVisible)
        return (boxes.count == 1 && large && visible && trailerKeyWell && muting.isEmpty && players == 0 && web == 0 && fullscreen, [
            "detailBoxTested": true, "detailBoxProbeCount": boxes.count,
            "detailBoxFrame": coordinates(frame), "detailBoxLargeEnough": large, "detailBoxFullyVisible": visible,
            "detailTrailerKeyExpected": fixture.scenario == "movie", "detailTrailerKeyWell": trailerKeyWell,
            "detailTrailerControlIDs": trailers.map(\.controlIdentifier),
            "detailTrailerControlDisabled": trailers.first?.disabledControl ?? false,
            "detailMuteControlIDs": muting.map(\.controlIdentifier),
            "detailPlayerLayerCount": players, "detailWebViewCount": web,
            "detailFullScreenProbeCount": screens.count, "detailFullScreenLargeEnough": screenLarge,
            "detailFullScreenFullyVisible": screenVisible, "detailFullScreenFrame": coordinates(screenFrame)
        ])
    }

    /// Both probes are laid out by the production view. The content probe
    /// finds its own UIScrollView ancestor rather than guessing from frames.
    /// No property of the scroll view is changed while taking this reading.
    static func dockLayoutJSON() -> String {
        let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            .filter { $0.activationState == .foregroundActive }.flatMap(\.windows)
        guard let window = windows.first(where: { $0.isKeyWindow && !$0.isHidden }) else { return "{}" }
        let probes = controlProbes(in: window).filter { $0.window === window }
        var frames: [String: [CGFloat]] = ["safe": coordinates(appSafeFrame(in: window))]
        for id in ["catalog-main-panel", "catalog-sidebar", "catalog-dock", "catalog-grid-viewport",
                   "catalog-search-field", "catalog-top-band", "desk-zone-hint", "desk-zone-map", "desk-zone-key"] {
            let matching = probes.filter { $0.controlIdentifier == id && !$0.bounds.isEmpty }
            if matching.count == 1, let probe = matching.first {
                frames[id] = coordinates(probe.convert(probe.bounds, to: window)).map { ($0 * 10).rounded() / 10 }
            }
        }
        if let data = try? JSONSerialization.data(withJSONObject: frames, options: [.sortedKeys]) {
            return String(decoding: data, as: UTF8.self)
        }
        return "{}"
    }

    static func gridGeometryJSON() -> String {
        func bounds(_ frame: CGRect) -> [CGFloat] {
            [frame.origin.x, frame.origin.y, frame.width, frame.height]
        }
        func encode(_ report: [String: Any]) -> String {
            guard let data = try? JSONSerialization.data(withJSONObject: report, options: [.sortedKeys]),
                  data.count < 512, let text = String(data: data, encoding: .utf8) else {
                return #"{"ready":false,"error":"encoding"}"#
            }
            return text
        }
        let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            .filter { $0.activationState == .foregroundActive }.flatMap(\.windows)
        guard let window = windows.first(where: { $0.isKeyWindow && !$0.isHidden }) else {
            return encode(["ready": false, "error": "window", "probes": [0, 0]])
        }
        let probes = controlProbes(in: window).filter { $0.window === window }
        let viewports = probes.filter { $0.controlIdentifier == "catalog-grid-viewport" }
        let contents = probes.filter { $0.controlIdentifier == "catalog-grid-content" }
        let counts = [viewports.count, contents.count]
        guard viewports.count == 1, contents.count == 1 else {
            return encode(["ready": false, "error": "probe-count", "probes": counts])
        }
        var ancestor = contents[0].superview
        var scrollView: UIScrollView?
        while let view = ancestor {
            if let scroll = view as? UIScrollView { scrollView = scroll; break }
            ancestor = view.superview
        }
        guard let scroll = scrollView, scroll.window === window else {
            return encode(["ready": false, "error": "scroll-ancestor", "probes": counts])
        }
        return encode([
            "ready": true, "probes": counts,
            "viewport": bounds(viewports[0].convert(viewports[0].bounds, to: window)),
            "scroll": bounds(scroll.convert(scroll.bounds, to: window)),
            "offset": [scroll.contentOffset.x, scroll.contentOffset.y],
            "contentSize": [scroll.contentSize.width, scroll.contentSize.height],
            "clips": scroll.clipsToBounds
        ])
    }

    private static func controlProbes(in view: UIView) -> [TVCatalogControlProbeView] {
        guard !view.isHidden, view.alpha > 0.01 else { return [] }
        var result: [TVCatalogControlProbeView] = []
        if let probe = view as? TVCatalogControlProbeView { result.append(probe) }
        for child in view.subviews { result.append(contentsOf: controlProbes(in: child)) }
        return result
    }

    /// The safe area that the application lays out in. Since the 0.9.17 the
    /// desk narrows the margins of the system on the controller that shows
    /// it (`FluxTelevisionMargins`), not on the window, whose safe area
    /// keeps 60 points at the foot of the screen.
    private static func appSafeFrame(in window: UIWindow) -> CGRect {
        guard let view = window.rootViewController?.view else { return window.safeAreaLayoutGuide.layoutFrame }
        return view.convert(view.bounds.inset(by: view.safeAreaInsets), to: window)
    }

    private static func visibleViewport(from view: UIView?, in window: UIWindow) -> CGRect {
        var visible = appSafeFrame(in: window).intersection(window.bounds)
        var ancestor = view
        while let candidate = ancestor {
            if candidate.isHidden || candidate.alpha <= 0.01 { return .null }
            if candidate.clipsToBounds {
                visible = visible.intersection(candidate.convert(candidate.bounds, to: window))
            }
            ancestor = candidate.superview
        }
        return visible
    }

    /// UIFocusItem.frame belongs to its containing UIFocusItemContainer, not
    /// necessarily the window. The parent focus environment supplies that
    /// container for its child items. SwiftUI can expose different responder
    /// proxies through focusedItem and focusItems(in:), so proxy identity is
    /// not a valid way to discover the coordinate space.
    /// Resolve the nearest parent container and require its ancestry to reach
    /// this window. Never select a space by comparing with the expected probe.
    /// https://developer.apple.com/documentation/uikit/uifocusitem/frame
    /// https://developer.apple.com/documentation/uikit/uifocusenvironment/focusitemcontainer
    /// https://developer.apple.com/documentation/uikit/uifocusenvironment/parentfocusenvironment
    private static func nativeFrame(_ focused: any UIFocusItem, in window: UIWindow)
        -> (frame: CGRect, method: String, trace: [String]) {
        if let view = focused as? UIView, view.window === window {
            return (view.convert(view.bounds, to: window), "UIView.bounds converted to the active UIWindow", [])
        }
        var environment = focused.parentFocusEnvironment
        var visited: Set<ObjectIdentifier> = []
        var trace: [String] = []
        var owningContainer: (any UIFocusItemContainer)?
        var owningEnvironmentType = ""
        var belongsToWindow = false
        for _ in 0..<24 {
            guard let ancestor = environment, visited.insert(ObjectIdentifier(ancestor)).inserted else { break }
            if let view = ancestor as? UIView, view.window === window { belongsToWindow = true }
            if let container = ancestor.focusItemContainer {
                let isOwner = owningContainer == nil
                trace.append("\(type(of: ancestor)): \(type(of: container)), nearest parent container=\(isOwner)")
                if isOwner {
                    owningContainer = container
                    owningEnvironmentType = String(describing: type(of: ancestor))
                }
            } else {
                trace.append("\(type(of: ancestor)): no child focus container")
            }
            if ObjectIdentifier(ancestor) == ObjectIdentifier(window) {
                belongsToWindow = true
                break
            }
            environment = ancestor.parentFocusEnvironment
        }
        guard belongsToWindow, let container = owningContainer else {
            return (.null, "No parent focus container attached to the active UIWindow; cannot pass", trace)
        }
        let space = container.coordinateSpace
        let frame = window.convert(focused.frame, from: space)
        trace.append("Owning environment: \(owningEnvironmentType); coordinate space: \(type(of: space)); bounds=\(space.bounds); bounds in window=\(window.convert(space.bounds, from: space)); converted focus=\(frame)")
        guard valid(frame) else {
            return (.null, "The parent focus container produced an invalid native frame; cannot pass", trace)
        }
        return (frame, "Nearest parentFocusEnvironment.focusItemContainer.coordinateSpace converted to the active UIWindow", trace)
    }

    private static func valid(_ frame: CGRect) -> Bool {
        !frame.isNull && !frame.isInfinite && !frame.isEmpty &&
        frame.origin.x.isFinite && frame.origin.y.isFinite && frame.width.isFinite && frame.height.isFinite
    }

    private static func area(_ frame: CGRect) -> CGFloat { valid(frame) ? frame.width * frame.height : 0 }

    private static func coordinates(_ frame: CGRect) -> [CGFloat] {
        valid(frame) ? [frame.origin.x, frame.origin.y, frame.width, frame.height] : []
    }

    private static func compareFocus(_ focus: CGRect, with control: CGRect, in window: CGRect)
        -> (matches: Bool, focusCoverage: Double, controlCoverage: Double, centerDistance: [Double], visibleFraction: Double) {
        guard valid(focus), valid(control) else { return (false, 0, 0, [], 0) }
        let intersection = area(focus.intersection(control))
        let focusCoverage = intersection / area(focus)
        let controlCoverage = intersection / area(control)
        let dx = abs(focus.midX - control.midX), dy = abs(focus.midY - control.midY)
        let visibleFraction = area(control.intersection(window)) / area(control)
        // Small scale animations may change the outline, but cannot move its
        // centre to another button or make a large ancestor count as the item.
        let centered = dx <= max(6, control.width * 0.04) && dy <= max(6, control.height * 0.04)
        let matches = centered && focusCoverage >= 0.88 && controlCoverage >= 0.88 && visibleFraction >= 0.98
        return (matches, Double(focusCoverage), Double(controlCoverage), [Double(dx), Double(dy)], Double(visibleFraction))
    }

    private static func containsSceneKit(_ view: UIView) -> Bool {
        view is SCNView || view.subviews.contains(where: containsSceneKit)
    }

    private static func focusIdentity(_ focused: any UIFocusItem) -> (identifier: String, label: String) {
        if let element = focused as? UIAccessibilityIdentification,
           let identifier = element.accessibilityIdentifier, !identifier.isEmpty {
            let label = (focused as? UIView)?.accessibilityLabel ?? (focused as? UIAccessibilityElement)?.accessibilityLabel ?? ""
            return (identifier, label)
        }
        var view = focused as? UIView
        var label = view?.accessibilityLabel ?? ""
        while let candidate = view {
            if label.isEmpty { label = candidate.accessibilityLabel ?? "" }
            if let identifier = candidate.accessibilityIdentifier, !identifier.isEmpty { return (identifier, label) }
            view = candidate.superview
        }
        return ("", label)
    }

    private static func write(_ report: [String: Any]) throws {
        try FileManager.default.createDirectory(at: reportURL.deletingLastPathComponent(), withIntermediateDirectories: true)
        let data = try JSONSerialization.data(withJSONObject: report, options: [.prettyPrinted, .sortedKeys])
        try data.write(to: reportURL, options: .atomic)
    }

    static func fail(_ error: Error) -> Never {
        try? write(["status": "failed", "scenario": ProcessInfo.processInfo.environment["FLUX_UI_SCENARIO"] ?? "", "error": String(describing: error)])
        fputs("FAIL: \(error)\n", stderr)
        exit(1)
    }

    static func require(_ value: Bool, _ message: String) throws {
        if !value { throw TVCatalogUIFailure.assertion(message) }
    }
}
#endif
