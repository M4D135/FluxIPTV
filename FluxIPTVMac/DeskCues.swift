import SwiftUI

// MARK: - Where the remote is
//
// A glint follows focus into the active zone. The miniature and its key close
// the row they belong to: that of the search in a catalogue, the heading of
// the page in the settings; beside a dock at the top of the screen they keep
// the corner. A screen that is one part shows neither.

/// What the small plan of the screen shows.
struct DeskMapModel: Equatable {
    /// The parts of this screen.
    let parts: [DeskZone]
    /// The part that holds the remote; nil lights none.
    let active: DeskZone?
    let dock: FluxDockPosition
}

/// A small plan of the screen: its parts drawn where they stand, the one
/// that holds the remote lit, and beside it the key that goes to the next.
struct DeskMiniMap: View, Equatable {
    let model: DeskMapModel
    let canChangeZone: Bool
    static var cornerInset: CGFloat { Desk.tv(4) }
    static var width: CGFloat { Desk.tv(114) }
    static var height: CGFloat { Desk.tv(40) }

    var body: some View {
        HStack(spacing: Desk.tv(8)) {
            plan.deskLayoutProbe("desk-zone-map")
            key.opacity(canChangeZone ? 1 : 0.6).deskLayoutProbe("desk-zone-key")
        }
        .frame(width: Self.width, height: Self.height)
        .fluxWindow(radius: Self.height / 2)
        .accessibilityElement(children: .ignore)
        #if os(tvOS)
        .accessibilityLabel(canChangeZone ? Text("Lecture/Pause : partie suivante de l’écran") : Text("Navigation"))
        #else
        .accessibilityLabel(canChangeZone ? Text("Tabulation : partie suivante de l’écran") : Text("Navigation"))
        .help(canChangeZone
              ? Text("Tab passe d’une partie de l’écran à la suivante, dans le sens des aiguilles d’une montre : contenu, aperçu, barre, colonne, recherche. ⌘ + flèche va droit à la partie de ce côté.")
              : Text("Navigation"))
        #endif
        .accessibilityIdentifier("desk-zone-hint")
        .deskLayoutProbe("desk-zone-hint")
    }

    /// The key, drawn small as a key.
    private var key: some View {
        Group {
            #if os(tvOS)
            Image(systemName: "playpause.fill")
            #else
            Text("⇥").fontWeight(.heavy)
            #endif
        }
        .font(.system(size: Desk.tv(15), weight: .bold))
        .foregroundStyle(.white.opacity(0.85))
        .frame(width: Desk.tv(30), height: Desk.tv(25))
        .overlay(RoundedRectangle(cornerRadius: Desk.pt(7), style: .continuous)
            .strokeBorder(.white.opacity(0.5), lineWidth: 1.5))
    }

    private var plan: some View {
        let w = Desk.tv(50), h = Desk.tv(28)
        return ZStack(alignment: .topLeading) {
            RoundedRectangle(cornerRadius: Desk.pt(5), style: .continuous)
                .strokeBorder(.white.opacity(0.45), lineWidth: 1.5)
            ForEach(model.parts, id: \.self) { part in
                let frame = Self.frame(part, dock: model.dock, in: CGSize(width: w, height: h))
                RoundedRectangle(cornerRadius: Desk.pt(2.5), style: .continuous)
                    .fill(.white.opacity(part == model.active ? 0.95 : 0.24))
                    .frame(width: frame.width, height: frame.height)
                    .offset(x: frame.minX, y: frame.minY)
            }
        }
        .frame(width: w, height: h)
        .animation(.easeOut(duration: 0.18), value: model.active)
    }

    /// Where each part stands on a screen of `size`, the bar on its edge.
    /// Margins and the bar grow with the plan, first drawn 30 points wide.
    static func frame(_ part: DeskZone, dock: FluxDockPosition, in size: CGSize) -> CGRect {
        let scale = max(1, size.width / 30)
        let inset = 2.5 * scale, gap = 1.5 * scale, bar = 3 * scale
        var area = CGRect(origin: .zero, size: size).insetBy(dx: inset, dy: inset)
        let barRect: CGRect
        switch dock {
        case .bottom:
            barRect = CGRect(x: area.minX + area.width * 0.25, y: area.maxY - bar, width: area.width * 0.5, height: bar)
            area.size.height -= bar + gap
        case .top:
            barRect = CGRect(x: area.minX + area.width * 0.25, y: area.minY, width: area.width * 0.5, height: bar)
            area.origin.y += bar + gap
            area.size.height -= bar + gap
        case .corner, .aboveColumn:
            let y = dock == .corner ? area.maxY - bar : area.minY
            barRect = CGRect(x: area.minX, y: y, width: area.width * 0.22, height: bar)
        case .leading:
            barRect = CGRect(x: area.minX, y: area.minY + area.height * 0.2, width: bar, height: area.height * 0.6)
            area.origin.x += bar + gap
            area.size.width -= bar + gap
        case .trailing:
            barRect = CGRect(x: area.maxX - bar, y: area.minY + area.height * 0.2, width: bar, height: area.height * 0.6)
            area.size.width -= bar + gap
        }

        let columnWidth = area.width * 0.22
        let headerX = dock.isCompact ? area.minX + columnWidth + gap : area.minX
        let top = CGRect(x: headerX, y: area.minY, width: area.maxX - headerX, height: 2.5 * scale)
        let columnTop = switch dock {
        case .aboveColumn: barRect.maxY + gap
        case .corner: area.minY
        default: top.maxY + gap
        }
        let columnBottom = dock == .corner ? barRect.minY - gap : area.maxY
        let column = CGRect(x: area.minX, y: columnTop, width: columnWidth, height: columnBottom - columnTop)
        let rest = CGRect(x: column.maxX + gap, y: top.maxY + gap, width: area.maxX - column.maxX - gap,
                          height: area.maxY - top.maxY - gap)
        switch part {
        case .dock: return barRect
        case .top: return top
        case .column: return column
        case .content: return CGRect(x: rest.minX, y: rest.minY, width: rest.width * 0.62, height: rest.height)
        case .actions: return CGRect(x: rest.minX + rest.width * 0.62 + gap, y: rest.minY,
                                     width: rest.width * 0.38 - gap, height: rest.height)
        }
    }
}

/// The thin edge of the part that holds the remote; with « reflet », a
/// glint crosses it once as the part is entered, as on a widget of the
/// Apple TV. One layer that moves once: nothing runs while the remote
/// stays in the part.
struct DeskPanelGlint: View {
    let radius: CGFloat
    let accent: Color
    let sweeps: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var crossed = false

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        ZStack {
            shape.strokeBorder(accent.opacity(0.5), lineWidth: 1.5)
            if sweeps && !reduceMotion {
                GeometryReader { geometry in
                    let size = geometry.size
                    let band = max(size.width, size.height) * 0.32
                    LinearGradient(stops: [.init(color: .white.opacity(0), location: 0),
                                           .init(color: .white.opacity(1), location: 0.5),
                                           .init(color: .white.opacity(0), location: 1)],
                                   startPoint: .leading, endPoint: .trailing)
                        .frame(width: band, height: size.height * 2.2)
                        .rotationEffect(.degrees(20))
                        .position(x: crossed ? size.width + band : -band, y: size.height / 2)
                }
                // A bright streak along the edge, a faint sheen inside.
                .mask {
                    ZStack {
                        shape.strokeBorder(lineWidth: 2.5)
                        shape.fill(.white.opacity(0.12))
                    }
                }
                .opacity(0.75)
            }
        }
        .compositingGroup()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .onAppear {
            guard sweeps, !reduceMotion, !crossed else { return }
            withAnimation(.easeOut(duration: 0.95).delay(0.04)) { crossed = true }
        }
    }
}
