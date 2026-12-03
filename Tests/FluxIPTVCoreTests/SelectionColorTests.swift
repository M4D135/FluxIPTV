import XCTest
@testable import FluxIPTVCore

final class SelectionColorTests: XCTestCase {
    private func luminance(_ color: SelectionColor.Components) -> Double {
        func linear(_ value: Double) -> Double { value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4) }
        return 0.2126 * linear(color.red) + 0.7152 * linear(color.green) + 0.0722 * linear(color.blue)
    }
    private func contrast(_ a: SelectionColor.Components, _ b: SelectionColor.Components) -> Double {
        let (light, dark) = (max(luminance(a), luminance(b)), min(luminance(a), luminance(b)))
        return (light + 0.05) / (dark + 0.05)
    }

    func testRedIsTheColourOfTheSelectionUnlessAnotherIsChosen() {
        XCTAssertEqual(SelectionColor.defaultValue, .red)
        XCTAssertEqual(SelectionColor.resolve(nil), .red)
        XCTAssertEqual(SelectionColor.resolve("a colour of another version"), .red)
        XCTAssertEqual(SelectionColor.resolve("blue"), .blue)
    }

    func testWhatIsWrittenOnASelectedKeyIsRead() {
        for color in SelectionColor.allCases {
            XCTAssertGreaterThanOrEqual(contrast(color.ink, color.fill), 4.5, "\(color.title): the ink is lost on its plate.")
            XCTAssertEqual(color.darkInk, luminance(color.ink) < 0.5)
        }
    }

    /// The screens are dark: the frame tells itself from them, and from the
    /// plate that stands beside it on a filled key.
    func testTheFrameIsSeenOnADarkScreen() {
        for color in SelectionColor.allCases {
            XCTAssertGreaterThanOrEqual(contrast(color.frame, (0.06, 0.07, 0.10)), 3, "\(color.title): the frame is lost on the screen.")
        }
    }

    func testEveryColourHasANameOfItsOwn() {
        XCTAssertEqual(Set(SelectionColor.allCases.map(\.title)).count, SelectionColor.allCases.count)
        XCTAssertEqual(Set(SelectionColor.allCases.map(\.id)).count, SelectionColor.allCases.count)
    }
}
