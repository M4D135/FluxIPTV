import Combine
import SwiftUI

// MARK: - A setting that a screen shows
//
// « on doit être comme une liseuse » (David, 14/12): what does not change is
// not drawn again. `@AppStorage` follows a key by key-value observing, which
// reads the dots of its name as a path: it cannot follow
// « fluxiptv.catalog.look.v1 », and falls back on the notification that says
// that some preference was written. Every view with such a key then started
// again at each write of any of them, an unchanged value included: the place
// of the remote a moment after each rest, the progress of a film, what the
// system keeps for itself. The screen of the catalogue reads twenty-nine
// settings: each write built it whole, with its keys, its sleeves and its dock
// (three screens and eighty-one sleeves for three presses, measured).
//
// Here that notification is heard once for the application, the values are
// compared, and only a view that shows a setting which changed starts again.

/// One preference, as the views that show it know it.
class FluxSettingCell: ObservableObject {
    let objectWillChange = ObservableObjectPublisher()
    fileprivate let key: String
    /// What the preferences hold, or nothing.
    fileprivate var stored: NSObject?

    fileprivate init(key: String) { self.key = key }

    /// Reads the preference again, and tells its views when it changed.
    fileprivate func readAgain() {
        let next = UserDefaults.standard.object(forKey: key) as? NSObject
        guard next != stored else { return }
        objectWillChange.send()
        stored = next
        changed()
    }
    fileprivate func changed() {}
}

/// The same, in the type its views read.
final class FluxSettingBox<Value>: FluxSettingCell {
    /// Nothing when the preference is absent, or holds what is no value.
    fileprivate private(set) var value: Value?
    private let decode: (NSObject) -> Value?
    private let encode: (Value) -> Any?

    fileprivate init(key: String, decode: @escaping (NSObject) -> Value?, encode: @escaping (Value) -> Any?) {
        self.decode = decode; self.encode = encode
        super.init(key: key)
        stored = UserDefaults.standard.object(forKey: key) as? NSObject
        changed()
    }

    fileprivate override func changed() { value = stored.flatMap(decode) }

    fileprivate func write(_ next: Value) {
        if let kept = encode(next) { UserDefaults.standard.set(kept, forKey: key) }
        else { UserDefaults.standard.removeObject(forKey: key) }
        // The notification of that write has already told it, on the main thread.
        readAgain()
    }
}

/// The settings that the screens of the application show, each read once.
final class FluxSettings {
    static let shared = FluxSettings()

    private struct Name: Hashable { let key: String; let type: ObjectIdentifier }
    private var cells: [Name: FluxSettingCell] = [:]
    private var watch: NSObjectProtocol?

    private init() {
        watch = NotificationCenter.default.addObserver(forName: UserDefaults.didChangeNotification, object: UserDefaults.standard, queue: nil) { [weak self] _ in
            if Thread.isMainThread { self?.readAgain() } else { DispatchQueue.main.async { self?.readAgain() } }
        }
    }

    private func readAgain() { for cell in cells.values { cell.readAgain() } }

    /// Views are made on the main thread, and nothing else asks for a setting here.
    fileprivate func box<Value>(_ key: String, decode: @escaping (NSObject) -> Value?, encode: @escaping (Value) -> Any?) -> FluxSettingBox<Value> {
        let name = Name(key: key, type: ObjectIdentifier(Value.self))
        if let known = cells[name] as? FluxSettingBox<Value> { return known }
        let box = FluxSettingBox(key: key, decode: decode, encode: encode)
        cells[name] = box
        return box
    }
}

/// `@AppStorage`, for a setting whose name has dots.
@propertyWrapper struct FluxSetting<Value>: DynamicProperty {
    @ObservedObject private var box: FluxSettingBox<Value>
    private let standard: Value

    private init(_ standard: Value, _ box: FluxSettingBox<Value>) { self.standard = standard; self.box = box }

    var wrappedValue: Value {
        get { box.value ?? standard }
        nonmutating set { box.write(newValue) }
    }
    var projectedValue: Binding<Value> {
        let box = box, standard = standard
        return Binding(get: { box.value ?? standard }, set: { box.write($0) })
    }
}

extension FluxSetting {
    init(wrappedValue: Value, _ key: String) where Value == Bool {
        // A preference given on a command line is a text.
        self.init(wrappedValue, FluxSettings.shared.box(key, decode: { ($0 as? Bool) ?? ($0 as? NSString)?.boolValue }, encode: { $0 }))
    }
    init(wrappedValue: Value, _ key: String) where Value == Int {
        self.init(wrappedValue, FluxSettings.shared.box(key, decode: { ($0 as? Int) ?? ($0 as? NSString)?.integerValue }, encode: { $0 }))
    }
    init(wrappedValue: Value, _ key: String) where Value == String {
        self.init(wrappedValue, FluxSettings.shared.box(key, decode: { $0 as? String }, encode: { $0 }))
    }
    init(wrappedValue: Value, _ key: String) where Value: RawRepresentable, Value.RawValue == String {
        self.init(wrappedValue, FluxSettings.shared.box(key, decode: { ($0 as? String).flatMap(Value.init(rawValue:)) }, encode: { $0.rawValue }))
    }
    init(wrappedValue: Value, _ key: String) where Value: RawRepresentable, Value.RawValue == Int {
        self.init(wrappedValue, FluxSettings.shared.box(key, decode: { ($0 as? Int).flatMap(Value.init(rawValue:)) }, encode: { $0.rawValue }))
    }
    /// A setting that may never have been chosen.
    init<Choice>(_ key: String) where Value == Choice?, Choice: RawRepresentable, Choice.RawValue == String {
        self.init(nil, FluxSettings.shared.box(key, decode: { ($0 as? String).flatMap(Choice.init(rawValue:)).map(Optional.some) }, encode: { $0?.rawValue }))
    }
}
