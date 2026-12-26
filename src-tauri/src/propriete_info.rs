//! Informations complémentaires d'une propriété (DOM-018) : toiture, chauffage, etc.
//! Chaque rubrique est facultative et modifiable à tout moment ; une rubrique vide est supprimée.
//! `lister` est aussi le point d'accès du futur moteur de recommandations.

use crate::propriete::{annee_courante, borne, erreur_base, texte};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

pub const RUBRIQUES: [&str; 9] = [
    "toiture",
    "chauffage",
    "ventilation",
    "climatisation",
    "thermopompe",
    "chauffe_eau",
    "fenetres",
    "sanitaires",
    "exterieur",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saisie {
    pub detail: Option<String>,
    pub annee: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub rubrique: String,
    pub detail: Option<String>,
    pub annee: Option<i64>,
    pub notes: Option<String>,
}

pub fn lister(c: &Connection, propriete_id: &str) -> Result<Vec<Info>, String> {
    let mut st = c
        .prepare(
            "SELECT rubrique, detail, annee, notes FROM propriete_info WHERE propriete_id=?1 ORDER BY rubrique",
        )
        .map_err(erreur_base)?;
    st.query_map([propriete_id], |r| {
        Ok(Info {
            rubrique: r.get(0)?,
            detail: r.get(1)?,
            annee: r.get(2)?,
            notes: r.get(3)?,
        })
    })
    .map_err(erreur_base)?
    .collect::<Result<_, _>>()
    .map_err(erreur_base)
}

/// Crée, met à jour ou (si tout est vide) supprime la rubrique.
pub fn enregistrer(
    c: &Connection,
    propriete_id: &str,
    rubrique: &str,
    s: &Saisie,
) -> Result<(), String> {
    if !RUBRIQUES.contains(&rubrique) {
        return Err("Rubrique : valeur inconnue.".into());
    }
    let detail = texte(&s.detail, 200, "Détail")?;
    let annee = borne(s.annee, 1600, annee_courante(), "Année")?;
    let notes = texte(&s.notes, 1000, "Notes")?;
    let existe: bool = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM propriete WHERE id=?1)",
            [propriete_id],
            |r| r.get(0),
        )
        .map_err(erreur_base)?;
    if !existe {
        return Err("Propriété introuvable.".into());
    }
    if detail.is_none() && annee.is_none() && notes.is_none() {
        let tx = c.unchecked_transaction().map_err(erreur_base)?;
        if crate::corbeille::garder(&tx, "info", &format!("{propriete_id}/{rubrique}"))? {
            tx.execute(
                "DELETE FROM propriete_info WHERE propriete_id=?1 AND rubrique=?2",
                params![propriete_id, rubrique],
            )
            .map_err(erreur_base)?;
        }
        tx.commit().map_err(erreur_base)?;
        return Ok(());
    }
    c.execute(
        "INSERT INTO propriete_info (propriete_id, rubrique, detail, annee, notes, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5, strftime('%Y-%m-%dT%H:%M:%SZ','now'), strftime('%Y-%m-%dT%H:%M:%SZ','now'))
         ON CONFLICT(propriete_id, rubrique) DO UPDATE SET
           detail=excluded.detail, annee=excluded.annee, notes=excluded.notes,
           updated_at=excluded.updated_at",
        params![propriete_id, rubrique, detail, annee, notes],
    )
    .map_err(erreur_base)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, propriete};

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn base() -> (tempfile::TempDir, Connection, String) {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        let p = propriete::creer(
            &c,
            &propriete::Saisie {
                nom: "M".into(),
                type_logement: "maison".into(),
                adresse: None,
                region: None,
                annee_construction: None,
                superficie_m2: None,
                etages: None,
                sous_sol: None,
                terrain_m2: None,
                notes: None,
            },
        )
        .unwrap();
        (d, c, p.id)
    }

    fn saisie(detail: Option<&str>, annee: Option<i64>) -> Saisie {
        Saisie {
            detail: detail.map(Into::into),
            annee,
            notes: None,
        }
    }

    #[test]
    fn renseigner_enrichir_puis_vider() {
        let (_d, c, id) = base();
        assert!(lister(&c, &id).unwrap().is_empty());
        enregistrer(&c, &id, "toiture", &saisie(Some(" Bardeaux "), None)).unwrap();
        enregistrer(&c, &id, "toiture", &saisie(Some("Bardeaux"), Some(2015))).unwrap();
        let l = lister(&c, &id).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(
            (l[0].detail.as_deref(), l[0].annee),
            (Some("Bardeaux"), Some(2015))
        );
        enregistrer(&c, &id, "toiture", &saisie(None, None)).unwrap();
        assert!(lister(&c, &id).unwrap().is_empty());
    }

    #[test]
    fn refuse_les_saisies_invalides() {
        let (_d, c, id) = base();
        assert!(enregistrer(&c, &id, "piscine", &saisie(Some("x"), None)).is_err());
        assert!(enregistrer(&c, &id, "toiture", &saisie(None, Some(1500))).is_err());
        assert!(enregistrer(&c, &id, "toiture", &saisie(Some(&"x".repeat(201)), None)).is_err());
        assert!(enregistrer(&c, "inconnue", "toiture", &saisie(Some("x"), None)).is_err());
        assert!(lister(&c, &id).unwrap().is_empty());
    }

    #[test]
    fn la_suppression_de_la_propriete_emporte_les_infos() {
        let (_d, c, id) = base();
        enregistrer(&c, &id, "chauffage", &saisie(Some("Électrique"), None)).unwrap();
        propriete::supprimer(&c, &id).unwrap();
        let n: i64 = c
            .query_row("SELECT count(*) FROM propriete_info", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }
}
