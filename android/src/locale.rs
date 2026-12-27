//! Use the original French -> English bundle. Labels are resolved before
//! inserting user/provider text; dynamic titles and addresses are never keys.
use std::sync::OnceLock;
static SYSTEM: OnceLock<bool> = OnceLock::new();
pub fn system(language: &str) {
    let _ = SYSTEM.set(!language.eq_ignore_ascii_case("fr"));
}
pub fn english(choice: u8) -> bool {
    match choice {
        1 => true,
        2 => false,
        _ => SYSTEM.get().copied().unwrap_or(false),
    }
}
pub fn translate(text: &str) -> &str {
    static TABLE: OnceLock<std::collections::HashMap<String, String>> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut table: std::collections::HashMap<String,String> = serde_json::from_str(include_str!("../../web/assets/en.json")).unwrap_or_default();
        for (original,translation) in [
            ("La recherche à la demande transmet le titre, son année et ses identifiants publics à Wikidata, Wikipédia, TMDB si configuré, KinoCheck, iTunes ou Internet Archive. TVmaze reçoit le titre de la série ou le nom des acteurs. Les résultats complètent les données du fournisseur.","On request, we send the title, year and public identifiers to Wikidata, Wikipedia, TMDB if configured, KinoCheck, iTunes or Internet Archive. TVmaze receives the series title or cast names. Results fill gaps in your provider’s information."),
            ("Facultative, enregistrée sur cet appareil.","Optional, saved on this device."),
            ("Chaîne introuvable dans cette liste.","Channel not found in this list."),
            ("Ce programme n’a pas encore commencé.","This programme hasn’t started yet."),
            ("Guide TV et replay","TV guide and replay"),
            ("Guide TV","TV guide"),
            ("Personnaliser le guide XMLTV","Set XMLTV guide"),
            ("Guide XMLTV enregistré pour cette source.","XMLTV guide saved for this source."),
            ("Guide du fournisseur rétabli.","Provider guide restored."),
            ("Le guide précédent est conservé.","Your previous guide has been kept."),
            ("Aucun programme pour cette chaîne.","No listings for this channel."),
            ("Le fournisseur demande de patienter avant de rouvrir le guide.","Please wait before reopening the guide."),
            ("Ouverture du guide TV et des replays…","Opening the TV guide and replays…"),
            ("Enregistrement du guide XMLTV…","Saving XMLTV guide…"),
            ("Lecture du catalogue local…","Opening the local catalogue…"),
            ("Lecture du fichier M3U…","Reading the M3U file…"),
            ("Réception et indexation de la liste…","Downloading and indexing the playlist…"),
            ("Actualisation de la source…","Updating the source…"),
            ("Retour   Annuler le chargement","Back   Cancel loading"),
            ("Programme à venir","Upcoming programme"),
            ("Autre version","Another version"),
            ("Ce choix s’applique à cette lecture.","This choice applies to this playback only."),
            ("Version indisponible.","Version unavailable."),
            ("Employer cette version","Use this version"),
            ("Lire depuis le début","Play from the beginning"),
            ("Replay indisponible","Replay unavailable"),
            ("Terminé","Ended"),("À venir","Upcoming"),
            ("OK　Regarder le direct","OK　Watch live"),("OK　Voir le replay","OK　Watch replay"),
            ("chaîne","channel"),("chaînes","channels"),("film","movie"),("films","movies"),("série","series"),("séries","series"),("titre","title"),("titres","titles"),
            ("Derniers ajouts","Recently added"),("Les mieux notés","Top rated"),
            ("Année","Year"),("À suivre","Up next"),
            ("Rechercher la bande-annonce et la fiche","Find trailer and information"),
            ("Rechercher la bande-annonce","Find trailer"),("Rechercher la fiche","Find information"),
        ]{
            table.entry(original.into()).or_insert_with(||translation.into());
        }
        table
    });
    t.get(text).map(String::as_str).unwrap_or(text)
}
pub fn label(choice: u8, text: &str) -> &str {
    if english(choice) {
        translate(text)
    } else {
        text
    }
}
pub fn control(choice: u8, text: &str) -> String {
    if !english(choice) {
        return text.into();
    }
    if let Some((key, value)) = text.split_once("    •    ") {
        return format!("{}    •    {}", translate(key), translate(value));
    }
    translate(text).into()
}
/// For static sections such as the welcome page and appearance controls.
/// HTML structure, URLs and icon paths are kept byte-identical.
pub fn static_labels(html: &str) -> String {
    let mut translated = String::with_capacity(html.len());
    let mut input = html;
    while let Some((before, rest)) = input.split_once('<') {
        let key = before.trim();
        if key.is_empty() {
            translated.push_str(before)
        } else {
            translated.push_str(&before.replacen(key, &crate::scene::escape(translate(key)), 1))
        }
        let Some((tag, after)) = rest.split_once('>') else {
            return html.into();
        };
        translated.push('<');
        let mut tag = tag.to_string();
        for attr in ["aria-label='", "placeholder='"] {
            if let Some((_, tail)) = tag.split_once(attr) {
                if let Some((key, _)) = tail.split_once('\'') {
                    let text = translate(key);
                    if text != key {
                        tag = tag.replacen(key, &crate::scene::escape(text), 1)
                    }
                }
            }
        }
        translated.push_str(&tag);
        translated.push('>');
        input = after;
    }
    translated.push_str(input);
    translated
}
