import XCTest
@testable import FluxIPTVCore

final class CatalogLookTests: XCTestCase {
    /// The frame that a television gives to the titles, its column unfolded,
    /// without and with the dock, and its column folded.
    private let frames: [(width: Double, height: Double)] = [(1_450, 900), (1_450, 730), (1_780, 900), (1_780, 730)]
    private let floor = 228.0, gap = 8.0

    private func cells(_ look: CatalogLook, _ spacing: CatalogSpacing = .tight, compact: Bool = false, scale: Double = 1) -> CatalogCells {
        CatalogCells(look: look, spacing: spacing, compact: compact, scale: scale, lean: true)
    }

    func testEveryLookShowsWholeRowsUnderTheBanner() {
        for look in CatalogLook.allCases {
            for spacing in CatalogSpacing.allCases {
                for compact in [false, true] {
                    for frame in frames {
                        let cells = cells(look, spacing, compact: compact)
                        let columns = cells.columns(aim: look.aim(compact: compact), width: frame.width, room: frame.height - floor - gap)
                        let shown = cells.underBanner(height: frame.height, width: frame.width, columns: columns, floor: floor, gap: gap)
                        let told = "\(look) \(spacing) compact=\(compact) \(frame): \(columns) × \(shown.rows)"
                        XCTAssertGreaterThanOrEqual(shown.rows, look.leastRows, told)
                        XCTAssertGreaterThanOrEqual(shown.banner, floor, told)
                        // The banner, the gap and the rows make the whole height: nothing is cut at the foot.
                        XCTAssertLessThanOrEqual(shown.banner + gap + cells.height(rows: shown.rows, columns: columns, width: frame.width), frame.height + 0.01, told)
                        // And one more row would not stand.
                        XCTAssertGreaterThan(cells.height(rows: shown.rows + 1, columns: columns, width: frame.width), frame.height - floor - gap, told)
                        // The columns fill the width, and no more.
                        let across = cells.cellWidth(columns: columns, width: frame.width) * Double(columns) + cells.columnGap * Double(columns - 1) + 2 * cells.inset
                        XCTAssertEqual(across, frame.width, accuracy: 0.01, told)
                    }
                }
            }
        }
    }

    /// The shelf that was there before the other looks keeps its measures:
    /// the same columns, the same rows, to the point.
    func testSleevesStandAsTheyDid() {
        let cells = cells(.sleeves)
        XCTAssertEqual([cells.columnGap, cells.rowGap, cells.inset, cells.outerEdge, cells.edgeX, cells.edgeY], [2, 8, 10, 6, 1, 2])
        for frame in frames {
            let room = frame.height - gap - floor
            let widest = (room - 2 * 2 * 2 - 8 - 20) / (1.5 * 2) + 2
            let needed = Int(((frame.width - 20 + 2) / (widest + 2)).rounded(.up))
            let estimated = Int(max(2, min(10, (frame.width - 20 + 2) / (240 + 2) + 0.02)))
            let columns = cells.columns(aim: 240, width: frame.width, room: room)
            XCTAssertEqual(columns, max(estimated, needed), "\(frame)")
            let column = (frame.width - 20 - 2 * Double(columns - 1)) / Double(columns)
            XCTAssertEqual(cells.height(rows: 2, columns: columns, width: frame.width), 2 * ((column - 2) * 1.5 + 4) + 8 + 20, accuracy: 0.001)
        }
        XCTAssertEqual(CatalogCells(look: .sleeves, spacing: .tight, compact: false, scale: 1, lean: false).rowGap, 6)
    }

    func testTheLooksDiffer() {
        let frame = frames[0], room = frame.height - floor - gap
        func shown(_ look: CatalogLook, compact: Bool = false) -> (columns: Int, rows: Int) {
            let cells = cells(look, compact: compact), columns = cells.columns(aim: look.aim(compact: compact), width: frame.width, room: room)
            return (columns, cells.underBanner(height: frame.height, width: frame.width, columns: columns, floor: floor, gap: gap).rows)
        }
        XCTAssertEqual(shown(.large).rows, 1)
        XCTAssertLessThan(shown(.large).columns, shown(.sleeves).columns)
        XCTAssertEqual(shown(.wide).rows, 2)
        XCTAssertEqual(shown(.wide, compact: true).rows, 3)
        XCTAssertGreaterThanOrEqual(shown(.list).rows, 4)
        XCTAssertGreaterThan(shown(.list, compact: true).columns, shown(.list).columns)
        // A card is as wide as a picture of cinema, whatever its size.
        let wide = cells(.wide), width = wide.cellWidth(columns: 3, width: frame.width)
        XCTAssertEqual((wide.cellHeight(width: width) - 2 * wide.edgeY) / (width - 2 * wide.edgeX), 9 / 16, accuracy: 0.0001)
        // The rows of a list keep their height when their width changes.
        XCTAssertEqual(cells(.list).cellHeight(width: 300), cells(.list).cellHeight(width: 900))
    }

    func testMoreRoomMakesNoMoreColumns() {
        for look in CatalogLook.allCases {
            let counts = CatalogSpacing.allCases.map { cells(look, $0).columns(aim: look.aim(compact: false), width: 1_450, room: nil) }
            XCTAssertEqual(counts, counts.sorted(by: >), "\(look)")
        }
    }

    /// A Mac draws the same screen at the size of its window.
    func testAWindowHoldsWhatATelevisionHolds() {
        for look in CatalogLook.allCases {
            for spacing in CatalogSpacing.allCases {
                for scale in [0.42, 0.5, 0.667, 0.75, 1.3] {
                    for frame in frames {
                        let large = cells(look, spacing), small = cells(look, spacing, scale: scale)
                        let one = large.columns(aim: look.aim(compact: false), width: frame.width, room: frame.height - floor - gap)
                        let other = small.columns(aim: look.aim(compact: false) * scale, width: frame.width * scale, room: (frame.height - floor - gap) * scale)
                        XCTAssertEqual(one, other, "\(look) \(spacing) \(scale)")
                        XCTAssertEqual(large.underBanner(height: frame.height, width: frame.width, columns: one, floor: floor, gap: gap).rows,
                                       small.underBanner(height: frame.height * scale, width: frame.width * scale, columns: other, floor: floor * scale, gap: gap * scale).rows,
                                       "\(look) \(spacing) \(scale)")
                    }
                }
            }
        }
    }

    /// Three rows of a list, two gaps and the margins that are drawn: 440
    /// points from left to right. One under the other, they keep the half of a
    /// gap above the first and under the last: 480.
    func testATelephoneCountsItsOwnMargins() {
        for (down, height) in [(false, 440.0), (true, 480.0)] {
            let cells = CatalogCells(look: .list, spacing: .wide, compact: false, scale: 1, lean: false, caption: 100, touch: true, scrollsDown: down)
            XCTAssertEqual(cells.rows(in: height + 10, columns: 2, width: 800), 3)
            XCTAssertEqual(cells.rows(in: height - 1, columns: 2, width: 800), 2)
            XCTAssertEqual(cells.height(rows: 3, columns: 2, width: 800), height)
        }
    }

    func testATelephoneHasOneColumnOfAList() {
        func columns(_ look: CatalogLook, width: Double, narrow: Bool) -> Int {
            CatalogCells(look: look, spacing: .tight, compact: false, scale: 1, lean: false, caption: 100, touch: true)
                .columns(aim: look.touchAim(narrow: narrow), width: width, room: nil)
        }
        XCTAssertEqual(columns(.list, width: 361, narrow: true), 1)
        XCTAssertEqual(columns(.large, width: 361, narrow: true), 2)
        XCTAssertEqual(columns(.wide, width: 361, narrow: true), 2)
        XCTAssertGreaterThanOrEqual(columns(.list, width: 980, narrow: false), 2)
        // Never a frame that is not measured yet.
        for look in CatalogLook.allCases {
            XCTAssertGreaterThanOrEqual(columns(look, width: 0, narrow: true), 1)
            XCTAssertGreaterThanOrEqual(columns(look, width: .nan, narrow: true), 1)
        }
    }
}
