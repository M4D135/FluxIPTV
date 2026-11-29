import Foundation

/// A panel of a desk screen that folds away to a strip along its edge, and
/// unfolds from it (0.9.12): "faut un tableau et pour l'aperçu faut pouvoir
/// le replier du coup, pareil pour liste de gauche, et aussi pour film serie,
/// pouvoir replier les panels" (David, 28/11). The preview of a channel had
/// its panel on the right of the television until the 0.9.17; it stands in
/// the tile of the channel since (`DeskChannelTiles`), and a fold of it that
/// an earlier version kept is forgotten.
public enum DeskPanel: String, CaseIterable, Sendable {
    /// The navigation column, on the left of each section.
    case column

    /// Whether a section of `kind` has this panel.
    public func exists(in kind: IPTVMediaKind) -> Bool { true }

    /// The key at the top of the open panel.
    public var foldID: String { "desk-\(rawValue)-fold" }
    /// The key of the strip that stands for the folded panel.
    public var unfoldID: String { "desk-\(rawValue)-unfold" }
    public var foldTitle: String { "Replier la colonne" }
    public var unfoldTitle: String { "Afficher la colonne" }
    /// The symbol of both keys: the side of the window the panel stands on.
    public var symbol: String { "sidebar.left" }
}

/// The panels folded away, section by section, kept in one preference. An
/// open panel is the default: nothing is folded until it is asked.
public struct DeskFolds: RawRepresentable, Equatable, Sendable {
    public static let storageKey = "fluxiptv.desk.folds.v1"

    /// "column-live", "column-movie", "column-series".
    public private(set) var folded: Set<String>

    public init() { folded = [] }

    /// What another version wrote and this one does not know is left out.
    public init?(rawValue: String) {
        let known = Set(IPTVMediaKind.allCases.flatMap { kind in
            DeskPanel.allCases.filter { $0.exists(in: kind) }.map { Self.token($0, kind) }
        })
        folded = Set(rawValue.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter(known.contains))
    }

    public var rawValue: String { folded.sorted().joined(separator: ",") }

    public func isFolded(_ panel: DeskPanel, in kind: IPTVMediaKind) -> Bool {
        panel.exists(in: kind) && folded.contains(Self.token(panel, kind))
    }

    /// The same folds, with `panel` of the section of `kind` folded or open.
    /// A panel the section does not have stays as it is.
    public func setting(_ panel: DeskPanel, in kind: IPTVMediaKind, folded fold: Bool) -> DeskFolds {
        guard panel.exists(in: kind) else { return self }
        var copy = self
        if fold { copy.folded.insert(Self.token(panel, kind)) } else { copy.folded.remove(Self.token(panel, kind)) }
        return copy
    }

    private static func token(_ panel: DeskPanel, _ kind: IPTVMediaKind) -> String { "\(panel.rawValue)-\(kind.rawValue)" }
}

/// The table of the channels (0.9.12): "la colonne c long a parcourir, faut
/// un tableau". As many columns as tiles fit the width the panels leave it,
/// and about forty channels a page, in whole rows.
public enum DeskChannelGrid {
    /// Tiles of at least `tile` wide, `gap` apart, in `width`: between one
    /// and `limit`. A rounding of the scale of the window must not cost a
    /// column, as it does not for the sleeves of the films.
    public static func columns(width: Double, tile: Double, gap: Double, limit: Int = 6) -> Int {
        guard width.isFinite, tile > 0 else { return 1 }
        let fit = (width + gap) / (tile + gap) + 0.02
        guard fit.isFinite else { return 1 }
        return max(1, min(max(1, limit), Int(fit.rounded(.down))))
    }

    /// About forty channels, as the single column held, in rows that are
    /// all full: the last row of a page does not stop short of its keys.
    /// Eight rows at least, so that a wide table does not turn its pages
    /// every few presses.
    public static func pageSize(columns: Int) -> Int {
        let width = max(1, columns)
        let rows = max(8, Int((40.0 / Double(width)).rounded(.up)))
        return width * rows
    }
}

/// The television in tiles (0.9.18), as Canal+ shows its channels: a picture
/// of 16:9 for each, its name and its group beneath. "comme canal+ chaque
/// chaine a sa vignette aperçu video qui demarre quand on est dessus … la
/// vignette selectionné grandit comme on a fait sur le dock", then "une
/// interface moins imposante plus compacte … moins de vide inutile" (David,
/// 28/11). The frame of the tiles holds whole rows only, as that of the
/// sleeves does since the 0.9.17. Of the counts of columns that keep a tile
/// between `smallest` and `largest` wide, the one that shows the most
/// picture in whole rows wins, and the rows share what they leave of the
/// height. Where whole rows of tiles as wide as the width lets them would
/// leave a band under them, as over the dock, tiles a little narrower fill
/// the height in one more row: the gaps of a row take what they leave of
/// the width, up to two and a half times their least, as those between the
/// rows do.
public struct DeskChannelTiles: Equatable, Sendable {
    public let columns: Int
    /// The width of a tile and of its picture.
    public let tileWidth: Double
    /// Its picture and the lines beneath.
    public let tileHeight: Double
    /// The rows that stand whole in the frame.
    public let rows: Int
    /// The gap between two rows.
    public let rowGap: Double
    /// The gap between two tiles of a row: the first and the last stand at
    /// the edges of the width.
    public let columnGap: Double

    public var pictureHeight: Double { tileWidth * 9 / 16 }
    /// The height of the rows that stand in the frame, their gaps included.
    public var rowsHeight: Double { Double(rows) * tileHeight + Double(max(0, rows - 1)) * rowGap }

    /// - Parameters:
    ///   - width: the width the tiles stand in, from the first to the last.
    ///   - height: the height the rows stand in.
    ///   - gap: the least gap between two tiles of a row.
    ///   - caption: the height of the lines beneath a picture.
    ///   - rowGap: the least gap between two rows; it grows to two and a half
    ///     times that to share the height whole rows leave.
    ///   - smallest: the narrowest tile.
    ///   - largest: the widest tile.
    public static func layout(width: Double, height: Double, gap: Double, caption: Double, rowGap: Double,
                              smallest: Double, largest: Double, maximumGapMultiplier: Double = 2.5) -> DeskChannelTiles {
        /// A gap grows to two and a half times its least, and no further.
        let stretch = maximumGapMultiplier.isFinite ? max(1, maximumGapMultiplier) : 1
        func laid(_ count: Int, tile: Double, rows: Int) -> DeskChannelTiles {
            let tall = tile * 9 / 16 + caption
            let share = rows > 1 ? (height - Double(rows) * tall) / Double(rows - 1) : rowGap
            let spread = count > 1 ? (width - Double(count) * tile) / Double(count - 1) : gap
            return DeskChannelTiles(columns: count, tileWidth: tile, tileHeight: tall, rows: rows,
                                    rowGap: min(rowGap * stretch, max(rowGap, share)),
                                    columnGap: min(gap * stretch, max(gap, spread)))
        }
        /// `count` tiles a row as wide as the width lets them, in as many
        /// whole rows as the height holds.
        func widest(_ count: Int) -> DeskChannelTiles? {
            let tile = (width - Double(count - 1) * gap) / Double(count)
            guard tile.isFinite, tile > 0 else { return nil }
            let fit = ((height + rowGap) / (tile * 9 / 16 + caption + rowGap) + 1e-9).rounded(.down)
            return laid(count, tile: tile, rows: fit.isFinite ? max(1, Int(fit)) : 1)
        }
        /// `count` tiles a row in `rows` rows that fill the height, narrower
        /// than the width lets them; nil where they would stand too far apart.
        func filling(_ count: Int, rows: Int) -> DeskChannelTiles? {
            let tile = ((height - Double(rows - 1) * rowGap) / Double(rows) - caption) * 16 / 9
            let room = (width - Double(count - 1) * gap) / Double(count)
            guard tile.isFinite, tile > 0, tile < room else { return nil }
            if count > 1, (width - Double(count) * tile) / Double(count - 1) > gap * stretch + 1e-9 { return nil }
            return laid(count, tile: tile, rows: rows)
        }
        let wide = (1...12).compactMap(widest)
        let filled = (1...12).flatMap { count in (1...24).compactMap { filling(count, rows: $0) } }
        // The picture shown: the tiles that stand whole, by the area of each.
        func shown(_ layout: DeskChannelTiles) -> Double { Double(layout.columns * layout.rows) * layout.tileWidth * layout.tileWidth }
        let fitting = (wide + filled).filter { $0.tileWidth >= smallest - 1e-9 && $0.tileWidth <= largest + 1e-9 }
        if let best = fitting.max(by: { shown($0) < shown($1) }) { return best }
        // No count keeps a tile in its bounds: the one nearest to them.
        func distance(_ layout: DeskChannelTiles) -> Double {
            layout.tileWidth < smallest ? smallest - layout.tileWidth : layout.tileWidth - largest
        }
        return wide.min(by: { distance($0) < distance($1) })
            ?? DeskChannelTiles(columns: 1, tileWidth: 1, tileHeight: 9 / 16 + caption, rows: 1, rowGap: rowGap, columnGap: gap)
    }
}
