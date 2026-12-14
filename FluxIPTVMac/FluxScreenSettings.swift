import SwiftUI

// MARK: - What the screens take from the settings
//
// Modifiers, and not values that the application reads for its screens: those
// of a television are given once to the controller of the pointer
// (`FluxRemoteHost`). What the application read for them stayed as it was at
// the launch, and a language, a colour of the selection, a larger text or
// another profile chosen on an Apple TV waited for the next one.

/// The settings of the device: the language, and the colour of the frame of
/// what is selected.
struct FluxDeviceSettings: ViewModifier {
    @FluxSetting(InterfaceLanguage.preferenceKey) private var language = "system"
    @FluxSetting(SelectionColor.storageKey) private var selectionColor: SelectionColor = .defaultValue

    func body(content: Content) -> some View {
        let code = InterfaceLanguage.resolve(language)
        content
            .environment(\.locale, Locale(identifier: code))
            .environment(\.layoutDirection, InterfaceLanguage.rightToLeft.contains(code) ? .rightToLeft : .leftToRight)
            .environment(\.fluxSelectionColor, selectionColor)
    }
}

/// The settings of the profile: the size of the text, the contrast, the
/// movements, and screens that start again when another profile is chosen.
struct FluxProfileSettings: ViewModifier {
    @EnvironmentObject private var library: IPTVLibrary
    let systemTypeSize: DynamicTypeSize
    let systemReduceMotion: Bool

    func body(content: Content) -> some View {
        if let message = library.personalStoreError {
            Text(message).padding()
        } else {
            let preferences = library.personalProfile.preferences
            let system = DeskTextScale.systemFactor(systemTypeSize), user = CGFloat(preferences.textScale)
            content.modifier(FluxProfileLook(session: library.personalSession, largeText: preferences.textScale > 1.3,
                                             textScale: user == 1 ? system : max(user, system),
                                             highContrast: preferences.highContrast,
                                             still: systemReduceMotion || preferences.reduceMotion))
        }
    }
}

/// Plain values, compared at a glance: what else the library publishes, at
/// every step of a load, leaves the screens alone.
private struct FluxProfileLook: ViewModifier {
    let session: UUID
    let largeText: Bool
    let textScale: CGFloat
    let highContrast: Bool
    let still: Bool

    func body(content: Content) -> some View {
        content
            .id(session)
            .dynamicTypeSize((largeText ? DynamicTypeSize.accessibility1 : .xSmall)...DynamicTypeSize.accessibility5)
            .contrast(highContrast ? 1.25 : 1)
            .onChange(of: textScale, initial: true) { _, value in
                if DeskTextScale.shared.value != value { DeskTextScale.shared.value = value }
            }
            .transaction {
                if still {
                    $0.animation = nil
                    $0.disablesAnimations = true
                }
            }
    }
}
