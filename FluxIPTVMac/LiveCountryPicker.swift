import SwiftUI

/// The choices always come from the complete TV catalogue, so an empty search
/// cannot hide the country needed to recover from that search.
struct LiveCountryPicker: View {
    let entries: [(code: String, name: String, count: Int)]
    let live: Bool
    let selection: Set<String>
    let select: (String?) -> Void
    let close: () -> Void
    @FocusState private var focusedCountry: String?
    /// The preset last written (lot F3, mission 0.9.64): the glass of this
    /// picker is taken in Quality only, as the mission asks.
    @AppStorage(FluxGraphics.appliedKey) private var appliedPreset = ""
    #if os(macOS) || os(tvOS)
    @State private var query = ""
    private var matches: [(code: String, name: String, count: Int)] {
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return term.isEmpty ? entries : entries.filter {
            $0.name.localizedStandardContains(term) || $0.code.localizedStandardContains(term)
        }
    }
    #endif

    private var allCount: Int { entries.reduce(0) { $0 + $1.count } }
    private var initialFocusKey: String {
        entries.first(where: { selection.contains($0.code) })?.code ?? "all"
    }
    private var rowFont: Font {
        #if os(tvOS)
        .system(size: 27, weight: .semibold)
        #else
        .headline
        #endif
    }

    var body: some View {
        #if os(macOS) || os(tvOS)
        searchPanel
        #else
        ScrollViewReader { reader in
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Text(live ? LocalizedStringKey("Pays des chaînes") : LocalizedStringKey("Langue")).font(.largeTitle.bold())
                    countryRow(code: nil, name: InterfaceLanguage.text(live ? "Tous les pays" : "Toutes les langues"), count: allCount)
                    ForEach(entries, id: \.code) { entry in
                        countryRow(code: entry.code, name: entry.name, count: entry.count)
                    }
                    Button("Fermer", action: close)
                        .font(rowFont).padding(.vertical, 16).padding(.horizontal, 20)
                        .buttonStyle(FluxBareButtonStyle())
                        .background(.white.opacity(focusedCountry == "close" ? 0.2 : 0.07),
                                    in: RoundedRectangle(cornerRadius: 15))
                        .overlay(RoundedRectangle(cornerRadius: 15)
                            .strokeBorder(.selectionFrame.opacity(focusedCountry == "close" ? 1 : 0), lineWidth: FluxSelection.line))
                        .focused($focusedCountry, equals: "close").id("close")
                }.padding(32)
            }
            .onAppear {
                let target = initialFocusKey
                focusedCountry = target
                reader.scrollTo(target, anchor: .center)
            }
            .onChange(of: focusedCountry) { _, code in
                guard let code else { return }
                reader.scrollTo(code, anchor: .center)
            }
        }
        .fluxSheetSize(width: 820, height: 650)
        #endif
    }

    #if os(macOS) || os(tvOS)
    private var searchPanel: some View {
        let panel = VStack(alignment: .leading, spacing: Desk.tv(18)) {
            HStack {
                Text(live ? "Rechercher un pays" : "Rechercher une langue")
                    .font(.title.bold()).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 8)
                Button(action: close) {
                    Image(systemName: "xmark.circle.fill").font(.title2)
                        .accessibilityLabel("Fermer")
                }.buttonStyle(.plain)
            }
            TextField("Rechercher", text: $query)
                .focused($focusedCountry, equals: "search")
                .accessibilityIdentifier("country-search-query")
                .onSubmit { focusedCountry = matches.first?.code ?? "search" }
            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 4) {
                        if query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                            countryRow(code: nil, name: InterfaceLanguage.text(live ? "Tous les pays" : "Toutes les langues"), count: allCount)
                            Divider()
                        }
                        ForEach(matches, id: \.code) { entry in
                            countryRow(code: entry.code, name: entry.name, count: entry.count)
                        }
                        if matches.isEmpty {
                            Text("Aucun résultat").foregroundStyle(.secondary)
                                .frame(maxWidth: .infinity).padding(.vertical, 30)
                                #if os(macOS) && FLUX_CATALOG_UI_TESTING
                                .background(CatalogDetailControlFrameProbe(identifier: "country-search-empty").allowsHitTesting(false))
                                #endif
                        }
                    }.padding(4)
                }
                .accessibilityIdentifier("country-search-results")
                .onChange(of: focusedCountry) { _, target in
                    if let target, target != "search" { reader.scrollTo(target) }
                }
            }
        }
        .padding(Desk.tv(32))
        .fluxSheetSize(width: 710, height: 640)
        .onAppear { focusedCountry = "search" }
        .onExitCommand(perform: close)
        // The glass of the panels, in Quality only (lot F3, mission 0.9.64):
        // the picker of the countries and of the languages was flat while its
        // peers wear the glass; elsewhere it stays exactly as it was.
        return appliedPreset == FluxQualityPreset.quality.rawValue ? AnyView(panel.fluxWindow(radius: Desk.pt(26))) : AnyView(panel)
    }
    #endif

    private func countryRow(code: String?, name: String, count: Int) -> some View {
        let key = code ?? "all"
        let focused = focusedCountry == key
        let selected = code.map(selection.contains) ?? selection.isEmpty
        return Button { select(code) } label: {
            HStack(spacing: 18) {
                Image(systemName: live ? "globe.europe.africa" : "character.bubble")
                VStack(alignment: .leading, spacing: 5) {
                    Text(name).font(rowFont)
                    if let code, code != LiveCountry.unknownCode {
                        Text(code).font(.caption).foregroundStyle(.secondary)
                    }
                }
                Spacer(minLength: 12)
                Text("\(count)").font(rowFont.monospacedDigit()).foregroundStyle(.secondary)
                Image(systemName: selected ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(selected ? Color.cyan : Color.white.opacity(0.3))
            }
            .padding(.horizontal, 22).padding(.vertical, 18)
            .frame(maxWidth: .infinity, minHeight: 66, alignment: .leading)
            .background(.white.opacity(focused ? 0.19 : selected ? 0.11 : 0.055),
                        in: RoundedRectangle(cornerRadius: 17))
            .overlay(RoundedRectangle(cornerRadius: 17)
                .strokeBorder(.selectionFrame.opacity(focused ? 1 : 0), lineWidth: FluxSelection.line))
            .contentShape(RoundedRectangle(cornerRadius: 17))
        }
        .buttonStyle(FluxBareButtonStyle())
        .focused($focusedCountry, equals: key).id(key)
        #if os(tvOS)
        .focusEffectDisabled()
        #if FLUX_CATALOG_UI_TESTING
        .background(TVCatalogControlFrameProbe(identifier: "live-country-option-\(code ?? "all")"))
        #endif
        #endif
        #if os(macOS) && FLUX_CATALOG_UI_TESTING
        .background(CatalogDetailControlFrameProbe(identifier: "country-search-result-\(key)", selected: selected).allowsHitTesting(false))
        #endif
        .accessibilityLabel(name)
        .accessibilityIdentifier("live-country-option-\(key)")
        .accessibilityValue(count.formatted())
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
