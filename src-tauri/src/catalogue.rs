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
    pub securite: Option<String>,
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

fn traduction_complete(t: &Option<Traduction>, langue: &str, code: &str) -> Result<(), String> {
    match t {
        Some(t) if !t.titre.trim().is_empty() && !t.instructions.trim().is_empty() => Ok(()),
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
    Ok(())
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
                "INSERT OR REPLACE INTO tache_traduction (tache_id, langue, titre, instructions, materiel, securite, recours_criteres)
                 VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![f.id, langue, t.titre, t.instructions, t.materiel, t.securite, t.recours_criteres],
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
                "fr": {"titre": "Nettoyer les gouttières", "instructions": "Retirer les feuilles.", "materiel": "Gants", "securite": "Échelle stable"},
                "en": {"titre": "Clean the gutters", "instructions": "Remove leaves.", "materiel": null, "securite": null}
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
}
