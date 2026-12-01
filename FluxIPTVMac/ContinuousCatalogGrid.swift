import SwiftUI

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
}

/// Vertical strips are rows, read left to right. Horizontal strips are columns,
/// read top to bottom. Only the cells of the mounted strips are constructed;
/// `CatalogItems` continues sharing its immutable catalogue storage.
struct FluxContinuousCatalogGrid<Cell: View>: View {
    let items: CatalogItems
    let axis: CatalogScrollAxis
    let columns: Int
    let horizontalRows: Int
    let cellWidth: CGFloat
    let columnSpacing: CGFloat
    let rowSpacing: CGFloat
    let cell: (IPTVItem) -> Cell

    init(items: CatalogItems, axis: CatalogScrollAxis, columns: Int, horizontalRows: Int,
         cellWidth: CGFloat, columnSpacing: CGFloat, rowSpacing: CGFloat,
         @ViewBuilder cell: @escaping (IPTVItem) -> Cell) {
        self.items = items; self.axis = axis; self.columns = columns
        self.horizontalRows = horizontalRows; self.cellWidth = cellWidth
        self.columnSpacing = columnSpacing; self.rowSpacing = rowSpacing; self.cell = cell
    }

    private var span: Int { max(1, axis == .vertical ? columns : horizontalRows) }
    private var stripCount: Int { items.isEmpty ? 0 : 1 + (items.count - 1) / span }

    @ViewBuilder var body: some View {
        if axis == .vertical {
            LazyVStack(alignment: .leading, spacing: rowSpacing) {
                ForEach(0..<stripCount, id: \.self) { strip in
                    HStack(alignment: .top, spacing: columnSpacing) {
                        cells(in: strip)
                    }
                    .id(stripID(strip))
                }
            }
        } else {
            LazyHStack(alignment: .top, spacing: columnSpacing) {
                ForEach(0..<stripCount, id: \.self) { strip in
                    VStack(alignment: .leading, spacing: rowSpacing) {
                        cells(in: strip)
                    }
                    .id(stripID(strip))
                }
            }
        }
    }

    private func stripID(_ number: Int) -> FluxCatalogStripID {
        FluxCatalogStripID(index: number * span, axis: axis, columns: columns, horizontalRows: horizontalRows)
    }

    private func cells(in strip: Int) -> some View {
        let first = strip * span
        return ForEach(0..<min(span, items.count - first), id: \.self) { offset in
            let item = items[first + offset]
            cell(item).frame(width: max(1, cellWidth)).id(item.id)
        }
    }
}
