import XCTest
@testable import FluxIPTVCore

/// The mirror of Tests/Web/channel-logo.test.mjs: the same names, the same
/// addresses, the same policies — the Swift module and the web module must
/// answer the same, because the probe of 10/12 (sonde-module.mjs) validated
/// the shape both read from tv-logo/tv-logos.
final class ChannelLogoTests: XCTestCase {
    private static let base = "https://raw.githubusercontent.com/tv-logo/tv-logos/main/countries/"

    /// Forty-six names of the shape the lists give (« FR: TF1 FHD », « |FR| TF1 HEVC »,
    /// « TF1 4K », « TF1 +1 »), invented for the tests: the slug of each, as the
    /// repository tv-logo/tv-logos names its files (probed 10/12).
    private static let names: [(String, String)] = [
        ("FR: TF1 FHD", "tf1"),
        ("|FR| TF1 HEVC", "tf1"),
        ("TF1 4K", "tf1"),
        ("TF1 +1", "tf1-plus"),
        ("TMC +1", "tmc-plus"),
        ("ITV 1 +1", "itv-1-plus"),
        ("🇫🇷 M6", "m6"),
        ("France 2", "france-2"),
        ("France 3 HD", "france-3"),
        ("M6", "m6"),
        ("M6 Music", "m6-music"),
        ("6ter", "6ter"),
        ("C8", "c8"),
        ("CNews", "c-news"),
        ("CStar", "c-star"),
        ("CNews Prime", "c-news-prime"),
        ("W9", "w9"),
        ("LCI", "lci"),
        ("Gulli", "gulli"),
        ("HD1", "hd1"),
        ("Téva", "teva"),
        ("Chérie 25", "cherie-25"),
        ("TF1 Séries Films", "tf1-series-films"),
        ("Ciné+ Classic", "cine-plus-classic"),
        ("Canal+ Sport", "canal-plus-sport"),
        ("Canal+ Sport 2", "canal-plus-sport-2"),
        ("Canal+ Top 14 Rugby", "canal-plus-top-14-rugby"),
        ("Paramount Channel Décalé", "paramount-channel-decale"),
        ("Public Sénat", "public-senat"),
        ("13ème Rue", "13eme-rue"),
        ("BFM TV", "bfm-tv"),
        ("TV5Monde", "tv5-monde"),
        ("Nickelodeon Junior", "nickelodeon-junior"),
        ("Serie Club", "serie-club"),
        ("BBC One", "bbc-one"),
        ("Channel 4", "channel-4"),
        ("Film4", "film-4"),
        ("ITV3", "itv-3"),
        ("Sky One", "sky-one"),
        ("3SAT", "3sat"),
        ("NRK 1", "nrk-1"),
        ("ABC Spark HD", "abc-spark"),
        ("CNN", "cnn"),
    ]

    /// A channel with no category to read a country from: only its name and its guide can say it.
    private func chaine(_ name: String, guide: String? = nil, groupe: String = "unclassified",
                        image: URL? = nil, kind: IPTVMediaKind = .live) -> IPTVItem {
        IPTVItem(id: "1", sourceID: UUID(), name: name, group: groupe, logoURL: image, kind: kind,
                 directURL: nil, xtreamStreamID: nil, fileExtension: nil, epgChannelID: guide)
    }

    func testLeNomDUnChainePrendLaFormeQueLeDepotDonneAFichiers() {
        for (name, slug) in Self.names {
            let said = ChannelLogo.countryInName(name)
            XCTAssertEqual(ChannelLogo.channelSlug(said?.rest ?? name), slug, name)
        }
    }

    func testLeEtSEcritDansLaLangueDuPaysQueLeDepotEcritSinonIlTombe() {
        XCTAssertEqual(ChannelLogo.channelSlug("Chasse & Pêche", amp: "et"), "chasse-et-peche")
        XCTAssertEqual(ChannelLogo.channelSlug("A & E", amp: "and"), "a-and-e")
        XCTAssertEqual(ChannelLogo.channelSlug("Chasse & Pêche"), "chasse-peche", "sans pays connu, le « & » tombe")
        XCTAssertEqual(ChannelLogo.address(for: chaine("FR: Chasse & Pêche"))?.absoluteString,
                       Self.base + "france/chasse-et-peche-fr.png")
        XCTAssertEqual(ChannelLogo.address(for: chaine("A & E", guide: "A&E.us"))?.absoluteString,
                       Self.base + "united-states/a-and-e-us.png")
    }

    func testUnNomEnDouteGardeSonNumero() {
        XCTAssertNotEqual(ChannelLogo.channelSlug("Canal+ Sport 2"), ChannelLogo.channelSlug("Canal+ Sport"))
        XCTAssertEqual(ChannelLogo.channelSlug("Canal+ Sport +24"), "canal-plus-sport-plus-24",
                       "le décalage autre que +1 garde son nombre")
    }

    func testRienDeSurNeSortDUnNomSansNom() {
        for junk in ["", "   ", "###", "HD", "FHD 4K"] {
            XCTAssertNil(ChannelLogo.channelSlug(junk), junk)
        }
        XCTAssertNil(ChannelLogo.channelSlug("Une chaîne qui porte un nom beaucoup beaucoup beaucoup trop long pour tenir"))
    }

    func testLePaysDitParUnNomSeLitEnTeteOuEnQueueJamaisAuMilieuDUnNom() {
        XCTAssertEqual(ChannelLogo.countryInName("FR: TF1 FHD")?.code, "fr")
        XCTAssertEqual(ChannelLogo.countryInName("FR: TF1 FHD")?.rest, ": TF1 FHD")
        XCTAssertEqual(ChannelLogo.countryInName("|FR| TF1 HEVC")?.code, "fr")
        XCTAssertEqual(ChannelLogo.countryInName("|FR| TF1 HEVC")?.rest, "| TF1 HEVC")
        XCTAssertEqual(ChannelLogo.countryInName("TF1 (FR)")?.code, "fr")
        XCTAssertEqual(ChannelLogo.countryInName("TF1 (FR)")?.rest, "TF1 ")
        XCTAssertEqual(ChannelLogo.countryInName("🇫🇷 M6")?.code, "fr")
        XCTAssertEqual(ChannelLogo.countryInName("🇫🇷 M6")?.rest, " M6")
        XCTAssertEqual(ChannelLogo.countryInName("UK: BBC One")?.code, "uk")
        XCTAssertEqual(ChannelLogo.countryInName("UK: BBC One")?.rest, ": BBC One")
        XCTAssertNil(ChannelLogo.countryInName("France 2"), "« France 2 » est un nom, pas un pays et un 2")
        XCTAssertNil(ChannelLogo.countryInName("TF1 Séries Films"))
        XCTAssertNil(ChannelLogo.countryInName("ATV"), "les deux lettres ne suffisent pas sans frontière")
        XCTAssertNil(ChannelLogo.countryInName("TF1 (HD)"), "« HD » n'est pas un pays")
    }

    func testLAdresseDUnLogoEstLaChaineSansImageDuFournisseurSonPaysConnuSonNomSeul() {
        XCTAssertEqual(ChannelLogo.address(for: chaine("FR: TF1 FHD"))?.absoluteString,
                       Self.base + "france/tf1-fr.png")
        XCTAssertEqual(ChannelLogo.address(for: chaine("TF1 4K", guide: "TF1.fr"))?.absoluteString,
                       Self.base + "france/tf1-fr.png")
        XCTAssertEqual(ChannelLogo.address(for: chaine("TF1 BELGIUM", guide: "TF1.be"))?.absoluteString,
                       Self.base + "belgium/tf1-be.png", "l'identifiant de guide prime sur le nom")
        XCTAssertEqual(ChannelLogo.address(for: chaine("BBC One", guide: "BBCOne.uk"))?.absoluteString,
                       Self.base + "united-kingdom/bbc-one-uk.png")
        XCTAssertEqual(ChannelLogo.address(for: chaine("CNN", guide: "CNN.us"))?.absoluteString,
                       Self.base + "united-states/cnn-us.png")
        XCTAssertEqual(ChannelLogo.address(for: chaine("ITV 1 +1", guide: "ITV1Plus.uk"))?.absoluteString,
                       Self.base + "united-kingdom/itv-1-plus-uk.png")
        // Le pays de la catégorie, lu comme le filtre de pays le lit.
        XCTAssertEqual(ChannelLogo.address(for: chaine("TF1 FHD", groupe: "FR | Généralistes"))?.absoluteString,
                       Self.base + "france/tf1-fr.png")
        XCTAssertNil(ChannelLogo.address(for: chaine("TF1 FHD", groupe: "unclassified")))
        // Jamais pour un film ou une série, jamais pour une chaîne qui a déjà son image.
        XCTAssertNil(ChannelLogo.address(for: chaine("FR: TF1 FHD", guide: "TF1.fr", kind: .movie)))
        XCTAssertNil(ChannelLogo.address(for: chaine("TF1", guide: "TF1.fr", kind: .series)))
        XCTAssertNil(ChannelLogo.address(for: chaine("TF1", guide: "TF1.fr", image: URL(string: "https://provider.invalid/logo.png"))))
        // Un pays que le dépôt ne connaît pas : rien, plutôt qu'un logo d'ailleurs.
        XCTAssertNil(ChannelLogo.address(for: chaine("Ashaar Radio", guide: "Ashaar.ma")))
        XCTAssertNil(ChannelLogo.address(for: chaine("Chaine sans pays")))
        XCTAssertNil(ChannelLogo.address(for: chaine("", guide: "")))
    }

    func testLIdentifiantDeGuideSeLitEntierJamaisAuMilieu() {
        XCTAssertEqual(ChannelLogo.guide("TF1.fr")?.code, "fr")
        XCTAssertEqual(ChannelLogo.guide("TF1.fr")?.name, "TF1")
        XCTAssertEqual(ChannelLogo.guide("  BBCOne.uk  ")?.code, "uk")
        XCTAssertNil(ChannelLogo.guide("TF1.paysinconnu"), "le pays inconnu ne se lit pas")
        XCTAssertNil(ChannelLogo.guide("A.B.fr"), "le nom du guide ne porte pas de point")
        XCTAssertNil(ChannelLogo.guide("TF1."), "pas de pays après le point")
        XCTAssertNil(ChannelLogo.guide(""))
    }
}