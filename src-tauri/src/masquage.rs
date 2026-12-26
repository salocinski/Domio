//! Masquer une tâche du catalogue non pertinente pour une propriété, et la réactiver (DOM-117).
//!
//! Les tâches de sécurité et de copropriété (vue `tache_protegee`) ne peuvent pas être masquées.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Masquee {
    pub tache_id: String,
    pub titre: String,
}

/// Masque la tâche de cette échéance, pour sa propriété.
pub fn masquer(c: &Connection, occurrence_id: &str) -> Result<(), String> {
    let erreur = |_| "Masquage de la tâche impossible.".to_string();
    let protegee: bool = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM tache_protegee g
                           WHERE g.propriete_id = o.propriete_id AND g.tache_id = o.tache_id)
             FROM occurrence o WHERE o.id = ?1",
            [occurrence_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(erreur)?
        .ok_or("Échéance introuvable.")?;
    if protegee {
        return Err(
            "Les tâches de sécurité et de copropriété ne peuvent pas être masquées.".into(),
        );
    }
    c.execute(
        "INSERT OR IGNORE INTO tache_masquee (propriete_id, tache_id, updated_at)
         SELECT propriete_id, tache_id, strftime('%Y-%m-%dT%H:%M:%SZ','now') FROM occurrence WHERE id = ?1",
        [occurrence_id],
    )
    .map_err(erreur)?;
    Ok(())
}

pub fn reactiver(c: &Connection, propriete_id: &str, tache_id: &str) -> Result<(), String> {
    c.execute(
        "DELETE FROM tache_masquee WHERE propriete_id = ?1 AND tache_id = ?2",
        params![propriete_id, tache_id],
    )
    .map_err(|_| "Réactivation de la tâche impossible.".to_string())?;
    Ok(())
}

/// Tâches masquées d'une propriété, titre dans la langue demandée (sinon l'autre, sinon le code).
pub fn lister(c: &Connection, propriete_id: &str, langue: &str) -> Result<Vec<Masquee>, String> {
    let (langue, autre) = match langue {
        "fr" => ("fr", "en"),
        "en" => ("en", "fr"),
        _ => return Err("Langue non prise en charge.".into()),
    };
    let erreur = |_| "Lecture des tâches masquées impossible.".to_string();
    let mut st = c
        .prepare(
            "SELECT t.id, COALESCE(tr.titre, tx.titre, t.code)
             FROM tache_masquee_effective m
             JOIN tache t ON t.id = m.tache_id
             LEFT JOIN tache_traduction tr ON tr.tache_id = t.id AND tr.langue = ?2
             LEFT JOIN tache_traduction tx ON tx.tache_id = t.id AND tx.langue = ?3
             WHERE m.propriete_id = ?1 ORDER BY 2, t.id",
        )
        .map_err(erreur)?;
    st.query_map(params![propriete_id, langue, autre], |r| {
        Ok(Masquee {
            tache_id: r.get(0)?,
            titre: r.get(1)?,
        })
    })
    .map_err(erreur)?
    .collect::<Result<_, _>>()
    .map_err(erreur)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, planificateur, propriete};

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// Une maison `p` et un condo `q`, chacun avec les mêmes trois tâches.
    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        c.execute_batch(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES
               ('k','k',1,'k','k'), ('s','electricite_securite',2,'s','s');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES
               ('p','M','maison','t','t'), ('q','C','condo','t','t');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence, responsabilite)
               VALUES ('libre','libre','k',1,'annee','recommandee','debutant','privative'),
                      ('secu','secu','s',1,'annee','recommandee','debutant','privative'),
                      ('copro','copro','k',1,'annee','recommandee','debutant','a_verifier');
             INSERT INTO occurrence (id, propriete_id, tache_id, echeance, created_at, updated_at)
               SELECT p.id || '-' || t.id, p.id, t.id, '2001-01-01', 't', 't' FROM propriete p, tache t;",
        )
        .unwrap();
        (d, c)
    }

    fn visibles(c: &Connection, p: &str) -> Vec<(String, bool)> {
        let mut v: Vec<_> = planificateur::lister(c, p, "fr")
            .unwrap()
            .into_iter()
            .map(|o| (o.tache_id, o.masquable))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn masquer_puis_reactiver_une_tache_pour_une_seule_propriete() {
        let (_d, c) = base();
        masquer(&c, "p-libre").unwrap();
        masquer(&c, "p-libre").unwrap();
        assert_eq!(visibles(&c, "p").len(), 2);
        assert_eq!(visibles(&c, "q").len(), 3);
        assert_eq!(lister(&c, "p", "fr").unwrap()[0].tache_id, "libre");
        // Les compteurs du tableau de bord suivent.
        let s = propriete::synthese(&c).unwrap();
        let maison = s.iter().find(|s| s.id == "p").unwrap();
        assert_eq!((maison.a_faire, maison.en_retard), (2, 2));
        reactiver(&c, "p", "libre").unwrap();
        assert_eq!(visibles(&c, "p").len(), 3);
        assert!(lister(&c, "p", "fr").unwrap().is_empty());
    }

    #[test]
    fn la_securite_et_la_copropriete_ne_se_masquent_pas() {
        let (_d, c) = base();
        assert!(masquer(&c, "p-secu").is_err());
        assert!(masquer(&c, "q-secu").is_err());
        assert!(masquer(&c, "q-copro").is_err());
        assert!(masquer(&c, "absente").is_err());
        // Hors copropriété, une responsabilité « à vérifier » ne protège pas.
        assert_eq!(
            visibles(&c, "p"),
            [
                ("copro".into(), true),
                ("libre".into(), true),
                ("secu".into(), false)
            ]
        );
        masquer(&c, "p-copro").unwrap();
    }

    #[test]
    fn une_tache_personnelle_reste_masquable() {
        let (_d, c) = base();
        c.execute("UPDATE tache SET propriete_id = 'q' WHERE id = 'secu'", [])
            .unwrap();
        masquer(&c, "q-secu").unwrap();
    }

    #[test]
    fn une_tache_devenue_protegee_redevient_visible() {
        let (_d, c) = base();
        masquer(&c, "p-libre").unwrap();
        c.execute(
            "UPDATE tache SET niveau = 'obligatoire' WHERE id = 'libre'",
            [],
        )
        .unwrap();
        assert_eq!(visibles(&c, "p").len(), 3);
        assert!(lister(&c, "p", "fr").unwrap().is_empty());
    }
}
