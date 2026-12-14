import SwiftUI

/// One thing to do with a title, besides keeping it in a list: a key of the
/// panel that a long press opens, a line of the menu of a right click.
struct TitleAction: Identifiable, Equatable {
    enum Kind: String { case play, open, watched, guide, follow, hide, look, more }
    let kind: Kind
    let title: String
    let symbol: String
    var id: String { kind.rawValue }
}

/// The face of such a key: its sign above its name, as tall as its
/// neighbours whatever the length of the name.
struct TitleActionLabel: View {
    let title: String
    let symbol: String
    /// It waits for a second press before it does what cannot be seen coming.
    let asks: Bool
    let focused: Bool

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Desk.pt(14), style: .continuous)
        VStack(spacing: Desk.pt(5)) {
            Image(systemName: symbol).font(Desk.font(.title3)).frame(height: Desk.pt(22))
            Text(LocalizedStringKey(title)).font(Desk.font(.caption, .semibold))
                .multilineTextAlignment(.center).lineLimit(2, reservesSpace: true).minimumScaleFactor(0.7)
        }
        .foregroundStyle(asks ? Color.orange : Color.white)
        .padding(.horizontal, Desk.pt(2)).padding(.top, Desk.pt(10)).padding(.bottom, Desk.pt(6))
        .frame(maxWidth: Desk.pt(112))
        .background(.white.opacity(focused ? 0.18 : 0.07), in: shape)
        .overlay(shape.strokeBorder(FluxSelection.frame(focused, otherwise: Color.white.opacity(0.12)), lineWidth: focused ? FluxSelection.line : 1).allowsHitTesting(false))
        .contentShape(shape)
    }
}

#if os(macOS)
/// The same in the menu of a right click, as they are when it opens: the
/// card it belongs to is only drawn again when its picture changes.
struct TitleActionMenu: View {
    let actions: () -> [TitleAction]
    let act: (TitleAction.Kind) -> Void

    var body: some View {
        ForEach(actions()) { action in
            Button(LocalizedStringKey(action.title), systemImage: action.symbol) { act(action.kind) }
        }
    }
}
#endif
