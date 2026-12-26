//! Fiche guide d'une tâche du catalogue (DOM-035, PRD EPIC-07) : lecture seule, dans la langue choisie.
//!
//! Les rubriques obligatoires (précautions, erreurs fréquentes) sont garanties à la publication
//! (`catalogue::valider`) ; ici, une rubrique absente d'une ligne ancienne est renvoyée vide.
//! shortcut: les étapes sont les lignes non vides de `instructions` ; un texte sans retour à la ligne donne une seule étape.

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideResume {
    pub id: String,
    pub titre: String,
    /// Code de la catégorie (pictogramme de la carte).
    pub categorie: String,
    /// printemps | ete | automne | hiver ; absente = toute l'année.
    pub saison: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Guide {
    pub id: String,
    pub titre: String,
    pub description: Option<String>,
    pub objectif: Option<String>,
    pub materiel: Option<String>,
    pub duree_minutes: Option<i64>,
    pub competence: String,
    pub recours: String,
    pub etapes: Vec<String>,
    pub precautions: String,
    pub erreurs_frequentes: String,
    pub recours_criteres: Option<String>,
}

fn langue_valide(langue: &str) -> Result<(), String> {
    if ["fr", "en"].contains(&langue) {
        Ok(())
    } else {
        Err("Langue inconnue.".into())
    }
}

pub fn lister(conn: &Connection, langue: &str) -> Result<Vec<GuideResume>, String> {
    langue_valide(langue)?;
    let erreur = |_| "Lecture des guides impossible.".to_string();
    let mut st = conn
        .prepare(
            "SELECT t.id, tt.titre, c.code, t.saison FROM tache t
             JOIN tache_traduction tt ON tt.tache_id = t.id
             JOIN categorie c ON c.id = t.categorie_id
             WHERE tt.langue = ?1 AND t.retiree = 0 AND t.propriete_id IS NULL ORDER BY tt.titre COLLATE NOCASE",
        )
        .map_err(erreur)?;
    let lignes = st
        .query_map([langue], |r| {
            Ok(GuideResume {
                id: r.get(0)?,
                titre: r.get(1)?,
                categorie: r.get(2)?,
                saison: r.get(3)?,
            })
        })
        .map_err(erreur)?
        .collect::<Result<_, _>>()
        .map_err(erreur)?;
    Ok(lignes)
}

pub fn lire(conn: &Connection, id: &str, langue: &str) -> Result<Guide, String> {
    langue_valide(langue)?;
    let guide = conn
        .query_row(
            "SELECT t.id, tt.titre, tt.description, tt.objectif, tt.materiel, t.duree_minutes, t.competence, t.recours,
                    tt.instructions, COALESCE(tt.securite, ''), COALESCE(tt.erreurs_frequentes, ''), tt.recours_criteres
             FROM tache t JOIN tache_traduction tt ON tt.tache_id = t.id
             WHERE t.id = ?1 AND tt.langue = ?2 AND t.retiree = 0 AND t.propriete_id IS NULL",
            [id, langue],
            |r| {
                let instructions: String = r.get(8)?;
                Ok(Guide {
                    id: r.get(0)?,
                    titre: r.get(1)?,
                    description: r.get(2)?,
                    objectif: r.get(3)?,
                    materiel: r.get(4)?,
                    duree_minutes: r.get(5)?,
                    competence: r.get(6)?,
                    recours: r.get(7)?,
                    etapes: instructions
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(String::from)
                        .collect(),
                    precautions: r.get(9)?,
                    erreurs_frequentes: r.get(10)?,
                    recours_criteres: r.get(11)?,
                })
            },
        )
        .optional()
        .map_err(|_| "Lecture du guide impossible.".to_string())?;
    guide.ok_or_else(|| "Guide introuvable.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = crate::db::ouvrir(&d.path().join("domio.db"), &"ab".repeat(32)).unwrap();
        c.execute_batch(
            "INSERT INTO categorie VALUES ('c1','exterieur',1,'Extérieur','Exterior');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence, recours_pro, recours, duree_minutes, valide_le)
               VALUES ('t1','gaz','c1',1,'annee','obligatoire','avance',1,'obligatoire',30,'2026-12-12'),
                      ('t2','vieille','c1',1,'annee','recommandee','debutant',0,'aucun',10,'2026-12-12');
             INSERT INTO tache_traduction (tache_id, langue, titre, instructions, securite, erreurs_frequentes, recours_criteres, objectif)
               VALUES ('t1','fr','Gaz','Couper le gaz.\n\n Appeler.','Aérer','Bricoler','Toute odeur de gaz','Sécurité'),
                      ('t1','en','Gas','Shut off gas.','Ventilate','Tinkering','Any gas smell',NULL),
                      ('t2','fr','Ancienne','Faire.',NULL,NULL,NULL,NULL);",
        )
        .unwrap();
        (d, c)
    }

    #[test]
    fn la_fiche_porte_toutes_les_rubriques_dans_la_langue_demandee() {
        let (_d, c) = base();
        let g = lire(&c, "t1", "fr").unwrap();
        assert_eq!(g.etapes, ["Couper le gaz.", "Appeler."]);
        assert_eq!(
            (g.precautions.as_str(), g.erreurs_frequentes.as_str()),
            ("Aérer", "Bricoler")
        );
        assert_eq!(g.recours_criteres.as_deref(), Some("Toute odeur de gaz"));
        assert_eq!(
            (g.recours.as_str(), g.competence.as_str(), g.duree_minutes),
            ("obligatoire", "avance", Some(30))
        );
        assert_eq!(lire(&c, "t1", "en").unwrap().titre, "Gas");
    }

    #[test]
    fn une_rubrique_absente_est_vide_et_les_entrees_invalides_sont_refusees() {
        let (_d, c) = base();
        let g = lire(&c, "t2", "fr").unwrap();
        assert!(g.precautions.is_empty() && g.erreurs_frequentes.is_empty());
        assert!(lire(&c, "inconnu", "fr").is_err());
        assert!(lire(&c, "t2", "en").is_err()); // pas de traduction anglaise
        assert!(lire(&c, "t1", "de").is_err());
        assert!(lister(&c, "xx").is_err());
        let liste = lister(&c, "fr").unwrap();
        assert_eq!(liste.len(), 2);
        assert_eq!(liste[0].titre, "Ancienne");
        assert_eq!(
            (liste[0].categorie.as_str(), liste[0].saison.as_deref()),
            ("exterieur", None)
        );
    }
}
