import SwiftUI

/// The same profile/action/capture loop on all Apple platforms. While this
/// editor is visible, the original arrows/OK/Back remain a recovery route.
struct RemoteKeySettings: View {
    @ObservedObject private var keys = FluxRemoteKeys.shared
    @State private var resetting = false

    #if os(tvOS)
    @FluxSetting(FluxRemoteMode.toggleKey) private var pointerHold = FluxRemoteMode.toggleDefault
    #endif

    private func rowValue(_ action: RemoteKeyAction) -> String {
        #if os(tvOS)
        let preferences = keys.preferences
        let key = preferences.tvShortcut(for: action)
        let title = key.map { InterfaceLanguage.text($0.title) }
        if action == .pointer {
            if pointerHold && preferences.nativeTVPlayPause {
                let held = InterfaceLanguage.text("Lecture / Pause · appui long")
                return title.map { $0 + "  +  " + held } ?? held
            }
            return title ?? InterfaceLanguage.text(pointerHold ? "Lecture / Pause réaffectée" : "Appui long désactivé")
        }
        if key?.code == "remote.playPause" {
            if action == .zones { return InterfaceLanguage.text("Lecture / Pause · appui bref") }
            if action == .playPause { return InterfaceLanguage.text("Lecture / Pause · en lecture") }
        }
        return title ?? InterfaceLanguage.text("Non affectée")
        #else
        return InterfaceLanguage.text(keys.key(for: action)?.title ?? "Non affectée")
        #endif
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Desk.pt(12)) {
            Text("Configuration des touches").font(Desk.font(.headline, .semibold))
            Text("Choisissez une action, puis appuyez sur la touche à lui affecter.")
                .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            DeskChoice(title: InterfaceLanguage.text("Profil de télécommande"), options: RemoteKeyProfile.allCases.map { ($0, InterfaceLanguage.text($0.title)) },
                       selection: Binding(get: { keys.activeProfile }, set: { keys.activeProfile = $0 }))
            Text("Les affectations sont conservées séparément pour chaque profil. Seules les touches transmises par le système peuvent être détectées.")
                .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            ForEach(keys.availableActions) { action in
                Button { keys.learn(action) } label: {
                    HStack(spacing: Desk.pt(16)) {
                        Text(LocalizedStringKey(action.title)).font(Desk.font(.body))
                        Spacer(minLength: Desk.pt(12))
                        Text(rowValue(action))
                            .font(Desk.font(.callout, .semibold)).foregroundStyle(.cyan)
                        Image(systemName: "keyboard").foregroundStyle(.secondary)
                    }
                    .padding(Desk.pt(13)).frame(maxWidth: .infinity, alignment: .leading)
                    .background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: Desk.pt(12)))
                    .contentShape(RoundedRectangle(cornerRadius: Desk.pt(12)))
                }
                // The row spans the whole card. Lifting it on tvOS clips both
                // the start of the action and the key at its trailing edge.
                .buttonStyle(DeskFocusStyle(radius: Desk.pt(12), stationary: true))
                .accessibilityIdentifier("remote-binding-" + action.rawValue)
                .accessibilityLabel(InterfaceLanguage.text(action.title))
                .accessibilityValue(rowValue(action))
                .deskTarget("remote-binding-" + action.rawValue) { keys.learn(action) }
            }
            // Two keys, drawn as keys: under a style that only rings the one
            // the remote is on, their names ran into each other like one
            // line of text ("que tout soit rangé parfaitement bien à sa
            // place", David, 2/12).
            HStack(spacing: Desk.pt(12)) {
                Button { keys.learn(nil) } label: {
                    Label("Détecter une touche", systemImage: "magnifyingglass")
                }
                .deskKey()
                .deskTarget("remote-detect") { keys.learn(nil) }
                Button { resetting = true } label: {
                    Label("Réinitialiser ce profil", systemImage: "arrow.uturn.backward")
                }
                .deskKey()
                .deskTarget("remote-reset") { resetting = true }
            }
            .padding(.top, Desk.pt(4))
            Text("Dans ce menu, les flèches, OK et Retour d’origine restent disponibles. Échap ou Retour/Menu annule la détection. Les raccourcis système et la saisie de texte sont conservés.")
                .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            if !keys.notice.isEmpty {
                Text(LocalizedStringKey(keys.notice)).font(Desk.font(.callout)).foregroundStyle(.cyan)
                    .accessibilityIdentifier("remote-key-notice")
            }
        }
        .padding(Desk.pt(16))
        .background(.white.opacity(0.035), in: RoundedRectangle(cornerRadius: Desk.pt(18)))
        .onAppear { keys.configuring = true }
        .onDisappear { keys.configuring = false; keys.cancelCapture(); keys.releaseAll() }
        .fluxSheet(isPresented: Binding(get: { keys.captureVisible }, set: { if !$0 { keys.cancelCapture() } })) {
            RemoteKeyCaptureView()
        }
        .fluxDecision(resetting ? FluxDecision(id: "reset-remote", title: InterfaceLanguage.text("Réinitialiser ce profil ?"),
            message: InterfaceLanguage.text("Les autres profils et les réglages de lecture seront conservés."), choices: [
                .init("cancel", InterfaceLanguage.text("Annuler"), role: .cancel),
                .init("reset", InterfaceLanguage.text("Réinitialiser"), role: .destructive) { keys.reset() }
            ]) : nil) { _ in resetting = false }
    }
}

#if os(tvOS)
struct RemoteHoldHint: View {
    @ObservedObject private var keys = FluxRemoteKeys.shared
    let enabled: Bool

    var body: some View {
        Group {
            if !keys.preferences.nativeTVPlayPause {
                Text("Lecture / Pause a été réaffectée. Rétablissez cette touche pour utiliser l’appui long.")
            } else if enabled {
                Text("Hors lecture, maintenez Lecture / Pause pendant 0,7 s pour basculer le pointeur. Dans le guide, un appui bref passe des programmes aux jours et inversement.")
            } else {
                Text("Le changement de mode par appui long est désactivé. Choisissez Classique ou Souris ci-dessus.")
            }
        }
        .font(Desk.font(.caption)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
    }
}
#endif

private struct RemoteKeyCaptureView: View {
    @ObservedObject private var keys = FluxRemoteKeys.shared
    @FocusState private var keyboardFocus: Bool
    var body: some View {
        VStack(spacing: Desk.pt(22)) {
            Image(systemName: "keyboard").font(Desk.system(38)).foregroundStyle(.cyan)
            if let action = keys.capture.action { Text(LocalizedStringKey(action.title)).font(Desk.font(.title2, .semibold)) }
            if keys.capture.waiting {
                Text("Appuyez sur une touche").font(Desk.font(.title2, .semibold))
                    #if os(tvOS)
                    .focusable().focused($keyboardFocus)
                    #endif
                Text("La détection s’arrête après 12 secondes.").font(Desk.font(.callout)).foregroundStyle(.secondary)
            } else if let stroke = keys.capture.detected {
                Text(InterfaceLanguage.text(stroke.title)).font(Desk.font(.largeTitle, .semibold))
                    .accessibilityIdentifier("remote-detected-key")
                if let other = keys.conflict {
                    Text("Cette touche est déjà affectée à une autre action.").font(Desk.font(.headline))
                    Text(LocalizedStringKey(other.title)).foregroundStyle(.cyan)
                    HStack(spacing: Desk.pt(18)) {
                        Button { keys.confirm(swapping: false) } label: { FluxSign("checkmark", "Réaffecter") }
                        // Menu and Escape stay with Back: such an exchange would
                        // leave the other action without any key.
                        if let action = keys.capture.action, let key = keys.key(for: action),
                           !key.isCancellation || other == .back {
                            Button { keys.confirm(swapping: true) } label: { FluxSign("arrow.left.arrow.right", "Échanger les touches") }
                        }
                    }
                    Text("Réaffecter retire la touche à l’autre action. Échanger lui donne la touche précédente.")
                        .font(Desk.font(.caption)).foregroundStyle(.secondary)
                } else {
                    Text("Touche détectée.").font(Desk.font(.headline))
                }
            }
            if !keys.notice.isEmpty { Text(LocalizedStringKey(keys.notice)).font(Desk.font(.callout)).foregroundStyle(.secondary) }
            #if os(tvOS)
            // The arrows and OK are what is being listened to: no key of this
            // window can be reached before one of them is detected.
            if keys.capture.waiting {
                Text("Retour/Menu annule la détection.").font(Desk.font(.callout)).foregroundStyle(.secondary)
                    .accessibilityIdentifier("remote-capture-hint")
            } else { cancelKey }
            #else
            cancelKey
            #endif
        }
        .multilineTextAlignment(.center)
        .padding(Desk.pt(36))
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .fluxWindow(radius: Desk.pt(26))
        #if os(tvOS)
        .onExitCommand { keys.cancelCapture() }
        .onMoveCommand(perform: keys.capture.waiting ? { _ = keys.receiveMove($0) } : nil)
        .onAppear { keyboardFocus = keys.capture.waiting }
        .onKeyPress(phases: [.down, .repeat, .up]) { press in
            if press.key == .escape { keys.cancelCapture(); return .handled }
            return keys.receive(press) ? .handled : .ignored
        }
        #else
        .focusable()
        .focused($keyboardFocus)
        .onAppear { keyboardFocus = true }
        .onKeyPress(phases: [.down, .repeat, .up]) { press in
            if press.key == .escape { keys.cancelCapture(); return .handled }
            return keys.receive(press) ? .handled : .ignored
        }
        #endif
    }

    private var cancelKey: some View {
        Button(role: .cancel) { keys.cancelCapture() } label: { FluxSign("xmark", "Annuler") }
            .accessibilityIdentifier("remote-capture-cancel")
    }
}
