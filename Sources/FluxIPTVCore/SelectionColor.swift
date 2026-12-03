import Foundation

/// The colour of what is selected. Up to the 0.9.54 it was white, the colour
/// of half of what a screen shows: "cadre rouge pour la chaine selectionnée,
/// on voit mal", then "les elements selectionné on va faire le faire en rouge
/// en fait, ou choix de la couleur du cadre des elements selectionné dans le
/// menu options" (David, 3/12).
public enum SelectionColor: String, CaseIterable, Codable, Identifiable, Sendable {
    case red, orange, yellow, green, blue, violet, pink, white

    public static let storageKey = "fluxiptv.selection.color.v1"
    public static let defaultValue: Self = .red
    /// A value written by another version, or by none.
    public static func resolve(_ stored: String?) -> Self { stored.flatMap(Self.init(rawValue:)) ?? .defaultValue }

    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .red: "Rouge"
        case .orange: "Orange"
        case .yellow: "Jaune"
        case .green: "Vert"
        case .blue: "Bleu"
        case .violet: "Violet"
        case .pink: "Rose"
        case .white: "Blanc"
        }
    }

    /// Red, green and blue, from 0 to 1.
    public typealias Components = (red: Double, green: Double, blue: Double)

    /// The frame around a tile, a sleeve, a row or a key.
    public var frame: Components {
        switch self {
        case .red: (1.0, 0.20, 0.22)
        case .orange: (1.0, 0.56, 0.12)
        case .yellow: (1.0, 0.84, 0.20)
        case .green: (0.25, 0.88, 0.42)
        case .blue: (0.36, 0.66, 1.0)
        case .violet: (0.72, 0.52, 1.0)
        case .pink: (1.0, 0.46, 0.72)
        case .white: (1, 1, 1)
        }
    }

    /// The plate of a key or of a row that is filled when it is selected:
    /// what is written on it stays readable.
    public var fill: Components {
        switch self {
        case .red: (0.80, 0.06, 0.11)
        case .orange: (1.0, 0.58, 0.16)
        case .yellow: (1.0, 0.85, 0.30)
        case .green: (0.22, 0.78, 0.40)
        case .blue: (0.12, 0.40, 0.88)
        case .violet: (0.46, 0.24, 0.86)
        case .pink: (0.80, 0.14, 0.45)
        case .white: (1, 1, 1)
        }
    }

    /// What is written on the plate is dark.
    public var darkInk: Bool {
        switch self {
        case .orange, .yellow, .green, .white: true
        case .red, .blue, .violet, .pink: false
        }
    }
    public var ink: Components { darkInk ? (0, 0, 0) : (1, 1, 1) }
}
