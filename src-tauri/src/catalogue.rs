//! Catalogue bilingue des tâches : validation et publication d'une fiche (DOM-022, ADR 0005 §5 et 0007).
//!
//! Les données métier (`tache`) sont séparées des textes (`tache_traduction`). Une fiche n'est publiée
//! que complète : FR et EN, au moins une source. La publication est une seule transaction.

use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub struct Traduction {
    pub titre: String,
    pub instructions: String,
    pub materiel: Option<String>,
    /// Précautions : obligatoires (DOM-035).
    pub securite: Option<String>,
    /// Présentation et but de la tâche (facultatifs).
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub objectif: Option<String>,
    /// Erreurs fréquentes : obligatoires (DOM-035).
    #[serde(default)]
    pub erreurs_frequentes: Option<String>,
    /// Critères de recours à un professionnel (DOM-025) ; requis si `recours` n'est pas « aucun ».
    #[serde(default)]
    pub recours_criteres: Option<String>,
}

#[derive(Deserialize)]
pub struct Traductions {
    pub fr: Option<Traduction>,
    pub en: Option<Traduction>,
}

#[derive(Deserialize)]
pub struct Source {
    pub id: String,
    pub titre: String,
    pub organisme: Option<String>,
    pub url: Option<String>,
    pub consultee_le: Option<String>,
}

#[derive(Deserialize)]
pub struct Fiche {
    pub id: String,
    pub code: String,
    /// Code de la catégorie (table `categorie`).
    pub categorie: String,
    pub frequence_valeur: i64,
    pub frequence_unite: String,
    pub saison: Option<String>,
    pub niveau: String,
    /// Difficulté.
    pub competence: String,
    pub recours_pro: bool,
    /// Seuil de recours : aucun, recommande, obligatoire (« obligatoire » bloque le mode guidé).
    #[serde(default = "recours_aucun")]
    pub recours: String,
    pub duree_minutes: i64,
    /// Conditions d'applicabilité (objet JSON libre, évalué par DOM-026).
    pub applicabilite: Value,
    pub responsabilite: String,
    pub sources: Vec<Source>,
    pub valide_le: String,
    pub version: i64,
    pub traductions: Traductions,
}

fn recours_aucun() -> String {
    "aucun".into()
}

fn date_valide(d: &str) -> bool {
    let o = d.as_bytes();
    o.len() == 10
        && o.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

fn plein(o: &Option<String>) -> bool {
    o.as_deref().is_some_and(|s| !s.trim().is_empty())
}

fn traduction_complete(t: &Option<Traduction>, langue: &str, code: &str) -> Result<(), String> {
    match t {
        Some(t) if !t.titre.trim().is_empty() && !t.instructions.trim().is_empty() => {
            if !plein(&t.securite) || !plein(&t.erreurs_frequentes) {
                return Err(format!(
                    "Fiche {code} refusée : précautions ou erreurs fréquentes absentes ({langue})."
                ));
            }
            Ok(())
        }
        _ => Err(format!(
            "Fiche {code} refusée : traduction {langue} absente ou incomplète."
        )),
    }
}

/// Refuse une fiche incomplète. Les énumérations sont en plus gardées par les CHECK de la base.
pub fn valider(f: &Fiche) -> Result<(), String> {
    traduction_complete(&f.traductions.fr, "fr", &f.code)?;
    traduction_complete(&f.traductions.en, "en", &f.code)?;
    if f.sources.is_empty() {
        return Err(format!("Fiche {} refusée : aucune source.", f.code));
    }
    if !date_valide(&f.valide_le) {
        return Err(format!(
            "Fiche {} refusée : date de validation invalide.",
            f.code
        ));
    }
    if !["aucun", "recommande", "obligatoire"].contains(&f.recours.as_str()) {
        return Err(format!("Fiche {} refusée : recours inconnu.", f.code));
    }
    if f.recours_pro != (f.recours != "aucun") {
        return Err(format!(
            "Fiche {} refusée : recours_pro incohérent avec recours.",
            f.code
        ));
    }
    if f.recours != "aucun" {
        let critere_ok = |t: &Option<Traduction>| {
            t.as_ref()
                .and_then(|t| t.recours_criteres.as_deref())
                .is_some_and(|c| !c.trim().is_empty())
        };
        if !critere_ok(&f.traductions.fr) || !critere_ok(&f.traductions.en) {
            return Err(format!(
                "Fiche {} refusée : critères de recours absents (FR et EN).",
                f.code
            ));
        }
    }
    if f.version < 1 || f.duree_minutes < 1 || !f.applicabilite.is_object() {
        return Err(format!(
            "Fiche {} refusée : version, durée ou applicabilité invalide.",
            f.code
        ));
    }
    crate::moteur::valider_condition(&f.applicabilite)
        .map_err(|e| format!("Fiche {} refusée : {e}", f.code))
}

/// Publie les fiches (ajout ou mise à jour par `id`, jamais de suppression : ADR 0005 §5).
/// Tout ou rien : une fiche refusée annule le lot.
pub fn publier(conn: &mut Connection, fiches: &[Fiche]) -> Result<(), String> {
    fiches.iter().try_for_each(valider)?;
    let erreur = |_| "Publication du catalogue impossible.".to_string();
    let tx = conn.transaction().map_err(erreur)?;
    for f in fiches {
        let categorie: String = tx
            .query_row(
                "SELECT id FROM categorie WHERE code = ?1",
                [&f.categorie],
                |r| r.get(0),
            )
            .map_err(|_| {
                format!(
                    "Fiche {} refusée : catégorie {} inconnue.",
                    f.code, f.categorie
                )
            })?;
        tx.execute(
            "INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, saison, niveau,
               competence, recours_pro, recours, duree_minutes, applicabilite, responsabilite, valide_le, version, retiree)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?15,?10,?11,?12,?13,?14,0)
             ON CONFLICT(id) DO UPDATE SET code=?2, categorie_id=?3, frequence_valeur=?4, frequence_unite=?5,
               saison=?6, niveau=?7, competence=?8, recours_pro=?9, recours=?15, duree_minutes=?10, applicabilite=?11,
               responsabilite=?12, valide_le=?13, version=?14, retiree=0",
            params![
                f.id, f.code, categorie, f.frequence_valeur, f.frequence_unite, f.saison, f.niveau,
                f.competence, f.recours_pro, f.duree_minutes, f.applicabilite.to_string(),
                f.responsabilite, f.valide_le, f.version, f.recours
            ],
        )
        .map_err(|_| format!("Fiche {} refusée : valeur hors contrainte.", f.code))?;
        for (langue, t) in [("fr", &f.traductions.fr), ("en", &f.traductions.en)] {
            let t = t.as_ref().expect("validée");
            tx.execute(
                "INSERT OR REPLACE INTO tache_traduction (tache_id, langue, titre, instructions, materiel, securite, recours_criteres,
                   description, objectif, erreurs_frequentes)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![
                    f.id, langue, t.titre, t.instructions, t.materiel, t.securite, t.recours_criteres,
                    t.description, t.objectif, t.erreurs_frequentes
                ],
            )
            .map_err(erreur)?;
        }
        tx.execute("DELETE FROM tache_source WHERE tache_id = ?1", [&f.id])
            .map_err(erreur)?;
        for s in &f.sources {
            tx.execute(
                "INSERT INTO source (id, titre, organisme, url, consultee_le) VALUES (?1,?2,?3,?4,?5)
                 ON CONFLICT(id) DO UPDATE SET titre=?2, organisme=?3, url=?4, consultee_le=?5",
                params![s.id, s.titre, s.organisme, s.url, s.consultee_le],
            )
            .map_err(erreur)?;
            tx.execute(
                "INSERT INTO tache_source (tache_id, source_id) VALUES (?1,?2)",
                [&f.id, &s.id],
            )
            .map_err(erreur)?;
        }
    }
    tx.commit().map_err(erreur)
}

#[derive(Deserialize)]
struct Categorie {
    code: String,
    ordre: i64,
    libelle_fr: String,
    libelle_en: String,
}

#[derive(Deserialize)]
struct Lot {
    /// Version du contenu : l'import n'a lieu que si elle dépasse `meta.catalogue_version`.
    version: i64,
    categories: Vec<Categorie>,
    fiches: Vec<Fiche>,
}

const CATALOGUE_EMBARQUE: &str = include_str!("../catalogue/taches.json");

/// Importe le catalogue embarqué au démarrage (DOM-087). Idempotent : sans effet si la base
/// porte déjà cette version ou une plus récente ; sinon catégories et fiches sont publiées.
pub fn importer_embarque(conn: &mut Connection) -> Result<(), String> {
    importer(conn, CATALOGUE_EMBARQUE)
}

fn importer(conn: &mut Connection, json: &str) -> Result<(), String> {
    let lot: Lot =
        serde_json::from_str(json).map_err(|e| format!("Catalogue embarqué illisible : {e}"))?;
    let erreur = |_| "Import du catalogue impossible.".to_string();
    let actuelle: i64 = conn
        .query_row(
            "SELECT valeur FROM meta WHERE cle = 'catalogue_version'",
            [],
            |r| r.get::<_, String>(0),
        )
        .map_err(erreur)?
        .parse()
        .unwrap_or(0);
    if actuelle >= lot.version {
        return Ok(());
    }
    for c in &lot.categories {
        conn.execute(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES (?1,?1,?2,?3,?4)
             ON CONFLICT(id) DO UPDATE SET ordre=?2, libelle_fr=?3, libelle_en=?4",
            params![c.code, c.ordre, c.libelle_fr, c.libelle_en],
        )
        .map_err(erreur)?;
    }
    publier(conn, &lot.fiches)?;
    conn.execute(
        "UPDATE meta SET valeur = ?1 WHERE cle = 'catalogue_version'",
        [lot.version.to_string()],
    )
    .map_err(erreur)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = crate::db::ouvrir(&d.path().join("domio.db"), &"ab".repeat(32)).unwrap();
        c.execute_batch(
            "INSERT INTO categorie VALUES ('c1','exterieur',1,'Extérieur','Exterior');",
        )
        .unwrap();
        (d, c)
    }

    fn fiche() -> Fiche {
        serde_json::from_value(json!({
            "id": "t1", "code": "gouttieres", "categorie": "exterieur",
            "frequence_valeur": 1, "frequence_unite": "annee", "saison": "automne",
            "niveau": "recommandee", "competence": "debutant", "recours_pro": false,
            "duree_minutes": 45, "applicabilite": {"type_composant": "toit"},
            "responsabilite": "privative",
            "sources": [{"id": "s1", "titre": "Guide", "organisme": "Org", "url": null, "consultee_le": "2026-12-01"}],
            "valide_le": "2026-12-11", "version": 1,
            "traductions": {
                "fr": {"titre": "Nettoyer les gouttières", "instructions": "Retirer les feuilles.", "materiel": "Gants", "securite": "Échelle stable", "erreurs_frequentes": "Oublier les descentes."},
                "en": {"titre": "Clean the gutters", "instructions": "Remove leaves.", "materiel": null, "securite": "Stable ladder", "erreurs_frequentes": "Forgetting downspouts."}
            }
        }))
        .unwrap()
    }

    fn nombre(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn une_fiche_complete_est_publiee_avec_ses_deux_traductions() {
        let (_d, mut c) = base();
        publier(&mut c, &[fiche()]).unwrap();
        assert_eq!(
            nombre(
                &c,
                "SELECT count(*) FROM tache_traduction WHERE tache_id='t1'"
            ),
            2
        );
        assert_eq!(nombre(&c, "SELECT count(*) FROM tache_source"), 1);
        assert_eq!(
            nombre(&c, "SELECT duree_minutes FROM tache WHERE id='t1'"),
            45
        );
    }

    #[test]
    fn une_fiche_sans_traduction_anglaise_est_refusee() {
        let (_d, mut c) = base();
        let mut f = fiche();
        f.traductions.en = None;
        assert!(publier(&mut c, &[f]).unwrap_err().contains("en"));
        let mut f = fiche();
        f.traductions.en.as_mut().unwrap().instructions = "  ".into();
        assert!(publier(&mut c, &[f]).is_err());
        assert_eq!(nombre(&c, "SELECT count(*) FROM tache"), 0);
    }

    #[test]
    fn precautions_et_erreurs_frequentes_sont_obligatoires() {
        let (_d, mut c) = base();
        for langue in ["fr", "en"] {
            let trad = |f: &mut Fiche| {
                let t = if langue == "fr" {
                    &mut f.traductions.fr
                } else {
                    &mut f.traductions.en
                };
                t.take().unwrap()
            };
            let mut f = fiche();
            let mut t = trad(&mut f);
            t.erreurs_frequentes = Some("  ".into());
            *(if langue == "fr" {
                &mut f.traductions.fr
            } else {
                &mut f.traductions.en
            }) = Some(t);
            assert!(
                publier(&mut c, &[f])
                    .unwrap_err()
                    .contains("erreurs fréquentes")
            );
            let mut f = fiche();
            let mut t = trad(&mut f);
            t.securite = None;
            *(if langue == "fr" {
                &mut f.traductions.fr
            } else {
                &mut f.traductions.en
            }) = Some(t);
            assert!(publier(&mut c, &[f]).unwrap_err().contains("précautions"));
        }
        assert_eq!(nombre(&c, "SELECT count(*) FROM tache"), 0);
        // Description et objectif restent facultatifs mais sont conservés.
        let mut f = fiche();
        f.traductions.fr.as_mut().unwrap().objectif = Some("Évacuer l'eau".into());
        publier(&mut c, &[f]).unwrap();
        assert_eq!(
            nombre(
                &c,
                "SELECT count(*) FROM tache_traduction WHERE objectif IS NOT NULL AND erreurs_frequentes IS NOT NULL"
            ),
            1
        );
    }

    #[test]
    fn une_fiche_sans_source_ou_mal_datee_est_refusee() {
        let (_d, mut c) = base();
        let mut f = fiche();
        f.sources.clear();
        assert!(publier(&mut c, &[f]).is_err());
        let mut f = fiche();
        f.valide_le = "11/12/2026".into();
        assert!(publier(&mut c, &[f]).is_err());
    }

    #[test]
    fn le_seuil_de_recours_exige_des_criteres_et_un_recours_pro_coherent() {
        let (_d, mut c) = base();
        let mut f = fiche();
        f.recours = "obligatoire".into();
        f.recours_pro = true;
        assert!(publier(&mut c, &[f]).unwrap_err().contains("critères"));
        let mut f = fiche();
        f.recours = "recommande".into(); // recours_pro reste false
        assert!(publier(&mut c, &[f]).unwrap_err().contains("incohérent"));
        let mut f = fiche();
        f.recours = "tres".into();
        assert!(publier(&mut c, &[f]).unwrap_err().contains("inconnu"));
        let mut f = fiche();
        f.recours = "obligatoire".into();
        f.recours_pro = true;
        for t in [&mut f.traductions.fr, &mut f.traductions.en] {
            t.as_mut().unwrap().recours_criteres = Some("Gaz : technicien certifié.".into());
        }
        publier(&mut c, &[f]).unwrap();
        assert_eq!(
            nombre(&c, "SELECT count(*) FROM tache WHERE recours='obligatoire'"),
            1
        );
        assert_eq!(
            nombre(
                &c,
                "SELECT count(*) FROM tache_traduction WHERE recours_criteres IS NOT NULL"
            ),
            2
        );
    }

    #[test]
    fn un_lot_avec_une_fiche_refusee_est_annule_en_entier() {
        let (_d, mut c) = base();
        let mut mauvaise = fiche();
        mauvaise.id = "t2".into();
        mauvaise.code = "autre".into();
        mauvaise.niveau = "inconnu".into(); // refusée par la base, après l'insertion de t1
        assert!(publier(&mut c, &[fiche(), mauvaise]).is_err());
        assert_eq!(nombre(&c, "SELECT count(*) FROM tache"), 0);
    }

    #[test]
    fn republier_met_a_jour_sans_dupliquer() {
        let (_d, mut c) = base();
        publier(&mut c, &[fiche()]).unwrap();
        let mut f = fiche();
        f.version = 2;
        f.traductions.fr.as_mut().unwrap().titre = "Nettoyer les gouttières (v2)".into();
        publier(&mut c, &[f]).unwrap();
        assert_eq!(nombre(&c, "SELECT count(*) FROM tache"), 1);
        assert_eq!(nombre(&c, "SELECT version FROM tache"), 2);
        assert_eq!(nombre(&c, "SELECT count(*) FROM tache_traduction"), 2);
    }

    /// Rang 1 ou 2 (ADR 0007 §2.1) : organismes publics, assureurs.
    fn source_officielle(url: &str) -> bool {
        [
            "://www.quebec.ca/",
            "://www.canada.ca/",
            "://sante.canada.ca/",
            "://www.hydroquebec.com/",
            "://bac.ibc.ca/",
            "://www.ville.quebec.qc.ca/",
        ]
        .iter()
        .any(|h| url.contains(h))
    }

    #[test]
    fn l_import_embarque_est_idempotent_et_fixe_la_version() {
        let d = tempfile::tempdir().unwrap();
        let mut c = crate::db::ouvrir(&d.path().join("domio.db"), &"ab".repeat(32)).unwrap();
        importer_embarque(&mut c).unwrap();
        importer_embarque(&mut c).unwrap();
        assert_eq!(nombre(&c, "SELECT count(*) FROM tache"), 65);
        assert_eq!(nombre(&c, "SELECT count(*) FROM tache_traduction"), 130);
        assert_eq!(
            nombre(
                &c,
                "SELECT CAST(valeur AS INTEGER) FROM meta WHERE cle='catalogue_version'"
            ),
            1
        );
        assert!(importer(&mut c, "{}").is_err());
    }

    #[test]
    fn le_catalogue_initial_a_65_taches_completes_dans_9_categories() {
        let lot: Lot = serde_json::from_str(include_str!("../catalogue/taches.json")).unwrap();
        assert_eq!(lot.categories.len(), 9);
        assert_eq!(lot.fiches.len(), 65);
        let mut ids = std::collections::HashSet::new();
        for f in &lot.fiches {
            assert!(ids.insert((&f.id, &f.code)), "doublon : {}", f.code);
            assert!(
                lot.categories.iter().any(|c| c.code == f.categorie),
                "{} : catégorie inconnue",
                f.code
            );
            assert!(f.sources.iter().all(|s| {
                s.url.as_deref().is_some_and(|u| u.starts_with("https://"))
                    && s.consultee_le.as_deref().is_some_and(date_valide)
            }));
            // ADR 0007 §2.1 et §2.2 : rang 1 ou 2, ou rang 3 corroboré par une seconde source ; « obligatoire » exige le rang 1 ou 2.
            let officielle = f
                .sources
                .iter()
                .any(|s| source_officielle(s.url.as_deref().unwrap()));
            assert!(
                officielle || f.sources.len() >= 2,
                "{} : source insuffisante",
                f.code
            );
            assert!(
                f.niveau != "obligatoire" || officielle,
                "{} : obligatoire sans source officielle",
                f.code
            );
        }
        for c in &lot.categories {
            assert!(!c.libelle_fr.is_empty() && !c.libelle_en.is_empty());
            assert!(
                lot.fiches.iter().any(|f| f.categorie == c.code),
                "catégorie vide : {}",
                c.code
            );
        }

        // Publication réelle : niveau de compétence, FR et EN, sources, tout passe les CHECK de la base.
        let d = tempfile::tempdir().unwrap();
        let mut conn = crate::db::ouvrir(&d.path().join("domio.db"), &"ab".repeat(32)).unwrap();
        for c in &lot.categories {
            conn.execute(
                "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES (?1,?1,?2,?3,?4)",
                params![c.code, c.ordre, c.libelle_fr, c.libelle_en],
            )
            .unwrap();
        }
        publier(&mut conn, &lot.fiches).unwrap();
        assert_eq!(nombre(&conn, "SELECT count(*) FROM tache"), 65);
        assert_eq!(nombre(&conn, "SELECT count(*) FROM tache_traduction"), 130);
        assert_eq!(
            nombre(&conn, "SELECT count(DISTINCT categorie_id) FROM tache"),
            9
        );
        assert_eq!(
            nombre(&conn, "SELECT count(*) FROM tache WHERE competence IS NULL"),
            0
        );
        assert_eq!(
            nombre(
                &conn,
                "SELECT count(*) FROM tache t WHERE NOT EXISTS (SELECT 1 FROM tache_source s WHERE s.tache_id = t.id)"
            ),
            0
        );
    }

    /// DOM-024 : toutes les rubriques obligatoires de chaque fiche, en FR et en EN.
    #[test]
    fn chaque_fiche_du_catalogue_a_toutes_ses_rubriques() {
        let lot: Lot = serde_json::from_str(include_str!("../catalogue/taches.json")).unwrap();
        let plein = |o: &Option<String>| o.as_deref().is_some_and(|s| !s.trim().is_empty());
        for f in &lot.fiches {
            assert!(
                f.frequence_valeur > 0 && f.duree_minutes > 0,
                "{} : fréquence ou durée",
                f.code
            );
            assert!(
                ["jour", "mois", "annee"].contains(&f.frequence_unite.as_str()),
                "{} : unité de fréquence",
                f.code
            );
            // saison absente = tâche valable toute l'année (fréquence courte ou pluriannuelle).
            assert!(
                f.saison
                    .as_deref()
                    .is_none_or(|s| ["printemps", "ete", "automne", "hiver"].contains(&s)),
                "{} : saison inconnue",
                f.code
            );
            // Applicabilité exploitable par DOM-026 : objet non vide à valeurs scalaires.
            let ap = f.applicabilite.as_object().expect("applicabilité : objet");
            assert!(
                !ap.is_empty()
                    && ap
                        .values()
                        .all(|v| v.is_string() || v.is_boolean() || v.is_number()),
                "{} : applicabilité vide ou non scalaire",
                f.code
            );
            for t in [
                f.traductions.fr.as_ref().unwrap(),
                f.traductions.en.as_ref().unwrap(),
            ] {
                assert!(plein(&t.materiel), "{} : matériel manquant", f.code);
                assert!(
                    plein(&t.securite),
                    "{} : consigne de sécurité manquante",
                    f.code
                );
                assert!(
                    plein(&t.erreurs_frequentes),
                    "{} : erreurs fréquentes manquantes",
                    f.code
                );
                assert!(
                    f.recours == "aucun" || plein(&t.recours_criteres),
                    "{} : critères de recours manquants",
                    f.code
                );
            }
        }
    }
}
