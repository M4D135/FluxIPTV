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
/// 28/11). The frame of the tiles holds whole rows only, and they fill it:
/// the same gap stands above the first, between two of them and under the
/// last ("pourquoi cette marge en bas de tableau", David, 3/12). Of the
/// counts of columns and of rows that keep a tile between `smallest` and
/// `largest` wide, the one that shows the most picture wins; a tile narrows
/// a little where that stands one more row in the height, as long as the
/// gaps of a row stay under three times their least.
public struct DeskChannelTiles: Equatable, Sendable {
    public let columns: Int
    /// The width of a tile and of its picture.
    public let tileWidth: Double
    /// Its picture and the lines beneath.
    public let tileHeight: Double
    /// The rows that stand whole in the frame.
    public let rows: Int
    /// The gap between two rows, above the first and under the last.
    public let rowGap: Double
    /// The gap between two tiles of a row: the first and the last stand at
    /// the edges of the width.
    public let columnGap: Double

    public var pictureHeight: Double { tileWidth * 9 / 16 }
    /// From one row to the next: the list scrolls by whole steps of it.
    public var rowPitch: Double { tileHeight + rowGap }
    /// The height of the rows that stand in the frame, with the half of a
    /// gap that each keeps above and under it.
    public var rowsHeight: Double { Double(rows) * rowPitch }

    /// - Parameters:
    ///   - width: the width the tiles stand in, from the first to the last.
    ///   - height: the height of the frame, which the rows and the gaps fill.
    ///   - gap: the least gap between two tiles of a row.
    ///   - caption: the height of the lines beneath a picture.
    ///   - rowGap: the least gap between two rows.
    ///   - smallest: the narrowest tile.
    ///   - largest: the widest tile.
    public static func layout(width: Double, height: Double, gap: Double, caption: Double, rowGap: Double,
                              smallest: Double, largest: Double) -> DeskChannelTiles {
        func laid(_ count: Int, _ rows: Int, tile: Double) -> DeskChannelTiles {
            let tall = tile * 9 / 16 + caption
            let shared = (height - Double(rows) * tall) / Double(rows + 1)
            let spread = count > 1 ? (width - Double(count) * tile) / Double(count - 1) : gap
            return DeskChannelTiles(columns: count, tileWidth: tile, tileHeight: tall, rows: rows,
                                    rowGap: shared.isFinite ? max(rowGap, shared) : rowGap,
                                    columnGap: spread.isFinite ? max(gap, spread) : gap)
        }
        /// The widest tile of `count` a row in `rows` rows.
        func widest(_ count: Int, _ rows: Int) -> Double {
            let across = (width - Double(count - 1) * gap) / Double(count)
            let down = ((height - Double(rows + 1) * rowGap) / Double(rows) - caption) * 16 / 9
            return min(across, down, largest)
        }
        // The picture shown: the tiles that stand whole, by the area of each.
        func shown(_ layout: DeskChannelTiles) -> Double { Double(layout.columns * layout.rows) * layout.tileWidth * layout.tileWidth }
        var best: DeskChannelTiles?
        for count in 1...12 {
            for rows in 1...24 {
                let tile = widest(count, rows)
                guard tile.isFinite, tile >= smallest - 1e-9 else { continue }
                let layout = laid(count, rows, tile: tile)
                // A single tile takes the width it is given.
                guard (count == 1 ? width - tile : layout.columnGap) <= gap * 3 + 1e-9 else { continue }
                if best.map({ shown(layout) > shown($0) + 1e-9 }) ?? true { best = layout }
            }
        }
        if let best { return best }
        // No count keeps a tile in its bounds: the one nearest to them, in as
        // many whole rows as the height holds.
        var nearest: (layout: DeskChannelTiles, distance: Double)?
        for count in 1...12 {
            let tile = (width - Double(count - 1) * gap) / Double(count)
            guard tile.isFinite, tile > 0 else { continue }
            let fit = ((height - rowGap) / (tile * 9 / 16 + caption + rowGap) + 1e-9).rounded(.down)
            let distance = tile < smallest ? smallest - tile : max(0, tile - largest)
            if nearest.map({ distance < $0.distance }) ?? true {
                nearest = (laid(count, fit.isFinite ? max(1, min(24, Int(fit))) : 1, tile: tile), distance)
            }
        }
        return nearest?.layout
            ?? DeskChannelTiles(columns: 1, tileWidth: 1, tileHeight: 9 / 16 + caption, rows: 1, rowGap: rowGap, columnGap: gap)
    }
}

/// Where the list of a catalogue comes to rest: on whole rows, none of them
/// cut at the edges of its frame. A television brings the title under the
/// remote to a distance of the edge that it chooses, which left two rows cut
/// ("pourquoi cette marge en bas", David, 3/12).
public enum CatalogRowRest {
    /// The offset that stands a row at the top of the frame, for a list that
    /// was at `current` and is brought to `proposed`: a whole number of
    /// `pitch`, within what the list can scroll. Where three rows or more
    /// stand in the frame, the nearest: the row reached keeps another one
    /// beyond it in sight. Where one or two do, the first that shows the row
    /// reached: a move between two rows in sight scrolls nothing.
    ///
    /// `ahead`: a list that goes from left to right rests one column further
    /// in the direction it goes, as `revealed` does for the keys. What comes
    /// next is seen, and it is there when the next press asks for it before
    /// the list has come to rest: the system leaves a twentieth of the frame
    /// beyond what it focuses, less than half of a column, and the remote
    /// walked on the very edge of what was built.
    public static func offset(proposed: Double, from current: Double, pitch: Double, frame: Double, length: Double,
                              ahead: Bool = false) -> Double {
        guard pitch > 0, proposed.isFinite, current.isFinite, frame.isFinite, length.isFinite else { return proposed }
        let place = proposed / pitch
        let rows: Double
        if frame / pitch < 2.5, proposed > current + 0.5 { rows = (place + 1e-6).rounded(.down) }
        else if frame / pitch < 2.5, proposed < current - 0.5 { rows = (place - 1e-6).rounded(.up) }
        else if ahead, proposed > current + 0.5 { rows = (place - 1e-6).rounded(.up) }
        else if ahead, proposed < current - 0.5 { rows = (place + 1e-6).rounded(.down) }
        else { rows = place.rounded() }
        return min(max(0, rows * pitch), max(0, length - frame))
    }

    /// Which row to bring into the frame for the keys to rest on `row`: one
    /// further in the direction they go, so that what comes next is seen.
    /// With two rows in the frame, the row itself: both are in sight.
    public static func revealed(row: Int, from previous: Int?, rows: Int, count: Int) -> Int {
        guard rows > 2, let previous, previous != row else { return row }
        return row > previous ? min(max(0, count - 1), row + 1) : max(0, row - 1)
    }

    /// The place of the frame to stand `row` at, from 0 at the top to 1 at the
    /// bottom: a list that opens on a title shows it on its second row.
    /// `pitch`, `frame` and `bleed`, when they are known, are those of the
    /// list: the rows then stand where they rest, whatever is left of the
    /// frame, and whatever of it stands out of sight on both sides.
    public static func anchor(row: Int, rows: Int, pitch: Double = 0, frame: Double = 0, bleed: Double = 0) -> Double {
        let place = rows > 1 ? min(row, 1) : 0
        guard pitch > 0, frame - pitch > 0.5 else { return rows > 1 ? Double(place) / Double(rows - 1) : 0 }
        return (bleed + Double(place) * pitch) / (frame - pitch)
    }

    /// The first row to show for `row` to be seen, in a frame of `rows` that
    /// shows `first` and the next ones: the list moves no further than it
    /// takes.
    public static func first(showing row: Int, from first: Int, rows: Int) -> Int {
        if row < first { return max(0, row) }
        if row > first + max(1, rows) - 1 { return row - max(1, rows) + 1 }
        return first
    }
}
