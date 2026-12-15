import SwiftUI
#if os(tvOS)
import UIKit
#endif

/// A lazy stack can locate a strip before its cells exist. Keeping strip IDs
/// separate from item IDs lets a remote restore any title without registering
/// every cover in a large provider catalogue with SwiftUI's focus system.
struct FluxCatalogStripID: Hashable {
    let axis: CatalogScrollAxis
    let number: Int

    init(index: Int, axis: CatalogScrollAxis, columns: Int, horizontalRows: Int) {
        self.axis = axis
        number = max(0, index) / max(1, axis == .vertical ? columns : horizontalRows)
    }

    init(number: Int, axis: CatalogScrollAxis) {
        self.axis = axis
        self.number = number
    }
}

/// Vertical strips are rows, read left to right. Horizontal strips are columns,
/// read top to bottom. Only the cells of the mounted strips are constructed;
/// `CatalogItems` continues sharing its immutable catalogue storage.
///
/// A strip carries the half of a gap on both sides of it, so that a frame of
/// whole strips shows nothing of the next one, and a strip brought into the
/// frame stands there as the others do.
struct FluxContinuousCatalogGrid<Cell: View>: View {
    let items: CatalogItems
    let axis: CatalogScrollAxis
    let columns: Int
    let horizontalRows: Int
    let cellWidth: CGFloat
    let columnSpacing: CGFloat
    let rowSpacing: CGFloat
    /// What the pictures of its cells are decoded for.
    let artwork: ArtworkLoader.Size
    let cell: (IPTVItem) -> Cell
    @Environment(\.fluxArtwork) private var artworkEnabled

    init(items: CatalogItems, axis: CatalogScrollAxis, columns: Int, horizontalRows: Int,
         cellWidth: CGFloat, columnSpacing: CGFloat, rowSpacing: CGFloat, artwork: ArtworkLoader.Size = .sleeve,
         @ViewBuilder cell: @escaping (IPTVItem) -> Cell) {
        self.items = items; self.axis = axis; self.columns = columns
        self.horizontalRows = horizontalRows; self.cellWidth = cellWidth
        self.columnSpacing = columnSpacing; self.rowSpacing = rowSpacing; self.artwork = artwork; self.cell = cell
    }

    private var span: Int { max(1, axis == .vertical ? columns : horizontalRows) }
    private var stripCount: Int { items.isEmpty ? 0 : 1 + (items.count - 1) / span }

    @ViewBuilder var body: some View {
        if axis == .vertical {
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(0..<stripCount, id: \.self) { strip in
                    HStack(alignment: .top, spacing: columnSpacing) {
                        cells(in: strip)
                    }
                    .padding(.vertical, rowSpacing / 2)
                    .id(stripID(strip))
                    .onAppear { prepare(around: strip) }
                }
            }
        } else {
            LazyHStack(alignment: .top, spacing: 0) {
                ForEach(0..<stripCount, id: \.self) { strip in
                    VStack(alignment: .leading, spacing: rowSpacing) {
                        cells(in: strip)
                    }
                    .padding(.horizontal, columnSpacing / 2)
                    .id(stripID(strip))
                    .onAppear { prepare(around: strip) }
                }
            }
        }
    }

    private func stripID(_ number: Int) -> FluxCatalogStripID {
        FluxCatalogStripID(index: number * span, axis: axis, columns: columns, horizontalRows: horizontalRows)
    }

    /// The pictures of the strips next to one that has come on the screen.
    private func prepare(around strip: Int) {
        guard artworkEnabled else { return }
        ArtworkAhead.prepare(size: artwork) { [items, span] in
            var urls: [URL] = []
            var seen = Set<String>()
            for offset in [1, 2, -1, -2] {
                let first = (strip + offset) * span
                guard first >= 0, first < items.count else { continue }
                for index in first..<min(items.count, first + span) {
                    if let url = items[index].logoURL, seen.insert(url.absoluteString).inserted {
                        urls.append(url)
                    }
                }
            }
            return urls
        }
    }

    private func cells(in strip: Int) -> some View {
        let first = strip * span
        return ForEach(0..<min(span, items.count - first), id: \.self) { offset in
            let item = items[first + offset]
            cell(item).frame(width: max(1, cellWidth)).id(item.id)
        }
    }
}

#if os(tvOS)
/// The remote moves the focus, and the system the list: it brings the title
/// reached to a distance of the edge, between two rows. The list comes to
/// rest on whole ones (`CatalogRowRest`).
private struct FluxStripRest: ScrollTargetBehavior {
    let pitch: CGFloat
    let axis: CatalogScrollAxis

    func updateTarget(_ target: inout ScrollTarget, context: TargetContext) {
        let from = context.originalTarget.rect
        if axis == .vertical {
            target.rect.origin.y = rest(target.rect.minY, from: from.minY, frame: context.containerSize.height, length: context.contentSize.height)
        } else {
            target.rect.origin.x = rest(target.rect.minX, from: from.minX, frame: context.containerSize.width, length: context.contentSize.width)
        }
    }

    private func rest(_ proposed: CGFloat, from current: CGFloat, frame: CGFloat, length: CGFloat) -> CGFloat {
        CGFloat(CatalogRowRest.offset(proposed: Double(proposed), from: Double(current), pitch: Double(pitch),
                                      frame: Double(frame), length: Double(length), ahead: axis == .horizontal))
    }
}
#endif

#if os(tvOS)
/// The list of strips that the screen shows, as the system scrolls it.
@MainActor final class FluxStripList {
    weak var view: UIScrollView?
    var pitch: CGFloat = 0
    /// What of the frame stands out of sight on both sides of the strips.
    var bleed: CGFloat = 0
    var axis = CatalogScrollAxis.vertical

    private var known: UIScrollView? {
        guard pitch > 0, let view, view.window != nil else { return nil }
        return view
    }
    /// The place the list can show: its bounds less what the insets keep out
    /// of sight, the same measure `ScrollTargetBehavior` rests on
    /// (`context.containerSize`). With the bounds alone, `reveal` stopped a
    /// whole inset short of the rest the system had reached (616 instead of
    /// 641, measured on the simulator).
    private var frame: CGFloat {
        guard let view = known else { return 0 }
        let inset = view.adjustedContentInset
        return max(0, axis == .vertical
            ? view.bounds.height - inset.top - inset.bottom
            : view.bounds.width - inset.left - inset.right)
    }

    /// Whether the frame stands `strip` wholly inside the visible place.
    /// A rest that cuts the card is the defect the settle corrects; a rest
    /// that stands the card whole is left alone, whatever its offset — on
    /// the channel list (0.9.58, measured), correcting a whole rest broke
    /// the quiet moves of the walk and cost more than it saved. Past the end
    /// of the list none does: opened while its frame was shorter, it kept its
    /// place when the frame grew back, over an empty half.
    func standsWhole(_ strip: Int) -> Bool {
        guard let view = known else { return true }
        let vertical = axis == .vertical
        let inset = vertical ? view.adjustedContentInset.top : view.adjustedContentInset.left
        let offset = (vertical ? view.contentOffset.y : view.contentOffset.x) + inset
        let length = vertical ? view.contentSize.height : view.contentSize.width
        guard offset <= max(0, length - frame) + 0.5 else { return false }
        let start = CGFloat(strip) * pitch
        return offset <= start + 0.5 && offset + frame >= start + pitch + 2 * bleed - 0.5
    }

    /// Whether the list is on the screen, and `strip` whole in it.
    func shows(_ strip: Int) -> Bool { known != nil && standsWhole(strip) }

    /// Where of the frame `strip` stands when the list opens on it.
    func anchor(strip: Int, shown: Int) -> CGFloat {
        CGFloat(CatalogRowRest.anchor(row: strip, rows: shown, pitch: Double(known == nil ? 0 : pitch),
                                      frame: Double(frame), bleed: Double(bleed)))
    }

    /// Moves the list no further than it takes to see `strip`, whole strips
    /// in its frame. False where the list is not on the screen yet. The
    /// settled correction after a native focus animation asks for no
    /// animation of its own: it only puts back what the system left between
    /// two strips.
    func reveal(_ strip: Int, shown: Int, animated: Bool = true) -> Bool {
        guard let view = known else { return false }
        let vertical = axis == .vertical
        let inset = vertical ? view.adjustedContentInset.top : view.adjustedContentInset.left
        let offset = (vertical ? view.contentOffset.y : view.contentOffset.x) + inset
        let length = vertical ? view.contentSize.height : view.contentSize.width
        let end = max(0, length - frame)
        let from = min(Int((offset / pitch).rounded()), Int((end / pitch + 0.001).rounded(.down)))
        let first = CatalogRowRest.first(showing: strip, from: from, rows: shown)
        let wanted = min(max(0, CGFloat(first) * pitch), end)
        guard abs(wanted - offset) > 0.5 else { return true }
        var target = view.contentOffset
        if vertical { target.y = wanted - inset } else { target.x = wanted - inset }
        view.setContentOffset(target, animated: animated && !UIAccessibility.isReduceMotionEnabled)
        return true
    }
}

/// Tells which scroll view of the system holds the strips.
private struct FluxStripFinder: UIViewRepresentable {
    let list: FluxStripList
    let pitch: CGFloat
    let bleed: CGFloat
    let axis: CatalogScrollAxis

    func makeUIView(context: Context) -> Finder { Finder(list: list) }
    func updateUIView(_ view: Finder, context: Context) {
        list.pitch = pitch; list.bleed = bleed; list.axis = axis
        view.find()
    }

    final class Finder: UIView {
        private let list: FluxStripList
        init(list: FluxStripList) {
            self.list = list
            super.init(frame: .zero)
            isUserInteractionEnabled = false
        }
        required init?(coder: NSCoder) { nil }
        override func didMoveToWindow() { super.didMoveToWindow(); find() }
        func find() {
            guard window != nil else { return }
            var above = superview
            while let view = above, !(view is UIScrollView) { above = view.superview }
            list.view = above as? UIScrollView
        }
    }
}
#endif

extension View {
    /// A list of strips `pitch` apart, in a frame that holds whole ones. A
    /// Mac scrolls freely under two fingers; its keys move by whole strips.
    @ViewBuilder func fluxRestsOnStrips(_ pitch: CGFloat, axis: CatalogScrollAxis) -> some View {
        #if os(tvOS)
        scrollTargetBehavior(FluxStripRest(pitch: pitch, axis: axis))
        #else
        self
        #endif
    }

    /// The strips of a list, in its scroll view: what moves it knows where
    /// they stand.
    @ViewBuilder func fluxStrips(_ handles: FluxScrollHandles, pitch: CGFloat, bleed: CGFloat, axis: CatalogScrollAxis) -> some View {
        #if os(tvOS)
        background(FluxStripFinder(list: handles.strips, pitch: pitch, bleed: bleed, axis: axis).accessibilityHidden(true))
        #else
        self
        #endif
    }

    /// A list whose frame goes out of sight by `bleed` at both ends of its
    /// axis. A lazy list builds the strips its frame reaches: the one right
    /// outside of what is seen is there, and the remote goes to it.
    func fluxBleeds(_ bleed: CGFloat, axis: CatalogScrollAxis) -> some View {
        padding(axis == .vertical ? .vertical : .horizontal, -bleed).clipped()
    }
}
