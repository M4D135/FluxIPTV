import XCTest
import Foundation
@testable import FluxIPTVCore

final class ThemeColoursTests: XCTestCase {
    private func withDefaults(_ body: (UserDefaults) throws -> Void) rethrows {
        let name = "FluxIPTV.Tests.ThemeColours.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: name)!
        defer { defaults.removePersistentDomain(forName: name) }
        try body(defaults)
    }

    /// The colours of Réglages › Interface, up to the 0.9.12, keep their
    /// values and their names: what was shown is shown again.
    func testTheColoursOfTheEarlierVersionsAreTheSame() {
        for legacy in VideoClubTheme.allCases {
            let palette = FluxPalette(legacy)
            XCTAssertEqual(palette.rawValue, legacy.rawValue)
            XCTAssertEqual(palette.ground, legacy.palette.wall, "\(legacy)")
            XCTAssertEqual(palette.accent, legacy.palette.accent, "\(legacy)")
            XCTAssertEqual(palette.second, legacy.palette.second, "\(legacy)")
        }
    }

    func testEveryThemeBringsItsColoursAndGlassKeepsCyanAndPink() {
        XCTAssertEqual(FluxDockTheme.defaultValue.colours, .neo90)
        XCTAssertEqual(FluxDockTheme.phosphor.colours, .phosphor)
        XCTAssertEqual(FluxDockTheme.artDeco.colours, .artDeco)
        XCTAssertEqual(Set(FluxDockTheme.allCases.map(\.colours)), Set(FluxPalette.allCases),
                       "Some colours are brought by no theme.")
    }

    func testThePalettesAreDistinctAndDrawable() {
        XCTAssertEqual(Set(FluxPalette.allCases.map(\.title)).count, FluxPalette.allCases.count)
        XCTAssertEqual(Set(FluxPalette.allCases.map(\.subtitle)).count, FluxPalette.allCases.count)
        for (index, palette) in FluxPalette.allCases.enumerated() {
            for colour in [palette.ground, palette.accent, palette.second] {
                for component in [colour.x, colour.y, colour.z] {
                    XCTAssertTrue((0...1).contains(component), "\(palette)")
                }
            }
            for other in FluxPalette.allCases.dropFirst(index + 1) {
                XCTAssertNotEqual(palette.accent, other.accent, "\(palette) and \(other)")
            }
        }
    }

    func testAChoiceIsSavedAndReadBack() {
        XCTAssertEqual(FluxPaletteChoice.allCases.count, FluxPalette.allCases.count + 1)
        XCTAssertEqual(FluxPaletteChoice.allCases.first, .theme)
        for choice in FluxPaletteChoice.allCases {
            XCTAssertEqual(FluxPaletteChoice(stored: choice.stored), choice)
        }
        XCTAssertEqual(Set(FluxPaletteChoice.allCases.map(\.id)).count, FluxPaletteChoice.allCases.count)
        // Nothing saved, or colours of a later version: those of the theme.
        XCTAssertEqual(FluxPaletteChoice(stored: ""), .theme)
        XCTAssertEqual(FluxPaletteChoice(stored: "aurora"), .theme)
        XCTAssertEqual(FluxPaletteChoice.theme.resolved(with: .phosphor), .phosphor)
        XCTAssertEqual(FluxPaletteChoice.palette(.zen).resolved(with: .phosphor), .zen)
        XCTAssertEqual(FluxPaletteChoice.theme.title, "Celles du thème")
    }

    func testAScreenKeepsItsColoursOrFollowsAllScreens() {
        let stored = FluxPaletteChoices.stored([.home: .palette(.phosphor), .live: .theme])
        XCTAssertEqual(stored, "home=phosphor,live=theme")
        XCTAssertEqual(FluxPaletteChoices.choice(for: .home, all: "", stored: stored), .palette(.phosphor))
        XCTAssertEqual(FluxPaletteChoices.choice(for: .live, all: "zen", stored: stored), .theme)
        XCTAssertEqual(FluxPaletteChoices.choice(for: .movie, all: "zen", stored: stored), .palette(.zen))
        XCTAssertEqual(FluxPaletteChoices.choice(for: .movie, all: "", stored: stored), .theme)
        XCTAssertEqual(FluxPaletteChoices.parse("home=phosphor, live = theme ,moon=zen,movie=chrome,=,x"),
                       [.home: .palette(.phosphor), .live: .theme])
        var edited = FluxPaletteChoices.setting(.palette(.artDeco), for: .series, in: stored)
        XCTAssertEqual(edited, "home=phosphor,live=theme,series=artDeco")
        edited = FluxPaletteChoices.setting(nil, for: .home, in: edited)
        XCTAssertEqual(edited, "live=theme,series=artDeco")
        XCTAssertEqual(FluxPaletteChoices.setting(nil, for: .live, in: "live=theme"), "")
    }

    @MainActor
    func testTheColoursOfAScreenFollowItsTheme() {
        func palette(_ space: FluxSpace, all theme: FluxDockTheme = .glass, themes: String = "",
                     colours: String = "", own: String = "") -> FluxPalette {
            FluxPaletteChoices.palette(for: space, allTheme: theme, spaceThemes: themes, all: colours, stored: own)
        }
        // A new install: Verre, and its cyan and pink, on every screen.
        for space in FluxSpace.allCases { XCTAssertEqual(palette(space), .neo90) }
        XCTAssertEqual(palette(.movie, all: .phosphor), .phosphor)
        // A screen that keeps its theme takes its colours.
        XCTAssertEqual(palette(.live, themes: "live=artDeco"), .artDeco)
        XCTAssertEqual(palette(.movie, themes: "live=artDeco"), .neo90)
        // Colours kept win over those of the theme, on all screens or one.
        XCTAssertEqual(palette(.live, themes: "live=artDeco", colours: "zen"), .zen)
        XCTAssertEqual(palette(.live, themes: "live=artDeco", colours: "zen", own: "live=theme"), .artDeco)
        XCTAssertEqual(palette(.series, all: .phosphor, own: "series=midnight"), .midnight)
        // What is read again gives the same, the cache aside.
        XCTAssertEqual(palette(.live, themes: "live=gel"), .future)
        XCTAssertEqual(palette(.live, themes: "live=artDeco"), .artDeco)
    }

    func testANewInstallTakesTheColoursOfTheTheme() {
        withDefaults { defaults in
            MediaThemePreferences.migrateLegacy(in: defaults)
            FluxPaletteChoices.migrate(in: defaults)
            XCTAssertEqual(defaults.string(forKey: FluxPaletteChoices.storageKey), "")
            XCTAssertNil(defaults.object(forKey: FluxPaletteChoices.allKey))
        }
    }

    func testColoursChangedForAKindStayWithItsScreen() {
        withDefaults { defaults in
            defaults.set("artDeco", forKey: MediaThemePreferences.cinemaKey)
            defaults.set("zen", forKey: MediaThemePreferences.seriesKey)
            defaults.set("neo90", forKey: MediaThemePreferences.tvKey)
            MediaThemePreferences.migrateLegacy(in: defaults)
            FluxPaletteChoices.migrate(in: defaults)
            XCTAssertEqual(FluxPaletteChoices.parse(defaults.string(forKey: FluxPaletteChoices.storageKey) ?? "x"),
                           [.movie: .palette(.artDeco), .series: .palette(.zen)])
            XCTAssertNil(defaults.object(forKey: FluxPaletteChoices.allKey))
        }
        // The club of the 0.8 gave its colours to the films and the series.
        withDefaults { defaults in
            defaults.set("vintage70", forKey: MediaThemePreferences.legacyClubKey)
            MediaThemePreferences.migrateLegacy(in: defaults)
            FluxPaletteChoices.migrate(in: defaults)
            XCTAssertEqual(defaults.string(forKey: FluxPaletteChoices.storageKey), "movie=vintage70,series=vintage70")
        }
    }

    func testTheSameColoursForEveryKindBecomeThoseOfAllScreens() {
        withDefaults { defaults in
            for kind in IPTVMediaKind.allCases { defaults.set("midnight", forKey: MediaThemePreferences.key(for: kind)) }
            FluxPaletteChoices.migrate(in: defaults)
            XCTAssertEqual(defaults.string(forKey: FluxPaletteChoices.allKey), "midnight")
            XCTAssertEqual(defaults.string(forKey: FluxPaletteChoices.storageKey), "")
        }
        // Colours already chosen for all screens win.
        withDefaults { defaults in
            for kind in IPTVMediaKind.allCases { defaults.set("midnight", forKey: MediaThemePreferences.key(for: kind)) }
            defaults.set("theme", forKey: FluxPaletteChoices.allKey)
            FluxPaletteChoices.migrate(in: defaults)
            XCTAssertEqual(defaults.string(forKey: FluxPaletteChoices.allKey), "theme")
        }
    }

    func testTheMigrationRunsOnceAndKeepsWhatIsSaved() {
        withDefaults { defaults in
            defaults.set("future", forKey: MediaThemePreferences.tvKey)
            MediaThemePreferences.migrateLegacy(in: defaults)
            FluxPaletteChoices.migrate(in: defaults)
            XCTAssertEqual(defaults.string(forKey: FluxPaletteChoices.storageKey), "live=future")
            // The screen is given the colours of its theme again; the old
            // value left in its key does not come back.
            defaults.set("", forKey: FluxPaletteChoices.storageKey)
            FluxPaletteChoices.migrate(in: defaults)
            XCTAssertEqual(defaults.string(forKey: FluxPaletteChoices.storageKey), "")
        }
        withDefaults { defaults in
            defaults.set("zen", forKey: MediaThemePreferences.cinemaKey)
            defaults.set("home=phosphor", forKey: FluxPaletteChoices.storageKey)
            FluxPaletteChoices.migrate(in: defaults)
            XCTAssertEqual(defaults.string(forKey: FluxPaletteChoices.storageKey), "home=phosphor")
        }
    }
}
