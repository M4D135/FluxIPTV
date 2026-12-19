#if os(macOS) && canImport(Sparkle) && !FLUX_APP_STORE
import AppKit
import Sparkle
import OSLog
import SwiftUI
import Combine

@MainActor
final class FluxMacUpdate: NSObject, ObservableObject, SPUUpdaterDelegate {
    static let shared = FluxMacUpdate()
    private let logger = Logger(subsystem: "com.m4d135.FluxIPTV", category: "updates")
    private lazy var controller = SPUStandardUpdaterController(startingUpdater: false, updaterDelegate: self, userDriverDelegate: nil)
    private var started = false
    @Published fileprivate(set) var waitingForUserCheck = false
    private var pendingCheck: AnyCancellable?
    private var downloadCredential: URLCredential?

    func start() {
        guard !started else { return }
        started = true
        controller.startUpdater()
        if controller.updater.automaticallyChecksForUpdates {
            controller.updater.checkForUpdatesInBackground()
        }
    }

    func check() {
        start()
        guard !waitingForUserCheck else { return }
        if controller.updater.canCheckForUpdates {
            controller.checkForUpdates(nil)
        } else {
            // Sparkle cannot start an interactive check while the launch check downloads its feed.
            waitingForUserCheck = true
            pendingCheck = controller.updater.publisher(for: \.canCheckForUpdates)
                .first(where: { $0 }).receive(on: DispatchQueue.main)
                .sink { [weak self] _ in
                    guard let self else { return }
                    self.pendingCheck = nil
                    self.waitingForUserCheck = false
                    self.check()
                }
        }
    }

    func updater(_ updater: SPUUpdater, didFinishLoading appcast: SUAppcast) {
        logger.info("Catalogue de mises à jour reçu.")
    }

    func updater(_ updater: SPUUpdater, willDownloadUpdate item: SUAppcastItem, with request: NSMutableURLRequest) {
        guard let url = request.url, url.scheme == "https", url.host == "flux.estrasse.fr",
              url.port == nil || url.port == 443, url.path.hasPrefix("/telechargements/") else { return }
        if downloadCredential == nil {
            let alert = NSAlert()
            alert.messageText = InterfaceLanguage.text("Télécharger la mise à jour")
            alert.informativeText = InterfaceLanguage.text("Saisissez le mot de passe de téléchargement de Dock IPTV.")
            let field = NSSecureTextField(frame: NSRect(x: 0, y: 0, width: 280, height: 24))
            field.placeholderString = InterfaceLanguage.text("Mot de passe")
            alert.accessoryView = field
            alert.window.initialFirstResponder = field
            alert.addButton(withTitle: InterfaceLanguage.text("Télécharger"))
            alert.addButton(withTitle: InterfaceLanguage.text("Annuler"))
            guard alert.runModal() == .alertFirstButtonReturn, !field.stringValue.isEmpty else { return }
            downloadCredential = URLCredential(user: "flux", password: field.stringValue, persistence: .none)
        }
        guard let credential = downloadCredential, let user = credential.user, let password = credential.password else { return }
        let value = Data((user + ":" + password).utf8).base64EncodedString()
        request.setValue("Basic " + value, forHTTPHeaderField: "Authorization")
    }

    func updater(_ updater: SPUUpdater, failedToDownloadUpdate item: SUAppcastItem, error: Error) {
        downloadCredential = nil
    }
}
struct FluxMacUpdateButton: View {
    @ObservedObject private var updater = FluxMacUpdate.shared
    var body: some View {
        Button(action: updater.check) {
            Label(LocalizedStringKey(InterfaceLanguage.text(updater.waitingForUserCheck ? "Vérification…" : "Rechercher une mise à jour…")),
                  systemImage: "arrow.triangle.2.circlepath")
        }
        .deskKey()
            .deskTarget("settings-check-update", perform: updater.check)
            .accessibilityIdentifier("settings-check-update")
    }
}
#endif
