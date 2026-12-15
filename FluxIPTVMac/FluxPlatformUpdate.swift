import Foundation

struct FluxPlatformRelease: Codable, Equatable {
    let version: String
    let build: Int

    private var components: [Int]? {
        guard version.utf8.count <= 29 else { return nil }
        let parts = version.split(separator: ".", omittingEmptySubsequences: false)
        guard build >= 0, (1...3).contains(parts.count) else { return nil }
        var numbers: [Int] = []
        for part in parts {
            guard (1...9).contains(part.utf8.count), part.utf8.allSatisfy({ (48...57).contains($0) }),
                  let number = Int(part) else { return nil }
            numbers.append(number)
        }
        while numbers.count < 3 { numbers.append(0) }
        return numbers + [build]
    }

    var identifier: String? { components?.map(String.init).joined(separator: ".") }

    func shouldOffer(over installed: Self, lastOffered: String?) -> Bool {
        guard let current = installed.components, let latest = components, identifier != lastOffered else { return false }
        return current.lexicographicallyPrecedes(latest)
    }
}

#if os(tvOS) && !FLUX_APP_STORE
import SwiftUI

@MainActor
private enum FluxReleaseCheck {
    static let manifest = URL(string: "https://flux.estrasse.fr/version.json")!
    private static var checkedAtLaunch = false
    private static var manualChecks = Set<UUID>()
    private static var pending: Task<FluxPlatformRelease, Error>?

    static func offer(manual: Bool) async throws -> FluxPlatformRelease? {
        try Task.checkCancellation()
        let id = UUID()
        if manual {
            manualChecks.insert(id)
        } else if checkedAtLaunch { return nil }
        defer {
            if manual { manualChecks.remove(id) }
            else if !Task.isCancelled { checkedAtLaunch = true }
        }
        guard let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String,
              let rawBuild = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String,
              let build = Int(rawBuild) else { throw URLError(.cannotParseResponse) }
        let installed = FluxPlatformRelease(version: version, build: build)
        let latest = try await withTaskCancellationHandler {
            try await latestRelease()
        } onCancel: {
            if manual {
                Task { @MainActor in manualChecks.remove(id) }
            }
        }
        try Task.checkCancellation()
        guard installed.identifier != nil, let identifier = latest.identifier else { throw URLError(.cannotParseResponse) }
        // A remounted view can join the cancelled view's transfer. Only one presents it.
        guard manual || (!checkedAtLaunch && manualChecks.isEmpty) else { return nil }
        let key = "fluxiptv.lastOfferedRelease"
        let previous = manual ? nil : UserDefaults.standard.string(forKey: key)
        guard latest.shouldOffer(over: installed, lastOffered: previous) else { return nil }
        LibraryPreferences.store(identifier, key: key, in: .standard)
        return latest
    }

    private static func latestRelease() async throws -> FluxPlatformRelease {
        if let pending { return try await pending.value }
        let task = Task {
            let config = URLSessionConfiguration.ephemeral
            config.timeoutIntervalForRequest = 7
            config.timeoutIntervalForResource = 15
            config.httpCookieStorage = nil
            config.httpShouldSetCookies = false
            let (data, http) = try await LibraryDownload.data(from: manifest, limit: 64 * 1024, configuration: config)
            guard http.url == manifest, http.statusCode == 200 else {
                throw URLError(.badServerResponse)
            }
            return try JSONDecoder().decode(FluxPlatformRelease.self, from: data)
        }
        pending = task
        defer { pending = nil }
        return try await task.value
    }
}

private struct FluxUpdatePrompt: ViewModifier {
    @Binding var offer: FluxPlatformRelease?

    func body(content: Content) -> some View {
        content.fluxDecision(updateDecision) { _ in offer = nil }
    }

    private var updateDecision: FluxDecision? {
        guard let release = offer else { return nil }
        var message = "Dock IPTV " + release.version + " (" + String(release.build) + ")"
        var choices: [FluxDecision.Choice] = []
        #if os(tvOS)
        message += "\n" + InterfaceLanguage.text("Pour mettre à jour Dock IPTV sur votre Apple TV, ouvrez flux.estrasse.fr/applications.html sur votre ordinateur.")
        #endif
        choices.append(.init("later", InterfaceLanguage.text("Plus tard"), role: .cancel))
        return FluxDecision(id: "update", title: InterfaceLanguage.text("Mise à jour disponible"), message: message, choices: choices)
    }
}

struct FluxPlatformUpdate: ViewModifier {
    @State private var offer: FluxPlatformRelease?

    func body(content: Content) -> some View {
        content.modifier(FluxUpdatePrompt(offer: $offer)).task {
            offer = try? await FluxReleaseCheck.offer(manual: false)
        }
    }
}

struct FluxManualUpdateButton: View {
    @State private var checking = false
    @State private var feedback: String?
    @State private var offer: FluxPlatformRelease?

    private func check() { checking = true }

    var body: some View {
        VStack(alignment: .leading) {
            Button(InterfaceLanguage.text(checking ? "Vérification…" : "Rechercher une mise à jour…"), action: check)
                .deskKey()
                .deskTarget("settings-check-update", perform: check)
                .accessibilityIdentifier("settings-check-update")
            if let feedback, !checking {
                Text(verbatim: InterfaceLanguage.text(feedback)).font(.callout).foregroundStyle(.secondary)
                    .accessibilityIdentifier("settings-update-status")
            }
        }
        .modifier(FluxUpdatePrompt(offer: $offer))
        .task(id: checking) {
            guard checking else { return }
            do {
                offer = try await FluxReleaseCheck.offer(manual: true)
                feedback = offer == nil ? "Dock IPTV est à jour." : nil
            } catch {
                feedback = "Vérification interrompue. Vous pouvez réessayer."
            }
            checking = false
        }
    }
}
#endif
