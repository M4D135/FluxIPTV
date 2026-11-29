#if os(tvOS) && FLUX_CATALOG_UI_TESTING
import Foundation
import Combine

/// Deterministic screenshot preview only. Production tvOS uses the native
/// highlight hover effect and never attaches a Game Controller observer.
@MainActor final class RemoteTouch {
    static let shared = RemoteTouch()
    let leans: AnyPublisher<CGSize, Never>
    let still: AnyPublisher<CGSize, Never> = Empty(completeImmediately: false).eraseToAnyPublisher()
    private let subject = CurrentValueSubject<CGSize, Never>(.zero)

    private init() { leans = subject.removeDuplicates().eraseToAnyPublisher() }

    /// An explicitly synthetic pose, replayed if focus changes in the capture.
    func place(_ lean: CGSize) {
        let pose = FocusLeanPosition(x: Double(lean.width), y: Double(lean.height))
        let value = CGSize(width: pose.x, height: pose.y)
        if subject.value != value { subject.send(value) }
    }
}
#endif
