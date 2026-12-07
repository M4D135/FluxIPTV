import Foundation

/// TV previews have their own preference, independent of case-back trailers.
public enum LiveTVPreviewDelay: Int, CaseIterable, Identifiable, Sendable {
    case one = 1, three = 3, five = 5, ten = 10
    /// The preview on, after one second, everywhere, Apple TV included:
    /// « par défaut, aperçu tv 1s » (David, 26/11), then « apercu automatique
    /// des chaines tv activé 1s par defaut aussi » (28/11, asked again at
    /// 23 h). Both keys changed with the 0.9.17: the Fluide of an Apple TV HD
    /// turned the preview off until then, and a device that an earlier
    /// version had set starts the preview after one second after the update,
    /// as a new one does (`FluxRetiredPreferences`).
    public static let storageKey = "fluxiptv.liveTV.previewDelay.v2"
    public static let automaticKey = "fluxiptv.liveTV.automaticPreview.v2"
    public static let defaultValue: Self = .one
    public static var platformDefault: Self { defaultValue }
    public var id: Int { rawValue }
    public var title: String { rawValue == 1 ? "1 seconde" : "\(rawValue) secondes" }
}

/// What the versions before the 0.9.17 kept under the keys it retired: the
/// dock shown, the automatic preview of a channel and its delay, and the mark
/// of the migration of the three seconds of the 0.9.3. Nothing reads them any
/// more; the launch removes them where they are left.
public enum FluxRetiredPreferences {
    /// The 0.9.60 retired the setting of the guide: it is always read (David,
    /// 7/12). The saved "guide désactivé" is dropped where it is left.
    public static let keys = ["fluxiptv.dock.shown.v1", "fluxiptv.liveTV.automaticPreview.v1",
                              "fluxiptv.liveTV.previewDelay.v1", "fluxiptv.liveTV.previewDelay.migrated.v2",
                              "fluxiptv.guide.enabled"]

    public static func forget(_ defaults: UserDefaults = .standard) {
        for key in keys where defaults.object(forKey: key) != nil { defaults.removeObject(forKey: key) }
    }
}
