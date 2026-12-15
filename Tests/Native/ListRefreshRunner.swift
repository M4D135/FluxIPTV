import Foundation
import SwiftUI

/// The geometry probes of the bench, as empty views here: these checks draw no screen. They
/// stand in for the ones of CatalogUISmoke, which this runner does not compile.
#if os(macOS) && FLUX_CATALOG_UI_TESTING
struct CatalogDetailBoxFrameProbe: View {
    var body: some View { CatalogDetailControlFrameProbe(identifier: "media-detail-box") }
}

struct CatalogDetailControlFrameProbe: View {
    let identifier: String
    var selected = false
    var spokenText = ""
    var disabled = false
    var body: some View { Color.clear }
}
#endif

/// The list-load checks of CatalogCountsSmoke alone, without the graphical bench around them:
/// the load of a list, its kept list, its frequency ("launch", 1 day, 3 days, manual) and what
/// is asked behind the list on screen. Fixtures and the in-process provider of the checks only:
/// no account, no network.
@main
struct ListRefreshRunner {
    @MainActor static func main() async {
        do {
            if CommandLine.arguments.contains("--fiches") {
                try await ListLoadingSmoke.checkDetailEnrichment()
                return
            }
            try await CatalogCountsSmoke.run()
            try await ListLoadingSmoke.run()
            try await ListLoadingSmoke.checkReserve()
            try await ListLoadingSmoke.checkSeries()
        } catch {
            FileHandle.standardError.write(Data("FAIL: \(error)\n".utf8))
            exit(1)
        }
    }
}