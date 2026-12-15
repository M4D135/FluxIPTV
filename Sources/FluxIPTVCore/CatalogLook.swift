import Foundation

/// How the films and the series stand in their catalogue: "aussi jaquette
/// différentes en largeur gros espacé etc" (David, 14/12/2026).
public enum CatalogLook: String, CaseIterable, Identifiable, Sendable {
    /// Sleeves side by side, two whole rows of them at least.
    case sleeves
    /// One row of large sleeves.
    case large
    /// Wide cards: the picture of the title, its name and its facts on it.
    case wide
    /// Small sleeves beside their name and their facts.
    case list

    public static let storageKey = "fluxiptv.catalog.look.v1"
    public static let defaultValue = Self.sleeves
    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .sleeves: "Jaquettes"
        case .large: "Grandes jaquettes"
        case .wide: "Cartes larges"
        case .list: "Liste"
        }
    }
    public var symbol: String {
        switch self {
        case .sleeves: "square.grid.3x2.fill"
        case .large: "rectangle.portrait.fill"
        case .wide: "rectangle.grid.2x2.fill"
        case .list: "list.bullet.rectangle.fill"
        }
    }
    /// Whether a cell is a sleeve alone. Others carry their own words.
    public var isSleeve: Bool { self == .sleeves || self == .large }
    /// The whole rows that stand under the banner, at the least: "il faut au
    /// moins deux lignes de film" (David, 28/11) for those side by side.
    public var leastRows: Int {
        switch self {
        case .sleeves, .wide: 2
        case .large: 1
        case .list: 3
        }
    }
    /// The width of a cell on a television, before the screen says how many
    /// of them stand whole; narrower when the cards are compact.
    public func aim(compact: Bool) -> Double {
        switch self {
        case .sleeves: compact ? 210 : 240
        case .large: compact ? 300 : 340
        case .wide: compact ? 345 : 440
        case .list: compact ? 450 : 620
        }
    }
    /// The same on a telephone, and on a tablet.
    public func touchAim(narrow: Bool) -> Double {
        switch self {
        case .sleeves: narrow ? 124 : 150
        case .large: narrow ? 168 : 220
        case .wide: narrow ? 168 : 250
        case .list: narrow ? 330 : 380
        }
    }
    /// The height of a row of the list: it does not follow its width.
    static func rowHeight(compact: Bool) -> Double { compact ? 92 : 112 }
}

/// The room between the titles of the catalogue.
public enum CatalogSpacing: String, CaseIterable, Identifiable, Sendable {
    case tight, airy, wide

    public static let storageKey = "fluxiptv.catalog.spacing.v1"
    public static let defaultValue = Self.tight
    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .tight: "Serré"
        case .airy: "Normal"
        case .wide: "Large"
        }
    }
}

/// The cells of the catalogue and the frame they stand in, in the points of
/// the screen: the frame holds whole rows only ("j'aime pas les jaquette hors
/// cadre en base", David, 28/11), whatever the cells are.
public struct CatalogCells: Equatable, Sendable {
    public let look: CatalogLook
    public let compact: Bool
    /// The points of the screen in one point of a television.
    public let scale: Double
    /// Between two columns, and between two rows.
    public let columnGap: Double
    public let rowGap: Double
    /// What a cell keeps around what it draws.
    public let edgeX: Double
    public let edgeY: Double
    /// Left and right of the grid, then above and under the frame of its rows.
    public let inset: Double
    public let outerEdge: Double
    /// Under a sleeve, for its name, on a screen whose banner names nothing.
    public let caption: Double
    /// Around the rows and the gaps between them: the half of a gap that the
    /// first and the last keep in the frame, and what stands around it; a
    /// screen that is touched has margins of its own.
    private let edges: Double
    /// As few columns as that, and as many.
    private let least: Int
    private static let most = 10

    /// - Parameter lean: the room under a television's sleeve, which grows
    ///   into it under the remote; a pointer needs less.
    /// - Parameter scrollsDown: a screen that is touched keeps half of a gap
    ///   above its first row and under its last one when they follow each other.
    public init(look: CatalogLook, spacing: CatalogSpacing, compact: Bool, scale: Double, lean: Bool, caption: Double = 0, touch: Bool = false,
                scrollsDown: Bool = false) {
        self.look = look; self.compact = compact; self.scale = scale
        let gaps: (Double, Double) = switch (look.isSleeve, spacing) {
        case (true, .tight): (2, lean ? 8 : 6)
        case (true, .airy): (18, 22)
        case (true, .wide): (42, 44)
        case (false, .tight): (14, 14)
        case (false, .airy): (24, 24)
        case (false, .wide): (44, 40)
        }
        columnGap = gaps.0 * scale; rowGap = gaps.1 * scale
        edgeX = scale; edgeY = 2 * scale
        inset = 10 * scale; outerEdge = 6 * scale
        edges = touch ? 24 * scale + (scrollsDown ? rowGap : 0) : rowGap + 2 * outerEdge
        self.caption = look.isSleeve ? caption : 0
        least = touch && look == .list ? 1 : 2
    }

    /// What a cell is as tall as, for each point of its width.
    private var ratio: Double { look == .wide ? 9 / 16 : 1.5 }

    public func cellWidth(columns: Int, width: Double) -> Double {
        let count = Double(max(1, columns))
        return max(1, (max(1, width - 2 * inset) - columnGap * (count - 1)) / count)
    }
    public func cellHeight(width cell: Double) -> Double {
        if look == .list { return CatalogLook.rowHeight(compact: compact) * scale }
        return max(1, max(0, cell - 2 * edgeX) * ratio + 2 * edgeY + caption)
    }
    /// The frame of `rows` whole rows.
    public func height(rows: Int, columns: Int, width: Double) -> Double {
        let count = Double(max(0, rows))
        return count * cellHeight(width: cellWidth(columns: columns, width: width)) + max(0, count - 1) * rowGap + edges
    }
    /// The whole rows that `height` holds; none when it holds not even one.
    public func rows(in height: Double, columns: Int, width: Double) -> Int {
        let one = cellHeight(width: cellWidth(columns: columns, width: width))
        guard height.isFinite, height - edges >= one - 0.01 else { return 0 }
        return Int((height - edges + rowGap + 0.01) / (one + rowGap))
    }
    /// As many columns as cells of the width `aim` make, and more where the
    /// least rows of this look would not stand whole in `room`.
    public func columns(aim: Double, width: Double, room: Double?) -> Int {
        // A window of the shape of a television holds what it holds: a
        // rounding of the scale must not cost a column.
        let estimated = (width - 2 * inset + columnGap) / (aim + columnGap) + 0.02
        let count = estimated.isFinite ? Int(max(Double(least), min(Double(Self.most), estimated))) : min(5, Self.most)
        guard let room, room > 0, look != .list else { return count }
        return max(count, columns(rows: look.leastRows, width: width, height: room))
    }
    /// Columns enough for `rows` whole rows to stand in `height`.
    func columns(rows: Int, width: Double, height: Double) -> Int {
        let count = Double(rows)
        let tallest = (height - (count - 1) * rowGap - edges) / count
        let widest = (tallest - 2 * edgeY - caption) / ratio + 2 * edgeX
        guard widest > 60 * scale else { return Self.most }
        return Int(((width - 2 * inset + columnGap) / (widest + columnGap)).rounded(.up))
    }
    /// The frame of the titles under a banner that keeps `floor` at least: as
    /// many whole rows as stand, the banner takes the rest.
    public func underBanner(height: Double, width: Double, columns: Int, floor: Double, gap: Double) -> (banner: Double, rows: Int) {
        let least = look == .list ? 1 : look.leastRows
        let rows = max(least, self.rows(in: height - floor - gap, columns: columns, width: width))
        return (max(floor, height - self.height(rows: rows, columns: columns, width: width) - gap), rows)
    }
}

/// Whether the name of each title stands under its sleeve (David, 15/12/2026,
/// from the film settings of another application): a television and a Mac
/// name the selected title in their banner, a touched screen under each one.
public enum CatalogSleeveNames: String, CaseIterable, Identifiable, Sendable {
    case shown, hidden

    public static let storageKey = "fluxiptv.catalog.sleeve-names.v1"
    #if os(iOS)
    public static let defaultValue = Self.shown
    #else
    public static let defaultValue = Self.hidden
    #endif
    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .shown: "Affichés"
        case .hidden: "Masqués"
        }
    }
}
