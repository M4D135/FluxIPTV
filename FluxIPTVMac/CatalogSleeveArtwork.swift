import SwiftUI

/// The address of a channel logo, kept per channel (P4, mission 0.9.64): it
/// is read from the name and the country — folded, split and read character
/// by character — and a grid of channels its provider gave no picture to asks
/// for it at every display. The table is bounded: thousands of channels do
/// not grow it without end, and a name that changes misses and is read again.
/// The computation itself stays pure in the core; only the app keeps the answer.
enum ChannelLogoCache {
    private struct Key: Hashable {
        let name: String
        let guide: String?
        let group: String
    }
    private static let lock = NSLock()
    nonisolated(unsafe) private static var cache: [Key: URL?] = [:]
    private static let limit = 512

    static func address(for item: IPTVItem) -> URL? {
        guard item.kind == .live, !item.hasPicture else { return nil }
        let key = Key(name: item.name, guide: item.epgChannelID, group: item.group)
        lock.lock()
        if let kept = cache[key] {
            lock.unlock()
            return kept
        }
        lock.unlock()
        let found = ChannelLogo.address(for: item)
        lock.lock()
        if cache.count >= limit { cache.removeAll(keepingCapacity: true) }
        cache.updateValue(found, forKey: key)
        lock.unlock()
        return found
    }
}

/// A cheap catalogue sleeve: the provider artwork stays complete inside a
/// plastic frame. The parent animates only the focused artwork; the sleeve
/// itself keeps constant bounds and does not scale neighbouring catalogue items.
struct CatalogSleeveArtwork: View {
    let item: IPTVItem
    /// Without artwork the sleeve says the name of its title: a sleeve
    /// without a caption would otherwise say nothing at all.
    var titled = false
    /// A dense catalogue uses the whole cell, including vintage posters.
    var fillsCell = false
    /// What its picture is decoded for.
    var size = ArtworkLoader.Size.sleeve
    /// Of the roundest of the two formats.
    static let radius: CGFloat = 6

    var body: some View {
        let format = CasePackageFormat.resolve(year: item.details.year)
        let logoURL = item.logoURL
        return GeometryReader { geometry in
            let width = geometry.size.width * (format == .vhs && !fillsCell ? 0.89 : 1)
            let spine = fillsCell ? max(1, width * 0.008) : max(format == .vhs ? 6 : 3, width * (format == .vhs ? 0.055 : 0.026))
            let radius: CGFloat = format == .vhs ? Self.radius : 4
            let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
            HStack(spacing: 0) {
                #if os(tvOS)
                // A narrow opaque edge keeps the sleeve depth without a
                // reflected gradient/composited gloss surface on every card.
                Rectangle().fill(Color(red: 0.09, green: 0.10, blue: 0.12))
                    .frame(width: spine)
                    .overlay(alignment: .trailing) { Rectangle().fill(.white.opacity(0.18)).frame(width: 1) }
                #else
                LinearGradient(colors: [.black, .white.opacity(0.20), .black.opacity(0.92)],
                               startPoint: .leading, endPoint: .trailing)
                    .frame(width: spine)
                    .overlay(alignment: .trailing) { Rectangle().fill(.white.opacity(0.22)).frame(width: 0.7) }
                #endif
                Group {
                    if logoURL == nil, let logo = ChannelLogoCache.address(for: item) {
                        // A channel its provider gave no picture to wears the
                        // public logo of the repository, computed from its name
                        // and its country; the printed sleeve stays while it
                        // comes, and when it never does.
                        ArtworkView(url: logo, fit: true, size: size) { SleevePrint(item: item, titled: titled) }
                    } else if logoURL == nil {
                        // No picture was given for this title: its sleeve is
                        // printed from its name, as a video club labels a
                        // tape that came without its jacket.
                        SleevePrint(item: item, titled: titled)
                    } else {
                        ArtworkView(url: logoURL, fit: true, size: size) {
                            // While the picture comes, and when it never does.
                            VStack(spacing: Desk.tv(10)) {
                                Image(systemName: item.kind == .series ? "square.stack.3d.up" : "film")
                                    .font(.largeTitle).foregroundStyle(.secondary)
                                if titled {
                                    Text(item.name).font(Desk.font(.callout, .semibold)).foregroundStyle(.white.opacity(0.86))
                                        .multilineTextAlignment(.center).lineLimit(5).minimumScaleFactor(0.7)
                                        .padding(.horizontal, Desk.tv(10))
                                }
                            }
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                        }
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(.black.opacity(0.72))
                #if !os(tvOS)
                .clipShape(RoundedRectangle(cornerRadius: 2))
                #endif
                .padding(.vertical, format == .vhs ? 3 : 2)
                .padding(.trailing, 2)
            }
            .frame(width: width, height: geometry.size.height)
            .background(Color(red: 0.075, green: 0.080, blue: 0.088), in: shape)
            .clipShape(shape)
            #if os(tvOS)
            // The light of the focus, in the shape of the sleeve itself:
            // nothing when the sleeve does not have the focus.
            .overlay { FluxFocusShine().clipShape(shape) }
            #else
            .overlay {
                LinearGradient(stops: [.init(color: .white.opacity(0.12), location: 0),
                                       .init(color: .clear, location: 0.26),
                                       .init(color: .clear, location: 0.80),
                                       .init(color: .white.opacity(0.045), location: 1)],
                               startPoint: .topLeading, endPoint: .bottomTrailing)
                    .clipShape(shape)
                    .allowsHitTesting(false)
            }
            #endif
            .overlay { shape.strokeBorder(.white.opacity(0.26), lineWidth: 0.8).allowsHitTesting(false) }
            #if !os(tvOS)
            .shadow(color: .black.opacity(0.46), radius: 2, x: 1.5, y: 2)
            #endif
            .frame(width: geometry.size.width, height: geometry.size.height, alignment: .center)
        }
        .accessibilityHidden(true)
    }
}

/// The sleeve of a title that came without a picture, printed from its name:
/// a colour that the name always gives again, the mark of its kind, its
/// title in full and its year. A black card with a small symbol said nothing
/// of a catalogue where a third of the titles have no picture ("un gros
/// travail d'amélioration … et surtout graphique", David, 2/12). Two
/// gradients and two texts: nothing that a television draws twice.
struct SleevePrint: View {
    let item: IPTVItem
    /// False where the name already stands under the sleeve.
    var titled = true

    /// Eight inks of a printer of jackets, from the lightest part to the darkest.
    private static let inks: [(Color, Color)] = [
        (Color(red: 0.16, green: 0.42, blue: 0.47), Color(red: 0.05, green: 0.16, blue: 0.20)),
        (Color(red: 0.30, green: 0.27, blue: 0.56), Color(red: 0.10, green: 0.08, blue: 0.24)),
        (Color(red: 0.52, green: 0.24, blue: 0.40), Color(red: 0.20, green: 0.07, blue: 0.16)),
        (Color(red: 0.60, green: 0.33, blue: 0.19), Color(red: 0.23, green: 0.10, blue: 0.06)),
        (Color(red: 0.38, green: 0.44, blue: 0.22), Color(red: 0.12, green: 0.16, blue: 0.07)),
        (Color(red: 0.24, green: 0.36, blue: 0.56), Color(red: 0.07, green: 0.12, blue: 0.24)),
        (Color(red: 0.55, green: 0.20, blue: 0.22), Color(red: 0.21, green: 0.06, blue: 0.08)),
        (Color(red: 0.33, green: 0.36, blue: 0.42), Color(red: 0.10, green: 0.11, blue: 0.14))
    ]

    /// The printed title and its ink, kept per name and year (P4, mission
    /// 0.9.64): reading the name character by character and hashing it is
    /// work a slow machine pays at every display of a sleeve without a
    /// picture. The table is bounded; a title whose name changes misses and
    /// is printed again.
    private struct PrintKey: Hashable {
        let name: String
        let year: String?
    }
    private static let printedLock = NSLock()
    nonisolated(unsafe) private static var printedCache: [PrintKey: (title: String, year: String?, ink: Int)] = [:]
    private static let printedLimit = 512

    private static func printed(for item: IPTVItem) -> (title: String, year: String?, ink: Int) {
        let key = PrintKey(name: item.name, year: item.details.year)
        printedLock.lock()
        if let kept = printedCache[key] {
            printedLock.unlock()
            return kept
        }
        printedLock.unlock()
        let label = TitleFacts.printed(name: item.name, year: item.details.year)
        let found = (label.title, label.year, TitleFacts.ink(for: label.title, among: inks.count))
        printedLock.lock()
        if printedCache.count >= printedLimit { printedCache.removeAll(keepingCapacity: true) }
        printedCache[key] = found
        printedLock.unlock()
        return found
    }

    var body: some View {
        let label = Self.printed(for: item)
        let ink = Self.inks[label.ink]
        return GeometryReader { geometry in
            let width = geometry.size.width
            ZStack(alignment: .bottomLeading) {
                LinearGradient(colors: [ink.0, ink.1], startPoint: .top, endPoint: .bottom)
                Image(systemName: item.kind == .series ? "square.stack.3d.up.fill" : "film.fill")
                    .font(.system(size: width * 0.30))
                    .foregroundStyle(.white.opacity(0.16))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                    .padding(.top, width * 0.18)
                if titled {
                    VStack(alignment: .leading, spacing: width * 0.025) {
                        Text(label.title)
                            .font(.system(size: max(11, width * 0.105), weight: .bold))
                            .lineLimit(4).minimumScaleFactor(0.7).multilineTextAlignment(.leading)
                        if let year = label.year {
                            Text(year).font(.system(size: max(9, width * 0.075), weight: .medium).monospacedDigit())
                                .opacity(0.74)
                        }
                    }
                    .foregroundStyle(.white)
                    .padding(.horizontal, width * 0.09).padding(.bottom, width * 0.09).padding(.top, width * 0.20)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(LinearGradient(colors: [.clear, .black.opacity(0.5)], startPoint: .top, endPoint: .bottom))
                }
            }
        }
    }
}
