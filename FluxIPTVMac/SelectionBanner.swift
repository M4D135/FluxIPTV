import SwiftUI
import ImageIO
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
        return IPTVTitleInfo(item: item)
    }

    /// Follows the selected title, or none. `pictures`: whether the screen
    /// shows the artwork of its titles at all; `shade`: how dark its picture
    /// is made, which composes it again when it changes.
    func follow(_ item: IPTVItem?, pictures: Bool, shade: SelectionShade,
                resolve: @escaping @MainActor (IPTVItem) async -> IPTVTitleInfo) {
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
    @Published fileprivate(set) var shown: SelectionStage.Picture? {
        didSet {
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
    /// Read here rather than by the screen: a change of it redraws nothing
    /// but this, and composes the picture again (Réglages › Apparence).
    @AppStorage(SelectionShade.storageKey) private var shade: SelectionShade = SelectionShade.defaultValue

    private struct Key: Equatable {
        let id: String?
        let pictures: Bool
        let shade: SelectionShade
    }

    var body: some View {
        Color.clear.frame(width: 0, height: 0)
            .allowsHitTesting(false).accessibilityHidden(true)
            .onChange(of: Key(id: item?.id, pictures: pictures, shade: shade), initial: true) { _, _ in
                stage.follow(item, pictures: pictures, shade: shade, resolve: resolve)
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
        cache.countLimit = 4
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
        let decoded = ArtworkLoader.anyCached(url)
        let data = decoded == nil ? await ArtworkLoader.bytes(url) : nil
        guard !Task.isCancelled, decoded != nil || data != nil else { return nil }
        let worker = Task.detached(priority: .utility) { () -> FluxBitmap? in
            guard !Task.isCancelled else { return nil }
            let largest = style == .wide ? width * 17 / 20 : 64
            guard let source = decoded?.image ?? data.flatMap({ decode($0, maxPixels: largest) }),
                  !Task.isCancelled, let image = draw(source, style: style, width: width, shade: shade) else { return nil }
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
        // How bright the picture came out where the text of the banner and
        // the head of the screen stand, as an Apple TV lays them out: a sky
        // by day is darkened under them far more than a night.
        // Without any shade, nothing is measured nor laid.
        guard shade.strength > 0 else { return context.makeImage() }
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

// MARK: - The banner

/// A compact preview of the selected title. Provider details arrive once the selection rests.
struct SelectionBanner: View {
    let item: IPTVItem?
    /// What the banner says before a title is selected.
    let placeholder: (title: String, line: String)
    @ObservedObject var stage: SelectionStage
    let favorite: Bool
    let accent: Color
    /// Lines of the story: as many as the height of the banner holds.
    let storyLines: Int
    /// How wide the text runs: the picture behind shows at its right, as
    /// on Plex, and white text keeps off its brightest part.
    let textWidth: CGFloat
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
    /// Number of synopsis lines that fit within the allotted preview height.
    static func storyLines(height: CGFloat) -> Int {
        max(3, min(16, Int(((height - fixedHeight) / storyLine + 0.01).rounded(.down))))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Self.gap) {
            if let item {
                let details = stage.info(for: item).details
                Text(item.group.uppercased())
                    .font(Desk.font(.caption2, .semibold)).tracking(1.6).foregroundStyle(accent).lineLimit(1)
                Text(item.name)
                    .font(.system(size: Self.nameSize, weight: .bold)).lineLimit(1).minimumScaleFactor(0.55)
                facts(details)
                if let story = TitleFacts.clean(details.synopsis) {
                    Text(story).font(Desk.font(.callout)).foregroundStyle(.white.opacity(0.9))
                        .lineLimit(storyLines).fixedSize(horizontal: false, vertical: true)
                        .accessibilityIdentifier("selection-banner-story")
                        .accessibilityLabel("Résumé")
                        .accessibilityValue(story)
                }
                if let credits = credits(details) {
                    Text(credits).font(Desk.font(.caption)).foregroundStyle(.white.opacity(0.72)).lineLimit(1)
                }
            } else {
                Text(placeholder.title).font(.system(size: Self.nameSize, weight: .bold)).lineLimit(1).minimumScaleFactor(0.55)
                Text(placeholder.line).font(Desk.font(.callout)).foregroundStyle(.white.opacity(0.72)).lineLimit(2)
            }
        }
        .frame(maxWidth: textWidth, alignment: .leading)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(item?.name ?? placeholder.title)
        .accessibilityIdentifier("selection-banner")
    }

    /// Year, length, genres, rating and the star of a favourite, on one line.
    private func facts(_ details: IPTVDetails) -> some View {
        let plain = [TitleFacts.year(details.year), TitleFacts.duration(details.duration),
                     TitleFacts.genres(details.genre, limit: 3).joined(separator: ", ")]
            .compactMap { $0 }.filter { !$0.isEmpty }
        return HStack(spacing: Desk.tv(14)) {
            if !plain.isEmpty { Text(plain.joined(separator: "  ·  ")).lineLimit(1) }
            // The star stays the mark of a favourite, as on the sleeves.
            if let rating = TitleFacts.rating(details.rating) {
                Text("Note \(rating)")
                    .padding(.horizontal, Desk.tv(10)).padding(.vertical, Desk.tv(3))
                    .background(.white.opacity(0.14), in: Capsule())
            }
            if favorite { Image(systemName: "star.fill").foregroundStyle(.yellow).accessibilityLabel("Favori") }
        }
        .font(Desk.font(.callout, .medium)).foregroundStyle(.white.opacity(0.84))
    }

    private func credits(_ details: IPTVDetails) -> String? {
        var parts: [String] = []
        let cast = TitleFacts.people(details.cast)
        if !cast.isEmpty { parts.append("Avec " + cast.joined(separator: ", ")) }
        let direction = TitleFacts.people(details.director, limit: 2)
        if !direction.isEmpty { parts.append("Réalisation : " + direction.joined(separator: ", ")) }
        return parts.isEmpty ? nil : parts.joined(separator: "   ·   ")
    }
}

// MARK: - Continuous catalogue grid

/// Scroll destination for one row or column, including strips not mounted yet.
struct FluxCatalogStripID: Hashable {
    let index: Int
}

struct FluxContinuousCatalogGrid<Cell: View>: View {
    let items: CatalogItems
    let horizontal: Bool
    let lanes: Int
    let cellWidth: CGFloat
    let columnGap: CGFloat
    let rowGap: CGFloat
    @ViewBuilder let cell: (IPTVItem) -> Cell

    var body: some View {
        let lanes = max(1, lanes)
        let count = items.isEmpty ? 0 : (items.count - 1) / lanes + 1
        let strips = (0..<count).lazy.map(FluxCatalogStripID.init(index:))
        if horizontal {
            LazyHStack(alignment: .top, spacing: columnGap) {
                ForEach(strips, id: \.self) { strip in
                    VStack(alignment: .leading, spacing: rowGap) { cells(in: strip, lanes: lanes) }
                }
            }
        } else {
            LazyVStack(alignment: .leading, spacing: rowGap) {
                ForEach(strips, id: \.self) { strip in
                    HStack(alignment: .top, spacing: columnGap) { cells(in: strip, lanes: lanes) }
                }
            }
        }
    }

    private func cells(in strip: FluxCatalogStripID, lanes: Int) -> some View {
        let first = strip.index * lanes
        let last = first + min(lanes, items.count - first)
        return ForEach(items[first..<last]) { item in
            cell(item).frame(width: cellWidth, alignment: .leading)
        }
    }
}
