/// Keyboard and remote navigation for the desk layout: a navigation column,
/// a virtual grid with its toolbar rows above, and an optional row of actions
/// on the far side of the grid. A move that cannot leave an edge returns the
/// identifier it received, so the caller can hand the direction to the dock.
public enum DeskNavigation {
    public static func move(from current: String?, action: RemoteAction, items: CatalogSlice, columns: Int,
                            sidebarIDs namedSidebar: @autoclosure () -> [String], preferredSidebarID: String?, preferredItemID: String?,
                            toolbar: @autoclosure () -> [[String]], trailingIDs: [String] = [], headerIDs: [String] = [],
                            preferredToolbarID: String? = nil, horizontalRows: Int? = nil) -> String? {
        let all = items.items
        let width = max(1, columns)
        let height = max(1, horizontalRows ?? 1)
        // From one title to the next, neither the column nor the toolbar is
        // named: the column holds every category of a subscription, and each
        // press of a remote in a list named and filtered them all.
        let place = items.index(of: current)
        if let place, let next = RemoteNavigation.gridNeighbour(index: place, count: all.count, columns: width,
                                                                horizontalRows: horizontalRows, action: action), next != place {
            return all[next].id
        }
        let rows = toolbar().filter { !$0.isEmpty }
        let sidebarIDs = namedSidebar()
        let gridEntry = items.item(id: preferredItemID)?.id ?? all.first?.id
        let sidebarEntry = preferredSidebarID.flatMap { sidebarIDs.contains($0) ? $0 : nil } ?? sidebarIDs.first

        // Controls of the top row that stand above the column lead down into
        // it, and the top of the column leads back up to them.
        if let current, headerIDs.contains(current), action == .down, let first = sidebarIDs.first { return first }

        if let current, let index = sidebarIDs.firstIndex(of: current) {
            switch action {
            case .up: return index > 0 ? sidebarIDs[index - 1] : headerIDs.first ?? current
            case .down: return sidebarIDs[min(sidebarIDs.count - 1, index + 1)]
            case .right: return gridEntry ?? rows.first?.first ?? trailingIDs.first ?? current
            default: return current
            }
        }

        if let current, let index = trailingIDs.firstIndex(of: current) {
            switch action {
            case .left: return index > 0 ? trailingIDs[index - 1] : gridEntry ?? rows.last?.last ?? sidebarEntry ?? current
            case .right: return trailingIDs[min(trailingIDs.count - 1, index + 1)]
            default: return current
            }
        }

        if let index = place {
            let row = horizontalRows == nil ? index / width : index % height
            let column = horizontalRows == nil ? index % width : index / height
            let neighbour = RemoteNavigation.gridNeighbour(index: index, count: all.count, columns: width,
                                                           horizontalRows: horizontalRows, action: action) ?? index
            switch action {
            case .left:
                return column == 0 ? sidebarEntry ?? all[index].id : all[neighbour].id
            case .right:
                if neighbour != index { return all[neighbour].id }
                if let first = trailingIDs.first { return first }
                // Reading order: the end of a row of a grid leads to the start
                // of the next one, as a line of a page does (David, 26/11). A
                // list of one column keeps Right for the edge.
                return horizontalRows == nil && width > 1 && index + 1 < all.count ? all[index + 1].id : all[index].id
            case .up:
                if row > 0 { return all[neighbour].id }
                // An expanded preview leaves a large gap over the grid.
                // Its collapse control remains one Up away, independent of
                // the column of the selected cover or the banner's height.
                if let preferredToolbarID, rows.contains(where: { $0.contains(preferredToolbarID) }) {
                    return preferredToolbarID
                }
                // The controls above the column are reached from the column:
                // the grid goes up to those that stand above it (0.9.12).
                return rows.last.map { line in
                    let above = line.filter { !headerIDs.contains($0) }
                    let keys = above.isEmpty ? line : above
                    return keys[min(column, keys.count - 1)]
                } ?? all[index].id
            case .down:
                return all[neighbour].id
            default: return all[index].id
            }
        }

        if let current, let row = rows.firstIndex(where: { $0.contains(current) }),
           let column = rows[row].firstIndex(of: current) {
            switch action {
            case .left: return column > 0 ? rows[row][column - 1] : sidebarEntry ?? current
            case .right: return column + 1 < rows[row].count ? rows[row][column + 1] : trailingIDs.first ?? current
            case .up: return row > 0 ? rows[row - 1][min(column, rows[row - 1].count - 1)] : current
            case .down:
                // Changing the axis keeps this control focused. Down returns
                // to the same title, even when it is far from the first strip.
                if current == "catalog-axis" { return gridEntry ?? current }
                if row + 1 < rows.count { return rows[row + 1][min(column, rows[row + 1].count - 1)] }
                // Into the grid under the control left, counted among those
                // that stand above the grid.
                let place = rows[row].filter { !headerIDs.contains($0) }.firstIndex(of: current) ?? 0
                guard !all.isEmpty else { return current }
                let index = horizontalRows == nil
                    ? min(place, min(width, all.count) - 1)
                    : min(place, (all.count - 1) / height) * height
                return all[index].id
            default: return current
            }
        }

        return gridEntry ?? rows.first?.first ?? sidebarEntry ?? trailingIDs.first
    }
}
