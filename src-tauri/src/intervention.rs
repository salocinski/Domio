//! Interventions (DOM-038) : démarrer depuis une occurrence planifiée, consulter les instructions de la
//! fiche du catalogue, interrompre puis reprendre.
//! shortcut: la fin d'une intervention passe par le statut « terminée » de l'occurrence (pas de réalisation
//! ni de durée enregistrée) ; à relier à la saisie de réalisation (journal). Table non exportée dans l'archive.

use crate::composant::nouvel_id;
use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Intervention {
    pub id: String,
    pub occurrence_id: String,
    pub propriete: String,
    pub titre: String,
    /// en_cours ou interrompue.
    pub statut: String,
    pub demarree_le: String,
    /// Fiche du catalogue, dans la langue demandée sinon l'autre langue.
    pub instructions: Option<String>,
    pub materiel: Option<String>,
    pub securite: Option<String>,
}

const MAJ: &str = "strftime('%Y-%m-%dT%H:%M:%SZ','now')";

/// Démarre l'intervention d'une occurrence ouverte (non terminée) ; refuse un doublon.
pub fn demarrer(c: &Connection, occurrence_id: &str) -> Result<String, String> {
    let statut: String = c
        .query_row(
            "SELECT statut FROM occurrence WHERE id = ?1",
            [occurrence_id],
            |r| r.get(0),
        )
        .map_err(|_| "Occurrence introuvable.".to_string())?;
    if statut == "terminee" {
        return Err("Cette tâche est déjà terminée.".into());
    }
    let id = nouvel_id()?;
    c.execute(
        &format!(
            "INSERT INTO intervention (id, occurrence_id, demarree_le, updated_at) VALUES (?1, ?2, {MAJ}, {MAJ})"
        ),
        params![id, occurrence_id],
    )
    .map_err(|_| "Une intervention existe déjà pour cette tâche.".to_string())?;
    Ok(id)
}

/// Bascule une intervention de `de` vers `vers` (en_cours <-> interrompue).
fn basculer(c: &Connection, id: &str, de: &str, vers: &str) -> Result<(), String> {
    let n = c
        .execute(
            &format!("UPDATE intervention SET statut = ?3, updated_at = {MAJ} WHERE id = ?1 AND statut = ?2"),
            params![id, de, vers],
        )
        .map_err(|_| "Mise à jour de l'intervention impossible.".to_string())?;
    if n == 0 {
        return Err("Intervention introuvable ou dans un état incompatible.".into());
    }
    Ok(())
}

pub fn interrompre(c: &Connection, id: &str) -> Result<(), String> {
    basculer(c, id, "en_cours", "interrompue")
}

pub fn reprendre(c: &Connection, id: &str) -> Result<(), String> {
    basculer(c, id, "interrompue", "en_cours")
}

/// Interventions dont l'occurrence n'est pas terminée, les plus récentes d'abord.
pub fn lister(c: &Connection, langue: &str) -> Result<Vec<Intervention>, String> {
    let (langue, autre) = match langue {
        "fr" => ("fr", "en"),
        "en" => ("en", "fr"),
        _ => return Err("Langue non prise en charge.".into()),
    };
    let erreur = |_| "Lecture des interventions impossible.".to_string();
    let mut st = c
        .prepare(
            "SELECT i.id, i.occurrence_id, p.nom, COALESCE(tr.titre, tx.titre, t.code), i.statut, i.demarree_le,
                    COALESCE(tr.instructions, tx.instructions), COALESCE(tr.materiel, tx.materiel),
                    COALESCE(tr.securite, tx.securite)
             FROM intervention i
             JOIN occurrence o ON o.id = i.occurrence_id
             JOIN propriete p ON p.id = o.propriete_id
             JOIN tache t ON t.id = o.tache_id
             LEFT JOIN tache_traduction tr ON tr.tache_id = t.id AND tr.langue = ?1
             LEFT JOIN tache_traduction tx ON tx.tache_id = t.id AND tx.langue = ?2
             WHERE o.statut <> 'terminee'
             ORDER BY i.demarree_le DESC, i.id",
        )
        .map_err(erreur)?;
    st.query_map(params![langue, autre], |r| {
        Ok(Intervention {
            id: r.get(0)?,
            occurrence_id: r.get(1)?,
            propriete: r.get(2)?,
            titre: r.get(3)?,
            statut: r.get(4)?,
            demarree_le: r.get(5)?,
            instructions: r.get(6)?,
            materiel: r.get(7)?,
            securite: r.get(8)?,
        })
    })
    .map_err(erreur)?
    .collect::<Result<_, _>>()
    .map_err(erreur)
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
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','Maison','maison','t','t');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence)
               VALUES ('t1','code1','k',1,'mois','recommandee','debutant');
             INSERT INTO tache_traduction (tache_id, langue, titre, instructions, materiel, securite)
               VALUES ('t1','fr','Nettoyer','Étape 1','Gants','Échelle stable'), ('t1','en','Clean','Step 1',NULL,NULL);
             INSERT INTO occurrence (id, propriete_id, tache_id, echeance, statut, created_at, updated_at) VALUES
               ('o1','p','t1','2027-01-10','planifiee','t','t'),
               ('o2','p','t1','2027-02-10','terminee','t','t');",
        )
        .unwrap();
        (d, c)
    }

    #[test]
    fn demarre_interrompt_reprend_avec_les_instructions() {
        let (_d, c) = base();
        let id = demarrer(&c, "o1").unwrap();
        let l = lister(&c, "fr").unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(
            (
                l[0].titre.as_str(),
                l[0].statut.as_str(),
                l[0].propriete.as_str()
            ),
            ("Nettoyer", "en_cours", "Maison")
        );
        assert_eq!(l[0].instructions.as_deref(), Some("Étape 1"));
        assert_eq!(l[0].securite.as_deref(), Some("Échelle stable"));
        // Repli sur l'autre langue champ par champ : `materiel` absent en anglais reste vide.
        assert_eq!(lister(&c, "en").unwrap()[0].titre, "Clean");

        interrompre(&c, &id).unwrap();
        assert_eq!(lister(&c, "fr").unwrap()[0].statut, "interrompue");
        assert!(interrompre(&c, &id).is_err());
        reprendre(&c, &id).unwrap();
        assert_eq!(lister(&c, "fr").unwrap()[0].statut, "en_cours");
        assert!(reprendre(&c, &id).is_err());
    }

    #[test]
    fn refuse_doublon_terminee_et_inconnue() {
        let (_d, c) = base();
        demarrer(&c, "o1").unwrap();
        assert!(demarrer(&c, "o1").is_err());
        assert!(demarrer(&c, "o2").is_err());
        assert!(demarrer(&c, "absente").is_err());
        assert!(interrompre(&c, "absente").is_err());
        assert!(lister(&c, "de").is_err());
    }

    #[test]
    fn une_occurrence_terminee_quitte_la_liste() {
        let (_d, c) = base();
        demarrer(&c, "o1").unwrap();
        c.execute("UPDATE occurrence SET statut='terminee' WHERE id='o1'", [])
            .unwrap();
        assert!(lister(&c, "fr").unwrap().is_empty());
    }
}
