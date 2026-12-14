import SwiftUI
import Combine
#if os(macOS)
import AppKit
#endif

@main
struct FluxIPTVApp: App {
    @Environment(\.dynamicTypeSize) private var systemTypeSize
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion
    @StateObject private var library = IPTVLibrary()
    @StateObject private var playback = PlaybackController()

    init() {
        // VLC writes the address of a stream that fails, with the account in it.
        setenv("VLC_VERBOSE", "-1", 0)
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
        // How many of the titles watched last the bar shows, where it was told to show none.
        if defaults.object(forKey: DockShelf.recentCountKey) == nil, defaults.object(forKey: DockShelf.recentsKey) as? Bool == false {
            defaults.set(0, forKey: DockShelf.recentCountKey)
        }
        // The graphics of this machine, with « Automatique ».
        FluxGraphics.applyAutomatic()
    }

    private var screens: some View {
        ContentView()
            .modifier(FluxProfileSettings(systemTypeSize: systemTypeSize, systemReduceMotion: systemReduceMotion))
            #if !os(macOS) && !FLUX_APP_STORE
            .modifier(FluxPlatformUpdate())
            #endif
            .environmentObject(library)
            .environmentObject(playback)
            .preferredColorScheme(.dark)
    }

    var body: some Scene {
        WindowGroup {
            #if os(tvOS)
            // The screens of a television stand under the controller of the
            // pointer, for the remote in the mode « Souris ».
            FluxRemoteHost { screens }
            #else
            screens.modifier(FluxDeviceSettings())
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
