import SwiftUI

/// A title of the catalogue as a wide card or as a row of a list
/// (`CatalogLook`): its picture, its name and what is known of it.
///
/// What the list does not say comes from the fiche that the device kept
/// (`TitleReserve`). Nothing is asked of the provider for a card: a screen of
/// them would be a screen of requests at every row.
struct CatalogTitleCard: View {
    let item: IPTVItem
    let wide: Bool
    /// The height that the grid gives it.
    let height: CGFloat
    /// Share already watched of a title that can be resumed.
    let progress: Double?
    let watched: Bool
    let selected: Bool
    let accent: Color
    let library: IPTVLibrary
    /// What was read of the title, as it was then: one that its user corrects
    /// is read again.
    @State private var read: Read?
    private struct Read {
        let item: IPTVItem
        var info: IPTVTitleInfo?
        var picture: (url: URL, bitmap: FluxBitmap)?
    }
    private struct Reading: Equatable { let item: IPTVItem; let details: IPTVDetails?; let backdrop: URL? }
    @Environment(\.fluxArtwork) private var artworkEnabled

    static var radius: CGFloat { Desk.tv(12) }
    static var margin: CGFloat { Desk.tv(8) }
    /// The sleeve of a card, as tall as it without its margins.
    static func sleeveWidth(height: CGFloat) -> CGFloat { max(1, (height - 2 * margin) / 1.5) }

    private var current: Read { read.flatMap { $0.item == item ? $0 : nil } ?? Read(item: item) }
    // The fiche may have renewed an expired disk copy while this card stayed mounted.
    private var shown: IPTVTitleInfo? { library.knownInfo(for: item) ?? current.info }
    private func backdrop(_ info: IPTVTitleInfo?) -> URL? {
        wide && artworkEnabled ? (info?.backdropURL ?? item.backdropURL) : nil
    }
    /// The wide picture of the title, when the device has it or brings it.
    private func scene(_ url: URL?) -> FluxBitmap? {
        guard let url else { return nil }
        if let picture = current.picture, picture.url == url { return picture.bitmap }
        return ArtworkLoader.cached(url, size: .finest) ?? ArtworkLoader.anyCached(url)
    }

    var body: some View {
        let shown = shown, shape = RoundedRectangle(cornerRadius: Self.radius, style: .continuous)
        let details = shown?.details ?? item.details, url = backdrop(shown)
        Group {
            if let scene = scene(url) { picture(scene, details) } else { sleeveAndWords(details) }
        }
        .frame(maxWidth: .infinity, alignment: .leading).frame(height: height)
        .background(.black.opacity(selected ? 0.62 : 0.46))
        .overlay(alignment: .bottom) {
            if let progress {
                ProgressView(value: progress).tint(accent)
                    .padding(.horizontal, Self.margin).padding(.bottom, Desk.tv(4)).allowsHitTesting(false)
            }
        }
        .clipShape(shape)
        .overlay(shape.strokeBorder(.white.opacity(selected ? 0 : 0.10), lineWidth: 1).allowsHitTesting(false))
        .overlay { if selected { FluxSelectionFrame(radius: Self.radius) } }
        .foregroundStyle(.white)
        .task(id: Reading(item: item, details: shown?.details, backdrop: url)) { await complete(for: url, info: shown) }
        .onDisappear { if read?.picture != nil { read?.picture = nil } }
        .accessibilityHidden(true)
    }

    /// What the disk knows of the title, then its wide picture.
    private func complete(for url: URL?, info: IPTVTitleInfo?) async {
        guard !Task.isCancelled else { return }
        if let picture = read?.picture, picture.url != url { read?.picture = nil }
        var current = current
        if let info {
            if current.info != info { current.info = info; read = current }
        } else if current.info == nil {
            // Nothing is read of a list that is running past.
            try? await Task.sleep(for: .milliseconds(140))
            guard !Task.isCancelled else { return }
            let kept = await library.keptInfo(for: item)
            guard !Task.isCancelled else { return }
            current.info = library.knownInfo(for: item) ?? kept
            if current.info != nil { read = current; return }
        }
        // A cache hit must stay visible too, even if the cache is purged.
        // A newly discovered URL starts its own task.
        guard let url, url == backdrop(current.info), !Task.isCancelled, current.picture == nil,
              let picture = await ArtworkLoader.load(url, size: .finest), !Task.isCancelled else { return }
        current.picture = (url, picture)
        read = current
    }

    private func picture(_ scene: FluxBitmap, _ details: IPTVDetails) -> some View {
        Color.clear
            .overlay { Image(decorative: scene.image, scale: 1).resizable().aspectRatio(contentMode: .fill) }
            .clipped()
            .overlay {
                LinearGradient(stops: [.init(color: .clear, location: 0.30), .init(color: .black.opacity(0.88), location: 1)],
                               startPoint: .top, endPoint: .bottom)
            }
            .overlay(alignment: .bottomLeading) {
                VStack(alignment: .leading, spacing: Desk.tv(3)) { name(lines: 2); facts(details) }
                    .padding(.horizontal, Desk.tv(14)).padding(.bottom, Desk.tv(progress == nil ? 12 : 18))
            }
            .overlay(alignment: .topLeading) { if watched { check.padding(Desk.tv(10)) } }
    }

    private func sleeveAndWords(_ details: IPTVDetails) -> some View {
        let story = wide ? TitleFacts.clean(details.synopsis) : nil
        return HStack(spacing: Desk.tv(14)) {
            CatalogSleeveArtwork(item: item, fillsCell: true)
                .frame(width: Self.sleeveWidth(height: height), height: max(1, height - 2 * Self.margin))
                .overlay(alignment: .topLeading) { if watched { check.padding(Desk.tv(5)) } }
            VStack(alignment: .leading, spacing: Desk.tv(wide ? 7 : 4)) {
                name(lines: wide ? 3 : height < Desk.tv(96) ? 1 : 2)
                facts(details)
                if let story {
                    Text(verbatim: story).font(Desk.font(.caption)).foregroundStyle(.white.opacity(0.78)).lineLimit(4)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        }
        .padding(Self.margin)
        // Its star stands at the right of a row.
        .padding(.trailing, wide ? 0 : Desk.tv(44))
    }

    private func name(lines: Int) -> some View {
        Text(verbatim: item.name).font(Desk.font(.callout, .semibold)).lineLimit(lines).multilineTextAlignment(.leading)
    }
    private func facts(_ details: IPTVDetails) -> some View {
        let parts = [TitleFacts.year(details.year), TitleFacts.duration(details.duration),
                     TitleFacts.rating(details.rating).map { InterfaceLanguage.format("Note %@", $0) },
                     TitleFacts.genres(details.genre, limit: 2).joined(separator: ", ")].compactMap { $0 }.filter { !$0.isEmpty }
        return Text(verbatim: parts.isEmpty ? InterfaceLanguage.text(item.group) : parts.joined(separator: " · "))
            .font(Desk.font(.caption)).foregroundStyle(.white.opacity(0.74)).lineLimit(1)
    }
    private var check: some View {
        Image(systemName: "checkmark.circle.fill").foregroundStyle(.white, .green).font(Desk.font(.title3, .bold)).allowsHitTesting(false)
    }
}
