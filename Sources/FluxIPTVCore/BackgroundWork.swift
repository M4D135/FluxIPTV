import Foundation

/// What background work owes on each machine (lot P3, mission 0.9.64). The
/// Apple TV HD has two cores, and the remote serves them first: « rapide doit
/// etre vraiment rapide » (David, 10/12). On a modest machine, the work behind
/// the screen runs at low priority and waits for a real rest, and the warming
/// of the neighbours of a selection warms fewer and rests longer. Each rule
/// here is a pure question of what is owed, what waits, and on which machine;
/// the app asks it, and the tests guard it.
public enum BackgroundWork {
    /// The priority of the work behind the screen: low on a modest machine, so
    /// a press of the remote is served before a list is read or built.
    public static func priority(modest: Bool) -> TaskPriority {
        modest ? .utility : .userInitiated
    }

    /// How many neighbours on each side of the selection its fiche warms: one
    /// a side on a modest machine, three elsewhere (« Plus de tampon pour la
    /// fluidité », David 7/12).
    public static func warmRadius(modest: Bool) -> Int { modest ? 1 : 3 }

    /// The rest the warming waits after the picture of the selection: on a
    /// modest machine a longer rest, so the picture composes before the
    /// neighbours are asked; elsewhere the warming waits no rest more.
    public static func warmRest(modest: Bool) -> Duration { modest ? .seconds(2) : .zero }

    /// The rest a background list refresh waits for on a modest machine: the
    /// remote must stop serving — twenty seconds without a browse change, as
    /// the mission says. A fast machine owes it no rest.
    public static let refreshRest = Duration.seconds(20)

    /// What a background list refresh owes now: on a modest machine, only
    /// after the remote has rested `refreshRest`; elsewhere, at once.
    public static func refreshOwed(modest: Bool, remoteRested: Duration) -> Bool {
        !modest || remoteRested >= refreshRest
    }

    /// How long the remote must have rested before anything is kept ahead of
    /// the library: the sleeves on their way to the screen go first.
    public static func reserveRest(modest: Bool) -> TimeInterval { modest ? 12 : 4 }
    /// The pause between two fiches asked of a provider, which answers
    /// everybody: a little more than one a second.
    public static let ficheRest = Duration.milliseconds(600)
    /// How many pictures are asked at once behind the screen.
    public static func reservePictures(modest: Bool) -> Int { modest ? 1 : 2 }
}
