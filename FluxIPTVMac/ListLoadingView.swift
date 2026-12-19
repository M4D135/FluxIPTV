import SwiftUI
#if os(macOS)
import AppKit
#endif

// "je veux voir les etapes, logo tv film serie guide et status de chacun en
// live pendant loading liste. aussi si on charge liste on reste fond accueil
// et pas d'acces a la barre" (David, 4/12): the panel that stands in the
// middle of the home screen while a list is asked of its provider, and in the
// form of a source being added. The guide has no box any more (David, 7/12):
// it is always read, and only « Annuler » gives the load up.

extension ListLoading.Step {
    /// The symbol and the colour of its icon in the dock.
    var symbol: String {
        switch self {
        case .live: FluxDockItem.live.symbol
        case .movie: FluxDockItem.movie.symbol
        case .series: FluxDockItem.series.symbol
        case .guide: "calendar.day.timeline.left"
        }
    }
    var tint: Color {
        switch self {
        case .live: FluxDockItem.live.tint
        case .movie: FluxDockItem.movie.tint
        case .series: FluxDockItem.series.tint
        case .guide: Color(red: 0.36, green: 0.47, blue: 0.98)
        }
    }
}

extension IPTVLibrary {
    /// The keys of a keyboard or of a gamepad while the panel stands: they
    /// reach its one control and nothing else.
    func loadingPanel(_ action: RemoteAction) {
        listLoading.press(action, cancel: cancelLoading)
    }
    #if os(macOS)
    func loadingPanel(_ press: KeyPress) {
        listLoading.press(press, cancel: cancelLoading)
    }
    #endif
}

extension ListLoadingState {
    func press(_ action: RemoteAction, cancel: () -> Void) {
        switch action {
        case .select, .back: cancel()
        default: break
        }
    }

    #if os(macOS)
    /// A key held down goes on moving and never presses again: « Annuler » was
    /// pressed at each of its repeats otherwise.
    func press(_ press: KeyPress, cancel: () -> Void) {
        let action: RemoteAction
        switch press.key {
        case .return, .space: action = .select
        case .escape: action = .back
        default: return
        }
        guard press.phase == .down else { return }
        dropsRepeats = true
        self.press(action, cancel: cancel)
    }
    #endif
}

struct ListLoadingPanel: View {
    @ObservedObject var state: ListLoadingState
    /// Written where it was: the same in the form of a source and in the window.
    let cancel: () -> Void
    /// The window hears the keys of a Mac for its panel, as it does for its
    /// messages; over the form of a source the panel hears them itself.
    var hearsKeys = false
    @Environment(\.fluxWindowLook) private var look
    @Environment(\.fluxScreenAccent) private var screenAccent
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    #if os(tvOS)
    @FocusState private var focus: String?
    #elseif os(macOS)
    @FocusState private var hasKeys: Bool
    #endif
    static let cancelID = "list-loading-cancel"

    var body: some View {
        let u = unit
        VStack(spacing: 24 * u) {
            Text(InterfaceLanguage.text("Chargement de la liste…")).font(.system(size: 29 * u, weight: .semibold))
                .lineLimit(1).minimumScaleFactor(0.7)
                .accessibilityAddTraits(.isHeader)
            if listed {
                VStack(spacing: 10 * u) { ForEach(ListLoading.Step.allCases) { row($0, u) } }
            } else {
                HStack(alignment: .top, spacing: 8 * u) { ForEach(ListLoading.Step.allCases) { column($0, u) } }
            }
            bar(u)
            cancelKey(u)
        }
        .padding(.horizontal, 34 * u).padding(.vertical, 28 * u)
        .frame(maxWidth: (listed ? 560 : 1000) * u)
        .foregroundStyle(.white)
        .fluxWindow(radius: 30 * u)
        .shadow(color: .black.opacity(0.40), radius: 30 * u, y: 14 * u)
        .padding(16)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
        .accessibilityIdentifier("list-loading")
        #if os(tvOS)
        .defaultFocus($focus, Self.cancelID)
        // What the panel covers is only put out of reach: the focus stays
        // there until the panel asks for it, and a cover that is closing
        // keeps it a moment longer.
        .task {
            for _ in 0..<40 {
                await Task.yield()
                guard !Task.isCancelled, FluxFocusLedger.shared.real != Self.cancelID else { return }
                focus = nil
                await Task.yield()
                focus = Self.cancelID
                do { try await Task.sleep(nanoseconds: 100_000_000) } catch { return }
            }
        }
        #elseif os(macOS)
        .focusable().focusEffectDisabled().focused($hasKeys)
        .onKeyPress(phases: [.down, .repeat]) { press in
            guard hearsKeys else { return .ignored }
            state.press(press, cancel: cancel)
            // No key goes past the panel.
            return .handled
        }
        .task {
            state.selected = .cancel
            // What was being typed under the panel is not typed in it.
            if NSApp.keyWindow?.firstResponder is NSText { NSApp.keyWindow?.makeFirstResponder(nil) }
            for _ in 0..<10 where !hasKeys {
                hasKeys = true
                do { try await Task.sleep(nanoseconds: 100_000_000) } catch { return }
            }
        }
        #endif
    }

    /// The four steps stand in a row, and one under the other on a phone held upright.
    private var listed: Bool {
        false
    }
    private var unit: CGFloat {
        #if os(tvOS)
        1
        #elseif os(macOS)
        // A small window keeps what is written legible.
        max(0.62, Desk.tv(1))
        #else
        listed ? 0.64 : 0.62
        #endif
    }
    private var accents: [Color] { look?.progressColors ?? [screenAccent] }

    // MARK: The steps

    private func column(_ step: ListLoading.Step, _ u: CGFloat) -> some View {
        VStack(spacing: 0) {
            tile(step, side: 74 * u)
            Text(InterfaceLanguage.text(step.frenchTitle)).font(.system(size: 23 * u, weight: .semibold))
                .lineLimit(1).padding(.top, 11 * u)
            status(step, u).padding(.top, 2 * u)
        }
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .combine).accessibilityIdentifier("list-loading-step-" + step.rawValue)
    }

    private func row(_ step: ListLoading.Step, _ u: CGFloat) -> some View {
        HStack(spacing: 16 * u) {
            tile(step, side: 52 * u)
            Text(InterfaceLanguage.text(step.frenchTitle)).font(.system(size: 25 * u, weight: .semibold)).lineLimit(1)
            Spacer(minLength: 8 * u)
            status(step, u)
        }
        .accessibilityElement(children: .combine).accessibilityIdentifier("list-loading-step-" + step.rawValue)
    }

    /// The icon of the dock, in its own colour: dim until its turn comes.
    private func tile(_ step: ListLoading.Step, side: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: side * 0.28, style: .continuous)
        let status = state.value[step]
        return Image(systemName: step.symbol).font(.system(size: side * 0.45, weight: .medium))
            .symbolRenderingMode(.hierarchical).foregroundStyle(.white.opacity(0.94))
            .frame(width: side, height: side)
            .background(shape.fill(LinearGradient(colors: [step.tint.opacity(0.74), step.tint.opacity(0.36)], startPoint: .top, endPoint: .bottom)))
            .overlay(shape.strokeBorder(LinearGradient(colors: [.white.opacity(0.60), step.tint.opacity(0.28)], startPoint: .top, endPoint: .bottom), lineWidth: 1))
            .opacity(status == .waiting ? 0.55 : 1)
            .animation(reduceMotion ? nil : .easeOut(duration: 0.25), value: status)
            .accessibilityHidden(true)
    }

    private func status(_ step: ListLoading.Step, _ u: CGFloat) -> some View {
        HStack(spacing: 7 * u) {
            switch state.value[step] {
            case .waiting:
                Text(InterfaceLanguage.text("En attente")).foregroundStyle(.white.opacity(0.62))
            case .loading:
                spinner(u)
                Text(InterfaceLanguage.text("Chargement…"))
            case .received(let count):
                Image(systemName: "checkmark").font(.system(size: 16 * u, weight: .bold)).foregroundStyle(step.tint)
                    .accessibilityHidden(true)
                Text(count, format: .number).monospacedDigit()
            case .unavailable:
                Text(InterfaceLanguage.text("Indisponible")).foregroundStyle(Color(red: 1, green: 0.74, blue: 0.40))
            case .onDemand:
                Text(InterfaceLanguage.text("À la demande")).foregroundStyle(.white.opacity(0.78))
            }
        }
        .font(.system(size: 20 * u, weight: .medium)).lineLimit(1).minimumScaleFactor(0.7)
        .frame(height: 28 * u)
    }

    private func spinner(_ u: CGFloat) -> some View {
        ProgressView()
            #if os(macOS)
            .controlSize(.small)
            .scaleEffect(1.3 * u).brightness(0.5)
            #elseif os(tvOS)
            .scaleEffect(0.42)
            #else
            .controlSize(.small)
            #endif
            .tint(.white)
            .frame(width: 22 * u, height: 22 * u)
            .accessibilityHidden(true)
    }

    private func bar(_ u: CGFloat) -> some View {
        let fraction = state.value.fraction
        let track = Capsule(style: .continuous)
        return GeometryReader { geometry in
            ZStack(alignment: .leading) {
                track.fill(.white.opacity(0.18))
                track.fill(LinearGradient(colors: accents, startPoint: .leading, endPoint: .trailing))
                    .frame(width: geometry.size.width * CGFloat(min(1, max(0.02, fraction))))
            }
            .animation(reduceMotion ? nil : .easeOut(duration: 0.35), value: fraction)
        }
        .frame(height: 6 * u)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(InterfaceLanguage.text("Chargement de la liste…"))
        .accessibilityValue(Text(fraction.formatted(.percent.precision(.fractionLength(0)))))
        .accessibilityIdentifier("list-loading-bar")
    }

    // MARK: The one control

    private func cancelKey(_ u: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: 18 * u, style: .continuous)
        return key(Self.cancelID, .cancel, radius: 18 * u, action: cancel) {
            // Its sign only (David, 19/12), as on the other ports.
            Image(systemName: "xmark").font(.system(size: 26 * u, weight: .bold)).foregroundStyle(.black)
                .frame(minWidth: 70 * u)
                .frame(maxWidth: listed ? .infinity : nil)
                .frame(height: 70 * u)
                .background(FluxActionColor.cancel, in: shape)
                .contentShape(shape)
        }
        .fluxShortcut(cancel: true)
        #if os(tvOS)
        .signName(Text(verbatim: InterfaceLanguage.text("Annuler")), id: Self.cancelID, chosen: focus == Self.cancelID)
        #else
        .signName(Text(verbatim: InterfaceLanguage.text("Annuler")), id: Self.cancelID, chosen: false)
        #endif
        .accessibilityIdentifier(Self.cancelID)
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: Self.cancelID).allowsHitTesting(false))
        #endif
    }

    private func key<Label: View>(_ id: String, _ control: ListLoadingState.Control, radius: CGFloat,
                                  action: @escaping () -> Void, @ViewBuilder label: @escaping () -> Label) -> some View {
        Button(action: action) {
            #if os(tvOS)
            FluxFocused(id: id, logical: false) { _ in label() }
            #else
            label()
            #endif
        }
        .buttonStyle(DeskFocusStyle(radius: radius, stationary: true))
        #if os(tvOS)
        .focused($focus, equals: id)
        .fluxPointerTarget(id, $focus)
        #elseif os(macOS)
        .environment(\.deskTargeted, state.selected == control)
        .onHover { if $0 { state.selected = control } }
        #endif
    }
}

/// The panel over the picture of the home screen, for what covers the window:
/// the form of a source, the settings of a phone.
struct ListLoadingScreen: View {
    @EnvironmentObject private var library: IPTVLibrary
    let cancel: () -> Void

    var body: some View {
        ZStack {
            FluxBackdrop()
            FluxSpaceStage(space: .home, kind: library.contentKind)
            ListLoadingPanel(state: library.listLoading, cancel: cancel, hearsKeys: true)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}