import SwiftUI
import ImageIO

// MARK: - Drawn packs of the dock
//
// Icons and plates drawn by David with ChatGPT for the shop to come
// ("voici les nouveaux icone et dock, servira pour le prochain store",
// 26/11): three families of seven icons, each on its own tile, and a plate
// for each. They are pictures, decoded once at the size they are shown and
// kept; the plate stretches between its ends, which keep their corners and
// their ornaments, and turns with a bar on a side of the screen.

extension FluxDockTheme {
    /// The folder of its pictures in `DockPacks`, for a drawn theme.
    var packName: String? {
        switch self {
        case .neon90: "neon-90"
        case .nightGlass: "verre-nocturne"
        case .artDeco: "art-deco"
        case .amber: "ambre"
        case .ceramic: "ceramique"
        default: nil
        }
    }
    /// Corner of the tiles drawn in the pictures, for the ring of the focus.
    var packTileRadius: CGFloat {
        switch self {
        case .artDeco: 0.2
        default: 0.22
        }
    }
}

extension FluxDockItem {
    /// The name of its picture in a pack.
    var packPicture: String {
        switch self {
        case .live: "live"
        case .movie: "movie"
        case .series: "series"
        case .search: "search"
        case .favorites: "favorites"
        case .settings: "settings"
        }
    }
}

struct DockPackArtwork: Hashable, Sendable {
    enum Form: Hashable, Sendable { case icon(Int), plate(standing: Bool) }
    let name: String
    let form: Form

    static func icon(_ pack: String, _ picture: String, pixels: CGFloat) -> Self {
        let step = min(640, max(128, (pixels / 128).rounded(.up) * 128))
        return Self(name: "\(pack)-\(picture)", form: .icon(Int(step)))
    }

    static func plate(_ pack: String, standing: Bool) -> Self {
        Self(name: "plate-\(pack)", form: .plate(standing: standing))
    }

    fileprivate var key: NSString {
        switch form {
        case .icon(let pixels): "\(name)@\(pixels)" as NSString
        case .plate(let standing): "\(name)/\(standing)" as NSString
        }
    }

    func canDisplay(whileLoading other: Self) -> Bool {
        if self == other { return true }
        if name == other.name, case .icon = form, case .icon = other.form { return true }
        return false
    }
}

/// The background actor serializes ImageIO work and shares a decoded image between simultaneous views.
actor DockPackArt {
    static let shared = DockPackArt()
    private static let cache: NSCache<NSString, FluxBitmap> = {
        let result = NSCache<NSString, FluxBitmap>()
        result.totalCostLimit = 16 * 1024 * 1024
        return result
    }()

    nonisolated static func cached(_ artwork: DockPackArtwork) -> FluxBitmap? {
        cache.object(forKey: artwork.key)
    }

    func load(_ artwork: DockPackArtwork) -> FluxBitmap? {
        if let hit = Self.cached(artwork) { return hit }
        guard !Task.isCancelled, let image = decode(artwork) else { return nil }
        let result = FluxBitmap(image)
        Self.cache.setObject(result, forKey: artwork.key, cost: image.bytesPerRow * image.height)
        return result
    }

    private func decode(_ artwork: DockPackArtwork) -> CGImage? {
        if case .plate(standing: true) = artwork.form,
           let lying = Self.cached(DockPackArtwork(name: artwork.name, form: .plate(standing: false)))?.image {
            return Self.turned(lying) ?? lying
        }
        guard let url = Bundle.main.url(forResource: artwork.name, withExtension: "heic", subdirectory: "DockPacks"),
              let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { return nil }
        switch artwork.form {
        case .icon(let pixels):
            let options: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true,
                                            kCGImageSourceThumbnailMaxPixelSize: pixels,
                                            kCGImageSourceCreateThumbnailWithTransform: true,
                                            kCGImageSourceShouldCacheImmediately: true]
            return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
        case .plate(let standing):
            guard let lying = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)
            else { return nil }
            return standing ? Self.turned(lying) ?? lying : lying
        }
    }

    /// A quarter turn: the left end of the plate goes to the top.
    private static func turned(_ image: CGImage) -> CGImage? {
        let width = image.height, height = image.width
        guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                                      space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        context.translateBy(x: CGFloat(width), y: 0)
        context.rotate(by: .pi / 2)
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return context.makeImage()
    }
}

/// Keep the current picture across a focus move, a cache eviction or a change of thumbnail size.
private struct DockPackImage<Content: View>: View {
    let artwork: DockPackArtwork
    @ViewBuilder let content: (CGImage?) -> Content
    @State private var displayed: (artwork: DockPackArtwork, bitmap: FluxBitmap)?

    var body: some View {
        let previous = displayed.flatMap { $0.artwork.canDisplay(whileLoading: artwork) ? $0.bitmap : nil }
        content((DockPackArt.cached(artwork) ?? previous)?.image)
            .task(id: artwork) {
                let result = await DockPackArt.shared.load(artwork)
                guard !Task.isCancelled, let result else { return }
                displayed = (artwork, result)
            }
    }
}

/// The plate of a drawn pack. Its ends, half as long as the plate is thick,
/// keep their curve and their ornaments; what lies between them stretches.
struct DockPackPlate: View {
    let pack: String
    let radius: CGFloat

    var body: some View {
        GeometryReader { geometry in
            let size = geometry.size
            let standing = size.height > size.width
            DockPackImage(artwork: .plate(pack, standing: standing)) { art in
                if let art {
                    // The picture is a capsule: its ends are half its thickness.
                    let thickness = CGFloat(standing ? art.width : art.height)
                    let scale = max(0.1, thickness / 2 / max(1, radius))
                    let cap = max(1, (thickness / 2 - 2) / scale)
                    Image(decorative: art, scale: scale)
                        .resizable(capInsets: EdgeInsets(top: cap, leading: cap, bottom: cap, trailing: cap), resizingMode: .stretch)
                        .frame(width: size.width, height: size.height)
                        .shadow(color: .black.opacity(0.35), radius: 14, y: 8)
                }
            }
        }
        .allowsHitTesting(false)
    }
}

/// A destination drawn by a pack: its tile is the picture; the ring of the
/// focus follows its corners. The halo and the lift are drawn around it by
/// the cell, as for every theme.
struct DockPackDestination: View {
    let theme: FluxDockTheme
    let pack: String
    let item: FluxDockItem
    let selected: Bool
    /// Draws the ring of the selection.
    let focused: Bool
    let side: CGFloat
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: side * theme.packTileRadius, style: .continuous)
        DockPackImage(artwork: .icon(pack, item.packPicture, pixels: side * displayScale * 2)) { art in
            if let art {
                Image(decorative: art, scale: 1).resizable().interpolation(.high)
            } else {
                Image(systemName: item.symbol).font(.system(size: side * 0.46, weight: .medium))
                    .foregroundStyle(.white).frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Color.black.opacity(0.6), in: shape)
            }
        }
        .frame(width: side, height: side)
        .brightness(selected ? 0.05 : 0)
        .clipShape(shape)
        .overlay(shape.strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line).allowsHitTesting(false))
        .shadow(color: .black.opacity(0.25), radius: 4, y: 2)
    }
}
