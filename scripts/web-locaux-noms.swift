// Les noms de pays de la table statique, lus par le CLDR de Foundation — le même que
// LiveCountry.swift lit sur les machines Apple — pour que la parité entre la page web et
// l'application Apple soit structurelle même quand les CLDR de Node et de macOS diffèrent
// (« China mainland » sur macOS contre « China » dans Node, par exemple).
// S'appelle depuis scripts/web-locaux.mjs : un code de pays par ligne en entrée, « nom en
// français, tabulation, nom en anglais » en sortie, dans le même ordre.
import Foundation

let french = Locale(identifier: "fr_FR")
let english = Locale(identifier: "en_US")
let invariant = Locale(identifier: "en_US_POSIX")

func normalized(_ value: String) -> String {
    value.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: invariant).uppercased()
}

while let line = readLine(strippingNewline: true) {
    let code = line.trimmingCharacters(in: .whitespaces)
    guard !code.isEmpty else { continue }
    let frName = french.localizedString(forRegionCode: code).map(normalized) ?? ""
    let enName = english.localizedString(forRegionCode: code).map(normalized) ?? ""
    print("\(frName)\t\(enName)")
}