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
    // Validation à la frontière : une vraie date au format ISO, pas un texte libre.
    let valide: bool = c
        .query_row("SELECT date(?1) = ?1", [echeance], |r| r.get(0))
        .unwrap_or(false);
    if !valide {
        return Err("Échéance invalide (AAAA-MM-JJ attendu).".into());
    }
    generer_avec(c, propriete_id, |_, _| Ok(echeance.to_string()))
}

/// Comme `generer_occurrences`, mais l'échéance de chaque tâche est calculée par `echeance`
/// (appelée seulement pour les tâches sans occurrence ouverte). DOM-027 s'appuie dessus.
pub fn generer_avec(
    c: &Connection,
    propriete_id: &str,
    echeance: impl Fn(&Connection, &Applicable) -> Result<String, String>,
) -> Result<usize, String> {
    let erreur = |_| "Génération des occurrences impossible.".to_string();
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
        let e = echeance(&tx, a)?;
        crees += tx
            .execute(
                "INSERT OR IGNORE INTO occurrence (id, propriete_id, composant_id, tache_id, echeance, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%SZ','now'), strftime('%Y-%m-%dT%H:%M:%SZ','now'))",
                params![nouvel_id()?, propriete_id, a.composant_id, a.tache_id, e],
            )
            .map_err(erreur)?;
    }
    tx.commit().map_err(erreur)?;
    Ok(crees)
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
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','M','maison','t','t');",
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
