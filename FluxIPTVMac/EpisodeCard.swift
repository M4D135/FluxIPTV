import SwiftUI

// MARK: - The card of an episode, and what it reads of it
//
// The fiche of a series draws its episodes in a rail (David, 2/12); the
// banner of the player draws the same episodes over the picture (R3, David,
// 11/12). Both draw the same card from the same facts: the number, the own
// name, the picture and the footnote live here, and the focus, the identity
// and the action stay with the screen that draws the card.

/// What a card of an episode reads of it.
enum EpisodeFacts {
    /// The violet of a series, as its fiche tints its seasons.
    static let tint = Color(red: 0.78, green: 0.70, blue: 1)
    /// Width of an episode of a rail: five stand across a television, and
    /// the next one shows that the rail goes on.
    static var width: CGFloat { Desk.tv(336) }
    /// Room that a line of tabs or of episodes keeps above and below what it
    /// holds, for the ring and the lift of the one under the remote.
    static var inset: CGFloat { Desk.tv(12) }
    /// From the first title of a line to the edge of the screen. A line goes
    /// on to that edge, as the shelves of a television do: what was passed
    /// leaves by the side, and what follows shows that the line goes on.
    static var bleed: CGFloat { Desk.screenMargins.leading + Desk.tv(6) }

    /// The number of an episode: its own when the provider gives one, and
    /// its place in the season otherwise.
    static func number(_ episode: IPTVItem, in episodes: [IPTVItem]) -> Int {
        episode.episodeNumber ?? ((episodes.firstIndex(where: { $0.id == episode.id }) ?? 0) + 1)
    }

    /// The name of an episode without the "E4 · " that the list puts in
    /// front of it: a sheet or a banner writes its number next to it already.
    static func ownName(_ episode: IPTVItem, number: Int) -> String {
        let prefix = "E\(number) · "
        return episode.name.hasPrefix(prefix) ? String(episode.name.dropFirst(prefix.count)) : episode.name
    }

    /// An episode whose name only repeats its number has no name to show.
    static func isNamed(_ episode: IPTVItem, number: Int) -> Bool {
        let name = ownName(episode, number: number).trimmingCharacters(in: .whitespacesAndNewlines)
        return !name.isEmpty && !["Épisode \(number)", "Episode \(number)", InterfaceLanguage.format("Épisode %lld", number), "\(number)"]
            .contains { name.compare($0, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame }
    }

    /// The picture of an episode: its own, and not the sleeve of its series
    /// cut to the shape of a screen when the provider gave nothing else.
    static func picture(_ episode: IPTVItem, series: IPTVItem) -> URL? {
        if let backdrop = episode.backdropURL { return backdrop }
        if let logo = episode.logoURL, logo != series.logoURL { return logo }
        return series.backdropURL
    }

    /// Under the name of an episode: its length, and what was watched of it.
    static func footnote(_ episode: IPTVItem, history: ViewingHistory.Entry?) -> String {
        var parts: [String] = []
        if let duration = TitleFacts.duration(episode.details.duration) { parts.append(duration) }
        if let history, history.completed { parts.append(InterfaceLanguage.text("Vu")) }
        else if let history, history.resumable { parts.append("\(Int((history.fraction * 100).rounded())) %") }
        return parts.isEmpty ? " " : parts.joined(separator: "  ·  ")
    }
}

/// One episode of a rail: its picture with its number and what was watched
/// of it, then its name and its length. The screen around it gives the focus
/// its ring, its identity and its action.
struct EpisodeRailCard: View {
    let episode: IPTVItem
    let series: IPTVItem
    let number: Int
    let history: ViewingHistory.Entry?
    /// The episode chosen where it stands: tinted, and played by OK.
    let selected: Bool
    /// The episode under the remote: lifted, ringed and lit.
    let focused: Bool
    let tint: Color
    let activate: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.fluxRichMotion) private var richMotion

    var body: some View {
        Button(action: activate) {
            FluxFocused(logical: focused) { nativeFocus in
                card(focused: nativeFocus)
            }
        }
        .buttonStyle(FluxBareButtonStyle())
    }

    private func card(focused: Bool) -> some View {
        let width = EpisodeFacts.width
        let shape = RoundedRectangle(cornerRadius: Desk.tv(16), style: .continuous)
        return VStack(alignment: .leading, spacing: Desk.tv(8)) {
                Color.clear
                    .frame(width: width, height: width * 9 / 16)
                    .overlay {
                        ArtworkView(url: EpisodeFacts.picture(episode, series: series), fit: false) {
                            // No picture: the number of the episode, large.
                            Text("\(number)").font(.system(size: Desk.tv(72), weight: .bold).monospacedDigit())
                                .foregroundStyle(.white.opacity(0.22))
                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                                .background(LinearGradient(colors: [tint.opacity(0.34), tint.opacity(0.10)],
                                                           startPoint: .topLeading, endPoint: .bottomTrailing))
                        }
                    }
                    .overlay(alignment: .bottom) {
                        // What was watched reads on the picture, as on a player.
                        if let history, history.resumable {
                            GeometryReader { geometry in
                                ZStack(alignment: .leading) {
                                    Rectangle().fill(.black.opacity(0.55))
                                    Rectangle().fill(tint).frame(width: geometry.size.width * history.fraction)
                                }
                            }
                            .frame(height: Desk.tv(6))
                        }
                    }
                    .overlay(alignment: .topTrailing) {
                        if history?.completed == true {
                            Image(systemName: "checkmark.circle.fill").font(.system(size: Desk.tv(26), weight: .bold))
                                .foregroundStyle(.white, Color(red: 0.16, green: 0.62, blue: 0.36))
                                .padding(Desk.tv(10))
                        }
                    }
                    .clipShape(shape)
                    .overlay {
                        if selected {
                            Image(systemName: "play.fill")
                                .font(.system(size: Desk.tv(18), weight: .bold))
                                .foregroundStyle(.white)
                                .padding(Desk.tv(7))
                                .background(.black.opacity(0.65), in: Circle())
                                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                                .padding(Desk.tv(8))
                                .accessibilityHidden(true)
                        }
                    }
                    .shadow(color: .black.opacity(focused ? 0.5 : 0), radius: Desk.tv(14), x: 0, y: Desk.tv(8))
                    // The picture under the remote rises from its foot, by less
                    // than the room between two cards: it covers neither its
                    // neighbours nor its own name.
                    .scaleEffect(focused && !reduceMotion ? 1.02 : 1, anchor: .bottom)
                    .animation(reduceMotion || !richMotion ? nil : .easeOut(duration: 0.16), value: focused)
                HStack(alignment: .firstTextBaseline, spacing: Desk.tv(8)) {
                    // Its number before its name; "Épisode 12" alone when it
                    // has no other name, and not "12 Épisode 12".
                    let named = EpisodeFacts.isNamed(episode, number: number)
                    if named {
                        Text("\(number)").font(.system(size: Desk.tv(22), weight: .bold).monospacedDigit())
                            .foregroundStyle(selected || focused ? tint : Color.white.opacity(0.6))
                    }
                    Text(named ? EpisodeFacts.ownName(episode, number: number)
                         : InterfaceLanguage.format("Épisode %lld", number))
                        .font(.system(size: Desk.tv(22), weight: .semibold)).lineLimit(1)
                        .foregroundStyle(.white.opacity(selected || focused ? 1 : 0.9))
                }
                .padding(.horizontal, Desk.tv(10))
                .frame(width: width, alignment: .leading)
                Text(EpisodeFacts.footnote(episode, history: history))
                    .font(.system(size: Desk.tv(19)).monospacedDigit()).foregroundStyle(.white.opacity(0.66)).lineLimit(1)
                    .padding(.horizontal, Desk.tv(10))
                .frame(width: width, alignment: .leading)
            }
            .frame(width: width, alignment: .topLeading)
            .fluxWindow(radius: Desk.tv(16))
            .overlay {
                if focused { FluxSelectionFrame(radius: Desk.tv(16)) }
            }
            .contentShape(shape)
    }
}
