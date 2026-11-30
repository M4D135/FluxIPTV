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

#if os(iOS) || os(tvOS)
import SwiftUI

@MainActor
struct FluxPlatformUpdate: ViewModifier {
    private static var checkedAtLaunch = false
    private static let manifest = URL(string: "https://flux.estrasse.fr/version.json")!
    private static let downloads = URL(string: "https://flux.estrasse.fr/applications.html")!
    @AppStorage("fluxiptv.lastOfferedRelease") private var lastOffered = ""
    @State private var offer: FluxPlatformRelease?
    @State private var showingOffer = false
    #if os(iOS)
    @Environment(\.openURL) private var openURL
    #endif

    func body(content: Content) -> some View {
        content.task { await check() }
            .alert(Text(verbatim: InterfaceLanguage.text("Mise à jour disponible")), isPresented: $showingOffer, presenting: offer) { _ in
                #if os(iOS)
                Button(InterfaceLanguage.text("Télécharger la mise à jour")) { openURL(Self.downloads) }
                #endif
                Button(InterfaceLanguage.text("Plus tard"), role: .cancel) {}
            } message: { release in
                #if os(tvOS)
                Text(verbatim: "FLUX " + release.version + " (" + String(release.build) + ")\n" + InterfaceLanguage.text("Pour mettre à jour FLUX sur votre Apple TV, ouvrez flux.estrasse.fr/applications.html sur votre ordinateur."))
                #else
                Text(verbatim: "FLUX " + release.version + " (" + String(release.build) + ")")
                #endif
            }
    }

    private func check() async {
        guard !Self.checkedAtLaunch,
              let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String,
              let rawBuild = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String,
              let build = Int(rawBuild) else { return }
        Self.checkedAtLaunch = true
        let session = URLSession(configuration: .ephemeral)
        defer { session.finishTasksAndInvalidate() }
        var request = URLRequest(url: Self.manifest, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 7)
        request.httpShouldHandleCookies = false
        guard let (data, response) = try? await session.data(for: request), !Task.isCancelled,
              let http = response as? HTTPURLResponse, http.url == Self.manifest, http.statusCode == 200,
              let latest = try? JSONDecoder().decode(FluxPlatformRelease.self, from: data),
              latest.shouldOffer(over: .init(version: version, build: build), lastOffered: lastOffered),
              let identifier = latest.identifier else { return }
        offer = latest
        showingOffer = true
        lastOffered = identifier
    }
}
#endif
