import Foundation

/// The colours of a screen: the marks of what is chosen and of what holds
/// the remote, the light of the plates that a theme colours (Couleurs,
/// Néon), and the plain backdrop of a screen without a picture. Each theme
/// brings its own, and a screen may keep others. Until the 0.9.12 they
/// were chosen apart from the theme, in Réglages › Interface, for each kind
/// of screen: "Je range les couleurs des écrans dans le thème ?" — « Oui,
/// range-les » (David, 28/11).
public enum FluxPalette: String, CaseIterable, Identifiable, Sendable {
    case neo90, midnight, vintage70, artDeco, zen, future, phosphor
    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .neo90: "Cyan et rose"
        case .midnight: "Bleu nuit"
        case .vintage70: "Ambre"
        case .artDeco: "Or et émeraude"
        case .zen: "Lin et sauge"
        case .future: "Indigo et glace"
        case .phosphor: "Vert phosphore"
        }
    }
    public var subtitle: String {
        switch self {
        case .neo90: "Cyan et rose néon sur fond violet nuit."
        case .midnight: "Bleu électrique et prune sur fond graphite."
        case .vintage70: "Ambre et orange brûlé sur fond noyer."
        case .artDeco: "Or et émeraude sur fond vert bouteille."
        case .zen: "Lin et sauge sur fond de pierre."
        case .future: "Bleu glace et violet sur fond indigo."
        case .phosphor: "Vert vif et vert sombre sur fond noir."
        }
    }

    public typealias V = ProceduralCinema.V
    /// The colour of the screen, which its plain backdrop darkens.
    public var ground: V {
        switch self {
        case .neo90: V(0.12, 0.055, 0.20)
        case .midnight: V(0.055, 0.07, 0.105)
        case .vintage70: V(0.27, 0.15, 0.075)
        case .artDeco: V(0.045, 0.17, 0.14)
        case .zen: V(0.34, 0.37, 0.39)
        case .future: V(0.075, 0.10, 0.21)
        case .phosphor: V(0.03, 0.10, 0.05)
        }
    }
    /// The marks of what is chosen, and the first light of a coloured plate.
    public var accent: V {
        switch self {
        case .neo90: V(0.08, 0.86, 0.96)
        case .midnight: V(0.36, 0.66, 1)
        case .vintage70: V(1, 0.64, 0.23)
        case .artDeco: V(0.95, 0.73, 0.32)
        case .zen: V(0.90, 0.80, 0.65)
        case .future: V(0.38, 0.83, 1)
        case .phosphor: V(0.33, 1, 0.45)
        }
    }
    /// The second light of a coloured plate and of the plain backdrop.
    public var second: V {
        switch self {
        case .neo90: V(0.97, 0.19, 0.55)
        case .midnight: V(0.47, 0.22, 0.45)
        case .vintage70: V(0.75, 0.23, 0.11)
        case .artDeco: V(0.28, 0.63, 0.49)
        case .zen: V(0.40, 0.63, 0.62)
        case .future: V(0.51, 0.31, 1)
        case .phosphor: V(0.10, 0.55, 0.25)
        }
    }

    /// The colours that Réglages › Interface kept for a kind of screen up
    /// to the 0.9.12: the same, under the name of their colours.
    public init(_ legacy: VideoClubTheme) {
        switch legacy {
        case .neo90: self = .neo90
        case .midnight: self = .midnight
        case .vintage70: self = .vintage70
        case .artDeco: self = .artDeco
        case .zen: self = .zen
        case .future: self = .future
        }
    }
}

extension FluxDockTheme {
    /// The colours that the theme brings to the screens it dresses.
    public var colours: FluxPalette {
        switch self {
        case .glass, .vivid, .neon, .floating, .neon90: .neo90
        case .smoked, .hills, .eightColor, .nightGlass: .midnight
        case .tactile, .frost, .gel: .future
        case .pebbles, .bevel: .zen
        case .fourColor: .vintage70
        case .artDeco: .artDeco
        case .greenDesk, .phosphor: .phosphor
        }
    }
}

/// The colours a screen keeps: those of its theme, or others whatever its
/// theme.
public enum FluxPaletteChoice: Hashable, Identifiable, Sendable {
    case theme
    case palette(FluxPalette)

    public static let themeValue = "theme"
    /// What is saved: `theme`, or the name of the colours. Nothing saved,
    /// or a name that a later version adds and this one lacks, gives the
    /// colours of the theme.
    public init(stored: String) {
        self = FluxPalette(rawValue: stored).map { .palette($0) } ?? .theme
    }
    public var stored: String {
        switch self {
        case .theme: Self.themeValue
        case .palette(let palette): palette.rawValue
        }
    }
    public var id: String { stored }
    public static var allCases: [FluxPaletteChoice] { [.theme] + FluxPalette.allCases.map { .palette($0) } }

    public var title: String {
        switch self {
        case .theme: "Celles du thème"
        case .palette(let palette): palette.title
        }
    }
    /// The colours shown on a screen drawn in that theme.
    public func resolved(with theme: FluxDockTheme) -> FluxPalette {
        switch self {
        case .theme: theme.colours
        case .palette(let palette): palette
        }
    }
}

/// The colours of the screens: the choice of all screens, `allKey`, and
/// those of single screens, `storageKey`, as their themes are kept
/// (`FluxDockTheme.storageKey`, `FluxDockThemeChoices`).
public enum FluxPaletteChoices {
    public static let allKey = "fluxiptv.theme.colours.v1"
    public static let storageKey = "fluxiptv.theme.colours.spaces.v1"

    /// `live=artDeco,movie=theme`: unknown screens and colours are dropped.
    public static func parse(_ stored: String) -> [FluxSpace: FluxPaletteChoice] {
        var result: [FluxSpace: FluxPaletteChoice] = [:]
        for pair in stored.split(separator: ",") {
            let parts = pair.split(separator: "=", maxSplits: 1).map { $0.trimmingCharacters(in: .whitespaces) }
            guard parts.count == 2, let space = FluxSpace(rawValue: parts[0]) else { continue }
            if parts[1] == FluxPaletteChoice.themeValue {
                result[space] = .theme
            } else if let palette = FluxPalette(rawValue: parts[1]) {
                result[space] = .palette(palette)
            }
        }
        return result
    }
    public static func stored(_ choices: [FluxSpace: FluxPaletteChoice]) -> String {
        FluxSpace.allCases.compactMap { space in choices[space].map { "\(space.rawValue)=\($0.stored)" } }
            .joined(separator: ",")
    }
    public static func choice(for space: FluxSpace, all: String, stored: String) -> FluxPaletteChoice {
        parse(stored)[space] ?? FluxPaletteChoice(stored: all)
    }
    /// `choice` nil: the screen takes the colours of all screens again.
    public static func setting(_ choice: FluxPaletteChoice?, for space: FluxSpace, in stored: String) -> String {
        var choices = parse(stored)
        choices[space] = choice
        return Self.stored(choices)
    }

    /// What is saved, parsed once for each text kept. A screen reads its
    /// colours for every mark that it draws, many times at each evaluation.
    @MainActor public static func reading(_ stored: String) -> [FluxSpace: FluxPaletteChoice] {
        if let last = lastRead, last.stored == stored { return last.choices }
        let choices = parse(stored)
        lastRead = (stored, choices)
        return choices
    }
    @MainActor private static var lastRead: (stored: String, choices: [FluxSpace: FluxPaletteChoice])?

    /// The colours a screen shows: those it keeps, else those of all
    /// screens, in the theme it keeps, else in that of all screens.
    @MainActor public static func palette(for space: FluxSpace, allTheme: FluxDockTheme, spaceThemes: String,
                                          all: String, stored: String) -> FluxPalette {
        let theme = FluxDockThemeChoices.reading(spaceThemes)[space] ?? allTheme
        return (reading(stored)[space] ?? FluxPaletteChoice(stored: all)).resolved(with: theme)
    }

    /// Up to the 0.9.12 each kind of screen had its colours, Cyan et rose
    /// unless they were changed. Those changed stay with the screens of
    /// that kind, or with all screens when the three kinds had the same;
    /// the others become those of the theme. Runs once, after
    /// `MediaThemePreferences.migrateLegacy`; what is saved already wins.
    public static func migrate(in defaults: UserDefaults = .standard) {
        guard defaults.object(forKey: storageKey) == nil else { return }
        let kept = IPTVMediaKind.allCases.map { kind in
            (kind: kind, palette: FluxPalette(MediaThemePreferences.theme(for: kind, in: defaults)))
        }
        let changed = kept.filter { $0.palette != .neo90 }
        var own: [FluxSpace: FluxPaletteChoice] = [:]
        if changed.count == kept.count, Set(changed.map(\.palette)).count == 1 {
            // The home screen, the search and the settings took the colours
            // of the kind on show: with one for all, they keep them too.
            if defaults.object(forKey: allKey) == nil { defaults.set(changed[0].palette.rawValue, forKey: allKey) }
        } else {
            for entry in changed { own[FluxSpace(kind: entry.kind)] = .palette(entry.palette) }
        }
        defaults.set(stored(own), forKey: storageKey)
    }
}
