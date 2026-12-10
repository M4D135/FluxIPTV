import XCTest
#if canImport(ImageIO)
import ImageIO
#endif
@testable import FluxIPTVCore

final class SpaceAppearanceTests: XCTestCase {
    func testTheScreenInFrontIsTheOneWhoseLookIsShown() {
        XCTAssertEqual(FluxSpace.current(home: true, settings: false, searching: true, kind: .movie), .home)
        XCTAssertEqual(FluxSpace.current(home: false, settings: true, searching: true, kind: .movie), .settings)
        XCTAssertEqual(FluxSpace.current(home: false, settings: false, searching: true, kind: .movie), .search)
        XCTAssertEqual(FluxSpace.current(home: false, settings: false, searching: false, kind: .live), .live)
        XCTAssertEqual(FluxSpace.current(home: false, settings: false, searching: false, kind: .series), .series)
        XCTAssertEqual(Set(FluxSpace.allCases.map(\.title)).count, FluxSpace.allCases.count)
    }

    func testFavoritesCanKeepAndReleaseTheirOwnBackdropAndTheme() {
        for kind in IPTVMediaKind.allCases {
            XCTAssertEqual(FluxSpace.current(home: false, settings: false, searching: false, favorites: true, kind: kind), .favorites)
        }
        var choices = FluxBackdropChoices.defaults
        choices.set(.picture("tv-3"), for: .favorites)
        XCTAssertEqual(FluxBackdropChoices(stored: choices.stored).plan(for: .favorites), .picture("tv-3"))
        choices.follow(.favorites)
        XCTAssertFalse(choices.keepsOwn(.favorites))
        XCTAssertEqual(choices.plan(for: .favorites), choices.all)
        let themes = FluxDockThemeChoices.setting(.neon, for: .favorites, in: "movie=gel")
        XCTAssertEqual(FluxDockThemeChoices.theme(for: .favorites, all: .glass, stored: themes), .neon)
        XCTAssertEqual(FluxDockThemeChoices.setting(nil, for: .favorites, in: themes), "movie=gel")
    }

    func testAScreenKeepsItsOwnDockThemeAndTheOthersFollowAllScreens() {
        let stored = FluxDockThemeChoices.stored([.home: .phosphor, .live: .gel])
        XCTAssertEqual(stored, "home=phosphor,live=gel")
        XCTAssertEqual(FluxDockThemeChoices.theme(for: .home, all: .glass, stored: stored), .phosphor)
        XCTAssertEqual(FluxDockThemeChoices.theme(for: .live, all: .glass, stored: stored), .gel)
        XCTAssertEqual(FluxDockThemeChoices.theme(for: .movie, all: .neon, stored: stored), .neon)
        // What a later version saved, or a typing slip, is dropped.
        XCTAssertEqual(FluxDockThemeChoices.parse("home=phosphor, live = gel ,moon=glass,movie=chrome,=,x"), [.home: .phosphor, .live: .gel])
        let back = FluxDockThemeChoices.setting(nil, for: .home, in: stored)
        XCTAssertEqual(back, "live=gel")
        XCTAssertEqual(FluxDockThemeChoices.setting(.bevel, for: .search, in: back), "live=gel,search=bevel")
    }

    func testEveryDockThemeHasAFamilyANameAndAWordOfItsOwn() {
        XCTAssertEqual(Set(FluxDockTheme.allCases.map(\.title)).count, FluxDockTheme.allCases.count)
        XCTAssertEqual(FluxDockTheme.Family.allCases.flatMap(\.themes), FluxDockTheme.allCases)
        XCTAssertEqual(FluxDockTheme.Family.retro.themes, [.bevel, .eightColor, .fourColor, .greenDesk, .phosphor])
        XCTAssertTrue(FluxDockTheme.allCases.allSatisfy { !$0.subtitle.isEmpty })
        XCTAssertTrue(FluxDockTheme.phosphor.pixelated)
        XCTAssertFalse(FluxDockTheme.gel.pixelated)
    }

    func testEveryPictureIsFoundAgainFromWhatIsSaved() {
        XCTAssertEqual(FluxBackdropLibrary.all.count, FluxBackdropLibrary.art.count)
        for picture in FluxBackdropLibrary.all {
            XCTAssertEqual(FluxBackdropPicture(id: picture.id), picture)
            XCTAssertFalse(picture.title.isEmpty)
        }
        // The rooms of the 0.9.2 are gone: what was saved of them reads as nothing.
        XCTAssertNil(FluxBackdropPicture(id: "room:cinema-zen"))
        XCTAssertNil(FluxBackdropPicture(id: "art:not-shipped"))
        XCTAssertNil(FluxBackdropPicture(id: "cinema-zen"))
        for space in FluxSpace.allCases {
            XCTAssertFalse(FluxBackdropLibrary.pictures(for: space).isEmpty, space.rawValue)
            XCTAssertFalse(FluxBackdropLibrary.pictures(for: space, holding: .series).isEmpty, space.rawValue)
        }
        for kind in IPTVMediaKind.allCases {
            XCTAssertEqual(FluxBackdropLibrary.pictures(for: .home, holding: kind), [.art("favoris-festival")], "Palmarès, David 10/12")
        }
        XCTAssertEqual(FluxBackdropPicture(id: "art:reglages-1")?.title, "Cabine de projection")
        XCTAssertEqual(FluxBackdropLibrary.pictures(for: .search, holding: .live).map(\.id), ["art:recherche-1", "art:recherche-2", "art:recherche-3"])
        // Three more were drawn for the boutique, which no screen shows by itself.
        XCTAssertEqual(FluxBackdropLibrary.boutique.map(\.id), ["art:store-1", "art:store-2", "art:store-3"])
        XCTAssertEqual(FluxBackdropLibrary.art.first { $0.name == "store-2" }?.section, "Boutique")
        XCTAssertEqual(FluxBackdropLibrary.art.first { $0.name == "films-2" }?.section, "Films")
        // Neither the entrance hall nor the video store: David, 26/11.
        XCTAssertNil(FluxBackdropPicture(id: "art:films-3"))
        XCTAssertNil(FluxBackdropPicture(id: "art:series-1"))
        XCTAssertEqual(FluxBackdropPicture.art("tv-2").resource.folder, "Backdrops")
        XCTAssertEqual(FluxBackdropPicture.art("tv-2").title, "Loft panoramique")
        XCTAssertEqual(Set(FluxBackdropLibrary.art.map(\.name)).count, FluxBackdropLibrary.art.count)
    }

    /// Every picture the library names is shipped with the app.
    func testEveryDrawnPictureIsInTheBackdropsFolder() throws {
        let folder = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("FluxIPTVMac/Backdrops")
        for art in FluxBackdropLibrary.art {
            let file = folder.appendingPathComponent(art.name + ".jpg")
            XCTAssertTrue(FileManager.default.fileExists(atPath: file.path), file.lastPathComponent)
        }
        let shipped = try FileManager.default.contentsOfDirectory(atPath: folder.path).filter { $0.hasSuffix(".jpg") }
        XCTAssertEqual(Set(shipped), Set(FluxBackdropLibrary.art.map { $0.name + ".jpg" }), "a picture of the folder that no screen offers")
    }

    /// The Apple TV has the same pictures at the size it decodes them,
    /// 1920 × 1080 (0.9.10, scripts/make-tv-backdrops.swift).
    func testTheAppleTVHasEachPictureAtTheSizeItShowsIt() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let mac = root.appendingPathComponent("FluxIPTVMac/Backdrops")
        let tv = root.appendingPathComponent("FluxIPTVMac/BackdropsTV/Backdrops")
        let names = try FileManager.default.contentsOfDirectory(atPath: mac.path).filter { $0.hasSuffix(".jpg") }.sorted()
        XCTAssertFalse(names.isEmpty)
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: tv.path).filter { $0.hasSuffix(".jpg") }.sorted(), names)
        #if canImport(ImageIO)
        for name in names {
            let source = try XCTUnwrap(CGImageSourceCreateWithURL(tv.appendingPathComponent(name) as CFURL, nil), name)
            let properties = try XCTUnwrap(CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any], name)
            XCTAssertEqual(properties[kCGImagePropertyPixelWidth] as? Int, 1920, name)
            XCTAssertEqual(properties[kCGImagePropertyPixelHeight] as? Int, 1080, name)
        }
        #endif
    }

    func testPicturesAreChosenAndPutInOrder() {
        var plan = FluxBackdropPlan(mode: .pictures)
        let a = FluxBackdropPicture.art("films-2"), b = FluxBackdropPicture.art("tv-1"), c = FluxBackdropPicture.art("series-3")
        plan.toggle(a); plan.toggle(b); plan.toggle(c)
        XCTAssertEqual(plan.shown, [a, b, c])
        plan.move(at: 2, by: -1)
        XCTAssertEqual(plan.shown, [a, c, b])
        plan.move(at: 0, by: -1)
        XCTAssertEqual(plan.shown, [a, c, b], "the first stays first")
        plan.move(at: 0, by: 5)
        XCTAssertEqual(plan.shown, [c, b, a], "a move beyond the end stops at it")
        plan.toggle(b)
        XCTAssertEqual(plan.shown, [c, a])
        XCTAssertTrue(plan.contains(a)); XCTAssertFalse(plan.contains(b))
        // A picture that is no longer shipped is left out.
        plan.pictures.insert("room:cinema-zen", at: 0)
        XCTAssertEqual(plan.shown, [c, a])
        // The automatic pictures and the plain colour show no chosen picture.
        plan.mode = .automatic
        XCTAssertEqual(plan.shown, [])
    }

    func testTheSlideshowFollowsTheClock() {
        let plan = FluxBackdropPlan(mode: .pictures, interval: .seconds30, order: .listed)
        XCTAssertEqual(plan.slot(at: 0, count: 3).current, 0)
        XCTAssertEqual(plan.slot(at: 29.9, count: 3).current, 0)
        XCTAssertEqual(plan.slot(at: 30, count: 3).current, 1)
        XCTAssertEqual(plan.slot(at: 95, count: 3).current, 0)
        XCTAssertEqual(plan.slot(at: 95, count: 3).next, 1)
        XCTAssertEqual(plan.slot(at: 95, count: 3).change, 120)
        // One picture, or none, never changes.
        XCTAssertEqual(plan.slot(at: 95, count: 1).change, .infinity)
        XCTAssertEqual(plan.slot(at: 95, count: 0).current, 0)
        XCTAssertEqual(plan.slot(at: -10, count: 3).current, 2, "a clock before the reference date still counts")
    }

    func testAShuffledSlideshowShowsEveryPictureOnceARoundWithoutRepeatingOne() {
        let plan = FluxBackdropPlan(mode: .pictures, interval: .seconds15, order: .shuffled)
        let count = 5
        var previous: Int?
        for round in 0..<40 {
            var seen: Set<Int> = []
            for step in 0..<count {
                let time = Double((round * count + step) * 15) + 1
                let slot = plan.slot(at: time, count: count)
                seen.insert(slot.current)
                if let previous { XCTAssertNotEqual(slot.current, previous, "round \(round), step \(step)") }
                previous = slot.current
                XCTAssertEqual(slot.next, plan.slot(at: time + 15, count: count).current)
            }
            XCTAssertEqual(seen, Set(0..<count), "round \(round)")
        }
        // Not the order of the list in every round.
        let firsts = Set((0..<12).map { plan.slot(at: Double($0 * count * 15) + 1, count: count).current })
        XCTAssertGreaterThan(firsts.count, 1)
    }

    func testAllScreensShareOnePlanAndAScreenMayKeepItsOwn() {
        var choices = FluxBackdropChoices()
        XCTAssertEqual(choices.plan(for: .home), .automatic)
        let pictures = FluxBackdropPlan(mode: .pictures, pictures: ["art:films-1", "art:series-2"], interval: .minutes5, order: .shuffled)
        choices.set(pictures, for: nil)
        XCTAssertEqual(choices.plan(for: .search), pictures)
        choices.set(FluxBackdropPlan(mode: .plain), for: .settings)
        XCTAssertEqual(choices.plan(for: .settings).mode, .plain)
        XCTAssertTrue(choices.keepsOwn(.settings)); XCTAssertFalse(choices.keepsOwn(.home))
        // A plan for all screens leaves those that keep their own alone.
        choices.set(.automatic, for: nil)
        XCTAssertEqual(choices.plan(for: .settings).mode, .plain)
        XCTAssertEqual(choices.plan(for: .home), .automatic)
        choices.follow(.settings)
        XCTAssertEqual(choices.plan(for: .settings), .automatic)
        choices.set(pictures, for: .live); choices.set(pictures, for: .movie)
        XCTAssertTrue(choices.anyOwn)
        choices.sameEverywhere()
        XCTAssertFalse(choices.anyOwn)
    }

    func testWhatIsSavedComesBackAndAnOlderSaveStillReads() {
        var choices = FluxBackdropChoices()
        choices.set(FluxBackdropPlan(mode: .pictures, pictures: ["art:reglages-3"], interval: .seconds15, order: .shuffled, transition: .cut), for: .home)
        let stored = choices.stored
        XCTAssertEqual(FluxBackdropChoices(stored: stored), choices)
        // Nothing saved, or nothing readable: the pictures of a new install.
        XCTAssertEqual(FluxBackdropChoices(stored: ""), .defaults)
        XCTAssertEqual(FluxBackdropChoices(stored: "{broken"), .defaults)
        // A plan saved before the transitions existed takes the fade.
        let older = #"{"all":{"mode":"plain"},"own":{"home":{"mode":"pictures","pictures":["room:cinema-zen"],"interval":300}}}"#
        let read = FluxBackdropChoices(stored: older)
        XCTAssertEqual(read.all.mode, .plain)
        XCTAssertEqual(read.plan(for: .home).interval, .minutes5)
        XCTAssertEqual(read.plan(for: .home).transition, .fade)
        XCTAssertEqual(read.plan(for: .home).order, .listed)
    }

    /// The choices are decoded once for each text kept (0.9.10): read again,
    /// after another text or the same one, they are those of their text.
    /// Its cache lives on the main actor, where the tests run: a class
    /// whose tests are not all isolated alike does not build under Linux.
    func testTheChoicesReadAgainAreThoseOfTheirText() { MainActor.assumeIsolated {
        var choices = FluxBackdropChoices()
        choices.set(FluxBackdropPlan(mode: .pictures, pictures: ["art:films-1"], interval: .seconds15, order: .shuffled, transition: .cut), for: .movie)
        let saved = choices.stored
        let older = #"{"all":{"mode":"plain"}}"#
        for stored in [saved, saved, "", "{broken", FluxBackdropChoices.defaults.stored, older, saved, "", older] {
            XCTAssertEqual(FluxBackdropChoices.reading(stored), FluxBackdropChoices(stored: stored), stored)
        }
        XCTAssertEqual(FluxBackdropChoices.reading(saved), choices)
    } }

    func testANewInstallShowsTheHomeArtworkAndTheCategoryDefaults() {
        let defaults = FluxBackdropChoices.defaults
        XCTAssertEqual(defaults.all, .automatic)
        let chosen: [FluxSpace: String] = [.home: "favoris-festival", .favorites: "recherche-2", .live: "tv-1", .movie: "films-1",
                                           .series: "series-2", .search: "recherche-1", .settings: "reglages-3"]
        for space in chosen.keys {
            let plan = defaults.plan(for: space)
            XCTAssertTrue(defaults.keepsOwn(space), "\(space)")
            XCTAssertEqual(plan.mode, .pictures, "\(space)")
            // Each one is a picture the app holds.
            XCTAssertEqual(plan.shown, [.art(chosen[space] ?? "")], "\(space)")
        }
        // What is saved from them comes back the same.
        XCTAssertEqual(FluxBackdropChoices(stored: defaults.stored), defaults)
    }

    /// The choices themselves, as the Apple TV of the living room saved them
    /// on 27/11 and as they were read from it: the defaults are these.
    func testPreviouslySavedAppleTVChoicesArePreserved() {
        let saved = #"{"all":{"interval":60,"mode":"automatic","order":"listed","pictures":[],"transition":"fade"},"own":{"home":{"interval":60,"mode":"pictures","order":"listed","pictures":["art:recherche-2"],"transition":"fade"},"live":{"interval":60,"mode":"pictures","order":"listed","pictures":["art:tv-1"],"transition":"fade"},"movie":{"interval":60,"mode":"pictures","order":"listed","pictures":["art:films-1"],"transition":"fade"},"search":{"interval":60,"mode":"pictures","order":"listed","pictures":["art:recherche-1"],"transition":"fade"},"series":{"interval":60,"mode":"pictures","order":"listed","pictures":["art:series-2"],"transition":"fade"},"settings":{"interval":60,"mode":"pictures","order":"listed","pictures":["art:reglages-3"],"transition":"fade"}}}"#
        let previous = FluxBackdropChoices(stored: saved)
        XCTAssertEqual(previous.plan(for: .home), .picture("recherche-2"))
        XCTAssertFalse(previous.keepsOwn(.favorites))
        let cabin = FluxBackdropChoices(stored: #"{"own":{"home":{"mode":"pictures","pictures":["art:reglages-1"]}}}"#)
        XCTAssertEqual(cabin.plan(for: .home).shown, [.art("reglages-1")])
    }

    func testThePresetsGoFromTheLightestToTheRichest() {
        XCTAssertEqual(FluxQualityPreset.matching(glass: false, motion: false, backdrops: true, livePreview: true, glint: .edge), .fluid)
        // The pictures turned off are no preset: Fluide keeps them (0.9.11).
        XCTAssertNil(FluxQualityPreset.matching(glass: false, motion: false, backdrops: false, livePreview: true, glint: .edge))
        XCTAssertTrue(FluxQualityPreset.allCases.allSatisfy(\.backdrops))
        // Every preset starts the preview of a channel (0.9.17), and each
        // step down takes away first what shows the least: the reflection
        // of the panel, then the movements and the glass.
        XCTAssertTrue(FluxQualityPreset.allCases.allSatisfy { $0.livePreview(modest: false) })
        // « ameliore la fluidité sur les machines faibles » (David, 10/12) : on one of the
        // slowest machines Fluide also stops the automatic preview, as the page does on a
        // television; the richer presets keep it.
        XCTAssertFalse(FluxQualityPreset.fluid.livePreview(modest: true))
        XCTAssertTrue(FluxQualityPreset.balanced.livePreview(modest: true) && FluxQualityPreset.quality.livePreview(modest: true))
        XCTAssertEqual(FluxQualityPreset.matching(glass: false, motion: false, backdrops: true, livePreview: false, glint: .edge, modest: true), .fluid)
        XCTAssertNil(FluxQualityPreset.matching(glass: false, motion: false, backdrops: true, livePreview: true, glint: .edge, modest: true))
        XCTAssertEqual(FluxQualityPreset.matching(glass: true, motion: true, backdrops: true, livePreview: true, glint: .glint, modest: true), .quality)
        XCTAssertNotEqual(FluxQualityPreset.fluid.subtitle(modest: true), FluxQualityPreset.fluid.subtitle())
        XCTAssertEqual(FluxQualityPreset.quality.subtitle(modest: true), FluxQualityPreset.quality.subtitle())
        XCTAssertNil(FluxQualityPreset.matching(glass: false, motion: false, backdrops: true, livePreview: false, glint: .edge))
        XCTAssertEqual(FluxQualityPreset.matching(glass: true, motion: true, backdrops: true, livePreview: true, glint: .edge), .balanced)
        XCTAssertEqual(FluxQualityPreset.matching(glass: true, motion: true, backdrops: true, livePreview: true, glint: .glint), .quality)
        XCTAssertNil(FluxQualityPreset.matching(glass: false, motion: true, backdrops: true, livePreview: true, glint: .glint))
        // The settings of a new install are the richest preset.
        XCTAssertTrue(FluxQualityPreset.quality.glass && FluxQualityPreset.quality.motion && FluxQualityPreset.quality.backdrops)
    }
}
