//! Commandes de sauvegarde : état et rappel, cadence, export, restauration (DOM-069, ADR 0001 adaptée).
//! Les chemins choisis par l'utilisateur restent côté Rust : la fenêtre ne transmet jamais de chemin.

use crate::{archive, archive::Echec, journal};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

const JOUR: i64 = 86_400;
const CADENCES: [u32; 4] = [0, 7, 14, 30];

#[derive(Default)]
pub struct Etat {
    suivi: archive::Suivi,
    occupe: AtomicBool,
    preparee: Mutex<Option<archive::Preparee>>,
}

struct Occupe<'a>(&'a AtomicBool);

impl<'a> Occupe<'a> {
    fn prendre(f: &'a AtomicBool) -> Result<Self, String> {
        f.compare_exchange(false, true, Relaxed, Relaxed)
            .map_err(|_| "Une sauvegarde ou une restauration est déjà en cours.".to_string())?;
        Ok(Self(f))
    }
}

impl Drop for Occupe<'_> {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}

fn maintenant() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Date civile UTC (AAAA-MM-JJTHH:MM:SSZ) d'un horodatage Unix, sans dépendance de calendrier.
pub fn iso_utc(s: i64) -> String {
    let (j, r) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    let z = j + 719_468;
    let ere = z.div_euclid(146_097);
    let jde = z - ere * 146_097;
    let ade = (jde - jde / 1460 + jde / 36_524 - jde / 146_096) / 365;
    let jda = jde - (365 * ade + ade / 4 - ade / 100);
    let mp = (5 * jda + 2) / 153;
    let jour = jda - (153 * mp + 2) / 5 + 1;
    let mois = if mp < 10 { mp + 3 } else { mp - 9 };
    let an = ade + ere * 400 + i64::from(mois <= 2);
    format!(
        "{an:04}-{mois:02}-{jour:02}T{:02}:{:02}:{:02}Z",
        r / 3600,
        r % 3600 / 60,
        r % 60
    )
}

/// `2026-12-11T20:37:00Z` -> `20261211-2037` pour les noms de fichiers.
fn horodatage_court(s: i64) -> String {
    let i = iso_utc(s);
    format!(
        "{}{}{}-{}{}",
        &i[0..4],
        &i[5..7],
        &i[8..10],
        &i[11..13],
        &i[14..16]
    )
}

#[derive(Serialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Resume {
    jours_depuis: Option<i64>,
    cadence_jours: u32,
    rappel_du: bool,
}

/// Rappel dû : cadence active, échéance passée (ou aucune sauvegarde) et pas reporté.
fn resumer(maintenant: i64, derniere: Option<i64>, cadence: u32, report: Option<i64>) -> Resume {
    let reporte = report.is_some_and(|r| maintenant < r);
    let echu = derniere.is_none_or(|d| maintenant >= d + i64::from(cadence) * JOUR);
    Resume {
        jours_depuis: derniere.map(|d| ((maintenant - d) / JOUR).max(0)),
        cadence_jours: cadence,
        rappel_du: cadence > 0 && echu && !reporte,
    }
}

fn pref_lire(c: &Connection, cle: &str) -> Result<Option<String>, String> {
    c.query_row("SELECT valeur FROM preference WHERE cle = ?1", [cle], |r| {
        r.get(0)
    })
    .optional()
    .map_err(|_| "Lecture des préférences impossible.".to_string())
}

fn pref_ecrire(c: &Connection, cle: &str, valeur: &str) -> Result<(), String> {
    c.execute(
        "INSERT OR REPLACE INTO preference (cle, valeur) VALUES (?1, ?2)",
        [cle, valeur],
    )
    .map(|_| ())
    .map_err(|_| "Écriture des préférences impossible.".to_string())
}

/// Identifiant de ce poste (UUID v4), créé au premier export ; jamais adopté depuis une archive.
fn device_id(c: &Connection) -> Result<String, String> {
    if let Some(id) = pref_lire(c, "device_id")? {
        return Ok(id);
    }
    let mut o = [0u8; 16];
    getrandom::fill(&mut o).map_err(|_| "Génération de l'identifiant impossible.".to_string())?;
    o[6] = o[6] & 0x0f | 0x40;
    o[8] = o[8] & 0x3f | 0x80;
    let h = archive::hex(&o);
    let id = format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    );
    pref_ecrire(c, "device_id", &id)?;
    Ok(id)
}

fn base(app: &AppHandle) -> tauri::State<'_, Mutex<Connection>> {
    app.state::<Mutex<Connection>>()
}

fn dossier(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|_| "Dossier de données introuvable.".to_string())
}

/// Exécute `f` avec la connexion verrouillée (verrou relâché au retour).
fn avec_base<T>(app: &AppHandle, f: impl FnOnce(&mut Connection) -> T) -> Result<T, String> {
    let b = base(app);
    let mut c = b
        .lock()
        .map_err(|_| "Base locale indisponible.".to_string())?;
    Ok(f(&mut c))
}

fn schema_local(app: &AppHandle) -> Result<i64, String> {
    avec_base(app, |c| {
        c.query_row("PRAGMA user_version", [], |r| r.get(0))
    })?
    .map_err(|_| "Lecture de la base impossible.".to_string())
}

fn etat(app: &AppHandle) -> tauri::State<'_, Etat> {
    app.state::<Etat>()
}

/// Exporte vers `dest` ; la base n'est verrouillée que le temps de lire les lignes.
fn faire_export(app: &AppHandle, dest: &std::path::Path) -> Result<(), Echec> {
    let msg = |e: String| Echec::Message(e);
    let schema = schema_local(app).map_err(msg)?;
    let (catalogue, appareil) =
        avec_base(app, |c| (pref_catalogue(c), device_id(c))).map_err(msg)?;
    let appareil = appareil.map_err(msg)?;
    let cree = iso_utc(maintenant());
    let ctx = archive::Contexte {
        app_version: env!("CARGO_PKG_VERSION"),
        schema_version: schema,
        catalogue_version: &catalogue,
        device_id: &appareil,
        created_at: &cree,
    };
    let dos = dossier(app).map_err(msg)?;
    archive::exporter(base(app).inner(), &dos, &ctx, dest, &etat(app).suivi)
}

fn pref_catalogue(c: &Connection) -> String {
    c.query_row(
        "SELECT valeur FROM meta WHERE cle = 'catalogue_version'",
        [],
        |r| r.get(0),
    )
    .unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progression {
    fait: u64,
    total: u64,
}

#[tauri::command]
pub fn sauvegarde_progression(app: AppHandle) -> Progression {
    let s = &etat(&app).suivi;
    Progression {
        fait: s.fait.load(Relaxed),
        total: s.total.load(Relaxed),
    }
}

#[tauri::command]
pub fn sauvegarde_annuler(app: AppHandle) {
    etat(&app).suivi.annule.store(true, Relaxed);
}

fn pref_entier(c: &Connection, cle: &str) -> Result<Option<i64>, String> {
    Ok(pref_lire(c, cle)?.and_then(|v| v.parse().ok()))
}

#[tauri::command]
pub fn sauvegarde_etat(app: AppHandle) -> Result<Resume, String> {
    avec_base(&app, |c| {
        let cadence = pref_entier(c, "rappel_export")?.unwrap_or(0) as u32;
        Ok(resumer(
            maintenant(),
            pref_entier(c, "derniere_sauvegarde")?,
            if CADENCES.contains(&cadence) {
                cadence
            } else {
                0
            },
            pref_entier(c, "rappel_report_jusqua")?,
        ))
    })?
}

#[tauri::command]
pub fn sauvegarde_cadence(app: AppHandle, jours: u32) -> Result<(), String> {
    if !CADENCES.contains(&jours) {
        return Err("Cadence invalide.".into());
    }
    avec_base(&app, |c| {
        pref_ecrire(c, "rappel_export", &jours.to_string())
    })?
}

/// « Plus tard » : reporte le rappel d'un jour (ADR 0001 §5.1).
#[tauri::command]
pub fn sauvegarde_reporter(app: AppHandle) -> Result<(), String> {
    avec_base(&app, |c| {
        pref_ecrire(
            c,
            "rappel_report_jusqua",
            &(maintenant() + JOUR).to_string(),
        )
    })?
}

/// Demande la destination, exporte, puis (succès seulement) fait repartir la cadence.
/// `None` : annulé par l'utilisateur, rien n'a été écrit.
#[tauri::command]
pub async fn sauvegarde_exporter(app: AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let e = etat(&app);
        let _occupe = Occupe::prendre(&e.occupe)?;
        etat(&app).suivi.demarrer(0);
        let nom = format!("domio-{}.domio", horodatage_court(maintenant()));
        let Some(choix) = app
            .dialog()
            .file()
            .add_filter("Archive Domio", &["domio"])
            .set_file_name(nom)
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let mut dest = choix
            .into_path()
            .map_err(|_| "Destination non prise en charge.".to_string())?;
        if dest.extension().is_none() {
            dest.set_extension("domio");
        }
        match faire_export(&app, &dest) {
            Ok(()) => {
                avec_base(&app, |c| {
                    pref_ecrire(c, "derniere_sauvegarde", &maintenant().to_string())?;
                    let _ = c.execute(
                        "DELETE FROM preference WHERE cle = 'rappel_report_jusqua'",
                        [],
                    );
                    Ok::<(), String>(())
                })??;
                journal::consigner("sauvegarde_ok");
                Ok(Some(dest.display().to_string()))
            }
            Err(Echec::Annule) => {
                journal::consigner("sauvegarde_annulee");
                Ok(None)
            }
            Err(e) => {
                journal::consigner("sauvegarde_echec");
                Err(e.texte())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Apercu {
    cree_le: String,
    app_version: String,
    compteurs: BTreeMap<String, u64>,
    photos: u64,
}

/// Choisit et valide une archive sans rien modifier ; la restauration attend `restauration_confirmer`.
#[tauri::command]
pub async fn restauration_choisir(app: AppHandle) -> Result<Option<Apercu>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let e = etat(&app);
        let _occupe = Occupe::prendre(&e.occupe)?;
        etat(&app).suivi.demarrer(0);
        if let Some(ancienne) = etat(&app)
            .preparee
            .lock()
            .map_err(|_| "État interne invalide.")?
            .take()
        {
            ancienne.nettoyer();
        }
        let Some(choix) = app
            .dialog()
            .file()
            .add_filter("Archive Domio", &["domio"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let chemin = choix
            .into_path()
            .map_err(|_| "Fichier non pris en charge.".to_string())?;
        let schema = schema_local(&app)?;
        match archive::valider(&chemin, &dossier(&app)?, schema, &etat(&app).suivi) {
            Ok(p) => {
                let h = &p.en_tete;
                let apercu = Apercu {
                    cree_le: h.created_at.clone(),
                    app_version: h.app_version.clone(),
                    compteurs: h.counts.clone(),
                    photos: h.photos,
                };
                *etat(&app)
                    .preparee
                    .lock()
                    .map_err(|_| "État interne invalide.")? = Some(p);
                Ok(Some(apercu))
            }
            Err(Echec::Annule) => Ok(None),
            Err(e) => {
                journal::consigner("restauration_refusee");
                Err(e.texte())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn restauration_abandonner(app: AppHandle) {
    if let Ok(mut p) = etat(&app).preparee.lock()
        && let Some(p) = p.take()
    {
        p.nettoyer();
    }
}

/// Export de sécurité puis remplacement complet. Renvoie le chemin de l'export de sécurité.
#[tauri::command]
pub async fn restauration_confirmer(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let e = etat(&app);
        let _occupe = Occupe::prendre(&e.occupe)?;
        let p = etat(&app)
            .preparee
            .lock()
            .map_err(|_| "État interne invalide.")?
            .take()
            .ok_or("Aucune archive validée à restaurer.")?;
        etat(&app).suivi.demarrer(0);
        let docs = app
            .path()
            .document_dir()
            .map_err(|_| "Dossier Documents introuvable.".to_string())?;
        let securite = docs.join(format!(
            "pre-restore-{}.domio",
            horodatage_court(maintenant())
        ));
        let r = faire_export(&app, &securite).and_then(|()| {
            let dos = dossier(&app).map_err(Echec::Message)?;
            avec_base(&app, |c| archive::appliquer(c, &dos, &p)).map_err(Echec::Message)?
        });
        p.nettoyer();
        match r {
            Ok(()) => {
                journal::consigner("restauration_ok");
                Ok(securite.display().to_string())
            }
            Err(Echec::Annule) => Err("Restauration annulée : aucune donnée modifiée.".into()),
            Err(e) => {
                journal::consigner("restauration_echec");
                Err(e.texte())
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_utc_convertit_les_dates() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(951_782_400 + 86_399), "2000-02-29T23:59:59Z");
        assert_eq!(iso_utc(1_800_000_000), "2027-01-15T08:00:00Z");
        assert_eq!(horodatage_court(1_800_000_000), "20270115-0800");
    }

    #[test]
    fn le_rappel_suit_la_cadence() {
        let j = JOUR;
        let n = 100 * j;
        // Cadence « jamais » : jamais de rappel.
        assert!(!resumer(n, None, 0, None).rappel_du);
        // Aucune sauvegarde et cadence active : dû.
        assert!(resumer(n, None, 7, None).rappel_du);
        // Pas encore échu, puis échu pile à la cadence.
        assert!(!resumer(n, Some(n - 6 * j), 7, None).rappel_du);
        assert!(resumer(n, Some(n - 7 * j), 7, None).rappel_du);
        // « Plus tard » reporte jusqu'à l'instant indiqué.
        assert!(!resumer(n, Some(n - 30 * j), 7, Some(n + 1)).rappel_du);
        assert!(resumer(n, Some(n - 30 * j), 7, Some(n)).rappel_du);
        // Libellé « il y a N jours ».
        assert_eq!(
            resumer(n, Some(n - 3 * j - 5), 0, None).jours_depuis,
            Some(3)
        );
        assert_eq!(resumer(n, None, 0, None).jours_depuis, None);
    }

    #[test]
    fn l_identifiant_d_appareil_est_stable_et_uuid() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE preference (cle TEXT PRIMARY KEY, valeur TEXT NOT NULL);")
            .unwrap();
        let a = device_id(&c).unwrap();
        assert_eq!(a, device_id(&c).unwrap());
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
    }
}
