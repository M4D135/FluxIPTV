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

    func testTheTilesOfTheTelevisionShowTheMostPictureInWholeRows() {
        func layout(_ width: Double, _ height: Double) -> DeskChannelTiles {
            DeskChannelTiles.layout(width: width, height: height, gap: 14, caption: 50, rowGap: 14, smallest: 255, largest: 374)
        }
        // Beside the column of an Apple TV: five tiles a row in four rows
        // that fill the height, rather than four in three rows over a band.
        let beside = layout(1_400, 900)
        XCTAssertEqual(beside.columns, 5)
        XCTAssertEqual(beside.rows, 4)
        XCTAssertEqual(beside.tileWidth, (1_400 - 4 * 14) / 5, accuracy: 0.001)
        XCTAssertEqual(beside.pictureHeight, beside.tileWidth * 9 / 16, accuracy: 0.001)
        XCTAssertEqual(beside.rowsHeight, 900, accuracy: 0.001, "the rows share the height whole rows leave")
        XCTAssertEqual(beside.columnGap, 14, accuracy: 0.001)
        // The column folded: six a row, four rows.
        let wide = layout(1_780, 900)
        XCTAssertEqual(wide.columns, 6)
        XCTAssertEqual(wide.rows, 4)
        XCTAssertLessThanOrEqual(wide.rowsHeight, 900 + 0.001)
        // Over the dock: three rows of five would leave a band of 66 points
        // under them; four a row, a little narrower than the width lets
        // them, fill the height.
        let docked = layout(1_400, 740)
        XCTAssertEqual(docked.columns, 4)
        XCTAssertEqual(docked.rows, 3)
        XCTAssertEqual(docked.rowsHeight, 740, accuracy: 0.001)
        XCTAssertLessThan(docked.tileWidth, (1_400 - 3 * 14) / 4)
        XCTAssertGreaterThan(docked.tileWidth, (1_400 - 4 * 14) / 5)
        XCTAssertEqual(4 * docked.tileWidth + 3 * docked.columnGap, 1_400, accuracy: 0.001)
        // Whatever the height, whole rows, a tile in its bounds, gaps between
        // the least and two and a half times it, a row from edge to edge.
        for height in stride(from: 300.0, through: 1_100, by: 37) {
            let tiles = layout(1_400, height)
            XCTAssertGreaterThanOrEqual(tiles.rowGap, 14)
            XCTAssertLessThanOrEqual(tiles.rowGap, 35 + 0.001)
            XCTAssertGreaterThanOrEqual(tiles.columnGap, 14)
            XCTAssertLessThanOrEqual(tiles.columnGap, 35 + 0.001)
            XCTAssertGreaterThanOrEqual(tiles.tileWidth, 255)
            XCTAssertLessThanOrEqual(tiles.tileWidth, 374)
            XCTAssertEqual(Double(tiles.columns) * tiles.tileWidth + Double(tiles.columns - 1) * tiles.columnGap, 1_400,
                           accuracy: 0.001, "height \(height)")
            if tiles.rows > 1 { XCTAssertLessThanOrEqual(tiles.rowsHeight, height + 0.001) }
        }
        // A width that keeps no tile in its bounds: the nearest.
        XCTAssertEqual(layout(200, 600).columns, 1)
        XCTAssertEqual(layout(200, 600).tileWidth, 200, accuracy: 0.001)
        XCTAssertEqual(layout(5_000, 600).columns, 12)
        // Nothing to lay out still gives one tile.
        XCTAssertEqual(layout(0, 0).columns, 1)
        XCTAssertEqual(layout(0, 0).rows, 1)
    }

    func testDenseTilesKeepSmallGapsAndWholeRowsWhenTheColumnSlides() {
        for width in [1_400.0, 1_740.0] {
            for height in [740.0, 900.0] {
                let tiles = DeskChannelTiles.layout(width: width, height: height, gap: 4, caption: 50,
                                                     rowGap: 12, smallest: 255, largest: 374,
                                                     maximumGapMultiplier: 1)
                XCTAssertGreaterThanOrEqual(tiles.rows, 2)
                XCTAssertGreaterThanOrEqual(tiles.tileWidth, 255)
                XCTAssertLessThanOrEqual(tiles.tileWidth, 374)
                XCTAssertEqual(tiles.columnGap, 4, accuracy: 0.001)
                XCTAssertEqual(tiles.rowGap, 12, accuracy: 0.001)
                XCTAssertLessThanOrEqual(tiles.rowsHeight, height + 0.001)
                XCTAssertEqual(Double(tiles.columns) * tiles.tileWidth + Double(tiles.columns - 1) * tiles.columnGap,
                               width, accuracy: 0.001)
            }
        }
    }
}
