import Foundation
import SwiftUI
#if os(tvOS)
import UIKit
#endif

/// Where the device keeps what can be made again.
enum FluxKept {
    #if FLUX_CATALOG_UI_TESTING
    /// What a check keeps says nothing to the next one, which throws it away.
    private static let root: URL = {
        let files = FileManager.default, place = files.temporaryDirectory, mark = "flux-kept-"
        for name in (try? files.contentsOfDirectory(atPath: place.path)) ?? [] where name.hasPrefix(mark) {
            if let process = Int32(name.dropFirst(mark.count)), kill(process, 0) != 0, errno == ESRCH { try? files.removeItem(at: place.appendingPathComponent(name)) }
        }
        return place.appendingPathComponent(mark + String(ProcessInfo.processInfo.processIdentifier), isDirectory: true)
    }()
    #endif
    /// The fiches of before 0.9.71 were as many files, in clear.
    static func forgetFormerFiches() { try? FileManager.default.removeItem(at: folder("FluxCatalogues").appendingPathComponent("fiches", isDirectory: true)) }
    static func folder(_ name: String) -> URL {
        #if FLUX_CATALOG_UI_TESTING
        root.appendingPathComponent(name, isDirectory: true)
        #elseif os(tvOS)
        // A television accepts files in its Caches only, which the system may
        // empty when it lacks room (David, 7/12): they are asked for again.
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent(name, isDirectory: true)
        #else
        // Out of Caches, which the system may empty, and out of the backup.
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent(name, isDirectory: true)
        #endif
    }
}

/// Keeps on the device, while nothing else is asked of it, the pictures and
/// the fiches that its user is likely to look at: "afin de mettre en cache
/// permanent qui se met à jour quand on met à jour la liste" (David,
/// 14/12/2026). It asks for little at a time, rests while a video plays and
/// while the remote moves, and stops when a provider asks for fewer requests.
@MainActor final class LibraryPreparation: ObservableObject {
    enum Wait: Equatable { case playing, remote, away, power }
    enum Phase: Equatable {
        case idle, counting, working, waiting(Wait), paused, done
        /// The provider refuses to answer so many questions.
        case refused
        /// Nothing answers: the network, or the provider.
        case silent
        /// The device does not keep it: its disk is full, or refuses.
        case full
    }
    struct Kept: Equatable { var fiches = 0, pictures = 0, bytes: Int64 = 0 }

    /// What is prepared, for whom, and how its provider is asked.
    struct Plan {
        let index: CatalogIndex
        let ids: [String]
        let codes: [IPTVMediaKind: Set<String>]
        let depth: ReserveDepth
        let pictures: Bool
        let reserve: TitleReserve
        /// Nil for a list that has no fiches to ask for.
        let ask: (@Sendable (IPTVItem) async throws -> IPTVTitleInfo)?
        /// Says whether the device could. nil: the provider had nothing to say of this title.
        let keep: @Sendable (_ info: IPTVTitleInfo?, _ item: IPTVItem, _ date: Date) async -> Bool
        let source: UUID
        /// The list as its provider gave it: what was kept of a title is under that name.
        let provider: CatalogIndex?
    }

    @Published private(set) var phase = Phase.idle
    @Published private(set) var done = 0
    @Published private(set) var wanted = 0
    @Published private(set) var kept: Kept?

    /// Whether a video is open, and how long the remote has rested, in seconds.
    var isPlaying: () -> Bool = { false }
    var rested: () -> TimeInterval = { .infinity }
    /// The screen that opens has the device to itself for so long.
    var opening = Duration.seconds(FluxGraphics.device.modest ? 20 : 6)

    /// How long it waits before it looks again: for the remote to rest, and
    /// for what is told to `wake` when it ends.
    var looks = (remote: Duration.seconds(2), other: Duration.seconds(30))

    private var work: Task<Void, Never>?
    private var naps: [UUID: Task<Void, Never>] = [:]
    private var heldByUser = false
    private var shownAt = Date.distantPast
    private var progress = 0

    var isRunning: Bool {
        switch phase {
        case .counting, .working, .waiting: true
        default: false
        }
    }

    /// Begins again with another plan, or stops with none.
    func begin(_ plan: Plan?) {
        work?.cancel(); work = nil
        done = 0; progress = 0; wanted = 0; phase = .idle
        guard let plan, plan.depth != .seen, plan.ask != nil || plan.pictures else { return }
        if heldByUser { phase = .paused }
        work = Task(priority: .utility) { [weak self] in await self?.run(plan) }
    }

    func pause() { heldByUser = true; if isRunning { phase = .paused } }
    func resume() { heldByUser = false; wake() }
    /// What held it may be over: a video that ends, the application in front
    /// again, « Reprendre ».
    func wake() { for nap in naps.values { nap.cancel() } }

    private func nap(_ time: Duration) async {
        let id = UUID(), nap = Task { _ = try? await Task.sleep(for: time) }
        naps[id] = nap
        await withTaskCancellationHandler(operation: { await nap.value }, onCancel: { nap.cancel() })
        naps[id] = nil
    }

    private func waiting() -> Phase? {
        if heldByUser { return .paused }
        if isPlaying() { return .waiting(.playing) }
        #if os(tvOS)
        if UIApplication.shared.applicationState != .active { return .waiting(.away) }
        #endif
        if ProcessInfo.processInfo.isLowPowerModeEnabled { return .waiting(.power) }
        if rested() < BackgroundWork.reserveRest(modest: FluxGraphics.device.modest) { return .waiting(.remote) }
        return nil
    }
    /// Returns when the device has nothing better to do.
    private func rest() async throws {
        try Task.checkCancellation()
        while let reason = waiting() {
            if phase != reason { phase = reason }
            await nap(reason == .waiting(.remote) ? looks.remote : looks.other)
            try Task.checkCancellation()
        }
        try Task.checkCancellation()
        if phase != .working { phase = .working }
    }
    /// The figure on screen follows twice a second.
    private func count(_ more: Int = 1) {
        progress += more
        guard Date().timeIntervalSince(shownAt) > 0.5 else { return }
        shownAt = Date(); done = progress
    }

    private struct Jobs: Sendable { var pictures: [URL] = [], fiches: [Int32] = [] }

    private func run(_ plan: Plan) async {
        do {
            try await Task.sleep(for: opening)
            try await rest()
            phase = .counting
            let jobs = await Self.jobs(of: plan)
            try Task.checkCancellation()
            wanted = jobs.pictures.count + jobs.fiches.count
            try await withThrowingTaskGroup(of: Void.self) { group in
                group.addTask { try await self.keepPictures(jobs.pictures) }
                group.addTask { try await self.keepFiches(jobs.fiches, of: plan) }
                // What stops the one stops the other, at once.
                for try await _ in group {}
            }
            try Task.checkCancellation()
            done = progress; phase = .done
        } catch {
            // Another preparation took its place meanwhile: what this one says is no longer so.
            guard !Task.isCancelled else { return }
            switch error {
            case is Refusal: done = progress; phase = .refused
            case is Silence: done = progress; phase = .silent
            case is NoRoom: done = progress; phase = .full
            default: return
            }
        }
        guard !Task.isCancelled else { return }
        await measure(plan.reserve)
    }

    /// What is missing, in the order it is worth having.
    private nonisolated static func jobs(of plan: Plan) async -> Jobs {
        let worker = Task.detached(priority: .background) {
            guard !Task.isCancelled else { return Jobs() }
            let places = plan.index.preparation(first: plan.ids, codes: plan.codes, newest: ReserveDepth.newest, everything: plan.depth == .all)
            guard !Task.isCancelled else { return Jobs() }
            let fresh: [String: Set<String>] = plan.ask == nil ? [:] : await plan.reserve.fresh(of: plan.source)
            var jobs = Jobs(), asked = Set<String>()
            for place in places {
                guard !Task.isCancelled else { break }
                let item = plan.index.items[Int(place)]
                // The number may have gone to another title since: its name tells, as its provider
                // gives it (the one that its user gave is not the one kept).
                if plan.ask != nil, item.kind == .movie || item.isSeriesCollection, item.xtreamStreamID != nil,
                   fresh[item.id]?.contains(TitleReserve.mark(of: (plan.provider?.item(id: item.id) ?? item).name)) != true { jobs.fiches.append(place) }
                if plan.pictures, let url = item.logoURL, !url.isFileURL, asked.insert(url.absoluteString).inserted,
                   !ArtworkLoader.misses.holds(url), !ArtworkLoader.reserve.holds(url) { jobs.pictures.append(url) }
            }
            return jobs
        }
        // A preparation given up stops its inventory with it.
        return await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
    }

    private struct Refusal: Error {}
    private struct Silence: Error {}
    private struct NoRoom: Error {}

    private func keepPictures(_ urls: [URL]) async throws {
        guard !urls.isEmpty else { return }
        let width = BackgroundWork.reservePictures(modest: FluxGraphics.device.modest)
        var next = 0, missed = 0, absent = 0
        // The tally of the folder is read once, away from the screen.
        _ = await Task.detached(priority: .background) { ArtworkLoader.reserve.isFull }.value
        while next < urls.count {
            try await rest()
            // What was kept first would go: the room is for what comes first.
            // A television may have taken some of the files since they were
            // counted: they are gone through before it is said to be full.
            if ArtworkLoader.reserve.isFull, await Task.detached(priority: .background, operation: { ArtworkLoader.reserve.isStillFull() }).value {
                // Another preparation may have taken its place meanwhile: it counts its own.
                try Task.checkCancellation()
                count(urls.count - next); return
            }
            let some = Array(urls[next..<min(urls.count, next + width)])
            let came = await withTaskGroup(of: ArtworkLoader.Ahead.self) { group in
                for url in some { group.addTask(priority: .background) { await ArtworkLoader.keepAhead(url) } }
                var came: [ArtworkLoader.Ahead] = []
                for await one in group {
                    came.append(one)
                    // It asks for fewer questions: those under way are dropped.
                    if one == .busy { group.cancelAll() }
                }
                return came
            }
            try Task.checkCancellation()
            if came.contains(.busy) { throw Refusal() }
            // Lists name many pictures that no longer exist, and their server
            // says so: a long run of silences tells that the network is gone,
            // a much longer one of absences that this server has nothing.
            if came.contains(.kept) { missed = 0; absent = 0 } else {
                let silent = came.lazy.filter { $0 == .silent }.count
                missed = silent == 0 ? 0 : missed + silent
                absent += came.count - silent
            }
            guard missed < 60, absent < 600 else { throw Silence() }
            next += some.count; count(some.count)
        }
    }

    private func keepFiches(_ places: [Int32], of plan: Plan) async throws {
        guard let ask = plan.ask else { return }
        var failures = 0, blanks = 0, unkept = 0
        for place in places {
            try await rest()
            let item = plan.index.items[Int(place)]
            do {
                let date = Date(), info = try await ask(item)
                try Task.checkCancellation()
                unkept = await plan.keep(info, item, date) ? 0 : unkept + 1
                failures = 0; blanks = 0
            } catch {
                try Task.checkCancellation()
                switch error as? IPTVError {
                case .serverError(429), .serverError(403), .serverError(401), .authenticationFailed, .subscriptionExpired, .subscriptionDisabled: throw Refusal()
                case .invalidResponse, .serverError(404):
                    // It has nothing to say of this title: not asked again for a week. What it
                    // said one day stays.
                    unkept = await plan.keep(nil, item, Date()) ? 0 : unkept + 1
                    // A long run of them says nothing of the titles: a page of
                    // error stands in for every answer.
                    blanks += 1
                    guard blanks < 20 else { throw Silence() }
                default:
                    failures += 1
                    guard failures < 5 else { throw Silence() }
                }
            }
            // Stopped while it was being written: another preparation counts its own.
            try Task.checkCancellation()
            guard unkept < 5 else { throw NoRoom() }
            count()
            try await Task.sleep(for: BackgroundWork.ficheRest)
        }
        // The last ones did not stay: it is not said to be ready.
        guard unkept == 0 else { throw NoRoom() }
    }

    // MARK: What is kept

    private var resize: Task<Void, Never>?
    private var measurement = UUID()

    func setRoom(_ megabytes: Int, for library: IPTVLibrary) {
        let previous = resize
        previous?.cancel()
        resize = Task { [weak self, weak library] in
            // A slower change (especially emptying the folder) must finish first.
            await previous?.value
            guard !Task.isCancelled else { return }
            await Task.detached(priority: .userInitiated) { ArtworkLoader.reserve.give(megabytes: megabytes) }.value
            guard !Task.isCancelled, let self, let library else { return }
            self.resize = nil
            library.prepareReserve()
            await self.measure(library.titleReserve)
        }
    }

    func measure(_ reserve: TitleReserve) async {
        let token = UUID()
        measurement = token
        let fiches = await reserve.count()
        guard measurement == token else { return }
        let (bytes, pictures) = await Task.detached(priority: .utility) { (reserve.bytes, ArtworkLoader.reserve.census()) }.value
        guard measurement == token else { return }
        let now = Kept(fiches: fiches, pictures: pictures.count, bytes: bytes + pictures.bytes)
        if kept != now { kept = now }
    }
}

/// Réglages › Bibliothèque: the room given to what is kept, how much of the
/// library is prepared, and where it stands.
struct ReserveSettings: View {
    @ObservedObject var library: IPTVLibrary
    @ObservedObject var preparation: LibraryPreparation
    @FluxSetting(ArtworkReserve.roomKey) private var room = ArtworkReserve.roomDefault
    @FluxSetting(ReserveDepth.storageKey) private var depth: ReserveDepth = .defaultValue
    @State private var emptying = false

    private static func title(ofRoom megabytes: Int) -> String {
        switch megabytes {
        case 0: InterfaceLanguage.text("Aucune")
        case ..<1_000: personalText("\(megabytes) Mo", "\(megabytes) MB")
        default: personalText("\(megabytes / 1_000) Go", "\(megabytes / 1_000) GB")
        }
    }

    var body: some View {
        DeskChoice(title: "Place pour les jaquettes", options: ArtworkReserve.rooms.map { ($0, Self.title(ofRoom: $0)) },
                   selection: Binding(get: { ArtworkReserve.room(room) }, set: { megabytes in
                       room = megabytes
                       preparation.setRoom(megabytes, for: library)
                   }))
        DeskChoice(title: "Préparer à l’avance", options: ReserveDepth.allCases.map { ($0, $0.title) },
                   selection: Binding(get: { depth }, set: { depth = $0; preparation.resume(); library.prepareReserve() }))
        caption(InterfaceLanguage.text(explanation))
        #if os(tvOS)
        caption(InterfaceLanguage.text("L’Apple TV peut vider cette réserve quand la place lui manque : elle se refait toute seule."))
        #endif
        if let kept = preparation.kept {
            Label { Text(verbatim: Self.summary(kept)) } icon: { Image(systemName: "internaldrive") }
                .font(Desk.font(.callout)).accessibilityIdentifier("settings-reserve-kept")
        }
        if let told = standing {
            VStack(alignment: .leading, spacing: Desk.pt(7)) {
                Text(verbatim: told).font(Desk.font(.callout)).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                if preparation.wanted > 0, preparation.phase != .done {
                    ProgressView(value: Double(min(preparation.done, preparation.wanted)), total: Double(preparation.wanted))
                        .tint(.cyan).frame(maxWidth: Desk.pt(420))
                }
            }
            .accessibilityElement(children: .combine).accessibilityIdentifier("settings-reserve-state")
        }
        HStack(spacing: Desk.pt(10)) {
            if depth != .seen {
                if preparation.isRunning { key("Mettre en pause", "reserve-pause") { preparation.pause() } }
                else if preparation.phase == .paused { key("Reprendre", "reserve-resume") { preparation.resume() } }
                else { key("Préparer maintenant", "reserve-begin") { preparation.resume(); library.prepareReserve() } }
            }
            key("Vider", "reserve-empty", role: .destructive) { emptying = true }
                .disabled(preparation.kept.map { $0.bytes == 0 } ?? true)
        }
        .task { await preparation.measure(library.titleReserve) }
        .fluxDecision(emptying ? FluxDecision(id: "empty-reserve", title: InterfaceLanguage.text("Vider les jaquettes et les résumés gardés ?"),
                                              message: InterfaceLanguage.text("Vos listes, vos favoris et vos positions de lecture ne changent pas. Les jaquettes seront redemandées quand elles s’afficheront."), choices: [
            .init("empty", InterfaceLanguage.text("Vider"), role: .destructive) { Task { await library.emptyReserve() } },
            .init("cancel", InterfaceLanguage.text("Annuler"), role: .cancel)
        ]) : nil) { _ in emptying = false }
    }

    private func caption(_ text: String) -> some View {
        Text(verbatim: text).font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
    }
    private func key(_ title: String, _ id: String, role: ButtonRole? = nil, action: @escaping () -> Void) -> some View {
        Button(LocalizedStringKey(title), role: role, action: action)
            .deskKey().deskTarget("key-" + id, perform: action).accessibilityIdentifier("settings-" + id)
    }

    private var explanation: String {
        switch depth {
        case .seen: "Rien n’est préparé. L’appareil garde les titres que vous parcourez, leurs voisins et les épisodes des séries que vous suivez."
        case .mine: "Vos favoris, vos listes, votre dock, vos derniers titres vus et les derniers ajouts. La préparation avance quand rien ne joue et que la télécommande se repose."
        case .all: "Les jaquettes des titres de vos langues et de vos pays, tant qu’il reste de la place, et leurs résumés quand la source en donne. Chaque résumé est demandé au fournisseur, un par un : cela peut prendre des heures. La préparation avance quand rien ne joue et reprend où elle s’était arrêtée."
        }
    }

    private static func summary(_ kept: LibraryPreparation.Kept) -> String {
        let size = ByteCountFormatter.string(fromByteCount: kept.bytes, countStyle: .file)
        return InterfaceLanguage.format("Fiches : %@ · Jaquettes : %@ · %@", kept.fiches.formatted(), kept.pictures.formatted(), size)
    }

    private var standing: String? {
        let figure = InterfaceLanguage.format("%@ sur %@", preparation.done.formatted(), preparation.wanted.formatted())
        switch preparation.phase {
        case .idle: return nil
        case .counting: return InterfaceLanguage.text("Recherche de ce qui manque…")
        case .working: return InterfaceLanguage.format("Préparation : %@", figure)
        case .waiting(.playing): return InterfaceLanguage.format("En attente de la fin de la lecture : %@", figure)
        case .waiting: return preparation.wanted == 0 ? InterfaceLanguage.text("La préparation va commencer.") : InterfaceLanguage.format("Préparation : %@", figure)
        case .paused: return preparation.wanted == 0 ? InterfaceLanguage.text("Préparation en pause.") : InterfaceLanguage.format("En pause : %@", figure)
        case .done: return InterfaceLanguage.text("Préparation terminée. La prochaine mise à jour de la liste ajoutera ses nouveautés.")
        case .refused: return InterfaceLanguage.text("Le fournisseur a refusé la suite : nouvelle tentative à la prochaine ouverture.")
        case .silent: return InterfaceLanguage.text("Plus de réponse : la préparation reprendra à la prochaine ouverture.")
        case .full: return InterfaceLanguage.text("L’appareil n’a pas pu garder les fiches : la préparation s’est arrêtée.")
        }
    }
}
