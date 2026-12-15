import Foundation

/// Stable names shared with the Web/Android remote profiles. These are intents,
/// not physical buttons: only buttons actually delivered by the OS are learned.
public enum RemoteKeyAction: String, CaseIterable, Codable, Identifiable, Sendable {
    case up, down, left, right, select, back, zones, pointer, playPause
    case live, movies, series, favorites, search, settings, home, dock
    public var id: String { rawValue }
    public var isDirection: Bool { [.up, .down, .left, .right].contains(self) }
    public var title: String {
        switch self {
        case .up: "Haut"
        case .down: "Bas"
        case .left: "Gauche"
        case .right: "Droite"
        case .select: "Valider"
        case .back: "Retour"
        case .zones: "Choisir une zone"
        case .pointer: "Basculer le pointeur"
        case .playPause: "Lecture / Pause"
        case .live: "TV"
        case .movies: "Films"
        case .series: "Séries"
        case .favorites: "Favoris"
        case .search: "Recherche"
        case .settings: "Réglages"
        case .home: "Accueil"
        case .dock: "Dock"
        }
    }
    public static func available(on platform: RemoteKeyPlatform) -> [Self] {
        allCases.filter { $0 != .pointer || platform == .tvOS }
    }
}

public enum RemoteKeyPlatform: Sendable { case macOS, tvOS }
public enum RemoteKeyPhase: Sendable {
    case press, repeatPress, hold, nativePress
    #if os(macOS)
    /// Let the active panel handle an arrow while its AppKit responder is being replaced.
    case responderTransition
    #endif
}

public enum RemoteKeyProfile: String, CaseIterable, Codable, Identifiable, Sendable {
    case appleTouch = "apple-touch", appleClickpad = "apple-clickpad"
    case androidBasic = "android-basic", multimedia, keyboard
    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .appleTouch: "Siri Remote tactile"
        case .appleClickpad: "Siri Remote clickpad"
        case .androidBasic: "Télécommande à grandes touches"
        case .multimedia: "Multimédia"
        case .keyboard: "Clavier"
        }
    }
}

/// Canonical key identities are independent of a keyboard's printed label.
/// A learnt character uses its logical value, so A/Z keep their meaning on AZERTY.
public struct RemoteKeyStroke: Hashable, Codable, Sendable {
    public var code: String
    public var shift: Bool
    public var systemModifier: Bool
    public init(_ code: String, shift: Bool = false, systemModifier: Bool = false) {
        self.code = code; self.shift = shift; self.systemModifier = systemModifier
    }
    public var isCancellation: Bool { code == "key.escape" || code == "remote.menu" }
    public var isReserved: Bool {
        systemModifier || ["system.power", "system.home", "system.volumeUp", "system.volumeDown", "system.mute"].contains(code)
    }
    public var isValid: Bool {
        !code.isEmpty && code.utf8.count <= 80 && !isReserved &&
        (code.hasPrefix("key.") || code.hasPrefix("remote."))
    }
    public var title: String {
        let word: String
        switch code {
        case "key.arrowUp", "remote.up": word = "↑"
        case "key.arrowDown", "remote.down": word = "↓"
        case "key.arrowLeft", "remote.left": word = "←"
        case "key.arrowRight", "remote.right": word = "→"
        case "key.enter": word = "Entrée"
        case "remote.select": word = "OK"
        case "key.escape": word = "Échap"
        case "remote.menu": word = "Retour / Menu"
        case "key.space": word = "Espace"
        case "key.tab": word = "Tab"
        case "remote.colors": word = "Touches de couleur"
        case "remote.numbers": word = "123"
        case "key.mediaNext": word = "Piste suivante"
        case "key.mediaPrevious": word = "Piste précédente"
        case "key.mediaFast": word = "Avance rapide"
        case "key.mediaRewind": word = "Retour rapide"
        case "key.backspace": word = "Effacement"
        case "key.delete": word = "Suppr."
        case "remote.playPause", "key.playPause": word = "Lecture / Pause"
        case "remote.pageUp", "key.pageUp": word = "Page ↑"
        case "remote.pageDown", "key.pageDown": word = "Page ↓"
        default:
            if code.hasPrefix("key.character.") { word = String(code.dropFirst("key.character.".count)).uppercased() }
            else if code.hasPrefix("key.f") { word = String(code.dropFirst(4)).uppercased() }
            else { word = code }
        }
        return shift ? "⇧ " + word : word
    }
    /// Functions already handled by the native focus/keyboard path. A factory
    /// mapping keeps that path, including platform gestures and long presses.
    public var nativeAction: RemoteKeyAction? {
        guard !shift && !systemModifier else { return nil }
        switch code {
        case "key.arrowUp", "remote.up": return .up
        case "key.arrowDown", "remote.down": return .down
        case "key.arrowLeft", "remote.left": return .left
        case "key.arrowRight", "remote.right": return .right
        case "key.enter", "remote.select": return .select
        case "key.escape", "remote.menu": return .back
        case "key.space", "remote.playPause": return .playPause
        case "key.tab": return .zones
        default: return nil
        }
    }
    public static func keyboard(character: String, shift: Bool = false, systemModifier: Bool = false) -> Self {
        let code: String
        switch character {
        case "\u{f700}": code = "key.arrowUp"
        case "\u{f701}": code = "key.arrowDown"
        case "\u{f702}": code = "key.arrowLeft"
        case "\u{f703}": code = "key.arrowRight"
        case "\r", "\n", "\u{3}": code = "key.enter"
        case "\u{1b}": code = "key.escape"
        case " ": code = "key.space"
        case "\t", "\u{19}": code = "key.tab"
        case "\u{7f}", "\u{8}": code = "key.backspace"
        case "\u{f728}": code = "key.delete"
        case "\u{f72c}": code = "key.pageUp"
        case "\u{f72d}": code = "key.pageDown"
        default:
            if let scalar = character.unicodeScalars.first, character.unicodeScalars.count == 1,
               (0xf704...0xf726).contains(scalar.value) { code = "key.f\(scalar.value - 0xf704 + 1)" }
            else { code = character.isEmpty ? "" : "key.character." + character.lowercased() }
        }
        return Self(code, shift: shift, systemModifier: systemModifier)
    }
}

public enum RemoteKeyResolution: Equatable, Sendable {
    case native, suppressed, action(RemoteKeyAction)
}
public enum RemoteKeyAssignment: Equatable, Sendable {
    case assigned, conflict(RemoteKeyAction), reserved, unavailable
}

/// Versioned, per-profile preferences. Missing actions mean deliberately
/// unassigned; a missing profile gets its complete preset. No playlist data is read.
public struct RemoteKeyPreferences: Codable, Equatable, Sendable {
    public static let storageKey = "fluxiptv.remote.bindings.v1"
    public private(set) var version = 1
    public var activeProfile: RemoteKeyProfile
    private var profiles: [String: [String: RemoteKeyStroke]]

    public init(profile: RemoteKeyProfile = .keyboard) {
        activeProfile = profile; profiles = [:]
    }
    public static func preset(_ profile: RemoteKeyProfile) -> [RemoteKeyAction: RemoteKeyStroke] {
        let keyboard = profile == .keyboard
        var result: [RemoteKeyAction: RemoteKeyStroke] = [
            .up: .init(keyboard ? "key.arrowUp" : "remote.up"),
            .down: .init(keyboard ? "key.arrowDown" : "remote.down"),
            .left: .init(keyboard ? "key.arrowLeft" : "remote.left"),
            .right: .init(keyboard ? "key.arrowRight" : "remote.right"),
            .select: .init(keyboard ? "key.enter" : "remote.select"),
            .back: .init(keyboard ? "key.escape" : "remote.menu")
        ]
        // The basic profile makes no claim that a Play button exists.
        if profile != .androidBasic { result[.playPause] = .init(keyboard ? "key.space" : "remote.playPause") }
        if keyboard {
            result[.zones] = .init("key.tab")
            for (index, action) in [RemoteKeyAction.home, .live, .movies, .series, .favorites, .search, .settings, .dock].enumerated() {
                result[action] = .init("key.f\(index + 1)")
            }
        }
        if profile == .multimedia {
            result[.movies] = .init("remote.pageUp")
            result[.live] = .init("remote.pageDown")
        }
        return result
    }
    public func bindings(for profile: RemoteKeyProfile? = nil) -> [RemoteKeyAction: RemoteKeyStroke] {
        let profile = profile ?? activeProfile
        guard let saved = profiles[profile.rawValue] else { return Self.preset(profile) }
        var result: [RemoteKeyAction: RemoteKeyStroke] = [:]
        var used: Set<RemoteKeyStroke> = []
        // Fixed order also makes corrupt duplicate mappings deterministic.
        for action in RemoteKeyAction.allCases {
            if let stroke = saved[action.rawValue], stroke.isValid,
               !stroke.isCancellation || action == .back, used.insert(stroke).inserted { result[action] = stroke }
        }
        return result
    }
    public func action(for stroke: RemoteKeyStroke) -> RemoteKeyAction? {
        bindings().first { $0.value == stroke }?.key
    }
    public func resolution(for stroke: RemoteKeyStroke, on platform: RemoteKeyPlatform, editingText: Bool = false) -> RemoteKeyResolution {
        guard !editingText, stroke.isValid, !stroke.isCancellation else { return .native }
        if let action = action(for: stroke) {
            guard RemoteKeyAction.available(on: platform).contains(action) else { return .native }
            return stroke.nativeAction == action ? .native : .action(action)
        }
        // An old factory key that has been reassigned must not execute its
        // former native action. Other unassigned keys retain native behaviour.
        if Self.preset(activeProfile).values.contains(stroke) { return .suppressed }
        return .native
    }
    /// The tvOS hold recognizer listens to the physical button only. Reassigning
    /// that button takes it away from both the short and the long native gesture.
    public var nativeTVPlayPause: Bool {
        resolution(for: .init("remote.playPause"), on: .tvOS) == .native
    }

    /// The short press also navigates the guide outside video playback.
    public func tvShortcut(for action: RemoteKeyAction) -> RemoteKeyStroke? {
        let map = bindings()
        if let key = map[action] { return key }
        if action == .zones { return map[.playPause] }
        return nil
    }

    @discardableResult public mutating func assign(_ stroke: RemoteKeyStroke, to action: RemoteKeyAction,
                                                   on platform: RemoteKeyPlatform, replacingConflict: Bool = false,
                                                   swappingConflict: Bool = false) -> RemoteKeyAssignment {
        guard stroke.isValid, !stroke.isCancellation || action == .back else { return .reserved }
        guard RemoteKeyAction.available(on: platform).contains(action) else { return .unavailable }
        var map = bindings()
        if let previous = map.first(where: { $0.key != action && $0.value == stroke })?.key {
            guard replacingConflict || swappingConflict else { return .conflict(previous) }
            let old = map[action]
            map[previous] = nil
            if swappingConflict, let old, !old.isCancellation || previous == .back { map[previous] = old }
        }
        map[action] = stroke
        profiles[activeProfile.rawValue] = Dictionary(uniqueKeysWithValues: map.map { ($0.key.rawValue, $0.value) })
        return .assigned
    }
    public mutating func resetActiveProfile() { profiles[activeProfile.rawValue] = nil }
    public func save(to defaults: UserDefaults) throws {
        defaults.set(try JSONEncoder().encode(self), forKey: Self.storageKey)
    }
    public static func load(from defaults: UserDefaults, fallback: RemoteKeyProfile) -> Self {
        guard let data = defaults.data(forKey: storageKey), data.count <= 64_000,
              let saved = try? JSONDecoder().decode(Self.self, from: data), saved.version == 1 else {
            return Self(profile: fallback)
        }
        return saved
    }
}

/// A monotonic deadline makes capture deterministic, including a key arriving
/// after timeout before the UI's timer has fired.
public struct RemoteKeyCapture: Equatable, Sendable {
    public var action: RemoteKeyAction?
    public private(set) var deadline: TimeInterval?
    public private(set) var detected: RemoteKeyStroke?
    public init() {}
    public mutating func begin(_ action: RemoteKeyAction?, at time: TimeInterval, timeout: TimeInterval = 12) {
        self.action = action; deadline = time + timeout; detected = nil
    }
    public var waiting: Bool { deadline != nil }
    @discardableResult public mutating func receive(_ stroke: RemoteKeyStroke, at time: TimeInterval) -> Bool {
        guard let deadline else { return false }
        guard time < deadline else { cancel(); return false }
        if stroke.isCancellation { cancel(); return false }
        guard stroke.isValid else { return false }
        detected = stroke; self.deadline = nil
        return true
    }
    @discardableResult public mutating func expire(at time: TimeInterval) -> Bool {
        guard let deadline, time >= deadline else { return false }
        cancel(); return true
    }
    public mutating func cancel() { action = nil; deadline = nil; detected = nil }
}

/// Apple IOHIDFamily's NX_SUBTYPE_AUX_CONTROL_BUTTONS packet, when macOS
/// delivers it to this app. See IOHIDSystem/IOKit/hidsystem/ev_keymap.h and
/// IOLLEvent.h in apple-oss-distributions/IOHIDFamily. Never decodes volume,
/// brightness, power, eject or any other reserved OS consumer control.
public struct RemoteMediaKeyEvent: Equatable, Sendable {
    public let stroke: RemoteKeyStroke
    public let isDown: Bool
    public let isRepeat: Bool
    public init?(subtype: Int, data: Int) {
        guard subtype == 8 else { return nil }
        let type = (data >> 16) & 0xffff
        let phase = (data >> 8) & 0xff
        guard phase == 0x0a || phase == 0x0b else { return nil }
        let code: String
        switch type {
        case 16: code = "key.playPause"
        case 17: code = "key.mediaNext"
        case 18: code = "key.mediaPrevious"
        case 19: code = "key.mediaFast"
        case 20: code = "key.mediaRewind"
        default: return nil
        }
        stroke = .init(code); isDown = phase == 0x0a; isRepeat = data & 0x1 != 0
    }
}
