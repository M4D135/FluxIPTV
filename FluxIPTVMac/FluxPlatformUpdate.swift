import Foundation

struct FluxPlatformRelease: Codable, Equatable {
    let version: String
    let build: Int

    private var components: [Int]? {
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

#if (os(iOS) || os(tvOS)) && !FLUX_APP_STORE
import SwiftUI

@MainActor
private enum FluxReleaseCheck {
    static let manifest = URL(string: "https://flux.estrasse.fr/version.json")!
    private static var checkedAtLaunch = false
    private static var manualRequested = false
    private static var pending: Task<FluxPlatformRelease, Error>?

    static func offer(manual: Bool) async throws -> FluxPlatformRelease? {
        if manual {
            manualRequested = true
        } else {
            guard !checkedAtLaunch else { return nil }
            checkedAtLaunch = true
        }
        guard let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String,
              let rawBuild = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String,
              let build = Int(rawBuild) else { throw URLError(.cannotParseResponse) }
        let installed = FluxPlatformRelease(version: version, build: build)
        let latest = try await latestRelease()
        try Task.checkCancellation()
        guard installed.identifier != nil, let identifier = latest.identifier else { throw URLError(.cannotParseResponse) }
        // A manual check that joins the launch request owns its result.
        guard manual || !manualRequested else { return nil }
        let key = "fluxiptv.lastOfferedRelease"
        let previous = manual ? nil : UserDefaults.standard.string(forKey: key)
        guard latest.shouldOffer(over: installed, lastOffered: previous) else { return nil }
        UserDefaults.standard.set(identifier, forKey: key)
        return latest
    }

    private static func latestRelease() async throws -> FluxPlatformRelease {
        if let pending { return try await pending.value }
        let task = Task {
            let session = URLSession(configuration: .ephemeral)
            defer { session.finishTasksAndInvalidate() }
            var request = URLRequest(url: manifest, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 7)
            request.httpShouldHandleCookies = false
            let (data, response) = try await session.data(for: request)
            guard let http = response as? HTTPURLResponse, http.url == manifest, http.statusCode == 200 else {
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
    #if os(iOS)
    @Environment(\.openURL) private var openURL
    #endif

    func body(content: Content) -> some View {
        content.fluxDecision(updateDecision) { _ in offer = nil }
    }

    private var updateDecision: FluxDecision? {
        guard let release = offer else { return nil }
        var message = "Dock IPTV " + release.version + " (" + String(release.build) + ")"
        var choices: [FluxDecision.Choice] = []
        #if os(iOS)
        choices.append(.init("download", InterfaceLanguage.text("Télécharger la mise à jour")) {
            openURL(URL(string: "https://flux.estrasse.fr/applications.html")!)
        })
        #elseif os(tvOS)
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
