import SwiftUI

#if os(tvOS)
/// The test card of the margins of the screen. "ca mord encore en bord
/// d'ecran, faudrait pouvoir choisir dans option les marges ou carrement la
/// mire par exemple comme dans les jeux" (David, 2/12, on a photograph of
/// his television, which cut the picture on its four sides).
///
/// It fills the whole picture, margins of the system included, and draws the
/// frame that the desk will keep to. Two corners are set one after the
/// other, each with the four arrows: the top left one, then the bottom right
/// one. OK goes on, then saves; Lecture/Pause gives the standard margins
/// back; Menu leaves without changing anything. Nothing is applied to the
/// screens behind until it is saved.
struct ScreenCalibrationView: View {
    let close: () -> Void
    @State private var draft = DeskMargins.shared.value
    @State private var corner = ScreenMargins.Corner.topLeading
    @FocusState private var focused: Bool

    private var accent: Color { Color(red: 0.35, green: 0.9, blue: 1) }

    var body: some View {
        GeometryReader { geometry in
            let size = geometry.size
            let frame = CGRect(x: draft.leading, y: draft.top,
                               width: max(1, size.width - draft.leading - draft.trailing),
                               height: max(1, size.height - draft.top - draft.bottom))
            ZStack(alignment: .topLeading) {
                Color(red: 0.03, green: 0.04, blue: 0.06)
                card(in: size)
                // The frame the desk keeps to, and its two corners.
                Rectangle().strokeBorder(Color.white.opacity(0.85), lineWidth: 2)
                    .frame(width: frame.width, height: frame.height).offset(x: frame.minX, y: frame.minY)
                bracket(.topLeading, in: frame)
                bracket(.bottomTrailing, in: frame)
                // One control holds the remote: its arrows move the corner.
                Button(action: advance) { Color.clear.frame(width: size.width, height: size.height) }
                    .buttonStyle(FluxBareButtonStyle())
                    .focused($focused)
                    .focusEffectDisabled()
                    .onMoveCommand(perform: move)
                    .accessibilityIdentifier("screen-calibration")
                    .accessibilityLabel("Marges de l’écran")
                    .accessibilityValue("corner=\(corner == .topLeading ? "top-leading" : "bottom-trailing") top=\(Int(draft.top)) leading=\(Int(draft.leading)) bottom=\(Int(draft.bottom)) trailing=\(Int(draft.trailing))")
                notice.frame(width: size.width, height: size.height)
            }
        }
        .ignoresSafeArea()
        .onExitCommand(perform: close)
        .onPlayPauseCommand { draft = .standard; corner = .topLeading }
        .onAppear { focused = true }
    }

    private func move(_ direction: MoveCommandDirection) {
        let step = ScreenMargins.step
        switch direction {
        case .left: draft.move(corner, dx: -step, dy: 0)
        case .right: draft.move(corner, dx: step, dy: 0)
        case .up: draft.move(corner, dx: 0, dy: -step)
        case .down: draft.move(corner, dx: 0, dy: step)
        @unknown default: break
        }
    }

    /// OK: the other corner, then the margins are kept.
    private func advance() {
        if corner == .topLeading { corner = .bottomTrailing; return }
        DeskMargins.shared.save(draft)
        close()
    }

    /// Lines of the picture as it is sent, edge to edge: what the television
    /// cuts of them shows how much it hides.
    private func card(in size: CGSize) -> some View {
        Canvas { context, canvas in
            let line = Color.white.opacity(0.10)
            var grid = Path()
            let pitch: CGFloat = 120
            var x = (canvas.width / 2).truncatingRemainder(dividingBy: pitch)
            while x <= canvas.width { grid.move(to: CGPoint(x: x, y: 0)); grid.addLine(to: CGPoint(x: x, y: canvas.height)); x += pitch }
            var y = (canvas.height / 2).truncatingRemainder(dividingBy: pitch)
            while y <= canvas.height { grid.move(to: CGPoint(x: 0, y: y)); grid.addLine(to: CGPoint(x: canvas.width, y: y)); y += pitch }
            context.stroke(grid, with: .color(line), lineWidth: 1)
            let radius = canvas.height * 0.44
            let circle = Path(ellipseIn: CGRect(x: canvas.width / 2 - radius, y: canvas.height / 2 - radius, width: radius * 2, height: radius * 2))
            context.stroke(circle, with: .color(Color.white.opacity(0.16)), lineWidth: 2)
            // The very edge of the picture that is sent.
            context.stroke(Path(CGRect(x: 1, y: 1, width: canvas.width - 2, height: canvas.height - 2)),
                           with: .color(Color.red.opacity(0.75)), lineWidth: 2)
        }
        .frame(width: size.width, height: size.height)
        .allowsHitTesting(false).accessibilityHidden(true)
    }

    /// The angle of a corner: bright while it is the one being set.
    private func bracket(_ which: ScreenMargins.Corner, in frame: CGRect) -> some View {
        let active = which == corner
        let arm: CGFloat = 96, thick: CGFloat = active ? 8 : 4
        let top = which == .topLeading
        return Path { path in
            if top {
                path.move(to: CGPoint(x: frame.minX, y: frame.minY + arm))
                path.addLine(to: CGPoint(x: frame.minX, y: frame.minY))
                path.addLine(to: CGPoint(x: frame.minX + arm, y: frame.minY))
            } else {
                path.move(to: CGPoint(x: frame.maxX, y: frame.maxY - arm))
                path.addLine(to: CGPoint(x: frame.maxX, y: frame.maxY))
                path.addLine(to: CGPoint(x: frame.maxX - arm, y: frame.maxY))
            }
        }
        .strokedPath(StrokeStyle(lineWidth: thick, lineCap: .square, lineJoin: .miter))
        .fill(active ? accent : Color.white.opacity(0.55))
        .allowsHitTesting(false).accessibilityHidden(true)
    }

    /// What to do, in the middle of the picture, where no television cuts.
    private var notice: some View {
        VStack(spacing: 14) {
            Text("Marges de l’écran").font(.system(size: 44, weight: .bold))
            Text(corner == .topLeading ? "Coin haut gauche (1/2)" : "Coin bas droit (2/2)")
                .font(.system(size: 30, weight: .semibold)).foregroundStyle(accent)
            Text("Avec les flèches, amenez l’angle lumineux au ras du bord de l’image, sans qu’il soit coupé.")
                .font(.system(size: 26)).multilineTextAlignment(.center).frame(maxWidth: 760)
            Text("Haut \(Int(draft.top)) · Bas \(Int(draft.bottom)) · Gauche \(Int(draft.leading)) · Droite \(Int(draft.trailing))")
                .font(.system(size: 24, weight: .medium).monospacedDigit()).foregroundStyle(.white.opacity(0.78))
            HStack(spacing: 28) {
                Text(corner == .topLeading ? "OK : coin suivant" : "OK : enregistrer")
                Text("Lecture/Pause : valeurs d’origine")
                Text("Retour : annuler")
            }
            .font(.system(size: 22, weight: .medium)).foregroundStyle(.white.opacity(0.7)).padding(.top, 8)
        }
        .foregroundStyle(.white)
        .padding(.horizontal, 44).padding(.vertical, 34)
        .background(Color.black.opacity(0.72), in: RoundedRectangle(cornerRadius: 30, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 30, style: .continuous).strokeBorder(Color.white.opacity(0.16), lineWidth: 1))
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
#endif
