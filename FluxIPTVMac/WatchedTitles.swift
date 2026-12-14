import Foundation

/// What the user watched and what they keep in the dock, as titles of the
/// catalogue: the home screen shows them in large, and the libraries that
/// fill themselves list them.
extension IPTVLibrary {
    /// A shortcut as a tile: the film, the series or the channel it stands
    /// for, and what of it was watched, where it was left unfinished.
    private func watchedTile(_ shortcut: DockShortcut, of item: IPTVItem, history: ViewingHistory) -> HomeTile {
        let played = shortcut.target == .film ? historyID(for: item) : shortcut.playedID
        let entry = played.flatMap { history.entries[$0] }.flatMap { $0.resumable ? $0 : nil }
        // A film that is over, and a channel, are opened as from any list.
        let resume = shortcut.target == .season || shortcut.target == .episode || (shortcut.target == .film && entry != nil) ? shortcut : nil
        return HomeTile(.title(item), resume: resume, progress: entry?.fraction)
    }

    /// What the user keeps in the dock: a season and an episode stand beside
    /// their series. It opens as from its icon, whatever was watched of it.
    func keptTile(_ shortcut: DockShortcut) -> HomeTile? {
        guard shortcut.sourceID == selectedSourceID, let item = catalogItem(id: shortcut.itemID) else { return nil }
        return HomeTile(.title(item), resume: shortcut.target == .season || shortcut.target == .episode ? shortcut : nil, key: shortcut.id)
    }

    /// What was watched last of a kind, the last one first, each title once:
    /// what the dock remembers, then the older films of the viewing history.
    func watchedTitles(_ kind: IPTVMediaKind, history: ViewingHistory, limit: Int) -> [HomeTile] {
        var seen = Set<String>(), tiles: [HomeTile] = []
        func add(_ shortcut: DockShortcut, _ item: IPTVItem?) {
            guard let item, item.kind == kind, !AdultCategory.matches(item.group), seen.insert(item.id).inserted else { return }
            tiles.append(watchedTile(shortcut, of: item, history: history))
        }
        for recent in visibleDockShelf.recents where recent.kind == kind && recent.sourceID == selectedSourceID {
            guard tiles.count < limit else { return tiles }
            add(recent, catalogItem(id: recent.itemID))
        }
        guard kind != .live, tiles.count < limit else { return tiles }
        let origin = selectedSourceID?.uuidString
        for entry in history.entries.values.lazy.filter({ $0.mayBelong(to: origin) }).sortedPrefix(limit * 4, by: { $0.updated > $1.updated }) {
            guard tiles.count < limit else { break }
            if let shortcut = watchedShortcut(entry.id, kind: kind) { add(shortcut, catalogItem(id: shortcut.itemID)) }
        }
        return tiles
    }

    /// The films and the episodes left unfinished, the last one first. A
    /// series stands once, on the episode watched last.
    func unfinishedTitles(history: ViewingHistory) -> [HomeTile] {
        let shelf = visibleDockShelf, origin = selectedSourceID?.uuidString
        var seen = Set<String>()
        return history.entries.values.lazy.filter { $0.resumable && $0.mayBelong(to: origin) }
            .sortedPrefix(40) { $0.updated > $1.updated }.compactMap { entry in
                guard let shortcut = shelf.recent(played: entry.id, sourceID: selectedSourceID)
                        ?? watchedShortcut(entry.id, kind: .movie) ?? watchedShortcut(entry.id, kind: .series),
                      let item = catalogItem(id: shortcut.itemID), item.kind != .live, !AdultCategory.matches(item.group),
                      seen.insert(item.id).inserted else { return nil }
                return HomeTile(.title(item), resume: shortcut, progress: entry.fraction)
            }
    }

    /// An episode of this series has been watched on this device.
    func hasEpisodeWatched(of series: IPTVItem) -> Bool {
        visibleDockShelf.recents.contains { $0.itemID == series.id && $0.target == .episode }
    }

    func follows(_ series: IPTVItem) -> Bool { personalProfile.followedSeries.contains { $0.id == series.id } }
    /// The new episodes of a followed series are told; what it holds now is
    /// read once, to know which ones are new.
    func follow(_ series: IPTVItem, _ wanted: Bool) throws {
        guard wanted != follows(series) else { return }
        try editProfile {
            if wanted { $0.followedSeries.append(PersonalSeriesFollow(id: series.id, sourceID: series.sourceID.uuidString, name: series.name)) }
            else { $0.followedSeries.removeAll { $0.id == series.id } }
        }
        if wanted { Task { _ = try? await seasons(for: series) } }
    }

    /// What an entry of the viewing history is about: a film of the
    /// catalogue, or an episode of a series opened since the beginning.
    private func watchedShortcut(_ id: String, kind: IPTVMediaKind) -> DockShortcut? {
        if kind == .movie {
            return catalogItem(id: id).flatMap { $0.kind == .movie && $0.sourceID == selectedSourceID ? DockShortcut(item: $0) : nil }
        }
        guard kind == .series, let collection = seriesID(ofEpisode: id).flatMap({ catalogItem(id: $0) }),
              let episode = cachedEpisode(id) else { return nil }
        return DockShortcut(series: collection, episode: episode)
    }
}
