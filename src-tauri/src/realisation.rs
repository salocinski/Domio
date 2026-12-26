//! Maintenance déjà faite, saisie hors planning (DOM-101) : une réalisation sans occurrence, avec un libellé libre
//! et/ou une tâche du catalogue. Une tâche du catalogue recalcule l'échéance ouverte de ce sujet
//! (dernière réalisation + fréquence, voir `moteur_filtre::echeance_suivante`).
//! shortcut: pas de modification ni de suppression d'une réalisation saisie ; à ajouter si le besoin apparaît.
//! shortcut: le recalcul vise toutes les occurrences ouvertes de la tâche dans la propriété (tous composants).

use crate::composant::{erreur_base, nouvel_id};
use crate::moteur_filtre;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

const MAJ: &str = "strftime('%Y-%m-%dT%H:%M:%SZ','now')";
const VALEUR_MAX: i64 = 100_000_000;
const LIBELLE_MAX: usize = 200;
const COMMENTAIRE_MAX: usize = 2000;

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Saisie {
    pub propriete_id: String,
    /// Tâche du catalogue (facultative si un libellé est donné).
    pub tache_id: Option<String>,
    pub libelle: Option<String>,
    /// Date effective AAAA-MM-JJ (pas dans le futur).
    pub realisee_le: String,
    pub duree_min: Option<i64>,
    pub cout_cents: Option<i64>,
    pub commentaire: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TacheProposee {
    pub id: String,
    pub titre: String,
}

fn texte(v: &Option<String>, max: usize, nom: &str) -> Result<Option<String>, String> {
    let t = v.as_deref().map(str::trim).filter(|t| !t.is_empty());
    if t.is_some_and(|t| t.chars().count() > max) {
        return Err(format!("{nom} trop long ({max} caractères maximum)."));
    }
    Ok(t.map(str::to_string))
}

/// Enregistre la réalisation ; retourne son id. Avec une tâche, l'échéance ouverte de ce sujet est recalculée.
pub fn creer(c: &Connection, s: &Saisie) -> Result<String, String> {
    let valide: bool = c
        .query_row("SELECT date(?1) = ?1", [&s.realisee_le], |r| r.get(0))
        .unwrap_or(false);
    if !valide {
        return Err("Date effective invalide (AAAA-MM-JJ attendu).".into());
    }
    let futur: bool = c
        .query_row(
            "SELECT ?1 > date('now','localtime')",
            [&s.realisee_le],
            |r| r.get(0),
        )
        .map_err(erreur_base)?;
    if futur {
        return Err("La date effective ne peut pas être dans le futur.".into());
    }
    for v in [s.duree_min, s.cout_cents].into_iter().flatten() {
        if !(0..=VALEUR_MAX).contains(&v) {
            return Err("Durée ou coût invalide (entier positif attendu).".into());
        }
    }
    let libelle = texte(&s.libelle, LIBELLE_MAX, "Libellé")?;
    let commentaire = texte(&s.commentaire, COMMENTAIRE_MAX, "Commentaire")?;
    let tache_id = s.tache_id.as_deref().filter(|t| !t.is_empty());
    if tache_id.is_none() && libelle.is_none() {
        return Err("Indiquez une tâche ou un libellé.".into());
    }
    let existe = |sql: &str, id: &str| -> Result<bool, String> {
        c.query_row(sql, [id], |r| r.get(0)).map_err(erreur_base)
    };
    if !existe(
        "SELECT EXISTS(SELECT 1 FROM propriete WHERE id = ?1)",
        &s.propriete_id,
    )? {
        return Err("Propriété introuvable.".into());
    }
    if let Some(t) = tache_id
        && !c
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM tache WHERE id = ?1 AND (propriete_id IS NULL OR propriete_id = ?2))",
                [t, &s.propriete_id],
                |r| r.get::<_, bool>(0),
            )
            .map_err(erreur_base)?
    {
        return Err("Tâche introuvable.".into());
    }
    let id = nouvel_id()?;
    let tx = c.unchecked_transaction().map_err(erreur_base)?;
    tx.execute(
        &format!(
            "INSERT INTO realisation (id, propriete_id, occurrence_id, tache_id, libelle, realisee_le, duree_min,
                 cout_cents, commentaire, created_at, updated_at)
             VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8, {MAJ}, {MAJ})"
        ),
        params![id, s.propriete_id, tache_id, libelle, s.realisee_le, s.duree_min, s.cout_cents, commentaire],
    )
    .map_err(erreur_base)?;
    if let Some(t) = tache_id {
        // Dernière réalisation + fréquence ; une saisie plus ancienne que la dernière ne recule pas l'échéance.
        // OR IGNORE : une occurrence déjà à cette date (index unique) est laissée telle quelle.
        let echeance = moteur_filtre::echeance_suivante(&tx, &s.propriete_id, t)?;
        tx.execute(
            &format!(
                "UPDATE OR IGNORE occurrence SET echeance = ?3, updated_at = {MAJ}
                 WHERE propriete_id = ?1 AND tache_id = ?2 AND statut <> 'terminee'"
            ),
            params![s.propriete_id, t, echeance],
        )
        .map_err(erreur_base)?;
    }
    tx.commit().map_err(erreur_base)?;
    Ok(id)
}

/// Tâches du catalogue proposées pour la propriété (titre dans la langue demandée, sinon l'autre).
pub fn taches_proposees(
    c: &Connection,
    propriete_id: &str,
    langue: &str,
) -> Result<Vec<TacheProposee>, String> {
    let (langue, autre) = match langue {
        "fr" => ("fr", "en"),
        "en" => ("en", "fr"),
        _ => return Err("Langue non prise en charge.".into()),
    };
    let mut st = c
        .prepare(
            "SELECT COALESCE(tr.titre, tx.titre, t.code) FROM tache t
             LEFT JOIN tache_traduction tr ON tr.tache_id = t.id AND tr.langue = ?1
             LEFT JOIN tache_traduction tx ON tx.tache_id = t.id AND tx.langue = ?2 WHERE t.id = ?3",
        )
        .map_err(erreur_base)?;
    let mut vues = std::collections::HashSet::new();
    let mut liste = Vec::new();
    for a in moteur_filtre::pertinentes(c, propriete_id)? {
        if vues.insert(a.tache_id.clone()) {
            let titre: String = st
                .query_row(params![langue, autre, a.tache_id], |r| r.get(0))
                .map_err(erreur_base)?;
            liste.push(TacheProposee {
                id: a.tache_id,
                titre,
            });
        }
    }
    liste.sort_by_key(|a| a.titre.to_lowercase());
    Ok(liste)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        c.execute_batch(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES ('k','k',1,'k','k');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at)
               VALUES ('p','Maison','maison','2026-01-10T08:00:00Z','t');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence, applicabilite)
               VALUES ('t1','code1','k',3,'mois','recommandee','debutant','{\"toutes_maisons\":true}');
             INSERT INTO tache_traduction (tache_id, langue, titre, instructions)
               VALUES ('t1','fr','Nettoyer','x'), ('t1','en','Clean','x');
             INSERT INTO occurrence (id, propriete_id, tache_id, echeance, statut, created_at, updated_at)
               VALUES ('o1','p','t1','2026-04-10','a_faire','t','t');",
        )
        .unwrap();
        (d, c)
    }

    fn saisie(tache: Option<&str>, libelle: Option<&str>, date: &str) -> Saisie {
        Saisie {
            propriete_id: "p".into(),
            tache_id: tache.map(str::to_string),
            libelle: libelle.map(str::to_string),
            realisee_le: date.into(),
            duree_min: None,
            cout_cents: None,
            commentaire: None,
        }
    }

    fn echeance(c: &Connection) -> String {
        c.query_row("SELECT echeance FROM occurrence WHERE id = 'o1'", [], |r| {
            r.get(0)
        })
        .unwrap()
    }

    #[test]
    fn tache_du_catalogue_recalcule_l_echeance_du_sujet() {
        let (_d, c) = base();
        creer(&c, &saisie(Some("t1"), None, "2026-03-01")).unwrap();
        assert_eq!(echeance(&c), "2026-06-01");
        // Une saisie plus ancienne ne fait pas reculer l'échéance.
        creer(&c, &saisie(Some("t1"), None, "2026-02-01")).unwrap();
        assert_eq!(echeance(&c), "2026-06-01");
    }

    #[test]
    fn libelle_libre_sans_tache_ne_touche_pas_au_planning() {
        let (_d, c) = base();
        creer(&c, &saisie(None, Some("  Robinet réparé "), "2026-03-01")).unwrap();
        assert_eq!(echeance(&c), "2026-04-10");
        let (l, o): (String, Option<String>) = c
            .query_row("SELECT libelle, occurrence_id FROM realisation", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((l.as_str(), o), ("Robinet réparé", None));
    }

    #[test]
    fn saisies_refusees() {
        let (_d, c) = base();
        let futur = "2999-01-01";
        for s in [
            saisie(Some("t1"), None, futur),
            saisie(Some("t1"), None, "pas-une-date"),
            saisie(None, None, "2026-03-01"),
            saisie(None, Some("   "), "2026-03-01"),
            saisie(Some("absente"), None, "2026-03-01"),
            saisie(None, Some(&"x".repeat(201)), "2026-03-01"),
            Saisie {
                propriete_id: "absente".into(),
                ..saisie(Some("t1"), None, "2026-03-01")
            },
            Saisie {
                cout_cents: Some(-1),
                ..saisie(Some("t1"), None, "2026-03-01")
            },
        ] {
            assert!(creer(&c, &s).is_err(), "{s:?}");
        }
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM realisation", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn calendrier_depuis_l_ouverture_puis_depuis_la_derniere_realisation() {
        let (_d, c) = base();
        c.execute("DELETE FROM occurrence", []).unwrap();
        // Aucune réalisation : ouverture de l'adresse (2026-01-10) + 3 mois.
        assert_eq!(moteur_filtre::generer_calendrier(&c, "p").unwrap(), 1);
        assert_eq!(moteur_filtre::generer_calendrier(&c, "p").unwrap(), 0);
        let e: String = c
            .query_row("SELECT echeance FROM occurrence", [], |r| r.get(0))
            .unwrap();
        assert_eq!(e, "2026-04-10");
        // Avec une réalisation : dernière réalisation + 3 mois.
        c.execute("DELETE FROM occurrence", []).unwrap();
        creer(&c, &saisie(Some("t1"), None, "2026-03-01")).unwrap();
        moteur_filtre::generer_calendrier(&c, "p").unwrap();
        let e: String = c
            .query_row("SELECT echeance FROM occurrence", [], |r| r.get(0))
            .unwrap();
        assert_eq!(e, "2026-06-01");
    }

    #[test]
    fn calendriers_de_toutes_les_proprietes_au_demarrage() {
        let (_d, c) = base();
        c.execute_batch(
            "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at)
               VALUES ('q','Studio','appartement','2026-02-10T08:00:00Z','t');",
        )
        .unwrap();
        // 'p' a déjà une occurrence ouverte (o1) : seule 'q' reçoit la sienne, à l'ouverture de 'q' + 3 mois.
        assert_eq!(moteur_filtre::generer_calendriers(&c).unwrap(), 1);
        assert_eq!(moteur_filtre::generer_calendriers(&c).unwrap(), 0);
        let e: String = c
            .query_row(
                "SELECT echeance FROM occurrence WHERE propriete_id = 'q'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(e, "2026-05-10");
    }

    #[test]
    fn taches_proposees_dans_la_langue() {
        let (_d, c) = base();
        assert_eq!(
            taches_proposees(&c, "p", "fr").unwrap(),
            vec![TacheProposee {
                id: "t1".into(),
                titre: "Nettoyer".into()
            }]
        );
        assert_eq!(taches_proposees(&c, "p", "en").unwrap()[0].titre, "Clean");
        assert!(taches_proposees(&c, "p", "de").is_err());
    }
}
