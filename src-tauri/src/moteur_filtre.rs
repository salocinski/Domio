//! Exclusion des tâches non pertinentes et anti-doublons (DOM-028), au-dessus du moteur d'applicabilité (DOM-026).
//!
//! - Exclusion : une tâche à charge de la copropriété (`responsabilite = 'commune'`) n'est pas à faire par
//!   le propriétaire ; `a_verifier` reste proposée (donnée non tranchée, DOM-025/DOM-018).
//!   shortcut: règle unique, sans exclusion manuelle par l'utilisateur ; ajouter une table d'exclusions
//!   (et l'inscrire à l'archive) si le besoin apparaît.
//! - Anti-doublons : une même tâche (par propriété et composant) n'a jamais deux occurrences ouvertes,
//!   et l'index unique `occurrence_unique` (ADR 0005) protège une même échéance. La génération est donc
//!   idempotente : la relancer ne crée rien de plus.

use crate::composant::nouvel_id;
use crate::moteur::{self, Applicable};
use rusqlite::{Connection, params};
use std::collections::HashSet;

/// Tâches applicables retenues pour le propriétaire : sans les tâches communes, sans doublon
/// (même tâche et même composant), dans l'ordre du moteur.
pub fn pertinentes(c: &Connection, propriete_id: &str) -> Result<Vec<Applicable>, String> {
    let mut vues = HashSet::new();
    Ok(moteur::taches_applicables(c, propriete_id)?
        .into_iter()
        .filter(|a| a.responsabilite != "commune")
        .filter(|a| vues.insert((a.tache_id.clone(), a.composant_id.clone())))
        .collect())
}

/// Crée l'occurrence à `echeance` (AAAA-MM-JJ) de chaque tâche pertinente qui n'en a pas déjà une
/// ouverte (non terminée). Retourne le nombre d'occurrences créées.
pub fn generer_occurrences(
    c: &Connection,
    propriete_id: &str,
    echeance: &str,
) -> Result<usize, String> {
    let erreur = |_| "Génération des occurrences impossible.".to_string();
    // Validation à la frontière : une vraie date au format ISO, pas un texte libre.
    let valide: bool = c
        .query_row("SELECT date(?1) = ?1", [echeance], |r| r.get(0))
        .unwrap_or(false);
    if !valide {
        return Err("Échéance invalide (AAAA-MM-JJ attendu).".into());
    }
    let taches = pertinentes(c, propriete_id)?;
    let tx = c.unchecked_transaction().map_err(erreur)?;
    let mut crees = 0;
    for a in &taches {
        let ouverte: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM occurrence
                 WHERE propriete_id = ?1 AND composant_id IS ?2 AND tache_id = ?3 AND statut <> 'terminee')",
                params![propriete_id, a.composant_id, a.tache_id],
                |r| r.get(0),
            )
            .map_err(erreur)?;
        if ouverte {
            continue;
        }
        crees += tx
            .execute(
                "INSERT OR IGNORE INTO occurrence (id, propriete_id, composant_id, tache_id, echeance, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%SZ','now'), strftime('%Y-%m-%dT%H:%M:%SZ','now'))",
                params![nouvel_id()?, propriete_id, a.composant_id, a.tache_id, echeance],
            )
            .map_err(erreur)?;
    }
    tx.commit().map_err(erreur)?;
    Ok(crees)
}

/// Prochaine échéance d'un sujet (propriété + tâche) : dernière réalisation + fréquence ; sans aucune réalisation
/// dans l'historique, ouverture de l'adresse en suivi (création de la propriété) + fréquence (DOM-101).
pub fn echeance_suivante(
    c: &Connection,
    propriete_id: &str,
    tache_id: &str,
) -> Result<String, String> {
    c.query_row(
        "SELECT CASE t.frequence_unite
                  WHEN 'jour' THEN date(b.base, '+' || t.frequence_valeur || ' days')
                  WHEN 'semaine' THEN date(b.base, '+' || (t.frequence_valeur * 7) || ' days')
                  WHEN 'mois' THEN date(b.base, '+' || t.frequence_valeur || ' months')
                  ELSE date(b.base, '+' || t.frequence_valeur || ' years') END
         FROM tache_frequence_effective t, (SELECT COALESCE(
                 (SELECT MAX(substr(realisee_le, 1, 10)) FROM realisation WHERE propriete_id = ?1 AND tache_id = ?2),
                 (SELECT date(created_at) FROM propriete WHERE id = ?1),
                 date('now','localtime')) AS base) b
         WHERE t.propriete_id = ?1 AND t.id = ?2",
        params![propriete_id, tache_id],
        |r| r.get(0),
    )
    .map_err(|_| "Calcul de l'échéance impossible.".to_string())
}

/// Calendrier d'une propriété : crée, pour chaque tâche pertinente sans occurrence ouverte, l'échéance
/// `echeance_suivante`. Idempotent. Retourne le nombre d'occurrences créées.
pub fn generer_calendrier(c: &Connection, propriete_id: &str) -> Result<usize, String> {
    let erreur = |_| "Génération du calendrier impossible.".to_string();
    let taches = pertinentes(c, propriete_id)?;
    let tx = c.unchecked_transaction().map_err(erreur)?;
    let mut crees = 0;
    for a in &taches {
        let ouverte: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM occurrence
                 WHERE propriete_id = ?1 AND composant_id IS ?2 AND tache_id = ?3 AND statut <> 'terminee')",
                params![propriete_id, a.composant_id, a.tache_id],
                |r| r.get(0),
            )
            .map_err(erreur)?;
        if ouverte {
            continue;
        }
        let echeance = echeance_suivante(&tx, propriete_id, &a.tache_id)?;
        crees += tx
            .execute(
                "INSERT OR IGNORE INTO occurrence (id, propriete_id, composant_id, tache_id, echeance, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%SZ','now'), strftime('%Y-%m-%dT%H:%M:%SZ','now'))",
                params![nouvel_id()?, propriete_id, a.composant_id, a.tache_id, echeance],
            )
            .map_err(erreur)?;
    }
    tx.commit().map_err(erreur)?;
    Ok(crees)
}

/// Calendrier de toutes les propriétés (au démarrage, DOM-103) ; retourne le nombre d'occurrences créées.
/// shortcut: l'échec d'une propriété est ignoré (elle sera reprise au prochain démarrage) pour ne pas bloquer
/// l'ouverture de l'application ; journaliser si le besoin de diagnostic apparaît.
pub fn generer_calendriers(c: &Connection) -> Result<usize, String> {
    let erreur = |_| "Lecture des propriétés impossible.".to_string();
    let ids: Vec<String> = c
        .prepare("SELECT id FROM propriete")
        .map_err(erreur)?
        .query_map([], |r| r.get(0))
        .map_err(erreur)?
        .collect::<Result<_, _>>()
        .map_err(erreur)?;
    Ok(ids
        .iter()
        .filter_map(|id| generer_calendrier(c, id).ok())
        .sum())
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
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','M','jumelee','t','t');",
        )
        .unwrap();
        for (id, ap, resp) in [
            ("t1", r#"{"toutes_maisons":true}"#, "privative"),
            ("t2", r#"{"toutes_maisons":true}"#, "commune"),
            ("t3", r#"{"toutes_maisons":true}"#, "a_verifier"),
            ("t4", r#"{"type_composant":"toit"}"#, "privative"),
        ] {
            c.execute(
                "INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence, applicabilite, responsabilite)
                 VALUES (?1, ?1, 'k', 1, 'mois', 'recommandee', 'debutant', ?2, ?3)",
                params![id, ap, resp],
            )
            .unwrap();
        }
        c.execute(
            "INSERT INTO composant (id, propriete_id, type_id, statut, responsabilite, created_at, updated_at)
             VALUES ('c1', 'p', 'tc-toiture', 'en_service', 'privative', 't', 't')",
            [],
        )
        .unwrap();
        (d, c)
    }

    fn codes(v: &[Applicable]) -> Vec<&str> {
        v.iter().map(|a| a.code.as_str()).collect()
    }

    #[test]
    fn les_taches_communes_sont_exclues_et_les_a_verifier_gardees() {
        let (_d, c) = base();
        assert_eq!(codes(&pertinentes(&c, "p").unwrap()), ["t1", "t3", "t4"]);
    }

    #[test]
    fn une_maison_n_exclut_aucune_tache_et_le_changement_de_type_suit() {
        let (_d, c) = base();
        let type_logement = |t: &str| {
            c.execute("UPDATE propriete SET type_logement = ?1", [t])
                .unwrap();
        };
        c.execute("UPDATE composant SET responsabilite = 'commune'", [])
            .unwrap();
        type_logement("condo");
        assert_eq!(generer_calendrier(&c, "p").unwrap(), 2);
        // Devenue maison : les tâches communes (catalogue et composant) reviennent.
        type_logement("maison");
        assert_eq!(
            codes(&pertinentes(&c, "p").unwrap()),
            ["t1", "t2", "t3", "t4"]
        );
        assert!(
            pertinentes(&c, "p")
                .unwrap()
                .iter()
                .all(|a| a.responsabilite == "privative")
        );
        assert_eq!(generer_calendrier(&c, "p").unwrap(), 2);
        // Retour en condo : la saisie d'origine est intacte.
        type_logement("condo");
        assert_eq!(codes(&pertinentes(&c, "p").unwrap()), ["t1", "t3"]);
    }

    #[test]
    fn la_generation_est_idempotente_et_sans_doublon_ouvert() {
        let (_d, c) = base();
        assert_eq!(generer_occurrences(&c, "p", "2027-01-15").unwrap(), 3);
        // Même échéance, puis échéance différente : l'occurrence ouverte suffit.
        assert_eq!(generer_occurrences(&c, "p", "2027-01-15").unwrap(), 0);
        assert_eq!(generer_occurrences(&c, "p", "2027-02-15").unwrap(), 0);
        // Une occurrence terminée libère la tâche pour la suivante.
        c.execute(
            "UPDATE occurrence SET statut = 'terminee' WHERE tache_id = 't1'",
            [],
        )
        .unwrap();
        assert_eq!(generer_occurrences(&c, "p", "2027-02-15").unwrap(), 1);
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM occurrence", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 4);
    }

    #[test]
    fn une_echeance_invalide_est_refusee() {
        let (_d, c) = base();
        for e in ["", "demain", "2027-13-01", "2027-02-30", "2027-1-5"] {
            assert!(generer_occurrences(&c, "p", e).is_err(), "{e}");
        }
        assert!(generer_occurrences(&c, "absente", "2027-01-15").is_err());
    }
}
