//! Fréquence d'une tâche du catalogue choisie par l'utilisateur (DOM-116).
//!
//! Elle vaut pour la seule propriété de la tâche affichée (DOM-123). Seules les échéances à venir encore « à faire » sont recalculées :
//! l'historique, les retards et les dates choisies (tâches planifiées ou reportées) ne bougent pas.

use crate::moteur_filtre::echeance_suivante;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Frequence {
    pub valeur: i64,
    /// jour, semaine, mois ou annee.
    pub unite: String,
}

#[derive(Serialize, Debug)]
pub struct Reglage {
    pub catalogue: Frequence,
    pub personnalisee: Option<Frequence>,
}

/// (propriété, tâche) de l'échéance affichée.
fn sujet(c: &Connection, occurrence_id: &str) -> Result<(String, String), String> {
    c.query_row(
        "SELECT propriete_id, tache_id FROM occurrence WHERE id = ?1",
        [occurrence_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(|_| "Lecture de la fréquence impossible.".to_string())?
    .ok_or_else(|| "Tâche introuvable.".to_string())
}

pub fn lire(c: &Connection, occurrence_id: &str) -> Result<Reglage, String> {
    let (propriete_id, tache_id) = sujet(c, occurrence_id)?;
    let erreur = |_| "Lecture de la fréquence impossible.".to_string();
    let paire = |r: &Row| {
        Ok(Frequence {
            valeur: r.get(0)?,
            unite: r.get(1)?,
        })
    };
    let catalogue = c
        .query_row(
            "SELECT frequence_valeur, frequence_unite FROM tache WHERE id = ?1",
            [&tache_id],
            paire,
        )
        .map_err(erreur)?;
    let personnalisee = c
        .query_row(
            "SELECT frequence_valeur, frequence_unite FROM frequence_personnalisee
             WHERE propriete_id = ?1 AND tache_id = ?2",
            [&propriete_id, &tache_id],
            paire,
        )
        .optional()
        .map_err(erreur)?;
    Ok(Reglage {
        catalogue,
        personnalisee,
    })
}

/// Fixe la fréquence de la tâche (`None` : retour à celle du catalogue) et recalcule les échéances à venir.
pub fn definir(
    c: &Connection,
    occurrence_id: &str,
    choix: Option<&Frequence>,
) -> Result<(), String> {
    let erreur = |_| "Enregistrement de la fréquence impossible.".to_string();
    if let Some(f) = choix
        && (!(1..=999).contains(&f.valeur)
            || !["jour", "semaine", "mois", "annee"].contains(&f.unite.as_str()))
    {
        return Err("Fréquence invalide (de 1 à 999 jours, semaines, mois ou années).".into());
    }
    let tx = c.unchecked_transaction().map_err(erreur)?;
    let (propriete_id, tache_id) = sujet(&tx, occurrence_id)?;
    let avant = lire(&tx, occurrence_id)?;
    match choix {
        Some(f) => tx.execute(
            "INSERT INTO frequence_personnalisee (propriete_id, tache_id, frequence_valeur, frequence_unite, updated_at)
             VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%SZ','now'))
             ON CONFLICT(propriete_id, tache_id) DO UPDATE SET frequence_valeur = ?3, frequence_unite = ?4,
               updated_at = excluded.updated_at",
            params![propriete_id, tache_id, f.valeur, f.unite],
        ),
        None => tx.execute(
            "DELETE FROM frequence_personnalisee WHERE propriete_id = ?1 AND tache_id = ?2",
            [&propriete_id, &tache_id],
        ),
    }
    .map_err(erreur)?;
    // Fréquence appliquée inchangée : les dates ajustées à la main sont laissées telles quelles.
    let ancienne = avant.personnalisee.as_ref().unwrap_or(&avant.catalogue);
    if choix.unwrap_or(&avant.catalogue) != ancienne {
        let a_venir: Vec<String> = tx
            .prepare(
                "SELECT id FROM occurrence
                 WHERE propriete_id = ?1 AND tache_id = ?2
                   AND statut = 'a_faire' AND echeance >= date('now','localtime')",
            )
            .map_err(erreur)?
            .query_map([&propriete_id, &tache_id], |r| r.get(0))
            .map_err(erreur)?
            .collect::<Result<_, _>>()
            .map_err(erreur)?;
        for id in a_venir {
            let echeance = echeance_suivante(&tx, &propriete_id, &tache_id)?;
            // Jamais dans le passé. OR IGNORE : une occurrence déjà à cette date (index unique) reste telle quelle.
            tx.execute(
                "UPDATE OR IGNORE occurrence SET echeance = max(?2, date('now','localtime')),
                   updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?1",
                params![id, echeance],
            )
            .map_err(erreur)?;
        }
    }
    tx.commit().map_err(erreur)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// Dernière réalisation au 2090-01-01 : les échéances calculées sont « à venir ».
    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        c.execute_batch(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES ('k','k',1,'k','k');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','M','maison','t','t');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence)
               VALUES ('t','x','k',1,'annee','recommandee','debutant');
             INSERT INTO realisation (id, propriete_id, tache_id, realisee_le, created_at, updated_at)
               VALUES ('r','p','t','2090-01-01','t','t');
             INSERT INTO occurrence (id, propriete_id, tache_id, echeance, statut, created_at, updated_at) VALUES
               ('avenir','p','t','2091-01-01','a_faire','t','t'),
               ('retard','p','t','2001-01-01','a_faire','t','t'),
               ('choisie','p','t','2095-05-05','planifiee','t','t'),
               ('faite','p','t','2089-01-01','terminee','t','t');",
        )
        .unwrap();
        (d, c)
    }

    fn echeances(c: &Connection) -> Vec<String> {
        ["avenir", "retard", "choisie", "faite"]
            .iter()
            .map(|id| {
                c.query_row("SELECT echeance FROM occurrence WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .unwrap()
            })
            .collect()
    }

    fn mois(valeur: i64) -> Frequence {
        Frequence {
            valeur,
            unite: "mois".into(),
        }
    }

    #[test]
    fn seules_les_echeances_a_venir_sont_recalculees_et_le_catalogue_revient() {
        let (_d, c) = base();
        definir(&c, "avenir", Some(&mois(3))).unwrap();
        assert_eq!(
            echeances(&c),
            ["2090-04-01", "2001-01-01", "2095-05-05", "2089-01-01"]
        );
        assert_eq!(lire(&c, "avenir").unwrap().personnalisee, Some(mois(3)));
        // La génération suivante applique la même fréquence.
        assert_eq!(echeance_suivante(&c, "p", "t").unwrap(), "2090-04-01");
        definir(&c, "avenir", None).unwrap();
        assert_eq!(echeances(&c)[0], "2091-01-01");
        assert_eq!(lire(&c, "avenir").unwrap().personnalisee, None);
    }

    #[test]
    fn une_echeance_recalculee_n_est_jamais_passee() {
        let (_d, c) = base();
        c.execute("UPDATE realisation SET realisee_le = '2000-01-01'", [])
            .unwrap();
        definir(&c, "avenir", Some(&mois(1))).unwrap();
        let auj: String = c
            .query_row("SELECT date('now','localtime')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(echeances(&c)[0], auj);
    }

    #[test]
    fn le_choix_survit_a_la_mise_a_jour_du_catalogue() {
        let (_d, c) = base();
        definir(&c, "avenir", Some(&mois(3))).unwrap();
        c.execute("UPDATE tache SET frequence_valeur = 2", [])
            .unwrap();
        let r = lire(&c, "avenir").unwrap();
        assert_eq!(r.catalogue.valeur, 2);
        assert_eq!(r.personnalisee, Some(mois(3)));
    }

    #[test]
    fn la_frequence_ne_vaut_que_pour_la_propriete_de_la_tache() {
        let (_d, c) = base();
        c.execute_batch(
            "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('q','C','maison','t','t');
             INSERT INTO realisation (id, propriete_id, tache_id, realisee_le, created_at, updated_at)
               VALUES ('r2','q','t','2090-01-01','t','t');
             INSERT INTO occurrence (id, propriete_id, tache_id, echeance, statut, created_at, updated_at)
               VALUES ('autre','q','t','2091-01-01','a_faire','t','t');",
        )
        .unwrap();
        let autre = || -> String {
            c.query_row(
                "SELECT echeance FROM occurrence WHERE id = 'autre'",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };
        definir(&c, "avenir", Some(&mois(3))).unwrap();
        assert_eq!(autre(), "2091-01-01");
        assert_eq!(lire(&c, "autre").unwrap().personnalisee, None);
        assert_eq!(echeance_suivante(&c, "q", "t").unwrap(), "2091-01-01");
        // Le retour au catalogue d'une propriété laisse le réglage de l'autre.
        definir(&c, "autre", Some(&mois(6))).unwrap();
        definir(&c, "avenir", None).unwrap();
        assert_eq!(lire(&c, "autre").unwrap().personnalisee, Some(mois(6)));
        assert_eq!(autre(), "2090-07-01");
    }

    #[test]
    fn les_saisies_invalides_sont_refusees() {
        let (_d, c) = base();
        for f in [mois(0), mois(1000), mois(-1)] {
            assert!(definir(&c, "avenir", Some(&f)).is_err(), "{f:?}");
        }
        let siecle = Frequence {
            valeur: 1,
            unite: "siecle".into(),
        };
        assert!(definir(&c, "avenir", Some(&siecle)).is_err());
        assert!(definir(&c, "absente", Some(&mois(1))).is_err());
        assert!(lire(&c, "absente").is_err());
        assert_eq!(echeances(&c)[0], "2091-01-01");
    }
}
