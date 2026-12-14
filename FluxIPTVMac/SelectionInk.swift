import SwiftUI

// MARK: - What a selected element is drawn with
//
// One colour for the whole interface, chosen in the settings (`SelectionColor`,
// red by default): the frame around a tile, a sleeve, a row or a key, and the
// plate of the keys that are filled when they are selected. It is read from
// the environment when the shape is drawn: a part of a screen that keeps its
// picture (`FluxStable`) changes its colour without being built again.

private struct FluxSelectionColorKey: EnvironmentKey {
    static var defaultValue: SelectionColor {
        SelectionColor.resolve(UserDefaults.standard.string(forKey: SelectionColor.storageKey))
    }
}

extension EnvironmentValues {
    var fluxSelectionColor: SelectionColor {
        get { self[FluxSelectionColorKey.self] }
        set { self[FluxSelectionColorKey.self] = newValue }
    }
}

struct FluxSelectionStyle: ShapeStyle {
    enum Part { case frame, fill, ink }
    var part: Part
    var strength: Double = 1

    func resolve(in environment: EnvironmentValues) -> Color {
        let color = environment.fluxSelectionColor
        let components = switch part {
        case .frame: color.frame
        case .fill: color.fill
        case .ink: color.ink
        }
        return Color(red: components.red, green: components.green, blue: components.blue).opacity(strength)
    }

    /// The same style, fainter: it stays of this type, as `Color.opacity` does.
    func opacity(_ strength: Double) -> FluxSelectionStyle {
        FluxSelectionStyle(part: part, strength: self.strength * strength)
    }
}

extension ShapeStyle where Self == FluxSelectionStyle {
    /// The frame of what is selected.
    static var selectionFrame: FluxSelectionStyle { FluxSelectionStyle(part: .frame) }
    /// The plate of a key that is filled when it is selected.
    static var selectionFill: FluxSelectionStyle { FluxSelectionStyle(part: .fill) }
    /// What is written on that plate.
    static var selectionInk: FluxSelectionStyle { FluxSelectionStyle(part: .ink) }
}

/// The star of the favourites, alone yellow on its key: "que l'etoile, sinon
/// couleur fond du bouton normale et cadre et police aussi" (David, 3/12). On
/// a plate of a light colour it takes the dark ink of the key.
struct FluxStarStyle: ShapeStyle {
    var selected = false
    func resolve(in environment: EnvironmentValues) -> Color {
        selected && environment.fluxSelectionColor.darkInk ? .black : Color(red: 1, green: 0.82, blue: 0.20)
    }
}

enum FluxSelection {
    /// The frame of a key or of a row, and that of a tile or of a sleeve, in
    /// the points of a television at the size of the window.
    static var line: CGFloat { max(2, Desk.tv(4)) }
    static var strong: CGFloat { max(3, Desk.tv(6)) }

    /// `ifSelected`, or what the element shows otherwise.
    static func ink<S: ShapeStyle>(_ selected: Bool, otherwise: S) -> AnyShapeStyle {
        selected ? AnyShapeStyle(.selectionInk) : AnyShapeStyle(otherwise)
    }
    static func fill<S: ShapeStyle>(_ selected: Bool, otherwise: S) -> AnyShapeStyle {
        selected ? AnyShapeStyle(.selectionFill) : AnyShapeStyle(otherwise)
    }
    static func frame<S: ShapeStyle>(_ selected: Bool, otherwise: S) -> AnyShapeStyle {
        selected ? AnyShapeStyle(.selectionFrame) : AnyShapeStyle(otherwise)
    }
}

/// The frame of the tile or of the sleeve under the remote, around its
/// picture: a dark line on both sides keeps it apart from a picture of its
/// own colour.
struct FluxSelectionFrame: View {
    /// The radius of what is framed.
    let radius: CGFloat
    var body: some View {
        let width = FluxSelection.strong, edge = Desk.tv(2)
        let shape = RoundedRectangle(cornerRadius: radius + width, style: .continuous)
        shape.inset(by: -(width + edge))
            .strokeBorder(.black.opacity(0.75), lineWidth: width + 2 * edge)
            .overlay(shape.inset(by: -width).strokeBorder(.selectionFrame, lineWidth: width))
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

#if os(tvOS)
/// A line of text takes the remote so that its page scrolls to it, and wears
/// the frame of any other selection: the remote went out of sight on the
/// texts of « Diagnostic » and of the privacy policy.
private struct FluxReachableLine: ViewModifier {
    @FocusState private var focused: Bool

    func body(content: Content) -> some View {
        // The frame lies over the focusable line, not inside it: the text stays
        // the element that VoiceOver reads when the remote comes to it.
        content
            .focusable()
            .focused($focused)
            .overlay {
                FluxSelectionFrame(radius: Desk.pt(4))
                    .padding(.horizontal, -Desk.pt(8)).padding(.vertical, -Desk.pt(4))
                    .opacity(focused ? 1 : 0)
            }
    }
}

extension View {
    func fluxReachableLine() -> some View { modifier(FluxReachableLine()) }
}
#endif
