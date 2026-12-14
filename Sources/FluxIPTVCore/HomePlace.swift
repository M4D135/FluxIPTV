import Foundation

/// A place of the home screen: what its shelf shows, above the bar, for the
/// icon selected there. "quand on survole les derniers regardé serie film ou
/// tv on affiche en grand la liste des derniers vus pas les elements de la
/// categorie […] quand on survole un dossier dans le dock on doit voir son
/// contenu en grand aussi" (David, 14/12/2026): up to the 0.9.69 what the
/// user keeps in the bar showed the films, the series or the channels of its
/// kind, and a folder showed nothing.
public enum HomePlace: Hashable, Sendable {
    case destination(FluxDockItem)
    /// What was left unfinished, then what was watched last.
    case resume
    /// What was watched last, this kind before the others.
    case recents(IPTVMediaKind)
    /// A folder of the dock, or one of the sections that stand in it.
    case folder(String)
    /// A list that the dock shows as a folder.
    case list(String)
    /// What the bar has no room for.
    case more

    public init(_ entry: DockEntry) {
        switch entry {
        case .destination(let item): self = .destination(item)
        case .shortcut(_, let section): self = .folder(section)
        case .resume: self = .resume
        case .recent(let shortcut): self = .recents(shortcut.kind)
        case .stack(let listID): self = .list(listID)
        case .folder(let sectionID): self = .folder(sectionID)
        case .more: self = .more
        }
    }

    public var destination: FluxDockItem? { if case .destination(let item) = self { item } else { nil } }
    /// The kind it is about, where it is about one.
    public var kind: IPTVMediaKind? {
        switch self {
        case .destination(let item): item.mediaKind
        case .recents(let kind): kind
        case .resume, .folder, .list, .more: nil
        }
    }

    // MARK: Its name, inside that of a tile

    private static let recentsPrefix = "recents.", folderPrefix = "folder.", listPrefix = "list."
    private static let resumeName = "resume", moreName = "more"

    /// Without a dash: what follows the first one is the tile.
    public var name: String {
        switch self {
        case .destination(let item): item.rawValue
        case .resume: Self.resumeName
        case .recents(let kind): Self.recentsPrefix + kind.rawValue
        case .folder(let id): Self.folderPrefix + Self.written(id)
        case .list(let id): Self.listPrefix + Self.written(id)
        case .more: Self.moreName
        }
    }
    public init?(name: String) {
        if let item = FluxDockItem(rawValue: name) { self = .destination(item); return }
        if name == Self.resumeName { self = .resume; return }
        if name == Self.moreName { self = .more; return }
        if name.hasPrefix(Self.recentsPrefix) {
            guard let kind = IPTVMediaKind(rawValue: String(name.dropFirst(Self.recentsPrefix.count))) else { return nil }
            self = .recents(kind)
        } else if name.hasPrefix(Self.folderPrefix), let id = Self.read(name.dropFirst(Self.folderPrefix.count)) {
            self = .folder(id)
        } else if name.hasPrefix(Self.listPrefix), let id = Self.read(name.dropFirst(Self.listPrefix.count)) {
            self = .list(id)
        } else { return nil }
    }

    private static func written(_ id: String) -> String { id.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? "" }
    private static func read(_ name: Substring) -> String? {
        guard let id = String(name).removingPercentEncoding, !id.isEmpty else { return nil }
        return id
    }
}
