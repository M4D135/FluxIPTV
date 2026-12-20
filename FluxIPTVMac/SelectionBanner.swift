import SwiftUI
import ImageIO
import CoreText
import QuartzCore
#if os(macOS)
import AppKit
#else
import UIKit
#endif

// MARK: - What the screen knows of its selected title

/// What the screen shows of its selected title beyond its name: the details
/// that its source gives when asked, and the picture behind the screen.
/// Both come once the selection has rested a moment: a run through a list
/// asks nothing of the source and draws nothing. The banner shows the name
/// and what the list knew at once. "le fait de faire le fond d'ecran de la
/// jaquette du film ou serie selectionnée c sympa" (David, 28/11, on Plex).
@MainActor final class SelectionStage: ObservableObject {
    struct Picture: Equatable {
        let itemID: String
        let bitmap: FluxBitmap
        static func == (left: Picture, right: Picture) -> Bool {
            left.itemID == right.itemID && left.bitmap === right.bitmap
        }
    }

    /// The details of the title named by `infoItemID`, as its source gave them.
    @Published private(set) var info: IPTVTitleInfo?
    @Published private(set) var infoItemID: String?
    /// The picture behind the screen, and the title it belongs to, kept
    /// apart: the banner is not rebuilt by a picture, nor the picture by
    /// the details.
    let backdrop = SelectionPicture()
    private var picture: Picture? {
        get { backdrop.shown }
        set { backdrop.shown = newValue }
    }
    #if FLUX_CATALOG_UI_TESTING
    /// The title whose picture stands behind the screen, read by the
    /// benches before a capture.
    static var benchPictureID: String?
    #endif
    private var followed: String?
    private var followedPictures = true
    private var followedShade = SelectionShade.defaultValue
    private var task: Task<Void, Never>?

    /// How long the selection rests before its source is asked and its
    /// picture drawn. The slowest machines wait a little longer: a run
    /// through a list must not leave them decoding pictures nobody stops on.
    static var dwell: Duration {
        FluxGraphics.device.modest ? .milliseconds(650) : .milliseconds(380)
    }
    /// Seconds of the fade from one picture to the next.
    static let fade = 0.45

    /// The details known of a title: those its source gave, or else those
    /// of the list it comes from.
    func info(for item: IPTVItem) -> IPTVTitleInfo {
        if infoItemID == item.id, let info { return info }
        // Asked before, its summary comes with its name. The slowest machines
        // lay out a story only where the selection stops.
        return (FluxGraphics.device.modest ? nil : known(item)) ?? IPTVTitleInfo(item: item)
    }
    /// What was already asked of the source of a title, without asking it.
    var known: @MainActor (IPTVItem) -> IPTVTitleInfo? = { _ in nil }

    /// Follows the selected title, or none. `pictures`: whether the screen
    /// shows the artwork of its titles at all; `shade`: how dark its picture
    /// is made, which composes it again when it changes. `warm`: what the
    /// neighbours of the selection would ask is asked in the background once
    /// the selection rests (« Plus de tampon pour la fluidité », chantier 3,
    /// David 7/12) — it waits for nothing the screen shows.
    func follow(_ item: IPTVItem?, pictures: Bool, shade: SelectionShade,
                resolve: @escaping @MainActor (IPTVItem) async -> IPTVTitleInfo,
                warm: @escaping @MainActor (IPTVItem) -> Void = { _ in }) {
        guard item?.id != followed || pictures != followedPictures || shade != followedShade else { return }
        followed = item?.id
        followedPictures = pictures
        followedShade = shade
        task?.cancel()
        task = nil
        // Without a title, or without artwork, the pictures of the theme come back.
        if item == nil || !pictures, picture != nil { picture = nil }
        guard let item else { return }
        task = Task { @MainActor [weak self] in
            try? await Task.sleep(for: SelectionStage.dwell)
            guard !Task.isCancelled, self?.followed == item.id else { return }
            let info = await resolve(item)
            guard let self, !Task.isCancelled, self.followed == item.id else { return }
            // What the list knew, the banner shows already: only what the
            // source adds to it redraws the banner.
            if info != IPTVTitleInfo(item: item), self.infoItemID != item.id || self.info != info {
                self.infoItemID = item.id
                self.info = info
            }
            warm(item)
            guard pictures else { return }
            let bitmap = await SelectionBackdropComposer.picture(for: item, info: info, shade: shade)
            guard !Task.isCancelled, self.followed == item.id else { return }
            // A title without any picture shows the pictures of the theme:
            // never the picture of the title before it.
            let next = bitmap.map { Picture(itemID: item.id, bitmap: $0) }
            if self.picture != next { self.picture = next }
        }
    }
}

/// The picture behind the screen, and the title it belongs to.
@MainActor final class SelectionPicture: ObservableObject {
    @Published var frame = CGRect.zero
    private(set) var ink: SelectionInk?
    @Published fileprivate(set) var shown: SelectionStage.Picture? {
        didSet {
            ink = shown.flatMap { SelectionInk($0.bitmap.image) }
            #if FLUX_CATALOG_UI_TESTING
            SelectionStage.benchPictureID = shown?.itemID
            #endif
        }
    }
}

/// Hands the selected title to the stage when it changes. It draws nothing.
struct SelectionFollower: View {
    let item: IPTVItem?
    let stage: SelectionStage
    let pictures: Bool
    let resolve: @MainActor (IPTVItem) async -> IPTVTitleInfo
    var known: @MainActor (IPTVItem) -> IPTVTitleInfo? = { _ in nil }
    /// Once the selection rests, the background asking for its neighbours
    /// (chantier 3, David 7/12). It draws nothing either.
    var warm: @MainActor (IPTVItem) -> Void = { _ in }
    /// Read here rather than by the screen: a change of it redraws nothing
    /// but this, and composes the picture again (Réglages › Apparence).
    @FluxSetting(SelectionShade.storageKey) private var shade: SelectionShade = SelectionShade.defaultValue

    private struct Key: Equatable {
        let id: String?
        let pictures: Bool
        let shade: SelectionShade
    }

    var body: some View {
        Color.clear.frame(width: 0, height: 0)
            .allowsHitTesting(false).accessibilityHidden(true)
            .onChange(of: Key(id: item?.id, pictures: pictures, shade: shade), initial: true) { _, _ in
                stage.known = known
                stage.follow(item, pictures: pictures, shade: shade, resolve: resolve, warm: warm)
            }
    }
}

// MARK: - The picture behind the screen

/// Composes the picture behind a selected title once, off the main thread,
/// at the size of the screen: the wide picture of the title at the top
/// right, faded into the colour it leaves at its left and at its foot,
/// where the banner and the titles are read. A poster alone is spread over
/// the screen until only its colours remain. Shown as one still picture, it
/// costs the screen one layer, and the fade from a title to the next two:
/// what moves is the opacity of a picture, never a blur or a mask.
enum SelectionBackdropComposer {
    enum Style: String, Sendable { case wide, soft }

    /// The pictures composed last, each as large as the screen.
    static let cache: NSCache<NSString, FluxBitmap> = {
        let cache = NSCache<NSString, FluxBitmap>()
        // By what they weigh: back on a title seen a moment before, its
        // picture is there. Those of colours alone weigh little.
        cache.countLimit = 12
        cache.totalCostLimit = 40 * 1024 * 1024
        return cache
    }()

    /// Pixels across a composed picture, by what the chip affords, whatever
    /// preset is chosen (`FluxDeviceClass.pictureWidth`). A poster spread
    /// out is only colours: a quarter of the width holds them, and the
    /// screen enlarges it smoothly.
    static func width(_ style: Style) -> Int {
        let full = FluxGraphics.device.pictureWidth
        return style == .soft ? full / 4 : full
    }

    /// The wide picture of the title, or else its poster spread out.
    static func picture(for item: IPTVItem, info: IPTVTitleInfo, shade: SelectionShade) async -> FluxBitmap? {
        if let wide = info.backdropURL ?? item.backdropURL, let picture = await compose(wide, style: .wide, shade: shade) { return picture }
        guard !Task.isCancelled, let poster = item.logoURL else { return nil }
        return await compose(poster, style: .soft, shade: shade)
    }

    static func compose(_ url: URL, style: Style, shade: SelectionShade) async -> FluxBitmap? {
        let width = Self.width(style)
        let key = "\(style.rawValue)|\(shade.rawValue)|\(width)|\(url.absoluteString)" as NSString
        if let hit = cache.object(forKey: key) { return hit }
        // A picture already decoded serves as it is: the sleeve of the
        // catalogue holds the poster, and nothing is fetched twice.
        // One made small for a card would be spread over the screen.
        let largest = style == .wide ? width * 17 / 20 : 64
        let decoded = ArtworkLoader.anyCached(url, width: style == .wide ? largest * 4 / 5 : 0)
        // What the device kept serves where it is fine enough: the copy made
        // for a sleeve holds all the colours of a poster.
        let came = decoded == nil ? await ArtworkLoader.bytes(url, pixels: style == .wide ? largest : 512) : nil
        guard !Task.isCancelled, decoded != nil || came != nil else { return nil }
        let worker = Task.detached(priority: .utility) { () -> FluxBitmap? in
            guard !Task.isCancelled else { return nil }
            guard let source = decoded?.image ?? came.flatMap({ decode($0.data, maxPixels: largest) }) else {
                if let came, !Task.isCancelled { ArtworkLoader.undrawable(url, kept: came.kept) }
                return nil
            }
            // Drawn once, it stays on the device: the fifth title back, and
            // every title after a launch, asked its provider for it again.
            if let came, !came.kept {
                ArtworkLoader.keepDrawn(came.data, for: url, pixels: style == .wide ? largest : 512, drawn: style == .wide ? source : nil)
            }
            guard !Task.isCancelled, let image = draw(source, style: style, width: width, shade: shade) else { return nil }
            return FluxBitmap(image)
        }
        let bitmap = await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
        guard !Task.isCancelled, let bitmap else { return nil }
        cache.setObject(bitmap, forKey: key, cost: bitmap.image.bytesPerRow * bitmap.image.height)
        return bitmap
    }

    private static func decode(_ data: Data, maxPixels: Int) -> CGImage? {
        let sourceOptions = [kCGImageSourceShouldCache as String: false] as CFDictionary
        guard let source = CGImageSourceCreateWithData(data as CFData, sourceOptions) else { return nil }
        let options: [String: Any] = [kCGImageSourceCreateThumbnailFromImageAlways as String: true,
                                      kCGImageSourceCreateThumbnailWithTransform as String: true,
                                      kCGImageSourceShouldCacheImmediately as String: true,
                                      kCGImageSourceThumbnailMaxPixelSize as String: maxPixels]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }

    /// The picture as the screen shows it, opaque, in 16:9, darkened under
    /// what is read on it as `shade` asks.
    static func draw(_ source: CGImage, style: Style, width: Int, shade: SelectionShade) -> CGImage? {
        let height = width * 9 / 16
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                                      space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return nil }
        let w = CGFloat(width), h = CGFloat(height)
        let screen = CGRect(x: 0, y: 0, width: w, height: h)
        let mean = meanColour(source, space: space)
        // The colour the picture leaves: dark enough under white text when
        // the shade is strong, closer to the picture as it lightens.
        let keep = CGFloat(shade.tint)
        let tint = [mean[0] * keep + 0.012, mean[1] * keep + 0.012, mean[2] * keep + 0.016]
        func colour(_ components: [CGFloat], _ alpha: CGFloat) -> CGColor {
            CGColor(colorSpace: space, components: components + [alpha]) ?? CGColor(gray: 0, alpha: alpha)
        }
        let black: [CGFloat] = [0, 0, 0]
        context.setFillColor(colour(tint, 1))
        context.fill(screen)
        context.interpolationQuality = style == .wide ? .high : .medium
        switch style {
        case .wide:
            // Over seven tenths of the width, at the top right: in Core
            // Graphics the top of the screen is its highest y.
            let region = CGRect(x: w * 0.30, y: h * 0.16, width: w * 0.70, height: h * 0.84)
            context.saveGState()
            context.clip(to: region)
            context.draw(source, in: fill(source, region))
            context.restoreGState()
            // Faded into its colour at its left, whole where the text of
            // the banner ends, and at its foot.
            gradient(context, space, colour(tint, 1), colour(tint, 0),
                     from: CGPoint(x: region.minX, y: 0), to: CGPoint(x: region.minX + w * 0.36, y: 0))
            gradient(context, space, colour(tint, 1), colour(tint, 0),
                     from: CGPoint(x: 0, y: region.minY), to: CGPoint(x: 0, y: region.minY + h * 0.36))
        case .soft:
            // A poster blurred until only its colours stay: a few pixels of
            // it drawn at the size of the screen.
            if let tiny = shrink(source, across: 12, space: space) { context.draw(tiny, in: fill(tiny, screen)) }
            if shade.spread > 0 {
                context.setFillColor(colour(tint, CGFloat(shade.spread)))
                context.fill(screen)
            }
        }
        if shade.strength > 0 {
            // How bright the picture came out where the text of the banner and
            // the head of the screen stand, as an Apple TV lays them out: a sky
            // by day is darkened under them far more than a night.
            let behindText = brightness(context, CGRect(x: w * 0.29, y: h * 0.58, width: w * 0.39, height: h * 0.25))
            let behindHead = brightness(context, CGRect(x: w * 0.29, y: h * 0.84, width: w * 0.71, height: h * 0.13))
            let side = CGFloat(shade.side(brightness: Double(behindText)))
            let head = CGFloat(shade.head(brightness: Double(behindHead)))
            let foot = CGFloat(shade.foot)
            // The banner is read at the left, the head of the screen at its top,
            // the titles at its foot; the picture stays whole at the right.
            gradient(context, space, [colour(black, side), colour(black, side), colour(black, 0)], at: [0, CGFloat(shade.sideHold), 1],
                     from: .zero, to: CGPoint(x: w * 0.86, y: 0))
            gradient(context, space, [colour(black, head), colour(black, head), colour(black, 0)], at: [0, 0.54, 1],
                     from: CGPoint(x: 0, y: h), to: CGPoint(x: 0, y: h * 0.74))
            gradient(context, space, colour(black, foot), colour(black, 0),
                     from: .zero, to: CGPoint(x: 0, y: h * 0.48))
        }

        // Keep the controls legible at the edges. The banner chooses its ink
        // per letter, so leave more of its artwork visible. Darken blends
        // only channels brighter than the ink. Bake this into the cached image
        // once, so the fade needs no new layers. Keep in sync with .title-wall.
        context.setBlendMode(.darken)
        let ink: [CGFloat] = [18 / 255, 23 / 255, 32 / 255]
        gradient(context, space, [0.92, 0.92, 0].map { colour(ink, $0) }, at: [0, 0.175, 0.198],
                 from: .zero, to: CGPoint(x: w, y: 0))
        gradient(context, space, [0.89, 0.89, 0.12, 0.12, 0.70, 0.89, 0.89].map { colour(ink, $0) },
                 at: [0, 0.08, 0.135, 0.40, 0.57, 0.88, 1],
                 from: CGPoint(x: 0, y: h), to: .zero)
        return context.makeImage()
    }

    /// The brightness of what is drawn in `rect`, from 0 to 1, for white
    /// text over it: the mean of a few points, raised halfway to the
    /// brightest of them.
    private static func brightness(_ context: CGContext, _ rect: CGRect) -> CGFloat {
        guard let data = context.data else { return 0.5 }
        let bytes = data.assumingMemoryBound(to: UInt8.self)
        let width = context.width, height = context.height, row = context.bytesPerRow
        var sum: CGFloat = 0, brightest: CGFloat = 0, count: CGFloat = 0
        for across in 0..<12 {
            for down in 0..<6 {
                let x = Int(rect.minX + rect.width * (CGFloat(across) + 0.5) / 12)
                let y = Int(rect.minY + rect.height * (CGFloat(down) + 0.5) / 6)
                guard x >= 0, x < width, y >= 0, y < height else { continue }
                // The first row in memory is the top of the picture.
                let offset = (height - 1 - y) * row + x * 4
                let value = (0.2126 * CGFloat(bytes[offset]) + 0.7152 * CGFloat(bytes[offset + 1])
                    + 0.0722 * CGFloat(bytes[offset + 2])) / 255
                sum += value
                brightest = max(brightest, value)
                count += 1
            }
        }
        guard count > 0 else { return 0.5 }
        return (sum / count + brightest) / 2
    }

    /// The rectangle that fills `rect` with the picture, centred across and
    /// from the top: the faces of a picture are seldom at its foot.
    private static func fill(_ image: CGImage, _ rect: CGRect) -> CGRect {
        let iw = CGFloat(image.width), ih = CGFloat(image.height)
        guard iw > 0, ih > 0 else { return rect }
        let scale = max(rect.width / iw, rect.height / ih)
        let size = CGSize(width: iw * scale, height: ih * scale)
        return CGRect(x: rect.midX - size.width / 2, y: rect.maxY - size.height, width: size.width, height: size.height)
    }

    private static func gradient(_ context: CGContext, _ space: CGColorSpace, _ start: CGColor, _ end: CGColor,
                                 from: CGPoint, to: CGPoint) {
        gradient(context, space, [start, end], at: [0, 1], from: from, to: to)
    }

    private static func gradient(_ context: CGContext, _ space: CGColorSpace, _ colours: [CGColor], at locations: [CGFloat],
                                 from: CGPoint, to: CGPoint) {
        guard let gradient = CGGradient(colorsSpace: space, colors: colours as CFArray, locations: locations) else { return }
        context.drawLinearGradient(gradient, start: from, end: to, options: [])
    }

    /// The mean colour of a picture, from 0 to 1.
    private static func meanColour(_ image: CGImage, space: CGColorSpace) -> [CGFloat] {
        var pixels = [UInt8](repeating: 0, count: 8 * 8 * 4)
        let drawn: Bool = pixels.withUnsafeMutableBytes { buffer in
            guard let context = CGContext(data: buffer.baseAddress, width: 8, height: 8, bitsPerComponent: 8, bytesPerRow: 32,
                                          space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return false }
            context.interpolationQuality = .high
            context.draw(image, in: CGRect(x: 0, y: 0, width: 8, height: 8))
            return true
        }
        guard drawn else { return [0.08, 0.09, 0.11] }
        var sum: [CGFloat] = [0, 0, 0]
        for index in stride(from: 0, to: pixels.count, by: 4) {
            sum[0] += CGFloat(pixels[index]); sum[1] += CGFloat(pixels[index + 1]); sum[2] += CGFloat(pixels[index + 2])
        }
        return sum.map { $0 / (64 * 255) }
    }

    private static func shrink(_ image: CGImage, across: Int, space: CGColorSpace) -> CGImage? {
        let ratio = CGFloat(image.height) / CGFloat(max(1, image.width))
        let width = max(2, across), height = max(2, Int((CGFloat(across) * ratio).rounded()))
        guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                                      space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return nil }
        context.interpolationQuality = .high
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        return context.makeImage()
    }
}

/// The picture of the selected title behind the screen, over the pictures
/// of the theme, which come back when no title is selected. One layer, whose
/// picture is replaced under a fade that Core Animation plays by itself: the
/// app draws nothing while one picture fades into the next. Faded by
/// SwiftUI, ten pictures in a row cost an Apple TV in the simulator twice
/// the processor time of the 0.9.13 (bench of the 0.9.14).
struct SelectionBackdrop: View {
    @ObservedObject var picture: SelectionPicture
    /// Seconds of the fade; none when the motion is reduced.
    let fade: Double

    var body: some View {
        SelectionPictureLayer(image: picture.shown?.bitmap.image, fade: fade)
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { picture.frame = $0 }
            .ignoresSafeArea().allowsHitTesting(false).accessibilityHidden(true)
    }
}

#if os(macOS)
private struct SelectionPictureLayer: NSViewRepresentable {
    let image: CGImage?
    let fade: Double
    func makeNSView(context: Context) -> SelectionPictureView { SelectionPictureView() }
    func updateNSView(_ view: SelectionPictureView, context: Context) { view.show(image, fade: fade) }
}

/// A view that hosts its own layer: AppKit leaves its picture alone.
final class SelectionPictureView: NSView {
    private let picture = SelectionPictureView.pictureLayer()
    private var shown: CGImage?
    init() {
        super.init(frame: .zero)
        layer = picture
        wantsLayer = true
    }
    required init?(coder: NSCoder) { nil }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    func show(_ image: CGImage?, fade: Double) {
        guard image !== shown else { return }
        shown = image
        SelectionPictureView.replace(picture, with: image, fade: fade)
    }
}
#else
private struct SelectionPictureLayer: UIViewRepresentable {
    let image: CGImage?
    let fade: Double
    func makeUIView(context: Context) -> SelectionPictureView { SelectionPictureView() }
    func updateUIView(_ view: SelectionPictureView, context: Context) { view.show(image, fade: fade) }
}

final class SelectionPictureView: UIView {
    private var shown: CGImage?
    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        layer.contentsGravity = .resizeAspectFill
        layer.masksToBounds = true
    }
    required init?(coder: NSCoder) { nil }
    func show(_ image: CGImage?, fade: Double) {
        guard image !== shown else { return }
        shown = image
        SelectionPictureView.replace(layer, with: image, fade: fade)
    }
}
#endif

extension SelectionPictureView {
    fileprivate static func pictureLayer() -> CALayer {
        let layer = CALayer()
        layer.contentsGravity = .resizeAspectFill
        layer.masksToBounds = true
        return layer
    }

    /// The picture of the layer replaced, faded into the next by Core
    /// Animation alone, or at once.
    fileprivate static func replace(_ layer: CALayer, with image: CGImage?, fade: Double) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        if fade > 0 {
            let transition = CATransition()
            transition.type = .fade
            transition.duration = fade
            transition.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
            layer.add(transition, forKey: "picture")
        }
        layer.contents = image
        CATransaction.commit()
    }
}

#if FLUX_CATALOG_UI_TESTING
/// The title whose picture stands behind the screen, for a flow: the
/// pictures themselves are hidden from accessibility.
struct SelectionStageProbe: View {
    @ObservedObject var picture: SelectionPicture
    var body: some View {
        Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
            .accessibilityElement().accessibilityLabel("Fond de la sélection")
            .accessibilityIdentifier("flux-selection-backdrop")
            .accessibilityValue(picture.shown?.itemID ?? "none")
    }
}
#endif

// The picture is already composed in sRGB. Hold its bytes once per selection,
// then look up only the cells occupied by glyphs, including after a resize.
struct SelectionInk {
    private let bytes: CFData
    private let width, height, stride: Int
    init?(_ image: CGImage) {
        guard image.bitsPerPixel == 32, let data = image.dataProvider?.data else { return nil }
        bytes = data
        width = image.width
        height = image.height
        stride = image.bytesPerRow
    }
    private static let linear = (0...255).map { component -> Double in
        let c = Double(component) / 255
        return c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4)
    }

    /// The same centre crop as SelectionPictureView.resizeAspectFill.
    func darkLetter(in box: CGRect, wall: CGRect) -> Bool {
        guard !wall.isEmpty, let pixels = CFDataGetBytePtr(bytes) else { return false }
        let scale = min(CGFloat(width) / wall.width, CGFloat(height) / wall.height)
        let x = (box.midX - wall.midX) * scale + CGFloat(width) / 2
        let y = (box.midY - wall.midY) * scale + CGFloat(height) / 2
        let dx = box.width * scale * 0.27, dy = box.height * scale * 0.24
        func luma(_ x: CGFloat, _ y: CGFloat) -> Double {
            let i = min(height - 1, max(0, Int(y))) * stride + min(width - 1, max(0, Int(x))) * 4
            return 0.2126 * Self.linear[Int(pixels[i])] + 0.7152 * Self.linear[Int(pixels[i+1])]
                + 0.0722 * Self.linear[Int(pixels[i+2])]
        }
        let average = (luma(x-dx, y-dy) + luma(x+dx, y-dy) + luma(x-dx, y+dy) + luma(x+dx, y+dy) + 2*luma(x, y)) / 6
        // At this luminance pure black and white give the same contrast ratio.
        return average > 0.179
    }
}

#if os(macOS)
private typealias BannerFont = NSFont
#else
private typealias BannerFont = UIFont
#endif

// The layout knows exactly where each glyph ended up after line wrapping,
// ligatures, bidirectional shaping, tightening and truncation. Batch adjacent
// glyphs of the same colour into one draw call.
@available(macOS 15.0, tvOS 18.0, *)
private struct SelectionRenderer: TextRenderer {
    let ink: SelectionInk?
    let origin: CGPoint
    let wall: CGRect

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        var black = context
        black.addFilter(.colorMultiply(.black))
        for line in layout {
            for run in line {
                guard let ink, !wall.isEmpty else { context.draw(run); continue }
                var start = run.startIndex
                var dark = false
                for index in run.indices {
                    let bounds = run[index].typographicBounds.rect.offsetBy(dx: origin.x, dy: origin.y)
                    let next = ink.darkLetter(in: bounds, wall: wall)
                    if next != dark {
                        if index > start { (dark ? black : context).draw(run[start..<index]) }
                        start = index
                        dark = next
                    }
                }
                if start < run.endIndex { (dark ? black : context).draw(run[start..<run.endIndex]) }
            }
        }
    }
}

/// One native Text retains its normal wrapping, accessibility and line limits.
private struct SelectionLabel: View {
    @ObservedObject var picture: SelectionPicture
    let value: String
    let size: CGFloat
    var weight: Font.Weight = .regular
    var tracking: CGFloat = 0
    var shrink = false
    var fallback: Color = .white
    @State private var rect = CGRect.zero

    var body: some View {
        Group {
            if #available(macOS 15.0, tvOS 18.0, *) {
                Text(verbatim: value).foregroundStyle(picture.ink == nil ? fallback : .white)
                    .textRenderer(SelectionRenderer(ink: picture.ink, origin: rect.origin, wall: picture.frame))
            } else {
                // Older systems expose line offsets through Core Text.
                Text(coloured())
            }
        }
        .font(.system(size: size, weight: weight)).tracking(tracking)
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { rect = $0 }
    }

    private func coloured() -> AttributedString {
        var result = AttributedString(value)
        result.foregroundColor = fallback
        guard !value.isEmpty, !rect.isEmpty, !picture.frame.isEmpty, let ink = picture.ink else { return result }
        let face: BannerFont.Weight = weight == .bold ? .bold : weight == .semibold ? .semibold : weight == .medium ? .medium : .regular
        let font = BannerFont.systemFont(ofSize: size, weight: face)
        let source = NSAttributedString(string: value, attributes: [.font: font, .kern: tracking])
        let setter = CTTypesetterCreateWithAttributedString(source)
        let lineHeight = ceil(font.ascender - font.descender + font.leading)
        var start = 0, index = result.startIndex, top = rect.minY
        result.foregroundColor = .white
        while start < source.length && top < rect.maxY {
            let count = shrink ? source.length : CTTypesetterSuggestLineBreak(setter, start, rect.width + 0.5)
            guard count > 0 else { break }
            let line = CTTypesetterCreateLine(setter, CFRange(location: start, length: count))
            let width = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
            let scale = shrink ? min(1, max(0.55, rect.width / max(1, width))) : 1
            let h = min(rect.height, lineHeight)
            var cursor = start
            while cursor < start + count && index < result.endIndex {
                let next = result.characters.index(after: index)
                let end = cursor + result.characters[index].utf16.count
                let a = CTLineGetOffsetForStringIndex(line, cursor, nil)
                let b = CTLineGetOffsetForStringIndex(line, end, nil)
                let cell = CGRect(x: rect.minX + min(a,b) * scale, y: top, width: abs(b-a) * scale, height: h)
                if ink.darkLetter(in: cell, wall: picture.frame) { result[index..<next].foregroundColor = .black }
                cursor = end
                index = next
            }
            start = cursor
            top += lineHeight
            if shrink { break }
        }
        return result
    }
}

// MARK: - The banner

/// The name of the selected title and what is known of it, above the
/// catalogue, as Plex shows it: its category, its name, its year, length,
/// genres and rating, three lines of its story or more, and who made it.
/// The catalogue keeps this compact preview above its continuous grid. The
/// detailed title sheet contains the full synopsis. The preview follows the
/// selection immediately; provider details arrive once that selection rests.
struct SelectionBanner: View {
    let item: IPTVItem?
    /// What the banner says before a title is selected.
    let placeholder: (title: String, line: String)
    @ObservedObject var stage: SelectionStage
    let favorite: Bool
    let accent: Color
    /// Lines of the story: as many as the height of the banner holds.
    let storyLines: Int
    /// How wide the text runs, leaving artwork visible on the right.
    let textWidth: CGFloat
    /// The story unfolded: the text stands at the foot of the banner, right
    /// above the sleeves, and the picture of the title fills what it leaves
    /// above it, as the heroes of the Apple TV app do.
    var low = false
    /// The selected page of an unfolded story. Its controls stand in the
    /// top band so they remain reachable above the expanded banner.
    var storyPage = 0
    var paginationChanged: (_ itemID: String?, _ count: Int) -> Void = { _, _ in }

    // The heights of its lines, in the points of a television: the banner
    // leaves two whole rows of sleeves beneath it (0.9.17, "compacte le
    // haut limite"), so its name is drawn at 40 points and its story at
    // the size of a callout.
    private static var gap: CGFloat { Desk.tv(6) }
    private static var nameSize: CGFloat { Desk.tv(40) }
    private static var storyLine: CGFloat { Desk.tv(22 * 1.2) }
    /// Its group, its name, its facts and who made it, with the gaps
    /// between its five lines.
    private static var fixedHeight: CGFloat {
        Desk.tv(18 * 1.2) + nameSize * 1.2 + Desk.tv(22 * 1.2 + 6) + Desk.tv(19 * 1.2) + 4 * gap
    }
    /// The height of the banner with that many lines of its story.
    static func height(storyLines: Int) -> CGFloat { fixedHeight + CGFloat(storyLines) * storyLine }
    /// The lines of the story that a banner of that height holds: three at
    /// least, as many as it holds when the story is unfolded.
    static func storyLines(height: CGFloat) -> Int {
        max(3, min(16, Int(((height - fixedHeight) / storyLine + 0.01).rounded(.down))))
    }

    private struct Pagination: Equatable {
        let itemID: String?
        let count: Int
    }
    private struct Reading: Equatable {
        let text: String
        let width: CGFloat
        let height: CGFloat
        let fontSize: CGFloat
    }
    @MainActor private static var lastReading: (key: Reading, pages: [String])?

    /// The same system font and width as the rendered story. Measuring the
    /// pages prevents an expanded banner from silently cutting off a long
    /// synopsis at its former sixteen-line limit.
    @MainActor private static func pages(_ text: String, width: CGFloat, lines: Int) -> [String] {
        #if os(macOS)
        let font = NSFont.systemFont(ofSize: Desk.tv(22))
        #else
        let font = UIFont.systemFont(ofSize: Desk.tv(22))
        #endif
        let key = Reading(text: text, width: max(font.pointSize * 2, width - Desk.tv(4)),
                          height: max(Self.storyLine, CGFloat(max(1, lines)) * Self.storyLine - Desk.tv(2)),
                          fontSize: font.pointSize)
        if let cached = lastReading, cached.key == key { return cached.pages }
        let pages = SynopsisPages.fitting(text) { candidate in
            let rect = (candidate as NSString).boundingRect(with: CGSize(width: key.width, height: .greatestFiniteMagnitude),
                                                           options: [.usesLineFragmentOrigin, .usesFontLeading],
                                                           attributes: [.font: font], context: nil)
            return ceil(rect.height) <= key.height
        }
        lastReading = (key, pages)
        return pages
    }

    private var story: String? {
        item.flatMap { TitleFacts.clean(stage.info(for: $0).details.synopsis) }
    }
    private var visiblePages: [String] {
        let story = self.story
        guard low, let story else { return [story ?? ""] }
        return Self.pages(story, width: textWidth, lines: storyLines)
    }

    var body: some View {
        let pages = visiblePages
        let page = max(0, min(storyPage, pages.count - 1))
        let renderedStory = story
        VStack(alignment: .leading, spacing: Self.gap) {
            if let item {
                let details = stage.info(for: item).details
                // A title without a category has « Sans catégorie », a key.
                SelectionLabel(picture: stage.backdrop, value: InterfaceLanguage.text(item.group).uppercased(),
                               size: labelSize(18), weight: .semibold, tracking: 1.6, fallback: accent).lineLimit(1)
                SelectionLabel(picture: stage.backdrop, value: item.name, size: Self.nameSize, weight: .bold, shrink: true)
                    .lineLimit(1).minimumScaleFactor(0.55)
                facts(details)
                if let story = renderedStory {
                    SelectionLabel(picture: stage.backdrop, value: low ? pages[page] : story, size: labelSize(22))
                        .lineLimit(low ? nil : storyLines).fixedSize(horizontal: false, vertical: true)
                        .accessibilityIdentifier("selection-banner-story")
                        .accessibilityLabel(low ? "Résumé, page \(page + 1) sur \(pages.count)" : "Résumé")
                        .accessibilityValue(low ? pages[page] : story)
                }
                if let credits = credits(details) {
                    SelectionLabel(picture: stage.backdrop, value: credits, size: labelSize(19)).lineLimit(1)
                }
            } else {
                Text(LocalizedStringKey(placeholder.title)).font(.system(size: Self.nameSize, weight: .bold)).lineLimit(1).minimumScaleFactor(0.55)
                Text(LocalizedStringKey(placeholder.line)).font(Desk.font(.callout)).foregroundStyle(.white.opacity(0.72)).lineLimit(2)
            }
        }
        .frame(maxWidth: textWidth, alignment: .leading)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: low ? .bottomLeading : .topLeading)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(item.map { Text(verbatim: $0.name) } ?? Text(LocalizedStringKey(placeholder.title)))
        .accessibilityIdentifier("selection-banner")
        #if os(tvOS) && FLUX_CATALOG_UI_TESTING
        .background {
            if let story = renderedStory {
                TVCatalogSynopsisProbe(identifier: "selection-banner-story", text: low ? pages[page] : story,
                                       page: page, count: pages.count).allowsHitTesting(false)
            }
        }
        #endif
        .onChange(of: Pagination(itemID: item?.id, count: pages.count), initial: true) { _, next in
            paginationChanged(next.itemID, next.count)
        }
    }

    private func labelSize(_ points: CGFloat) -> CGFloat { Desk.tv(points) * DeskTextScale.shared.value }

    /// Year, length, genres, rating and the star of a favourite, on one line.
    private func facts(_ details: IPTVDetails) -> some View {
        let plain = [TitleFacts.year(details.year), TitleFacts.duration(details.duration),
                     TitleFacts.genres(details.genre, limit: 3).joined(separator: ", ")]
            .compactMap { $0 }.filter { !$0.isEmpty }
        return HStack(spacing: Desk.tv(14)) {
            if !plain.isEmpty {
                SelectionLabel(picture: stage.backdrop, value: plain.joined(separator: "  ·  "),
                               size: labelSize(22), weight: .medium).lineLimit(1)
            }
            // The star stays the mark of a favourite, as on the sleeves.
            if let rating = TitleFacts.rating(details.rating) {
                Text("Note \(rating)")
                    .padding(.horizontal, Desk.tv(10)).padding(.vertical, Desk.tv(3))
                    .background(.black.opacity(0.65), in: Capsule())
            }
            if favorite { Image(systemName: "star.fill").foregroundStyle(.yellow).accessibilityLabel("Favori") }
        }
        .font(Desk.font(.callout, .medium)).foregroundStyle(.white)
    }

    private func credits(_ details: IPTVDetails) -> String? {
        var parts: [String] = []
        let cast = TitleFacts.people(details.cast)
        if !cast.isEmpty { parts.append(InterfaceLanguage.format("Avec %@", cast.joined(separator: ", "))) }
        let direction = TitleFacts.people(details.director, limit: 2)
        if !direction.isEmpty { parts.append(InterfaceLanguage.text("Réalisation :") + " " + direction.joined(separator: ", ")) }
        return parts.isEmpty ? nil : parts.joined(separator: "   ·   ")
    }
}
