import SwiftUI
import Combine
#if os(macOS)
import AppKit
#endif

@main
struct FluxIPTVApp: App {
    @AppStorage(InterfaceLanguage.preferenceKey) private var language = "system"
    /// The colour of the frame of what is selected, read everywhere.
    @AppStorage(SelectionColor.storageKey) private var selectionColor: SelectionColor = .defaultValue
    @StateObject private var library = IPTVLibrary()
    @StateObject private var playback = PlaybackController()

    init() {
        MediaThemePreferences.migrateLegacy(in: .standard)
        // The keys the 0.9.17 retired: the dock and the preview of a channel
        // start from their defaults after the update.
        FluxRetiredPreferences.forget()
        // The compact dock positions are gone: the bar under the column is
        // read as the bottom bar, the bar above the column as the top bar.
        FluxDockPosition.migrate()
        DeskBackBehavior.migrate()
        FluxDockZoom.migrate()
        let defaults = UserDefaults.standard
        if defaults.object(forKey: DockShelf.resumeKey) == nil {
            defaults.set(defaults.object(forKey: DockShelf.recentsKey) as? Bool ?? true, forKey: DockShelf.resumeKey)
        }
        // The graphics of this machine, with « Automatique ».
        FluxGraphics.applyAutomatic()
    }

    var body: some Scene {
        WindowGroup {
            #if os(tvOS)
            // The screens of a television stand under the controller of the
            // pointer, for the remote in the mode « Souris ».
            FluxRemoteHost {
                ContentView()
                    #if !FLUX_APP_STORE
                    .modifier(FluxPlatformUpdate())
                    #endif
                    .environment(\.locale, Locale(identifier: InterfaceLanguage.resolve(language)))
                    .environment(\.layoutDirection, InterfaceLanguage.rightToLeft.contains(InterfaceLanguage.resolve(language)) ? .rightToLeft : .leftToRight)
                    .environment(\.fluxSelectionColor, selectionColor)
                    .environmentObject(library)
                    .environmentObject(playback)
                    .preferredColorScheme(.dark)
            }
            #else
            ContentView()
                #if os(iOS) && !FLUX_APP_STORE
                .modifier(FluxPlatformUpdate())
                #endif
                .environment(\.locale, Locale(identifier: InterfaceLanguage.resolve(language)))
                .environment(\.layoutDirection, InterfaceLanguage.rightToLeft.contains(InterfaceLanguage.resolve(language)) ? .rightToLeft : .leftToRight)
                .environment(\.fluxSelectionColor, selectionColor)
                .environmentObject(library)
                .environmentObject(playback)
                .preferredColorScheme(.dark)
                #if os(macOS)
                #if canImport(Sparkle) && !FLUX_APP_STORE
                .onAppear { FluxMacUpdate.shared.start() }
                #endif
                .onReceive(NotificationCenter.default.publisher(for:NSApplication.willTerminateNotification)) { _ in
                    library.flushBrowsingPreferences()
                    playback.stop()
                }
                #endif
            #endif
        }
        #if os(macOS)
        .defaultSize(width: 1440, height: 850)
        #if canImport(Sparkle) && !FLUX_APP_STORE
        .commands {
            CommandGroup(after: .appInfo) {
                Button(InterfaceLanguage.text("Rechercher une mise à jour…")) { FluxMacUpdate.shared.check() }
            }
        }
        #endif
        #endif
    }
}
