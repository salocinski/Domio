//! Report et préservation des tâches dépassées (DOM-030), au-dessus de la génération (DOM-028).
//!
//! - Préservation : une occurrence ouverte dont l'échéance est passée n'est jamais supprimée ni
//!   remplacée ; elle reste « en retard » jusqu'à sa réalisation (la génération n'en crée pas d'autre
//!   tant qu'elle est ouverte, voir `moteur_filtre`).
//! - Report : l'utilisateur repousse l'échéance ; la date d'origine est conservée dans
//!   `reportee_depuis` (jamais écrasée par un second report) et le statut devient `reportee`.
//!   shortcut: pas de limite ni d'historique des reports successifs (seule la date d'origine est gardée) ;
//!   ajouter une table d'historique si le besoin apparaît.

use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Depassee {
    pub id: String,
    pub tache_id: String,
    pub composant_id: Option<String>,
    pub echeance: String,
    pub reportee_depuis: Option<String>,
    pub jours_retard: i64,
}

/// Valide une date ISO réelle (frontière de confiance : texte libre refusé).
pub(crate) fn date_valide(c: &Connection, d: &str) -> bool {
    c.query_row("SELECT date(?1) = ?1", [d], |r| r.get(0))
        .unwrap_or(false)
}

/// Occurrences ouvertes (non terminées) dont l'échéance est antérieure à `aujourdhui` (AAAA-MM-JJ),
/// les plus anciennes d'abord.
pub fn depassees(
    c: &Connection,
    propriete_id: &str,
    aujourdhui: &str,
) -> Result<Vec<Depassee>, String> {
    let erreur = |_| "Lecture des tâches dépassées impossible.".to_string();
    if !date_valide(c, aujourdhui) {
        return Err("Date invalide (AAAA-MM-JJ attendu).".into());
    }
    let mut s = c
        .prepare(
            "SELECT id, tache_id, composant_id, echeance, reportee_depuis,
                    CAST(julianday(?2) - julianday(echeance) AS INTEGER)
             FROM occurrence
             WHERE propriete_id = ?1 AND statut <> 'terminee' AND echeance < ?2
             ORDER BY echeance, id",
        )
        .map_err(erreur)?;
    s.query_map(params![propriete_id, aujourdhui], |r| {
        Ok(Depassee {
            id: r.get(0)?,
            tache_id: r.get(1)?,
            composant_id: r.get(2)?,
            echeance: r.get(3)?,
            reportee_depuis: r.get(4)?,
            jours_retard: r.get(5)?,
        })
    })
    .map_err(erreur)?
    .collect::<Result<_, _>>()
    .map_err(erreur)
}

/// Reporte une occurrence ouverte à `nouvelle_echeance` (strictement postérieure à l'actuelle).
/// Conserve la toute première échéance dans `reportee_depuis`.
pub fn reporter(c: &Connection, id: &str, nouvelle_echeance: &str) -> Result<(), String> {
    if !date_valide(c, nouvelle_echeance) {
        return Err("Échéance invalide (AAAA-MM-JJ attendu).".into());
    }
    let (statut, echeance): (String, String) = c
        .query_row(
            "SELECT statut, echeance FROM occurrence WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "Occurrence introuvable.".to_string())?;
    if statut == "terminee" {
        return Err("Une tâche terminée ne peut pas être reportée.".into());
    }
    if nouvelle_echeance <= echeance.as_str() {
        return Err("La nouvelle échéance doit être postérieure à l'actuelle.".into());
    }
    c.execute(
        "UPDATE occurrence SET echeance = ?2, statut = 'reportee',
             reportee_depuis = COALESCE(reportee_depuis, echeance),
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
         WHERE id = ?1",
        params![id, nouvelle_echeance],
    )
    .map_err(|_| "Une occurrence existe déjà à cette échéance pour cette tâche.".to_string())?;
    Ok(())
}

/// Modifie l'échéance d'une occurrence ouverte (avant ou après l'actuelle) sans la marquer « reportée »
/// ni toucher à `reportee_depuis` (DOM-033).
/// shortcut: la date n'est pas bornée (passé lointain accepté, l'occurrence apparaît alors en retard) ;
/// ajouter des bornes si le besoin apparaît.
pub fn modifier_echeance(c: &Connection, id: &str, nouvelle_echeance: &str) -> Result<(), String> {
    if !date_valide(c, nouvelle_echeance) {
        return Err("Échéance invalide (AAAA-MM-JJ attendu).".into());
    }
    let statut: String = c
        .query_row("SELECT statut FROM occurrence WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .map_err(|_| "Occurrence introuvable.".to_string())?;
    if statut == "terminee" {
        return Err("L'échéance d'une tâche terminée ne peut pas être modifiée.".into());
    }
    c.execute(
        "UPDATE occurrence SET echeance = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
         WHERE id = ?1",
        params![id, nouvelle_echeance],
    )
    .map_err(|_| "Une occurrence existe déjà à cette échéance pour cette tâche.".to_string())?;
    Ok(())
}

/// Change le statut d'une occurrence ouverte : à faire, planifiée ou terminée (DOM-034).
/// « reportée » n'est atteint que par `reporter` ; une tâche terminée est figée.
/// shortcut: terminer ne crée pas de réalisation (journal) ; à relier à la saisie de réalisation.
pub fn changer_statut(c: &Connection, id: &str, statut: &str) -> Result<(), String> {
    if !matches!(statut, "a_faire" | "planifiee" | "terminee") {
        return Err("Statut invalide (le report passe par « Reporter »).".into());
    }
    let actuel: String = c
        .query_row("SELECT statut FROM occurrence WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .map_err(|_| "Occurrence introuvable.".to_string())?;
    if actuel == "terminee" {
        return Err("Le statut d'une tâche terminée ne peut pas être modifié.".into());
    }
    c.execute(
        "UPDATE occurrence SET statut = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
         WHERE id = ?1",
        params![id, statut],
    )
    .map_err(|_| "Mise à jour du statut impossible.".to_string())?;
    Ok(())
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
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','M','maison','t','t');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence, applicabilite, responsabilite)
               VALUES ('t1','t1','k',1,'mois','recommandee','debutant','{\"toutes_maisons\":true}','privative');
             INSERT INTO occurrence (id, propriete_id, tache_id, echeance, statut, created_at, updated_at) VALUES
               ('o1','p','t1','2027-01-10','a_faire','t','t'),
               ('o2','p','t1','2027-01-05','terminee','t','t'),
               ('o3','p','t1','2027-03-01','a_faire','t','t');",
        )
        .unwrap();
        (d, c)
    }

    #[test]
    fn liste_les_ouvertes_depassees_seulement() {
        let (_d, c) = base();
        let v = depassees(&c, "p", "2027-01-20").unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].id.as_str(), v[0].jours_retard), ("o1", 10));
        assert!(depassees(&c, "p", "demain").is_err());
    }

    #[test]
    fn le_report_garde_la_date_d_origine_et_ne_l_ecrase_pas() {
        let (_d, c) = base();
        reporter(&c, "o1", "2027-01-25").unwrap();
        reporter(&c, "o1", "2027-02-10").unwrap();
        let (e, o, s): (String, Option<String>, String) = c
            .query_row(
                "SELECT echeance, reportee_depuis, statut FROM occurrence WHERE id='o1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            (e.as_str(), o.as_deref(), s.as_str()),
            ("2027-02-10", Some("2027-01-10"), "reportee")
        );
        // Reportée à une date future : n'est plus dépassée.
        assert!(depassees(&c, "p", "2027-01-20").unwrap().is_empty());
    }

    #[test]
    fn les_reports_invalides_sont_refuses() {
        let (_d, c) = base();
        assert!(reporter(&c, "o1", "2027-02-30").is_err()); // date inexistante
        assert!(reporter(&c, "o1", "2027-01-10").is_err()); // pas postérieure
        assert!(reporter(&c, "o1", "2027-01-01").is_err()); // antérieure
        assert!(reporter(&c, "o2", "2027-02-01").is_err()); // terminée
        assert!(reporter(&c, "absente", "2027-02-01").is_err());
        assert!(reporter(&c, "o1", "2027-03-01").is_err()); // collision avec o3 (même tâche)
    }

    #[test]
    fn la_modification_deplace_sans_marquer_reportee() {
        let (_d, c) = base();
        modifier_echeance(&c, "o1", "2027-01-03").unwrap(); // avancer
        modifier_echeance(&c, "o1", "2027-02-01").unwrap(); // repousser
        let (e, o, s): (String, Option<String>, String) = c
            .query_row(
                "SELECT echeance, reportee_depuis, statut FROM occurrence WHERE id='o1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!((e.as_str(), o, s.as_str()), ("2027-02-01", None, "a_faire"));
    }

    #[test]
    fn les_modifications_invalides_sont_refusees() {
        let (_d, c) = base();
        assert!(modifier_echeance(&c, "o1", "2027-02-30").is_err());
        assert!(modifier_echeance(&c, "o1", "bientôt").is_err());
        assert!(modifier_echeance(&c, "o2", "2027-02-01").is_err()); // terminée
        assert!(modifier_echeance(&c, "absente", "2027-02-01").is_err());
        assert!(modifier_echeance(&c, "o1", "2027-03-01").is_err()); // collision avec o3
    }

    #[test]
    fn le_statut_change_sauf_report_et_terminee() {
        let (_d, c) = base();
        let statut = |id: &str| -> String {
            c.query_row("SELECT statut FROM occurrence WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap()
        };
        changer_statut(&c, "o1", "planifiee").unwrap();
        assert_eq!(statut("o1"), "planifiee");
        assert!(changer_statut(&c, "o1", "reportee").is_err());
        assert!(changer_statut(&c, "o1", "n'importe quoi").is_err());
        assert!(changer_statut(&c, "absente", "a_faire").is_err());
        changer_statut(&c, "o1", "terminee").unwrap();
        assert!(changer_statut(&c, "o1", "a_faire").is_err());
        assert_eq!(statut("o1"), "terminee");
        assert!(changer_statut(&c, "o2", "a_faire").is_err()); // déjà terminée dans la base de test
    }
}
