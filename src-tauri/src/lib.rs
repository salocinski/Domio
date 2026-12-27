mod archive;
// shortcut: pas encore appelé (l'import au démarrage viendra avec les fiches, DOM-026 et suivantes).
#[allow(dead_code)]
mod catalogue;
mod composant;
mod corbeille;
mod db;
mod document;
mod frequence;
mod guide;
mod intervention;
mod journal;
mod masquage;
mod moteur;
mod moteur_filtre;
mod moteur_niveau;
mod moteur_report;
mod notification;
mod planificateur;
mod propriete;
mod propriete_info;
mod realisation;
mod reponses;
mod sauvegarde;
mod secrets;
mod suivi;
mod tache_perso;
mod telegram;

use serde::Serialize;
use std::sync::Mutex;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

const JETON: &str = "telegram_jeton";
const CONVERSATION: &str = "telegram_conversation";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Etat {
    jeton_enregistre: bool,
    conversation_liee: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Verification {
    bot: String,
    conversation_liee: bool,
}

fn jeton_effectif(saisi: Option<String>) -> Result<String, String> {
    match saisi
        .map(|j| j.trim().to_string())
        .filter(|j| !j.is_empty())
    {
        Some(j) => Ok(j),
        None => secrets::lire(JETON)?.ok_or_else(|| "Aucun jeton enregistré.".to_string()),
    }
}

fn conversation() -> Result<i64, String> {
    secrets::lire(CONVERSATION)?
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| "Conversation non liée : vérifiez le bot d'abord.".to_string())
}

#[tauri::command]
fn telegram_etat() -> Result<Etat, String> {
    Ok(Etat {
        jeton_enregistre: secrets::lire(JETON)?.is_some(),
        conversation_liee: secrets::lire(CONVERSATION)?.is_some(),
    })
}

/// Valide le jeton (saisi, sinon enregistré), l'enregistre s'il est bon, puis lie la
/// conversation de l'utilisateur d'après le code qu'il a envoyé au bot.
#[tauri::command]
async fn telegram_verifier(jeton: Option<String>, code: String) -> Result<Verification, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let jeton = jeton_effectif(jeton)?;
        let client = telegram::Client::new(&jeton);
        let bot = client.bot().map_err(|e| e.to_string())?;
        secrets::ecrire(JETON, &jeton)?;
        let maj = client.mises_a_jour().map_err(|e| e.to_string())?;
        let liee = match telegram::conversation_liee(&maj, code.trim()) {
            Some(id) => {
                secrets::ecrire(CONVERSATION, &id.to_string())?;
                true
            }
            None => secrets::lire(CONVERSATION)?.is_some(),
        };
        Ok(Verification {
            bot,
            conversation_liee: liee,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Applique les réponses « fait » / « reporter » reçues depuis le dernier passage (DOM-109).
#[tauri::command]
async fn telegram_reponses(app: tauri::AppHandle) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dossier = app.path().app_data_dir().map_err(|e| e.to_string())?;
        reponses::au_lancement(&dossier)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn telegram_tester() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        let client = telegram::Client::new(&jeton_effectif(None)?);
        client
            .envoyer(
                conversation()?,
                "Domio : message de test. L'envoi fonctionne.",
            )
            .map_err(|e| {
                journal::consigner("telegram_test_echec");
                e.to_string()
            })
    })
    .await
    .map_err(|e| e.to_string())?
}

type Base<'a> = tauri::State<'a, Mutex<rusqlite::Connection>>;

fn verrou<'a>(b: &'a Base) -> Result<std::sync::MutexGuard<'a, rusqlite::Connection>, String> {
    b.lock()
        .map_err(|_| "Base locale indisponible.".to_string())
}

#[tauri::command]
fn propriete_lister(b: Base) -> Result<Vec<propriete::Propriete>, String> {
    propriete::lister(&*verrou(&b)?)
}

#[tauri::command]
fn propriete_creer(b: Base, saisie: propriete::Saisie) -> Result<propriete::Propriete, String> {
    let c = verrou(&b)?;
    let p = propriete::creer(&c, &saisie)?;
    // Calendrier selon l'ouverture de l'adresse en suivi (DOM-101).
    // shortcut: un échec de génération n'annule pas la création ; relancer via `calendrier_generer`.
    let _ = moteur_filtre::generer_calendrier(&c, &p.id);
    Ok(p)
}

#[tauri::command]
fn calendrier_generer(b: Base, propriete_id: String) -> Result<usize, String> {
    moteur_filtre::generer_calendrier(&*verrou(&b)?, &propriete_id)
}

/// Maintenance déjà faite hors planning ; recalcule l'échéance du sujet et complète le calendrier (DOM-101).
#[tauri::command]
fn realisation_creer(b: Base, saisie: realisation::Saisie) -> Result<String, String> {
    let c = verrou(&b)?;
    let id = realisation::creer(&c, &saisie)?;
    moteur_filtre::generer_calendrier(&c, &saisie.propriete_id)?;
    Ok(id)
}

/// Corrige une intervention réalisée (DOM-118) ; les échéances suivent.
#[tauri::command]
fn realisation_modifier(
    b: Base,
    id: String,
    saisie: realisation::Correction,
) -> Result<(), String> {
    let c = verrou(&b)?;
    let propriete_id = realisation::modifier(&c, &id, &saisie)?;
    moteur_filtre::generer_calendrier(&c, &propriete_id)?;
    Ok(())
}

#[tauri::command]
fn realisation_supprimer(b: Base, id: String) -> Result<(), String> {
    let c = verrou(&b)?;
    let propriete_id = realisation::supprimer(&c, &id)?;
    moteur_filtre::generer_calendrier(&c, &propriete_id)?;
    Ok(())
}

#[tauri::command]
fn realisation_taches(
    b: Base,
    propriete_id: String,
    langue: String,
) -> Result<Vec<realisation::TacheProposee>, String> {
    realisation::taches_proposees(&*verrou(&b)?, &propriete_id, &langue)
}

#[tauri::command]
fn propriete_modifier(
    b: Base,
    id: String,
    saisie: propriete::Saisie,
) -> Result<propriete::Propriete, String> {
    let c = verrou(&b)?;
    let p = propriete::modifier(&c, &id, &saisie)?;
    // Un changement de type de logement peut rendre des tâches pertinentes (DOM-120).
    // shortcut: comme à la création, un échec de génération n'annule pas la modification.
    let _ = moteur_filtre::generer_calendrier(&c, &p.id);
    Ok(p)
}

#[tauri::command]
fn propriete_supprimer(b: Base, id: String) -> Result<(), String> {
    propriete::supprimer(&*verrou(&b)?, &id)
}

#[tauri::command]
fn propriete_synthese(b: Base) -> Result<Vec<propriete::Synthese>, String> {
    propriete::synthese(&*verrou(&b)?)
}

#[tauri::command]
fn propriete_info_lister(b: Base, id: String) -> Result<Vec<propriete_info::Info>, String> {
    propriete_info::lister(&*verrou(&b)?, &id)
}

#[tauri::command]
fn propriete_info_enregistrer(
    b: Base,
    id: String,
    rubrique: String,
    saisie: propriete_info::Saisie,
) -> Result<(), String> {
    propriete_info::enregistrer(&*verrou(&b)?, &id, &rubrique, &saisie)
}

#[tauri::command]
fn guide_lister(b: Base, langue: String) -> Result<Vec<guide::GuideResume>, String> {
    guide::lister(&*verrou(&b)?, &langue)
}

#[tauri::command]
fn guide_lire(b: Base, id: String, langue: String) -> Result<guide::Guide, String> {
    guide::lire(&*verrou(&b)?, &id, &langue)
}

#[tauri::command]
fn type_composant_lister(b: Base) -> Result<Vec<composant::TypeComposant>, String> {
    composant::types(&*verrou(&b)?)
}

#[tauri::command]
fn composant_lister(b: Base, propriete_id: String) -> Result<Vec<composant::Composant>, String> {
    composant::lister(&*verrou(&b)?, &propriete_id)
}

#[tauri::command]
fn composant_creer(b: Base, saisie: composant::Saisie) -> Result<composant::Composant, String> {
    composant::creer(&*verrou(&b)?, &saisie)
}

#[tauri::command]
fn composant_modifier(
    b: Base,
    id: String,
    saisie: composant::Saisie,
) -> Result<composant::Composant, String> {
    composant::modifier(&*verrou(&b)?, &id, &saisie)
}

#[tauri::command]
fn taches_pertinentes(b: Base, propriete_id: String) -> Result<Vec<moteur::Applicable>, String> {
    moteur_filtre::pertinentes(&*verrou(&b)?, &propriete_id)
}

#[tauri::command]
fn occurrences_generer(b: Base, propriete_id: String, echeance: String) -> Result<usize, String> {
    moteur_filtre::generer_occurrences(&*verrou(&b)?, &propriete_id, &echeance)
}

#[tauri::command]
fn categories_lister(b: Base, langue: String) -> Result<Vec<tache_perso::Categorie>, String> {
    tache_perso::categories(&*verrou(&b)?, &langue)
}

#[tauri::command]
fn tache_perso_creer(b: Base, saisie: tache_perso::Saisie) -> Result<String, String> {
    tache_perso::creer(&*verrou(&b)?, &saisie)
}

#[tauri::command]
fn tache_perso_lire(b: Base, tache_id: String) -> Result<tache_perso::Saisie, String> {
    tache_perso::lire(&*verrou(&b)?, &tache_id)
}

#[tauri::command]
fn tache_perso_modifier(
    b: Base,
    tache_id: String,
    saisie: tache_perso::Saisie,
) -> Result<(), String> {
    tache_perso::modifier(&*verrou(&b)?, &tache_id, &saisie)
}

#[tauri::command]
fn tache_perso_supprimer(b: Base, tache_id: String) -> Result<(), String> {
    tache_perso::supprimer(&*verrou(&b)?, &tache_id)
}

#[tauri::command]
fn occurrences_lister(
    b: Base,
    propriete_id: String,
    langue: String,
) -> Result<Vec<planificateur::OccurrenceVue>, String> {
    planificateur::lister(&*verrou(&b)?, &propriete_id, &langue)
}

#[tauri::command]
fn occurrences_depassees(
    b: Base,
    propriete_id: String,
    aujourdhui: String,
) -> Result<Vec<moteur_report::Depassee>, String> {
    moteur_report::depassees(&*verrou(&b)?, &propriete_id, &aujourdhui)
}

#[tauri::command]
fn occurrence_reporter(b: Base, id: String, echeance: String) -> Result<(), String> {
    moteur_report::reporter(&*verrou(&b)?, &id, &echeance)
}

#[tauri::command]
fn occurrence_modifier_echeance(b: Base, id: String, echeance: String) -> Result<(), String> {
    moteur_report::modifier_echeance(&*verrou(&b)?, &id, &echeance)
}

#[tauri::command]
fn occurrence_changer_statut(b: Base, id: String, statut: String) -> Result<(), String> {
    moteur_report::changer_statut(&*verrou(&b)?, &id, &statut)
}

#[tauri::command]
fn tache_frequence_lire(b: Base, occurrence_id: String) -> Result<frequence::Reglage, String> {
    frequence::lire(&*verrou(&b)?, &occurrence_id)
}

#[tauri::command]
fn tache_frequence_definir(
    b: Base,
    occurrence_id: String,
    frequence: Option<frequence::Frequence>,
) -> Result<(), String> {
    frequence::definir(&*verrou(&b)?, &occurrence_id, frequence.as_ref())
}

#[tauri::command]
fn intervention_demarrer(b: Base, occurrence_id: String) -> Result<String, String> {
    intervention::demarrer(&*verrou(&b)?, &occurrence_id)
}

#[tauri::command]
fn intervention_interrompre(b: Base, id: String) -> Result<(), String> {
    intervention::interrompre(&*verrou(&b)?, &id)
}

#[tauri::command]
fn intervention_reprendre(b: Base, id: String) -> Result<(), String> {
    intervention::reprendre(&*verrou(&b)?, &id)
}

#[tauri::command]
fn intervention_terminer(
    b: Base,
    id: String,
    saisie: intervention::Saisie,
) -> Result<String, String> {
    intervention::terminer(&*verrou(&b)?, &id, &saisie)
}

#[tauri::command]
fn intervention_lister(b: Base, langue: String) -> Result<Vec<intervention::Intervention>, String> {
    intervention::lister(&*verrou(&b)?, &langue)
}

#[tauri::command]
fn taches_applicables(b: Base, propriete_id: String) -> Result<Vec<moteur::Applicable>, String> {
    moteur::taches_applicables(&*verrou(&b)?, &propriete_id)
}

#[tauri::command]
fn taches_niveaux(
    b: Base,
    propriete_id: String,
) -> Result<Vec<moteur_niveau::NiveauJustifie>, String> {
    moteur_niveau::niveaux_justifies(&*verrou(&b)?, &propriete_id)
}

#[tauri::command]
fn tache_masquer(b: Base, occurrence_id: String) -> Result<(), String> {
    masquage::masquer(&*verrou(&b)?, &occurrence_id)
}

#[tauri::command]
fn tache_reactiver(b: Base, propriete_id: String, tache_id: String) -> Result<(), String> {
    masquage::reactiver(&*verrou(&b)?, &propriete_id, &tache_id)
}

#[tauri::command]
fn taches_masquees(
    b: Base,
    propriete_id: String,
    langue: String,
) -> Result<Vec<masquage::Masquee>, String> {
    masquage::lister(&*verrou(&b)?, &propriete_id, &langue)
}

#[tauri::command]
fn regles_copropriete(
    b: Base,
    propriete_id: String,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    composant::regles(&*verrou(&b)?, &propriete_id)
}

#[tauri::command]
fn regle_copropriete_definir(
    b: Base,
    propriete_id: String,
    type_id: String,
    responsabilite: Option<String>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    composant::definir_regle(
        &*verrou(&b)?,
        &propriete_id,
        &type_id,
        responsabilite.as_deref(),
    )
}

#[tauri::command]
fn composant_supprimer(b: Base, id: String) -> Result<(), String> {
    composant::supprimer(&*verrou(&b)?, &id)
}

#[tauri::command]
fn composant_dossier(b: Base, composant_id: String) -> Result<document::Dossier, String> {
    document::dossier(&*verrou(&b)?, &composant_id)
}

#[tauri::command]
fn garantie_enregistrer(
    b: Base,
    composant_id: String,
    garantie: document::Garantie,
) -> Result<Option<document::Garantie>, String> {
    document::enregistrer_garantie(&*verrou(&b)?, &composant_id, &garantie)
}

/// Choix du fichier par l'utilisateur (dialogue natif) puis copie contrôlée dans le dossier de données.
#[tauri::command]
async fn document_ajouter(
    app: tauri::AppHandle,
    composant_id: String,
) -> Result<Option<document::Document>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(choix) = app
            .dialog()
            .file()
            .add_filter("Documents", &document::EXTENSIONS)
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let chemin = choix
            .into_path()
            .map_err(|_| "Fichier non pris en charge.".to_string())?;
        let b = app.state::<Mutex<rusqlite::Connection>>();
        document::importer(&*verrou(&b)?, &composant_id, &chemin).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ouvre le document avec l'application par défaut ; le chemin vient de la base, jamais de l'interface.
#[tauri::command]
fn document_ouvrir(b: Base, id: String) -> Result<(), String> {
    let chemin = document::fichier(&*verrou(&b)?, &id)?;
    std::process::Command::new("explorer")
        .arg(chemin)
        .spawn()
        .map(|_| ())
        .map_err(|_| "Ouverture du document impossible.".to_string())
}

#[tauri::command]
fn document_supprimer(b: Base, id: String) -> Result<(), String> {
    document::supprimer(&*verrou(&b)?, &id)
}

#[tauri::command]
fn suivi_lire(b: Base, occurrence_id: String) -> Result<suivi::Suivi, String> {
    suivi::lire(&*verrou(&b)?, &occurrence_id)
}

#[tauri::command]
fn suivi_commenter(
    b: Base,
    occurrence_id: String,
    texte: String,
) -> Result<suivi::Commentaire, String> {
    suivi::commenter(&*verrou(&b)?, &occurrence_id, &texte)
}

#[tauri::command]
async fn suivi_photo_ajouter(
    app: tauri::AppHandle,
    occurrence_id: String,
) -> Result<Option<suivi::Photo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(choix) = app
            .dialog()
            .file()
            .add_filter("Photos", &suivi::EXTENSIONS_PHOTO)
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let chemin = choix
            .into_path()
            .map_err(|_| "Fichier non pris en charge.".to_string())?;
        let b = app.state::<Mutex<rusqlite::Connection>>();
        suivi::ajouter_photo(&*verrou(&b)?, &occurrence_id, &chemin).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn suivi_photo_ouvrir(b: Base, id: String) -> Result<(), String> {
    let chemin = suivi::fichier_photo(&*verrou(&b)?, &id)?;
    std::process::Command::new("explorer")
        .arg(chemin)
        .spawn()
        .map(|_| ())
        .map_err(|_| "Ouverture de la photo impossible.".to_string())
}

#[tauri::command]
fn suivi_commentaire_supprimer(b: Base, id: String) -> Result<(), String> {
    suivi::supprimer_commentaire(&*verrou(&b)?, &id)
}

#[tauri::command]
fn suivi_photo_supprimer(b: Base, id: String) -> Result<(), String> {
    suivi::supprimer_photo(&*verrou(&b)?, &id)
}

#[tauri::command]
fn corbeille_lister(b: Base, langue: String) -> Result<Vec<corbeille::Entree>, String> {
    corbeille::lister(&*verrou(&b)?, &langue)
}

#[tauri::command]
fn corbeille_restaurer(b: Base, id: String) -> Result<(), String> {
    corbeille::restaurer(&*verrou(&b)?, &id)
}

#[tauri::command]
fn corbeille_vider(b: Base) -> Result<(), String> {
    corbeille::vider(&*verrou(&b)?)
}

#[tauri::command]
fn depenses_bilan(b: Base, langue: String) -> Result<Vec<suivi::Depense>, String> {
    suivi::depenses(&*verrou(&b)?, &langue)
}

#[tauri::command]
fn historique_lister(
    b: Base,
    langue: String,
    filtre: Option<suivi::Filtre>,
) -> Result<Vec<suivi::Historique>, String> {
    suivi::historique(&*verrou(&b)?, &langue, &filtre.unwrap_or_default())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Mode sans fenêtre lancé par le Planificateur de tâches (ADR 0004) : pas d'interface.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--notify") {
        std::process::exit(notification::executer(
            args.get(2).map(String::as_str),
            args.get(3).map(String::as_str),
        ));
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(sauvegarde::Etat::default())
        .setup(|app| {
            let dossier = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dossier)?;
            journal::init(&dossier);
            // Temporaires d'un export ou d'une restauration interrompus par un arrêt brutal.
            archive::purger_temporaires(&dossier);
            let chemin = dossier.join("domio.db");
            let cle = secrets::cle_base(chemin.exists())?;
            let mut conn = db::ouvrir(&chemin, &cle)?;
            catalogue::importer_embarque(&mut conn)?;
            // Calendrier des propriétés qui n'en ont pas encore (idempotent, DOM-103).
            let _ = moteur_filtre::generer_calendriers(&conn);
            app.manage(Mutex::new(conn));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            telegram_etat,
            corbeille_lister,
            corbeille_restaurer,
            corbeille_vider,
            telegram_verifier,
            telegram_tester,
            telegram_reponses,
            notification::notification_planifier,
            notification::notification_deplanifier,
            sauvegarde::sauvegarde_etat,
            sauvegarde::sauvegarde_cadence,
            sauvegarde::sauvegarde_reporter,
            sauvegarde::sauvegarde_progression,
            sauvegarde::sauvegarde_annuler,
            sauvegarde::sauvegarde_exporter,
            sauvegarde::restauration_choisir,
            sauvegarde::restauration_abandonner,
            sauvegarde::restauration_confirmer,
            propriete_lister,
            propriete_creer,
            propriete_modifier,
            propriete_supprimer,
            propriete_synthese,
            propriete_info_lister,
            propriete_info_enregistrer,
            guide_lister,
            guide_lire,
            type_composant_lister,
            composant_lister,
            composant_creer,
            composant_modifier,
            composant_supprimer,
            composant_dossier,
            garantie_enregistrer,
            document_ajouter,
            document_ouvrir,
            document_supprimer,
            suivi_lire,
            suivi_commenter,
            suivi_photo_ajouter,
            suivi_photo_ouvrir,
            suivi_commentaire_supprimer,
            suivi_photo_supprimer,
            historique_lister,
            depenses_bilan,
            calendrier_generer,
            realisation_creer,
            realisation_modifier,
            realisation_supprimer,
            realisation_taches,
            intervention_demarrer,
            intervention_interrompre,
            intervention_reprendre,
            intervention_terminer,
            intervention_lister,
            taches_applicables,
            taches_niveaux,
            taches_pertinentes,
            occurrences_generer,
            categories_lister,
            tache_perso_creer,
            tache_perso_lire,
            tache_perso_modifier,
            tache_perso_supprimer,
            occurrences_lister,
            occurrences_depassees,
            occurrence_reporter,
            occurrence_modifier_echeance,
            occurrence_changer_statut,
            tache_frequence_lire,
            tache_frequence_definir,
            tache_masquer,
            tache_reactiver,
            taches_masquees,
            regles_copropriete,
            regle_copropriete_definir
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application Tauri");
}

#[cfg(test)]
mod tests {
    // Vérifie que le moteur SQLite embarqué est bien SQLCipher (DOM-81).
    #[test]
    fn sqlcipher_est_embarque() {
        let c = rusqlite::Connection::open_in_memory().unwrap();
        let v: String = c
            .query_row("PRAGMA cipher_version", [], |r| r.get(0))
            .unwrap();
        assert!(!v.is_empty());
    }
}
