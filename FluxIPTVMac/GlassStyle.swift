import SwiftUI

enum FluxActionColor {
    static let confirm = Color(red: 0.66, green: 0.90, blue: 0.76)
    static let cancel = Color(red: 1.0, green: 0.78, blue: 0.62)
}

/// tvOS PlainButtonStyle can add a focus platter. Controls that draw their own
/// focus treatment use this explicit label-only style, including the invisible
/// Select target above a playing video.
struct FluxBareButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.82 : 1)
    }
}

#if os(iOS)
/// A bare key that says when a finger is on it.
struct PlayerPressStyle: ButtonStyle {
    let pressing: (Bool) -> Void
    func makeBody(configuration: Configuration) -> some View {
        FluxBareButtonStyle().makeBody(configuration: configuration)
            .onChange(of: configuration.isPressed) { _, pressed in pressing(pressed) }
            .onDisappear { pressing(false) }
    }
}
#endif

private struct DeskTargetedKey: EnvironmentKey { static let defaultValue = false }
private struct FluxAwayKey: EnvironmentKey { static let defaultValue = false }

extension EnvironmentValues {
    /// The keyboard of a Mac is on this control of the settings: it shows the
    /// ring that the remote of a television shows. Declared beside the styles
    /// that read it: the harness of the YouTube session builds them alone.
    var deskTargeted: Bool {
        get { self[DeskTargetedKey.self] }
        set { self[DeskTargetedKey.self] = newValue }
    }
    /// The screen this is on waits behind another one, kept as it was.
    var fluxAway: Bool {
        get { self[FluxAwayKey.self] }
        set { self[FluxAwayKey.self] = newValue }
    }
}

/// A control that draws nothing of its own for the focus. On a television a
/// ring of the colour of the selection shows where the remote stands;
/// elsewhere it is the bare style.
struct DeskFocusStyle: ButtonStyle {
    var radius: CGFloat = 12
    var stationary = false

    func makeBody(configuration: Configuration) -> some View {
        Ring(configuration: configuration, radius: radius, stationary: stationary)
    }

    private struct Ring: View {
        let configuration: ButtonStyleConfiguration
        let radius: CGFloat
        let stationary: Bool
        @Environment(\.isFocused) private var isFocused
        @Environment(\.accessibilityReduceMotion) private var reduceMotion
        @Environment(\.fluxRichMotion) private var richMotion
        #if os(macOS)
        @State private var hovered = false
        /// The keyboard of the settings is on this control.
        @Environment(\.deskTargeted) private var targeted
        #endif

        var body: some View {
            let label = configuration.label.opacity(configuration.isPressed ? 0.82 : 1)
            #if os(tvOS)
            let marked = label.overlay(RoundedRectangle(cornerRadius: radius, style: .continuous)
                .strokeBorder(.selectionFrame.opacity(isFocused ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false))
            if stationary {
                marked.focusEffectDisabled()
            } else {
                marked.fluxFocusLift(isFocused, in: RoundedRectangle(cornerRadius: radius, style: .continuous), grow: 1.02, angle: 2)
            }
            #else
            label
                #if os(macOS)
                // A pointer shows what it is on, as the remote does; the
                // keyboard shows the ring of a television.
                .overlay(RoundedRectangle(cornerRadius: radius, style: .continuous)
                    .strokeBorder(.selectionFrame.opacity(targeted ? 1 : hovered ? 0.7 : 0), lineWidth: targeted ? FluxSelection.line : 2).allowsHitTesting(false))
                .scaleEffect(targeted && !reduceMotion ? 1.02 : 1)
                .animation(reduceMotion || !richMotion ? nil : .easeOut(duration: 0.14), value: targeted)
                .onHover { hovered = $0 }
                #endif
            #endif
        }
    }
}

/// A part of a screen that is rebuilt only when what it shows changes.
/// The screen keeps its state in one place, and any change of that state
/// rebuilds all of it: a move of the remote used to rebuild every sleeve,
/// row and button five times. A part gives here the values it is drawn
/// from; it is left alone while they are the same. Its actions read the
/// state when they run, not when they were built.
struct FluxStable<Key: Equatable, Content: View>: View, Equatable {
    let key: Key
    let content: () -> Content

    init(_ key: Key, @ViewBuilder content: @escaping () -> Content) {
        self.key = key
        self.content = content
    }

    /// The size that the desk is drawn at: a window that changes size
    /// draws every part again, whatever its values.
    private let scale = Desk.scale

    static func == (left: Self, right: Self) -> Bool { left.key == right.key && left.scale == right.scale }
    var body: some View { content() }
}

extension View {
    /// A screen that waits behind another one leaves the accessibility tree whole. It
    /// declares containers of its own, which a hidden ancestor alone does not keep out of
    /// it: VoiceOver still found the keys of the home screen behind a video.
    func leavesAccessibility(_ away: Bool) -> some View {
        accessibilityElement(children: away ? .ignore : .contain)
    }

    /// This part of a screen kept in a box. A screen of the desk is one
    /// SwiftUI value built in one go on the main thread, and each modifier
    /// on the way down copies all that the value holds onto its stack. In
    /// 0.9.14 the desk weighed 17.6 KB and its building went 934 KB deep in
    /// a simulator, whose main thread has the Mac's 8 MB; an Apple TV gives
    /// it 1 MB, and Chambre stopped when its list came ("la v14 plante au
    /// chargement de la liste", David, 28/11). What holds a boxed part holds
    /// a pointer to it. The part keeps its identity, its state and its
    /// transitions, its own type being always the same.
    func deskBoxed() -> AnyView { AnyView(self) }
}

/// What a control shows when it is selected. A keyboard moves a selection
/// that the screen keeps. The remote of a television moves the focus of the
/// system, which each control reads from itself: a move then redraws the
/// two controls it concerns, and shows where the remote really is.
struct FluxFocused<Content: View>: View {
    /// Name under which the control says that it really has the remote,
    /// for a request that waits for it.
    var id: String? = nil
    /// The selection of a keyboard; a television does not read it.
    let logical: Bool
    @ViewBuilder let content: (Bool) -> Content
    @Environment(\.isFocused) private var isFocused

    var body: some View {
        #if os(tvOS)
        if let id {
            content(isFocused)
                .onChange(of: isFocused, initial: true) { _, now in FluxFocusLedger.shared.report(id, focused: now) }
                .onDisappear { FluxFocusLedger.shared.report(id, focused: false) }
        } else {
            content(isFocused)
        }
        #else
        content(logical)
        #endif
    }
}

/// What really has the focus of a remote, told by the controls themselves.
/// A focus that was asked for reads as granted even when the system has
/// declined it, which it does for a control that cannot take it yet: a
/// request is repeated until the control it names is found here.
@MainActor final class FluxFocusLedger {
    static let shared = FluxFocusLedger()
    private(set) var real: String?

    func report(_ id: String, focused: Bool) {
        if focused { real = id } else if real == id { real = nil }
    }

    #if os(tvOS)
    /// A lazy list that jumps takes away the title the remote was on. The
    /// system goes on holding it and declines every request from there: it is
    /// made to look for a control that is still on the screen, in that list
    /// first.
    static func recover() {
        guard shared.real == nil,
              let window = UIApplication.shared.connectedScenes.lazy.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first,
              let system = UIFocusSystem.focusSystem(for: window), let item = system.focusedItem else { return }
        let list = list(of: item)
        guard lost(item, from: list, in: window) else { return }
        for place in [list, window].compactMap({ $0 }) {
            system.requestFocusUpdate(to: place)
            system.updateFocusIfNeeded()
            guard system.focusedItem.map({ $0 === item }) ?? true else { return }
        }
    }
    /// The list that holds this control.
    private static func list(of item: any UIFocusItem) -> UIScrollView? {
        var environment = item.parentFocusEnvironment
        while let current = environment {
            if let found = current as? UIScrollView { return found }
            environment = current.parentFocusEnvironment
        }
        return nil
    }
    /// It stands nowhere in what its list shows, or the screen without one.
    private static func lost(_ item: any UIFocusItem, from list: UIScrollView?, in window: UIWindow) -> Bool {
        guard let space = item.parentFocusEnvironment?.focusItemContainer?.coordinateSpace else { return true }
        let shown: UIView = list ?? window
        return !space.convert(item.frame, to: shown).intersects(shown.bounds)
    }
    #endif
}

/// tvOS owns the focus projection and specular motion through its public
/// highlight hover effect. This keeps the remote in UIKit's native focus
/// path, without relying on Game Controller callbacks while UIKit owns input.
/// macOS observes pointer position for a separate, bounded visual transform.
struct FluxFocusLean: ViewModifier {
    let focused: Bool
    var grow: CGFloat = 1.06
    /// Custom Mac/preview geometry. tvOS chooses its own native amplitude.
    var angle: Double = 5
    var shift: CGFloat = 3
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.fluxRichMotion) private var rich
    @Environment(\.scenePhase) private var scenePhase
    @State private var lean: CGSize = .zero
    #if os(macOS)
    @State private var hovered = false
    @State private var size: CGSize = .zero
    #endif
    private var leans: Bool { rich && !reduceMotion && scenePhase == .active }
    private var active: Bool {
        #if os(macOS)
        focused || hovered
        #else
        focused
        #endif
    }
    private var visibleLean: CGSize { active && leans ? lean : .zero }
    private var previewing: Bool {
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        visibleLean != .zero
        #else
        false
        #endif
    }

    func body(content: Content) -> some View {
        #if os(tvOS)
        content
            // Native highlight supplies the lift, projection and specular
            // offset. Do not multiply it by another custom scale/rotation.
            .environment(\.fluxLean, previewing ? visibleLean : nil)
            .hoverEffect(.highlight, isEnabled: leans && !previewing)
            #if FLUX_CATALOG_UI_TESTING
            // A deterministic screenshot can place a synthetic pose. This
            // branch is not part of the production remote-input path and is
            // not evidence of a gesture performed on a physical Siri Remote.
            .rotation3DEffect(.degrees(Double(visibleLean.width) * min(5, max(0, angle))), axis: (x: 0, y: 1, z: 0), perspective: 0.35)
            .rotation3DEffect(.degrees(Double(-visibleLean.height) * min(5, max(0, angle))), axis: (x: 1, y: 0, z: 0), perspective: 0.35)
            .offset(x: visibleLean.width * min(4, max(0, shift)), y: visibleLean.height * min(4, max(0, shift)))
            .scaleEffect(previewing ? grow : 1)
            .onReceive(focused && leans ? RemoteTouch.shared.leans : RemoteTouch.shared.still) { value in
                guard focused && leans else { return }
                if value == .zero { withAnimation(.easeOut(duration: 0.18)) { lean = .zero } }
                else { lean = value }
            }
            .onChange(of: focused) { _, now in
                if !now { lean = .zero }
            }
            .onChange(of: leans) { _, enabled in if !enabled { lean = .zero } }
            .onDisappear { lean = .zero }
            #endif
        #elseif os(macOS)
        transformed(content)
            .background {
                GeometryReader { geometry in
                    Color.clear
                        .onAppear { size = geometry.size }
                        .onChange(of: geometry.size) { _, newSize in size = newSize }
                }.allowsHitTesting(false)
            }
            // Observe pointer motion in the existing control. No drag gesture,
            // focus reassignment, or cursor repositioning is introduced.
            .onContinuousHover { phase in
                switch phase {
                case .active(let point):
                    hovered = true
                    guard leans else { lean = .zero; return }
                    let position = FocusLeanPosition.pointer(x: Double(point.x), y: Double(point.y),
                                                              width: Double(size.width), height: Double(size.height))
                    lean = CGSize(width: position.x, height: position.y)
                case .ended:
                    hovered = false
                    withAnimation(leans ? .easeOut(duration: 0.18) : nil) { lean = .zero }
                }
            }
            .onChange(of: active) { _, now in if !now { lean = .zero } }
            .onChange(of: leans) { _, enabled in if !enabled { lean = .zero } }
            .onDisappear { hovered = false; lean = .zero }
        #else
        content
        #endif
    }

    private func transformed(_ content: Content) -> some View {
        let pose = visibleLean
        let degrees = min(5, max(0, angle))
        let distance = min(4, max(0, shift))
        return content
            .environment(\.fluxLean, active && leans ? pose : nil)
            .rotation3DEffect(.degrees(Double(pose.width) * degrees), axis: (x: 0, y: 1, z: 0), perspective: 0.35)
            .rotation3DEffect(.degrees(Double(-pose.height) * degrees), axis: (x: 1, y: 0, z: 0), perspective: 0.35)
            .offset(x: pose.width * distance, y: pose.height * distance)
            .scaleEffect(active && leans ? grow : 1)
            .animation(leans ? .easeOut(duration: 0.14) : nil, value: active)
    }
}

extension View {
    func fluxFocusLean(_ focused: Bool, grow: CGFloat = 1.06, angle: Double = 5, shift: CGFloat = 3) -> some View {
        modifier(FluxFocusLean(focused: focused, grow: grow, angle: angle, shift: shift))
    }
}

extension View {
    /// Uses the native tvOS focus highlight, or the Mac's pointer effect,
    /// for a shaped control. The custom shine is inactive in production tvOS.
    @ViewBuilder func fluxFocusLift<S: Shape>(_ focused: Bool, in shape: S, grow: CGFloat = 1.04,
                                              angle: Double = 3, shift: CGFloat = 3) -> some View {
        #if os(tvOS) || os(macOS)
        overlay { FluxFocusShine().clipShape(shape).allowsHitTesting(false) }
            #if os(tvOS)
            .fluxHoverShape(shape)
            #endif
            .fluxFocusLean(focused, grow: grow, angle: angle, shift: shift)
        #else
        self
        #endif
    }

    #if os(tvOS)
    @ViewBuilder private func fluxHoverShape<S: Shape>(_ shape: S) -> some View {
        if #available(tvOS 18.0, *) {
            contentShape(.hoverEffect, shape)
        } else {
            // tvOS 17 supports the highlight effect, but not this optional
            // content-shape kind. Keep the native effect with its default shape.
            self
        }
    }
    #endif
}

private struct FluxLeanKey: EnvironmentKey {
    static let defaultValue: CGSize? = nil
}

extension EnvironmentValues {
    /// Custom Mac/preview lean, from -1 to 1 on each axis. Production tvOS
    /// leaves this nil because its native hover effect supplies the highlight.
    var fluxLean: CGSize? {
        get { self[FluxLeanKey.self] }
        set { self[FluxLeanKey.self] = newValue }
    }
}

#if os(tvOS) || os(macOS)
/// A custom light for the Mac pointer and deterministic screenshot poses.
/// Production tvOS supplies its specular highlight through the hover effect.
struct FluxFocusShine: View {
    @Environment(\.fluxLean) private var lean

    var body: some View {
        if let lean {
            EllipticalGradient(colors: [.white.opacity(0.18), .white.opacity(0.055), .clear],
                               center: UnitPoint(x: 0.5 + lean.width * 0.32, y: 0.32 + lean.height * 0.28),
                               startRadiusFraction: 0, endRadiusFraction: 0.7)
                .blendMode(.plusLighter)
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
    }
}
#endif

/// The handles that scroll the lists of a screen, kept for requests made
/// when nothing is being rebuilt. A list observed a counter to learn that
/// it had to move: its observer sits in the part of the screen that is
/// built when the list is, and that part is not built again for a state
/// it alone reads. The request is made to the list itself.
@MainActor final class FluxScrollHandles {
    /// The catalogue of the screen.
    var pane: ScrollViewProxy?
    /// The navigation column.
    var column: ScrollViewProxy?
    /// The list of channels over the picture.
    var channels: ScrollViewProxy?
    /// The seasons above the episodes, over the picture.
    var seasons: ScrollViewProxy?
    #if os(tvOS)
    /// The strips of the catalogue, and where they stand.
    let strips = FluxStripList()
    #endif
}

/// Hands the moves of the focus of the system to a screen that does not
/// own it. The view that owns a focus is rebuilt each time it moves, and
/// only that view is told: the window owns it, and tells the screen here.
@MainActor final class FluxFocusRelay {
    var moved: ((String?) -> Void)?
}

/// Tells whether the control it is drawn in really has the focus. A request
/// the system declined still reads as granted in a focus binding: the
/// control itself is the one to ask.
struct DeskFocusReport: View {
    let report: (Bool) -> Void
    @Environment(\.isFocused) private var isFocused

    var body: some View {
        Color.clear
            .onAppear { if isFocused { report(true) } }
            .onChange(of: isFocused) { _, focused in report(focused) }
            .onDisappear { report(false) }
    }
}

/// A card that says when it has the remote, and stands above its neighbours then: only the
/// two cards that a press concerns are drawn again.
struct RaisedUnderRemote: ViewModifier {
    let report: (Bool) -> Void
    @State private var raised = false

    func body(content: Content) -> some View {
        content.background(DeskFocusReport { focused in raised = focused; report(focused) }).zIndex(raised ? 1 : 0)
    }
}

#if FLUX_CATALOG_UI_TESTING
/// Counts what a screen rebuilds, for the bench: a move of the remote must
/// not rebuild the whole catalogue, and a flow checks that it does not.
/// It counts nothing in the application.
enum FluxProbe {
    nonisolated(unsafe) static var counts: [String: Int] = [:]
    @inline(__always) static func hit(_ name: String) { counts[name, default: 0] += 1 }
}
#else
enum FluxProbe {
    @inline(__always) static func hit(_ name: String) {}
}
#endif

/// System glass is reserved for navigation and transient playback controls.
enum FluxAppearance {
    /// The glass of the panels. A new key: an Apple TV HD and the first
    /// Apple TV 4K started without it, and now start with it.
    static let glassKey = "fluxiptv.appearance.glass.v3"
    /// An Apple TV shows what a Mac shows: the glass is on until the user
    /// says otherwise, on every model.
    static let richDefault = true
    /// What moves when the focus does: the title that grows, the icons of
    /// the bar that slide. Apart from the glass, so that a television that
    /// draws them badly can keep the one without the other.
    static let motionKey = "fluxiptv.appearance.motion.v1"
    static let motionDefault = true
    /// Whether this machine draws the glass of the system itself. tvOS
    /// keeps it for the second Apple TV 4K and the later ones; on an Apple
    /// TV HD and on the first Apple TV 4K the panels are drawn from the
    /// blur of the system, which those have had since their first days.
    /// The expensive full-screen blur behind a panel follows this setting.
    /// Focus parallax is separate and uses the native tvOS hover effect.
    static let systemGlass: Bool = {
        #if FLUX_CATALOG_UI_TESTING
        // A bench shows the panels of an older Apple TV on any simulator.
        if ProcessInfo.processInfo.environment["FLUX_UI_EFFECTS"] == "material" { return false }
        #endif
        #if os(tvOS)
        var system = utsname()
        uname(&system)
        let machine = withUnsafeBytes(of: &system.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        // A simulator names the model it stands for in its environment.
        let model = machine.hasPrefix("AppleTV") ? machine
            : ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] ?? machine
        // "AppleTV5,3" is the Apple TV HD and "AppleTV6,2" the first
        // Apple TV 4K; the second one, "AppleTV11,1", has the chip the
        // system itself asks for its glass.
        guard model.hasPrefix("AppleTV"), let generation = Int(model.dropFirst(7).prefix { $0.isNumber }) else { return true }
        return generation >= 11
        #else
        return true
        #endif
    }()
    static let artworkKey = "fluxiptv.appearance.artwork"
    static let densityKey = "fluxiptv.appearance.density"
    /// Liquid Glass exists on the three platforms from version 26. On Apple
    /// TV the same setting returns to the inexpensive dark surfaces.
    static var nativeAvailable: Bool {
        #if compiler(>=6.2)
        if #available(macOS 26.0, iOS 26.0, tvOS 26.0, *) { return true }
        #endif
        return false
    }
}

// The settings that every tile and every panel reads, handed down once by
// the screen. Read by each of them from the defaults, they were as many
// readers of the defaults, set up again for each tile that a list builds as
// it scrolls: two per tile, several hundred over a large catalogue.
private struct FluxRichGlassKey: EnvironmentKey { static let defaultValue = FluxAppearance.richDefault }
private struct FluxRichMotionKey: EnvironmentKey { static let defaultValue = FluxAppearance.motionDefault }
private struct FluxArtworkKey: EnvironmentKey { static let defaultValue = true }

extension EnvironmentValues {
    /// `FluxAppearance.glassKey`, as the screen reads it.
    var fluxRichGlass: Bool {
        get { self[FluxRichGlassKey.self] }
        set { self[FluxRichGlassKey.self] = newValue }
    }
    /// `FluxAppearance.motionKey`, as the screen reads it.
    var fluxRichMotion: Bool {
        get { self[FluxRichMotionKey.self] }
        set { self[FluxRichMotionKey.self] = newValue }
    }
    /// `FluxAppearance.artworkKey`, as the screen reads it.
    var fluxArtwork: Bool {
        get { self[FluxArtworkKey.self] }
        set { self[FluxArtworkKey.self] = newValue }
    }
}

private struct FluxGlassChrome: ViewModifier {
    @Environment(\.fluxRichGlass) private var richGlass
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    let radius: CGFloat

    @ViewBuilder func body(content: Content) -> some View {
        if richGlass && !reduceTransparency {
            #if compiler(>=6.2)
            if #available(macOS 26.0, iOS 26.0, tvOS 26.0, *), FluxAppearance.systemGlass {
                content.glassEffect(.regular, in: .rect(cornerRadius: radius))
            } else { content.fluxMaterial(radius: radius) }
            #else
            content.fluxMaterial(radius: radius)
            #endif
        } else { content.fluxOpaque(radius: radius) }
    }
}

/// Independent navigation capsules reveal the room between controls. Selected
/// destinations use a tinted native glass; other destinations stay clear.
private struct FluxNavigationGlass: ViewModifier {
    @Environment(\.fluxRichGlass) private var richGlass
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    let selected: Bool
    let tint: Color
    let radius: CGFloat

    @ViewBuilder func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        if richGlass && !reduceTransparency {
            #if compiler(>=6.2)
            if #available(macOS 26.0, iOS 26.0, tvOS 26.0, *), FluxAppearance.systemGlass {
                #if os(tvOS)
                // The focus engine, not a touch, animates a control on Apple TV.
                if selected {
                    content.glassEffect(.regular.tint(tint.opacity(0.38)), in: shape)
                } else {
                    content.glassEffect(.clear, in: shape)
                        .background(.black.opacity(0.16), in: shape)
                }
                #else
                if selected {
                    content.glassEffect(.regular.tint(tint.opacity(0.38)).interactive(), in: shape)
                } else {
                    content.glassEffect(.clear.interactive(), in: shape)
                        .background(.black.opacity(0.16), in: shape)
                }
                #endif
            } else { content.fluxMaterial(radius: radius, tint: selected ? tint : .clear) }
            #else
            content.fluxMaterial(radius: radius, tint: selected ? tint : .clear)
            #endif
        } else {
            #if os(tvOS)
            content.fluxTelevisionGlass(radius: radius, tint: selected ? tint : .clear, translucent: false)
            #else
            content.fluxFrosted(radius: radius)
            #endif
        }
    }
}

/// Render nearby glass shapes in one system container. Older systems preserve
/// the same layout and use real system material through the modifiers above.
struct FluxGlassGroup<Content: View>: View {
    private let content: Content
    init(@ViewBuilder content: () -> Content) { self.content = content() }
    @ViewBuilder var body: some View {
        #if compiler(>=6.2)
        if #available(macOS 26.0, iOS 26.0, tvOS 26.0, *) {
            GlassEffectContainer(spacing: 12) { content }
        } else { content }
        #else
        content
        #endif
    }
}

extension View {
    /// No backdrop sampling or blur passes on Apple TV. A static dark tint and
    /// a thin highlight retain depth while focus/press/transition animations
    /// remain independent of the surface treatment.
    func fluxTelevisionGlass(radius: CGFloat, tint: Color = .clear, translucent: Bool = true) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        return background(tint.opacity(0.18), in: shape)
            .background(Color(red: 0.07, green: 0.085, blue: 0.12).opacity(translucent ? 0.9 : 1), in: shape)
            .overlay(shape.strokeBorder(LinearGradient(colors: [.white.opacity(0.32), .white.opacity(0.08)],
                                                        startPoint: .topLeading, endPoint: .bottomTrailing), lineWidth: 1)
                .allowsHitTesting(false))
    }
    /// Surface used when Liquid Glass is switched off or unavailable: the
    /// inexpensive dark plate on Apple TV, the opaque frost elsewhere.
    @ViewBuilder func fluxOpaque(radius: CGFloat) -> some View {
        #if os(tvOS)
        fluxTelevisionGlass(radius: radius, translucent: false)
        #else
        fluxFrosted(radius: radius)
        #endif
    }
    func fluxNavigationGlass(selected: Bool = false, tint: Color = .cyan, radius: CGFloat = 22) -> some View {
        modifier(FluxNavigationGlass(selected: selected, tint: tint, radius: radius))
    }

    func fluxGlass(radius: CGFloat = 20) -> some View {
        modifier(FluxGlassChrome(radius: radius))
    }

    /// Large moving case panel: static translucent fill instead of sampling the
    /// full live catalogue every animation frame. Native glass stays on navigation.
    func fluxCasePanel(radius: CGFloat = 30) -> some View {
        let shape=RoundedRectangle(cornerRadius:radius,style:.continuous)
        return background(Color(red:0.09,green:0.10,blue:0.14).opacity(0.88),in:shape)
            .overlay(shape.strokeBorder(.white.opacity(0.22),lineWidth:1).allowsHitTesting(false))
    }

    /// Where the system gives no glass of its own — an older OS, or the
    /// chip of an Apple TV HD and of the first Apple TV 4K —: its real
    /// blur of what is behind, under a light tint and a bright rim. The
    /// panels of a television then look like those of a Mac, with the blur
    /// those televisions have always drawn.
    func fluxMaterial(radius: CGFloat = 20, tint: Color = .clear) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        #if os(tvOS)
        // The blur of the system is darker than its glass: it is let
        // through in part, so that the room behind keeps its colours as
        // it does behind the glass of a Mac.
        return background(tint.opacity(0.24), in: shape)
            .background(Color.white.opacity(0.035), in: shape)
            .background { shape.fill(.ultraThinMaterial).opacity(0.74) }
            .overlay(shape.strokeBorder(LinearGradient(colors: [.white.opacity(0.46), .white.opacity(0.10)],
                                                        startPoint: .topLeading, endPoint: .bottomTrailing), lineWidth: 1)
                .allowsHitTesting(false))
        #else
        return background(tint.opacity(0.18), in: shape)
            .background(.regularMaterial, in: shape)
            .overlay(shape.strokeBorder(.white.opacity(0.17), lineWidth: 1).allowsHitTesting(false))
        #endif
    }

    /// Opaque treatment when transparency is disabled or for diagnostic content.
    func fluxFrosted(radius: CGFloat = 20) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        return background(Color(red: 0.095, green: 0.112, blue: 0.145).opacity(0.97), in: shape)
            .overlay(shape.strokeBorder(.white.opacity(0.14), lineWidth: 1).allowsHitTesting(false))
    }
}

/// Sizes of the desk. Text styles do not keep their proportions between a
/// Mac and a television: a title is 1.3 times the body on one and twice on
/// the other. The Mac and the phone keep the system styles; the television
/// uses sizes that are read from a sofa and keep the layout of the Mac.
#if os(macOS)
/// How much of the screen of a television the window of a Mac is. The
/// desk is drawn for the 1920 × 1080 points of a television; a window
/// shows the same desk, with the same proportions, at its own size.
/// Observed: what was drawn from it is drawn again when the window changes.
@Observable final class DeskScale {
    static let shared = DeskScale()
    /// A window of 1440 × 900 points, until the window says its size.
    var value: CGFloat = 0.75

    static func fitting(_ size: CGSize) -> CGFloat {
        guard size.width > 0, size.height > 0 else { return 0.75 }
        // To the hundredth: a window being resized does not draw the
        // whole desk again for every point of its way.
        return max(0.5, min(1.8, (min(size.width / 1920, size.height / 1080) * 100).rounded() / 100))
    }
}
#endif

/// Font sizes used by the television and desktop also follow profile and system settings.
@Observable final class DeskTextScale {
    static let shared = DeskTextScale()
    var value: CGFloat = 1

    static func systemFactor(_ type: DynamicTypeSize) -> CGFloat {
        switch type {
        case .xSmall: return 0.88
        case .small: return 0.94
        case .xLarge: return 1.12
        case .xxLarge: return 1.23
        case .xxxLarge: return 1.35
        case .accessibility1: return 1.5
        case .accessibility2: return 1.65
        case .accessibility3: return 1.85
        case .accessibility4: return 2
        case .accessibility5: return 2.2
        default: return 1
        }
    }
}

enum Desk {
    static let catalogSelectionScale: CGFloat = 1.12
    /// A large sleeve gains as many points as one of the shelf does.
    static let largeSelectionScale: CGFloat = 1.05
    /// The tile of a channel under the remote grows less than a sleeve does:
    /// a tile carries its name beneath its picture, and its neighbours keep
    /// at the sides of theirs what it gains (`LiveTVChannelTile.captionInset`).
    /// At a ninth, that room cut the long names of a playlist short.
    static let liveSelectionScale: CGFloat = 1.08

    /// Share of the screen of a television that the desk is drawn at: one
    /// on a television, the size of the window on a Mac.
    static var scale: CGFloat {
        #if os(macOS)
        DeskScale.shared.value
        #else
        1
        #endif
    }
    /// Factor of the lengths: paddings, frames, radii.
    static var unit: CGFloat {
        #if os(iOS)
        1
        #else
        1.35 * scale
        #endif
    }
    static func pt(_ value: CGFloat) -> CGFloat { value * unit }
    /// A length stated in the points of a television, where it is not
    /// one of the lengths of the desk.
    static func tv(_ value: CGFloat) -> CGFloat { value * scale }
    /// The margins kept around the desk, on a television and in the window
    /// of a Mac alike. The system keeps 60 points above and below the
    /// picture of a television and 80 at its sides, for the sets that cut
    /// its edges; the desk keeps far less, and the screen shows more of it
    /// (0.9.17: "prend bien toute la place sur les bords aussi là on gache
    /// trop de place a coup de marges", David, 28/11). The picture of a
    /// title, the backdrops and the video still reach the edges.
    static var screenMargins: EdgeInsets {
        #if os(tvOS)
        // Those of this television: the standard ones, or what its owner
        // set on the test card when it cuts the edges of the picture.
        let margins = DeskMargins.shared.value
        return EdgeInsets(top: margins.top, leading: margins.leading, bottom: margins.bottom, trailing: margins.trailing)
        #else
        EdgeInsets(top: tv(24), leading: tv(28), bottom: tv(20), trailing: tv(28))
        #endif
    }

    #if os(tvOS)
    /// What a cover adds to the margins of the system, its own, on a
    /// television whose owner brought the sides further in.
    static var coverMargins: EdgeInsets {
        let wanted = screenMargins
        return EdgeInsets(top: max(0, wanted.top - 60), leading: max(0, wanted.leading - 80),
                          bottom: max(0, wanted.bottom - 60), trailing: max(0, wanted.trailing - 80))
    }
    #endif

    static func font(_ style: Font.TextStyle, _ weight: Font.Weight? = nil) -> Font {
        #if !os(iOS)
        let size: CGFloat
        switch style {
        case .largeTitle: size = 42
        case .title: size = 36
        case .title2: size = 30
        case .title3: size = 26
        case .headline, .body: size = 23
        case .callout: size = 22
        case .subheadline: size = 21
        case .footnote, .caption: size = 19
        case .caption2: size = 18
        @unknown default: size = 23
        }
        return .system(size: size * scale * DeskTextScale.shared.value, weight: weight ?? (style == .headline ? .semibold : .regular))
        #else
        let font = Font.system(style)
        return weight.map { font.weight($0) } ?? font
        #endif
    }

    /// A text size stated for a phone, as a television needs it.
    static func size(_ value: CGFloat) -> CGFloat {
        #if os(iOS)
        value * DeskTextScale.shared.value
        #else
        max(17, value * 1.6) * scale * DeskTextScale.shared.value
        #endif
    }

    /// A size stated for a phone.
    static func system(_ size: CGFloat, _ weight: Font.Weight = .regular) -> Font {
        .system(size: Desk.size(size), weight: weight)
    }
}

extension View {
    /// On a television a column answers as a whole: the arrow that points to
    /// it enters it, whatever stands at the height the remote comes from.
    @ViewBuilder func deskFocusSection() -> some View {
        #if os(tvOS)
        focusSection()
        #else
        self
        #endif
    }
}

/// Places its views in rows and starts a new row when the width is used:
/// chips of a fiche, choices of a setting.
struct DeskFlow: Layout {
    var spacing: CGFloat = 8

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let limit = proposal.width ?? .infinity
        var x: CGFloat = 0, y: CGFloat = 0, row: CGFloat = 0, widest: CGFloat = 0
        for view in subviews {
            let size = view.sizeThatFits(.unspecified)
            if x > 0 && x + size.width > limit { x = 0; y += row + spacing; row = 0 }
            x += size.width + spacing
            row = max(row, size.height); widest = max(widest, x - spacing)
        }
        return CGSize(width: limit.isFinite ? limit : widest, height: y + row)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX, y = bounds.minY, row: CGFloat = 0
        for view in subviews {
            let size = view.sizeThatFits(.unspecified)
            if x > bounds.minX && x + size.width > bounds.maxX { x = bounds.minX; y += row + spacing; row = 0 }
            view.place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(size))
            x += size.width + spacing
            row = max(row, size.height)
        }
    }
}

/// As many columns as the width holds, like an adaptive `LazyVGrid`, but
/// every view is built at once. The keys of the Mac and the remote reach
/// only a view that is built, and a lazy grid builds nothing below the edge
/// of a page: on the page of the dock, Down from its places jumped over
/// every theme to the key under them (0.9.8, once the switch that shows
/// the dock had pushed the themes below that edge).
struct DeskGrid: Layout {
    var minimum: CGFloat
    var spacing: CGFloat = 8

    private func rows(_ subviews: Subviews, width: CGFloat?) -> (columns: Int, cell: CGFloat, heights: [CGFloat]) {
        let finite = width.flatMap { $0.isFinite ? $0 : nil }
        let columns = finite.map { max(1, Int(($0 + spacing) / (minimum + spacing))) } ?? max(1, subviews.count)
        let cell = finite.map { max(0, ($0 - spacing * CGFloat(columns - 1)) / CGFloat(columns)) } ?? minimum
        var heights: [CGFloat] = []
        var start = 0
        while start < subviews.count {
            let end = min(start + columns, subviews.count)
            heights.append((start..<end).map { subviews[$0].sizeThatFits(ProposedViewSize(width: cell, height: nil)).height }.max() ?? 0)
            start = end
        }
        return (columns, cell, heights)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let grid = rows(subviews, width: proposal.width)
        let width = proposal.width.flatMap { $0.isFinite ? $0 : nil }
            ?? CGFloat(grid.columns) * grid.cell + spacing * CGFloat(grid.columns - 1)
        return CGSize(width: width, height: grid.heights.reduce(0, +) + spacing * CGFloat(max(0, grid.heights.count - 1)))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let grid = rows(subviews, width: bounds.width)
        var y = bounds.minY
        for (row, height) in grid.heights.enumerated() {
            for column in 0..<grid.columns {
                let index = row * grid.columns + column
                guard index < subviews.count else { break }
                // In the middle of its row, from the leading edge of its column.
                subviews[index].place(at: CGPoint(x: bounds.minX + CGFloat(column) * (grid.cell + spacing), y: y + height / 2),
                                      anchor: .leading, proposal: ProposedViewSize(width: grid.cell, height: nil))
            }
            y += height + spacing
        }
    }
}

/// Static scene with broad color fields so the system glass has visible depth.
struct FluxBackdrop: View {
    var theme: VideoClubTheme = .neo90
    var body: some View {
        ZStack {
            Color(red: theme.palette.wall.x*0.35, green: theme.palette.wall.y*0.35, blue: theme.palette.wall.z*0.35)
            RadialGradient(colors: [Color(red: theme.palette.accent.x, green: theme.palette.accent.y, blue: theme.palette.accent.z).opacity(0.30), .clear], center: .topLeading, startRadius: 0, endRadius: 720)
            RadialGradient(colors: [Color(red: theme.palette.second.x, green: theme.palette.second.y, blue: theme.palette.second.z).opacity(0.35), .clear], center: .topTrailing, startRadius: 0, endRadius: 620)
        }.ignoresSafeArea().allowsHitTesting(false)
    }
}

// Only desktop and mobile have keyboard shortcuts; Apple TV uses focus and remote commands.
extension View {
    @ViewBuilder func fluxShortcut(cancel: Bool = false) -> some View {
        #if os(tvOS)
        self
        #else
        self.keyboardShortcut(cancel ? .cancelAction : .defaultAction)
        #endif
    }
    @ViewBuilder func fluxFieldStyle() -> some View {
        #if os(tvOS)
        self
        #else
        self.textFieldStyle(.roundedBorder)
        #endif
    }
    func fluxDecision(_ request: FluxDecision?, dismiss: @escaping (String) -> Void) -> some View {
        modifier(FluxDecisionPresenter(request: request, dismiss: dismiss))
    }

    /// The panel supplies its own themed surface. Let that material sample the
    /// presenting scene instead of the sheet controller's opaque background.
    func fluxSheet<Panel: View>(isPresented: Binding<Bool>, onDismiss: (() -> Void)? = nil,
                                @ViewBuilder content: @escaping () -> Panel) -> some View {
        sheet(isPresented: isPresented, onDismiss: onDismiss) { content().presentationBackground(.clear) }
    }
    func fluxSheet<Item: Identifiable, Panel: View>(item: Binding<Item?>,
                                                     @ViewBuilder content: @escaping (Item) -> Panel) -> some View {
        sheet(item: item) { value in content(value).presentationBackground(.clear) }
    }

    /// A form takes the whole television screen, where a sheet would cut it
    /// and make it scroll; elsewhere it stays a sheet.
    @ViewBuilder func fluxFormCover<Content: View>(isPresented: Binding<Bool>,
                                                   @ViewBuilder content: @escaping () -> Content) -> some View {
        #if os(tvOS)
        fullScreenCover(isPresented: isPresented) { content().safeAreaPadding(Desk.coverMargins).presentationBackground(.clear) }
        #else
        fluxSheet(isPresented: isPresented, content: content)
        #endif
    }
    @ViewBuilder func fluxFormCover<Item: Identifiable, Content: View>(item: Binding<Item?>,
                                                                       @ViewBuilder content: @escaping (Item) -> Content) -> some View {
        #if os(tvOS)
        fullScreenCover(item: item) { value in content(value).safeAreaPadding(Desk.coverMargins).presentationBackground(.clear) }
        #else
        fluxSheet(item: item, content: content)
        #endif
    }
    /// An address or an identifier is kept as it is typed: « client42 »
    /// became « Client42 », which its provider refuses.
    @ViewBuilder func fluxLiteralField(address: Bool = false) -> some View {
        #if os(macOS)
        autocorrectionDisabled()
        #else
        textInputAutocapitalization(.never).autocorrectionDisabled().keyboardType(address ? .URL : .default)
        #endif
    }
    @ViewBuilder func fluxSheetSize(width: CGFloat, height: CGFloat? = nil) -> some View {
        #if os(macOS)
        self.frame(width: width, height: height)
        #else
        self.frame(maxWidth: width)
        #endif
    }
}

#if os(tvOS)
import UIKit

/// The margins of the desk on this television (`ScreenMargins`), kept from
/// one launch to the next. Observed: what was laid out from them is laid out
/// again when the test card saves others. A bench keeps them in memory only:
/// a flow that sets them leaves nothing to the flows that follow.
@Observable final class DeskMargins {
    static let shared = DeskMargins()
    private(set) var value: ScreenMargins

    private init() {
        #if FLUX_CATALOG_UI_TESTING
        value = .standard
        #else
        value = ScreenMargins.stored(UserDefaults.standard.data(forKey: ScreenMargins.storageKey))
        #endif
    }

    func save(_ margins: ScreenMargins) {
        guard margins != value else { return }
        value = margins
        #if !FLUX_CATALOG_UI_TESTING
        if margins.isStandard { UserDefaults.standard.removeObject(forKey: ScreenMargins.storageKey) }
        else { UserDefaults.standard.set(margins.storedData, forKey: ScreenMargins.storageKey) }
        #endif
    }
}

/// Narrows the margins that tvOS keeps around the picture of a television,
/// 60 points above and below and 80 at the sides, to those of the desk
/// (`Desk.screenMargins`), for the controller that shows the application.
/// What SwiftUI lays out, the scroll views of UIKit and the focus engine
/// then agree on the edges of the screen. Ignoring the safe area in SwiftUI
/// alone left UIKit keeping its 60 points at the foot: a column ran under
/// the edge of the screen, and the focus held the last row of a grid out
/// of that strip.
struct FluxTelevisionMargins: UIViewRepresentable {
    /// Read where the screen is built, so that it is laid out again when
    /// the margins are set on the test card (`ScreenCalibrationView`).
    let margins: EdgeInsets
    func makeUIView(context: Context) -> Probe { Probe() }
    func updateUIView(_ probe: Probe, context: Context) { probe.apply() }

    final class Probe: UIView {
        override init(frame: CGRect) {
            super.init(frame: frame)
            isUserInteractionEnabled = false
        }

        @available(*, unavailable) required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            apply()
        }

        /// The margins of the system, read without what was added to them,
        /// brought down to those of the desk; nothing is set twice.
        func apply() {
            guard let window, let root = window.rootViewController else { return }
            let added = root.additionalSafeAreaInsets
            var system = root.view.safeAreaInsets
            system = UIEdgeInsets(top: system.top - added.top, left: system.left - added.left,
                                  bottom: system.bottom - added.bottom, right: system.right - added.right)
            if system == .zero { system = window.safeAreaInsets }
            // Narrower than those of the system as a rule, and wider on a
            // television whose owner brought the sides further in.
            let wanted = Desk.screenMargins
            let margins = UIEdgeInsets(top: wanted.top - system.top, left: wanted.leading - system.left,
                                       bottom: wanted.bottom - system.bottom, right: wanted.trailing - system.right)
            if margins != added { root.additionalSafeAreaInsets = margins }
        }
    }
}
#endif

/// A decision owned by the application, shown on the same material as its other windows.
struct FluxDecision: Identifiable {
    struct Choice: Identifiable {
        let id: String
        let title: String
        var role: ButtonRole?
        var action: () -> Void
        init(_ id: String, _ title: String, role: ButtonRole? = nil, action: @escaping () -> Void = {}) {
            self.id = id
            self.title = title
            self.role = role
            self.action = action
        }
    }

    let id: String
    let title: String
    var message: String?
    var choices: [Choice]
    var cancel: Choice { choices.first(where: { $0.role == .cancel }) ?? Choice("cancel", InterfaceLanguage.text("Annuler"), role: .cancel) }
}

private struct FluxDecisionPresenter: ViewModifier {
    let request: FluxDecision?
    let dismiss: (String) -> Void
    @State private var afterDismiss: (() -> Void)?
    #if os(iOS)
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize
    #endif

    func body(content: Content) -> some View {
        content.sheet(item: Binding(get: { request }, set: { updated in
            guard updated == nil, let request else { return }
            if afterDismiss == nil { afterDismiss = request.cancel.action }
            dismiss(request.id)
        }), onDismiss: {
            let action = afterDismiss
            afterDismiss = nil
            action?()
        }) { current in
            FluxDecisionCard(request: current) { choice in
                guard afterDismiss == nil else { return }
                afterDismiss = choice.action
                dismiss(current.id)
            }
            .presentationBackground(.clear)
            #if os(iOS)
            .presentationDetents(dynamicTypeSize.isAccessibilitySize ? [.large] : [.medium, .large])
            #endif
        }
    }
}

private struct FluxDecisionCard: View {
    let request: FluxDecision
    let choose: (FluxDecision.Choice) -> Void
    @FocusState private var focus: String?

    private var initial: String? {
        request.choices.first(where: { $0.role == nil })?.id ?? request.cancel.id
    }

    var body: some View {
        ViewThatFits(in: .vertical) {
            card
            ScrollView { card }
        }
        .padding(Desk.pt(12))
        #if os(macOS)
        .frame(minWidth: 340, idealWidth: 420)
        #elseif os(tvOS)
        .frame(width: Desk.tv(660))
        #endif
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("decision-" + request.id)
        .accessibilityAction(.escape) { choose(request.cancel) }
        #if os(macOS) || os(tvOS)
        .defaultFocus($focus, initial)
        .onExitCommand { choose(request.cancel) }
        #endif
    }

    private var card: some View {
        VStack(alignment: .leading, spacing: Desk.pt(14)) {
            Text(verbatim: request.title).font(Desk.font(.title2, .bold)).accessibilityAddTraits(.isHeader)
            if let message = request.message {
                Text(verbatim: message).font(Desk.font(.body)).fixedSize(horizontal: false, vertical: true)
            }
            ForEach(request.choices) { choice in
                let button = Button(role: choice.role) { choose(choice) } label: {
                    #if os(iOS)
                    HStack(spacing: 12) {
                        if choice.role == .destructive {
                            Image(systemName: "exclamationmark.triangle").accessibilityHidden(true)
                        }
                        Text(verbatim: choice.title)
                            .multilineTextAlignment(.leading)
                            .fixedSize(horizontal: false, vertical: true)
                        Spacer(minLength: 0)
                        if request.id == "navigation" && choice.role == nil {
                            Image(systemName: "chevron.right").font(.footnote.weight(.semibold))
                                .foregroundStyle(.secondary).accessibilityHidden(true)
                        }
                    }
                    .font(.body.weight(.medium))
                    .foregroundStyle(choice.role == .destructive ? Color.red : Color.primary)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 8)
                    .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                    .contentShape(Rectangle())
                    #else
                    Text(verbatim: choice.title).multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    #endif
                }
                #if os(iOS)
                .buttonStyle(FluxDecisionRowStyle())
                #endif
                .focused($focus, equals: choice.id)
                .accessibilityIdentifier("decision-" + request.id + "-" + choice.id)
                #if os(tvOS)
                button
                #else
                if choice.role == .cancel { button.keyboardShortcut(.cancelAction) }
                else { button }
                #endif
            }
        }
        .padding(Desk.pt(22))
        .frame(maxWidth: 620, alignment: .leading)
        .fluxWindow(radius: Desk.pt(22))
    }
}

#if os(iOS)
private struct FluxDecisionRowStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(.primary.opacity(configuration.isPressed ? 0.20 : 0.09),
                        in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}
#endif
