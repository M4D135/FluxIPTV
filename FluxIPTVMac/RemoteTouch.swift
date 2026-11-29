import Foundation
import GameController
import Combine
#if os(tvOS)
import UIKit
#elseif FLUX_REMOTE_TOUCH_TESTING
import AppKit
#endif

#if os(tvOS) || FLUX_REMOTE_TOUCH_TESTING
/// Observes the finger relative to the physical centre of the Siri Remote.
/// No button handler, focus request, or synthetic navigation event is used.
/// State and publishers belong to the main actor, including device removal.
@MainActor final class RemoteTouch {
    static let shared = RemoteTouch()
    /// Current position is replayed when a different tile gains focus while
    /// the finger stays still. Right and down are positive; release is zero.
    let leans: AnyPublisher<CGSize, Never>
    /// The same, twenty times a second at most, for the oldest Apple TVs:
    /// what leans glides from one to the next (`FluxFocusLean`).
    let gentleLeans: AnyPublisher<CGSize, Never>
    /// For what does not have the focus: nothing ever comes.
    let still: AnyPublisher<CGSize, Never> = Empty(completeImmediately: false).eraseToAnyPublisher()
    private let subject = CurrentValueSubject<CGSize, Never>(.zero)
    private var state = RemoteTouchLeanState()
    private var observers: [NSObjectProtocol] = []
    private var acceptingTouches = true
    private var attachments: [ObjectIdentifier: Attachment] = [:]

    private struct Attachment {
        let token: UUID
        let pad: GCMicroGamepad
        let originalAbsolute: Bool
        let originalHandler: GCControllerDirectionPadValueChangedHandler?
    }

    private init() {
        leans = subject.removeDuplicates().eraseToAnyPublisher()
        gentleLeans = subject.removeDuplicates().throttle(for: .milliseconds(50), scheduler: DispatchQueue.main, latest: true)
            .eraseToAnyPublisher()
        observers.append(NotificationCenter.default.addObserver(forName: .GCControllerDidConnect, object: nil, queue: .main) { [weak self] note in
            MainActor.assumeIsolated {
                if let controller = note.object as? GCController { self?.attach(controller) }
            }
        })
        observers.append(NotificationCenter.default.addObserver(forName: .GCControllerDidDisconnect, object: nil, queue: .main) { [weak self] note in
            MainActor.assumeIsolated {
                if let controller = note.object as? GCController { self?.detach(controller) }
            }
        })
        #if os(tvOS)
        let resign = UIApplication.willResignActiveNotification
        let activate = UIApplication.didBecomeActiveNotification
        #else
        let resign = NSApplication.willResignActiveNotification
        let activate = NSApplication.didBecomeActiveNotification
        #endif
        observers.append(NotificationCenter.default.addObserver(forName: resign, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.acceptingTouches = false
                self?.state.reset()
                self?.publish()
            }
        })
        observers.append(NotificationCenter.default.addObserver(forName: activate, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.acceptingTouches = true }
        })
        #if !FLUX_REMOTE_TOUCH_TESTING
        GCController.controllers().forEach(attach)
        #endif
    }

    private func attach(_ controller: GCController) {
        let identity = ObjectIdentifier(controller)
        guard attachments[identity] == nil, let pad = controller.microGamepad, pad.dpad.isAnalog else { return }
        let token = UUID()
        let previous = pad.dpad.valueChangedHandler
        attachments[identity] = Attachment(token: token, pad: pad, originalAbsolute: pad.reportsAbsoluteDpadValues,
                                            originalHandler: previous)
        // This changes the Game Controller coordinates only. UIKit continues
        // to own Siri Remote swipes, Select, Menu, and the native focus engine.
        pad.reportsAbsoluteDpadValues = true
        pad.dpad.valueChangedHandler = { [weak self] input, x, y in
            // Preserve a pre-existing observer. RemoteInputBridge never binds
            // on tvOS, and TVPointer reads UIKit events, not this handler.
            previous?(input, x, y)
            let analog = input.isAnalog
            DispatchQueue.main.async { [weak self] in
                guard let self, self.acceptingTouches, self.attachments[identity]?.token == token else { return }
                self.state.receive(source: token, x: Double(x), y: Double(y), isAnalog: analog)
                self.publish()
            }
        }
        if acceptingTouches {
            state.receive(source: token, x: Double(pad.dpad.xAxis.value), y: Double(pad.dpad.yAxis.value), isAnalog: pad.dpad.isAnalog)
            publish()
        }
    }

    private func detach(_ controller: GCController) {
        guard let attachment = attachments.removeValue(forKey: ObjectIdentifier(controller)) else { return }
        attachment.pad.dpad.valueChangedHandler = attachment.originalHandler
        attachment.pad.reportsAbsoluteDpadValues = attachment.originalAbsolute
        state.disconnect(source: attachment.token)
        publish()
    }

    private func publish() {
        let position = state.position
        let value = CGSize(width: position.x, height: position.y)
        if subject.value != value { subject.send(value) }
    }

    #if FLUX_CATALOG_UI_TESTING
    /// A bench has no thumb: it places one.
    private let fixtureSource = UUID()
    func place(_ lean: CGSize) {
        state.receive(source: fixtureSource, x: Double(lean.width), y: -Double(lean.height), isAnalog: true)
        publish()
    }
    #endif
}
#endif
