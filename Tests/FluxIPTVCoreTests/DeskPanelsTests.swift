import XCTest
@testable import FluxIPTVCore

final class DeskPanelsTests: XCTestCase {
    func testNothingIsFoldedUntilItIsAsked() {
        let folds = DeskFolds()
        for kind in IPTVMediaKind.allCases {
            for panel in DeskPanel.allCases {
                XCTAssertFalse(folds.isFolded(panel, in: kind), "\(panel) \(kind)")
            }
        }
        XCTAssertEqual(folds.rawValue, "")
        XCTAssertEqual(DeskFolds(rawValue: ""), folds)
    }

    func testEachSectionKeepsItsOwnPanels() {
        let folds = DeskFolds().setting(.column, in: .movie, folded: true).setting(.column, in: .live, folded: true)
        XCTAssertTrue(folds.isFolded(.column, in: .movie))
        XCTAssertFalse(folds.isFolded(.column, in: .series))
        XCTAssertTrue(folds.isFolded(.column, in: .live))
        XCTAssertEqual(folds.rawValue, "column-live,column-movie")

        let open = folds.setting(.column, in: .movie, folded: false)
        XCTAssertFalse(open.isFolded(.column, in: .movie))
        XCTAssertTrue(open.isFolded(.column, in: .live))
    }

    func testThePreviewOfAChannelHasNoPanelToFoldAnyMore() {
        // It stands in the tile of the channel since the 0.9.18: a fold that
        // an earlier version kept is forgotten when it is read.
        XCTAssertEqual(DeskPanel.allCases, [.column])
        for kind in IPTVMediaKind.allCases { XCTAssertTrue(DeskPanel.column.exists(in: kind)) }
        XCTAssertEqual(DeskFolds(rawValue: "preview-live,column-movie")?.rawValue, "column-movie")
    }

    func testThePreferenceSurvivesItsTextAndForgetsWhatItDoesNotKnow() {
        let folds = DeskFolds().setting(.column, in: .live, folded: true).setting(.column, in: .series, folded: true)
        XCTAssertEqual(DeskFolds(rawValue: folds.rawValue), folds)

        let read = DeskFolds(rawValue: " column-live , preview-movie,dock-live,,column-series")
        XCTAssertEqual(read?.rawValue, "column-live,column-series")
    }

    func testTheKeysOfThePanelsAreDistinct() {
        let ids = DeskPanel.allCases.flatMap { [$0.foldID, $0.unfoldID] }
        XCTAssertEqual(Set(ids).count, ids.count)
        XCTAssertEqual(DeskPanel.column.unfoldID, "desk-column-unfold")
        XCTAssertEqual(DeskPanel.column.foldTitle, "Replier la colonne")
    }

    func testTheTableTakesAsManyTilesAsTheWidthHolds() {
        XCTAssertEqual(DeskChannelGrid.columns(width: 600, tile: 300, gap: 10), 1)
        XCTAssertEqual(DeskChannelGrid.columns(width: 610, tile: 300, gap: 10), 2)
        XCTAssertEqual(DeskChannelGrid.columns(width: 604, tile: 300, gap: 10), 2, "a rounding does not cost a column")
        XCTAssertEqual(DeskChannelGrid.columns(width: 1_240, tile: 300, gap: 10), 4)
        XCTAssertEqual(DeskChannelGrid.columns(width: 5_000, tile: 300, gap: 10), 6)
        XCTAssertEqual(DeskChannelGrid.columns(width: 5_000, tile: 300, gap: 10, limit: 3), 3)
        XCTAssertEqual(DeskChannelGrid.columns(width: 100, tile: 300, gap: 10), 1)
        XCTAssertEqual(DeskChannelGrid.columns(width: .nan, tile: 300, gap: 10), 1)
        XCTAssertEqual(DeskChannelGrid.columns(width: 900, tile: 0, gap: 10), 1)
    }

    func testAPageHoldsAboutFortyChannelsInFullRows() {
        XCTAssertEqual(DeskChannelGrid.pageSize(columns: 1), 40)
        XCTAssertEqual(DeskChannelGrid.pageSize(columns: 2), 40)
        XCTAssertEqual(DeskChannelGrid.pageSize(columns: 3), 42)
        XCTAssertEqual(DeskChannelGrid.pageSize(columns: 4), 40)
        XCTAssertEqual(DeskChannelGrid.pageSize(columns: 6), 48)
        XCTAssertEqual(DeskChannelGrid.pageSize(columns: 0), 40)
        for columns in 1...6 { XCTAssertEqual(DeskChannelGrid.pageSize(columns: columns) % columns, 0) }
    }

    /// What an Apple TV gives to the tiles: 1442 points beside the column,
    /// 946 high without the dock and 757 over it; the caption is 44.6 high.
    private func television(_ width: Double, _ height: Double) -> DeskChannelTiles {
        DeskChannelTiles.layout(width: width, height: height, gap: 4, caption: 44.6, rowGap: 18, smallest: 255, largest: 374)
    }

    func testTheTilesOfTheTelevisionShowTheMostPictureInWholeRows() {
        let beside = television(1_442, 946)
        XCTAssertEqual(beside.columns, 5)
        XCTAssertEqual(beside.rows, 4)
        XCTAssertEqual(beside.tileWidth, (1_442 - 4 * 4) / 5, accuracy: 0.001)
        XCTAssertEqual(beside.pictureHeight, beside.tileWidth * 9 / 16, accuracy: 0.001)
        XCTAssertEqual(beside.columnGap, 4, accuracy: 0.001)
        // Over the dock, five a row in three rows: the tiles keep their size.
        let docked = television(1_442, 757)
        XCTAssertEqual(docked.columns, 5)
        XCTAssertEqual(docked.rows, 3)
        XCTAssertEqual(docked.tileWidth, beside.tileWidth, accuracy: 0.001)
        // The column folded: six a row, four rows.
        let wide = television(1_780, 946)
        XCTAssertEqual(wide.columns, 6)
        XCTAssertEqual(wide.rows, 4)
        // Where a row nearly fits, the tiles narrow a little and it stands.
        let tight = television(1_442, 680)
        XCTAssertEqual(tight.columns, 5)
        XCTAssertEqual(tight.rows, 3)
        XCTAssertLessThan(tight.tileWidth, beside.tileWidth)
        XCTAssertLessThanOrEqual(tight.columnGap, 12 + 0.001)
        XCTAssertEqual(tight.rowGap, 18, accuracy: 0.001)
    }

    func testNoBandIsLeftUnderTheRowsOfTheTelevision() {
        for width in [1_200.0, 1_442.0, 1_780.0] {
            for height in stride(from: 420.0, through: 1_100, by: 7) {
                let tiles = television(width, height)
                XCTAssertGreaterThanOrEqual(tiles.tileWidth, 255 - 0.001, "\(width) × \(height)")
                XCTAssertLessThanOrEqual(tiles.tileWidth, 374 + 0.001, "\(width) × \(height)")
                XCTAssertGreaterThanOrEqual(tiles.rowGap, 18, "\(width) × \(height)")
                XCTAssertGreaterThanOrEqual(tiles.columnGap, 4, "\(width) × \(height)")
                XCTAssertLessThanOrEqual(tiles.columnGap, 12 + 0.001, "\(width) × \(height)")
                // From the first tile of a row to its last, the whole width;
                // from the gap above the first row to the one under the last,
                // the whole height.
                XCTAssertEqual(Double(tiles.columns) * tiles.tileWidth + Double(tiles.columns - 1) * tiles.columnGap, width,
                               accuracy: 0.001, "\(width) × \(height)")
                XCTAssertEqual(Double(tiles.rows) * tiles.tileHeight + Double(tiles.rows + 1) * tiles.rowGap, height,
                               accuracy: 0.001, "\(width) × \(height)")
                XCTAssertEqual(tiles.rowsHeight + tiles.rowGap, height, accuracy: 0.001, "\(width) × \(height)")
            }
        }
    }

    func testAFrameThatKeepsNoTileInItsBoundsStillShowsWholeOnes() {
        // The nearest to its bounds.
        XCTAssertEqual(television(200, 600).columns, 1)
        XCTAssertEqual(television(200, 600).tileWidth, 200, accuracy: 0.001)
        XCTAssertEqual(television(5_000, 600).columns, 12)
        // One row that does not fit stands all the same.
        XCTAssertEqual(television(1_442, 100).rows, 1)
        XCTAssertGreaterThanOrEqual(television(1_442, 100).rowGap, 18)
        // Nothing to lay out still gives one tile.
        XCTAssertEqual(television(0, 0).columns, 1)
        XCTAssertEqual(television(0, 0).rows, 1)
        XCTAssertEqual(television(.nan, .nan).columns, 1)
    }

    func testTheListRestsOnWholeRows() {
        // Four rows of 230.2 points in the frame, forty in the list.
        let pitch = 230.2, frame = 4 * pitch, length = 40 * pitch
        func rest(_ proposed: Double, from current: Double) -> Double {
            CatalogRowRest.offset(proposed: proposed, from: current, pitch: pitch, frame: frame, length: length)
        }
        // What a television proposed for the fourth row of a list, measured:
        // it left the first row and the last one cut. The list stands one row
        // further, with the next one in sight; and the same on the way back.
        XCTAssertEqual(rest(158, from: 0), pitch, accuracy: 0.001)
        XCTAssertEqual(rest(5 * pitch - 158, from: 5 * pitch), 4 * pitch, accuracy: 0.001)
        XCTAssertEqual(rest(0, from: 0), 0)
        XCTAssertEqual(rest(-30, from: 200), 0)
        XCTAssertEqual(rest(99_999, from: 0), 36 * pitch, accuracy: 0.001)
        for step in 0...200 {
            let proposed = Double(step) * 41
            let place = rest(proposed, from: 3 * pitch)
            XCTAssertEqual((place / pitch).rounded() * pitch, place, accuracy: 0.001)
            XCTAssertLessThanOrEqual(abs(place - proposed), pitch / 2 + 0.001)
        }
        // A list shorter than its frame does not move.
        XCTAssertEqual(CatalogRowRest.offset(proposed: 80, from: 0, pitch: pitch, frame: frame, length: 2 * pitch), 0)
        XCTAssertEqual(CatalogRowRest.offset(proposed: 80, from: 0, pitch: 0, frame: 400, length: 900), 80)
        XCTAssertTrue(CatalogRowRest.offset(proposed: .nan, from: 0, pitch: pitch, frame: frame, length: length).isNaN)
    }

    func testTwoRowsOfSleevesStayWhereTheyAreWhileBothAreInSight() {
        // Two rows of 350 points in the frame. A television keeps 180 points
        // under the title it reaches: the second row asked for 180 points.
        let pitch = 350.0
        func rest(_ proposed: Double, from current: Double) -> Double {
            CatalogRowRest.offset(proposed: proposed, from: current, pitch: pitch, frame: 2 * pitch, length: 30 * pitch)
        }
        XCTAssertEqual(rest(180, from: 0), 0, "both rows are in sight")
        XCTAssertEqual(rest(pitch + 180, from: 0), pitch, "the third row comes in under the second")
        XCTAssertEqual(rest(2 * pitch + 180, from: pitch), 2 * pitch)
        // Up: the third and the fourth row in sight, the third is reached.
        XCTAssertEqual(rest(2 * pitch - 180, from: 2 * pitch), 2 * pitch)
        XCTAssertEqual(rest(pitch - 180, from: 2 * pitch), pitch)
        XCTAssertEqual(rest(0, from: pitch), 0)
        // Nothing moves: the list stands where it is, on a row.
        XCTAssertEqual(rest(3 * pitch, from: 3 * pitch), 3 * pitch)
    }

    func testAListFromLeftToRightShowsTheColumnThatComesNext() {
        // Nine columns of 163.7 points. A television keeps 74 points beyond
        // the title it reaches, less than half of a column: the list stood
        // still, and the title on its edge.
        let pitch = 163.7, frame = 9 * pitch + 8, length = 400 * pitch
        func rest(_ proposed: Double, from current: Double) -> Double {
            CatalogRowRest.offset(proposed: proposed, from: current, pitch: pitch, frame: frame, length: length, ahead: true)
        }
        XCTAssertEqual(rest(74, from: 0), pitch, accuracy: 0.001)
        XCTAssertEqual(rest(pitch + 74, from: pitch), 2 * pitch, accuracy: 0.001)
        XCTAssertEqual(rest(9 * pitch - 74, from: 9 * pitch), 8 * pitch, accuracy: 0.001)
        // At rest, opened on a title, and at both ends.
        XCTAssertEqual(rest(5 * pitch, from: 5 * pitch), 5 * pitch, accuracy: 0.001)
        XCTAssertEqual(rest(5 * pitch + 5, from: 5 * pitch + 5), 5 * pitch, accuracy: 0.001)
        XCTAssertEqual(rest(3 * pitch, from: 0), 3 * pitch, accuracy: 0.001)
        XCTAssertEqual(rest(-74, from: pitch), 0)
        XCTAssertEqual(rest(99_999, from: 0), length - frame, accuracy: 0.001)
        // Two columns: the title reached comes in, and no further.
        XCTAssertEqual(CatalogRowRest.offset(proposed: 735 + 74, from: 0, pitch: 735, frame: 1478, length: 73_500, ahead: true), 735)
    }

    func testTheKeysSeeTheRowThatComesNext() {
        // Four rows in the frame: one more than the row reached is brought in.
        XCTAssertEqual(CatalogRowRest.revealed(row: 3, from: 2, rows: 4, count: 40), 4)
        XCTAssertEqual(CatalogRowRest.revealed(row: 7, from: 8, rows: 4, count: 40), 6)
        XCTAssertEqual(CatalogRowRest.revealed(row: 39, from: 38, rows: 4, count: 40), 39)
        XCTAssertEqual(CatalogRowRest.revealed(row: 0, from: 1, rows: 4, count: 40), 0)
        // Along a row, and for a title reached from elsewhere: the row itself.
        XCTAssertEqual(CatalogRowRest.revealed(row: 5, from: 5, rows: 4, count: 40), 5)
        XCTAssertEqual(CatalogRowRest.revealed(row: 5, from: nil, rows: 4, count: 40), 5)
        // Two rows of sleeves: neither moves while both are in sight.
        XCTAssertEqual(CatalogRowRest.revealed(row: 1, from: 0, rows: 2, count: 40), 1)

        // And the list moves no further than it takes to see it.
        XCTAssertEqual(CatalogRowRest.first(showing: 4, from: 3, rows: 2), 3)
        XCTAssertEqual(CatalogRowRest.first(showing: 5, from: 3, rows: 2), 4)
        XCTAssertEqual(CatalogRowRest.first(showing: 2, from: 3, rows: 2), 2)
        XCTAssertEqual(CatalogRowRest.first(showing: 0, from: 3, rows: 2), 0)
        XCTAssertEqual(CatalogRowRest.first(showing: 9, from: 0, rows: 1), 9)
    }

    func testAListOpensOnTheSecondRowOfItsFrame() {
        XCTAssertEqual(CatalogRowRest.anchor(row: 0, rows: 4), 0)
        XCTAssertEqual(CatalogRowRest.anchor(row: 9, rows: 4), 1.0 / 3, accuracy: 0.001)
        XCTAssertEqual(CatalogRowRest.anchor(row: 9, rows: 2), 1)
        XCTAssertEqual(CatalogRowRest.anchor(row: 9, rows: 1), 0)
        // A frame a little taller than its rows, out of sight by 8 on both
        // sides: the row stands where the list rests, not a few points off.
        let pitch = 200.0, bleed = 8.0, frame = 2 * pitch + 3 + 2 * bleed
        for (row, place) in [(0, 0.0), (1, 1.0), (9, 1.0)] {
            let anchor = CatalogRowRest.anchor(row: row, rows: 2, pitch: pitch, frame: frame, bleed: bleed)
            let top = bleed + Double(row) * pitch
            XCTAssertEqual(top + anchor * pitch - anchor * frame, (Double(row) - place) * pitch, accuracy: 0.001)
        }
        XCTAssertEqual(CatalogRowRest.anchor(row: 4, rows: 1, pitch: 200, frame: 216, bleed: 8), 0.5)
        XCTAssertEqual(CatalogRowRest.anchor(row: 4, rows: 1, pitch: 200, frame: 200, bleed: 0), 0)
    }
}
