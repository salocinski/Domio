//! Planificateur (DOM-031) : lecture des occurrences ouvertes d'une propriété pour la liste, le calendrier
//! mensuel et la vue saisonnière. Le report (DOM-033) et les statuts (DOM-034) s'ajouteront ici.
//! shortcut: toutes les occurrences ouvertes sont renvoyées, sans fenêtre de dates ni pagination ;
//! ajouter des bornes (du, au) si le volume dépasse quelques centaines de lignes.

use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OccurrenceVue {
    pub id: String,
    pub tache_id: String,
    /// Titre de la fiche dans la langue demandée, sinon l'autre langue, sinon le code.
    pub titre: String,
    /// Libellé du composant visé ; absent pour une tâche qui vise la propriété entière.
    pub composant: Option<String>,
    /// AAAA-MM-JJ.
    pub echeance: String,
    pub statut: String,
    /// Catégorie de la tâche (filtre DOM-032) : identifiant et libellé dans la langue demandée.
    pub categorie_id: String,
    pub categorie: String,
    /// Priorité = niveau de la tâche : obligatoire, recommandee ou facultative.
    pub niveau: String,
    /// Faux pour les tâches de sécurité et de copropriété (DOM-117).
    pub masquable: bool,
}

/// Occurrences non terminées de la propriété, par échéance puis titre.
pub fn lister(
    c: &Connection,
    propriete_id: &str,
    langue: &str,
) -> Result<Vec<OccurrenceVue>, String> {
    let (langue, autre) = match langue {
        "fr" => ("fr", "en"),
        "en" => ("en", "fr"),
        _ => return Err("Langue non prise en charge.".into()),
    };
    let erreur = |_| "Lecture du planificateur impossible.".to_string();
    let mut st = c
        .prepare(
            "SELECT o.id, o.tache_id, COALESCE(tr.titre, tx.titre, t.code),
                    CASE WHEN o.composant_id IS NULL THEN NULL
                         ELSE COALESCE(co.libelle, CASE ?2 WHEN 'en' THEN tc.libelle_en ELSE tc.libelle_fr END) END,
                    o.echeance, o.statut, t.categorie_id,
                    CASE ?2 WHEN 'en' THEN ca.libelle_en ELSE ca.libelle_fr END, t.niveau,
                    NOT EXISTS(SELECT 1 FROM tache_protegee g
                               WHERE g.propriete_id = o.propriete_id AND g.tache_id = o.tache_id)
             FROM occurrence o
             JOIN tache t ON t.id = o.tache_id
             JOIN categorie ca ON ca.id = t.categorie_id
             LEFT JOIN tache_traduction tr ON tr.tache_id = t.id AND tr.langue = ?2
             LEFT JOIN tache_traduction tx ON tx.tache_id = t.id AND tx.langue = ?3
             LEFT JOIN composant co ON co.id = o.composant_id
             LEFT JOIN type_composant tc ON tc.id = co.type_id
             WHERE o.propriete_id = ?1 AND o.statut <> 'terminee'
               AND NOT EXISTS(SELECT 1 FROM tache_masquee_effective m
                              WHERE m.propriete_id = o.propriete_id AND m.tache_id = o.tache_id)
             ORDER BY o.echeance, 3, o.id",
        )
        .map_err(erreur)?;
    st.query_map(params![propriete_id, langue, autre], |r| {
        Ok(OccurrenceVue {
            id: r.get(0)?,
            tache_id: r.get(1)?,
            titre: r.get(2)?,
            composant: r.get(3)?,
            echeance: r.get(4)?,
            statut: r.get(5)?,
            categorie_id: r.get(6)?,
            categorie: r.get(7)?,
            niveau: r.get(8)?,
            masquable: r.get(9)?,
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

    #[test]
    fn liste_les_occurrences_ouvertes_dans_la_langue_avec_repli() {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        c.execute_batch(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES ('k','k',1,'k','k');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','M','maison','t','t');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('q','N','maison','t','t');
             INSERT INTO composant (id, propriete_id, type_id, libelle, statut, responsabilite, created_at, updated_at)
               VALUES ('c1', 'p', 'tc-toiture', 'Toit nord', 'en_service', 'privative', 't', 't');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence)
               VALUES ('t1','code1','k',1,'mois','recommandee','debutant'),
                      ('t2','code2','k',1,'mois','recommandee','debutant'),
                      ('t3','code3','k',1,'mois','recommandee','debutant');
             INSERT INTO tache_traduction (tache_id, langue, titre, instructions)
               VALUES ('t1','fr','Nettoyer','i'), ('t1','en','Clean','i'), ('t2','en','Only EN','i');
             INSERT INTO occurrence (id, propriete_id, composant_id, tache_id, echeance, statut, created_at, updated_at)
               VALUES ('o1','p','c1','t1','2027-03-10','a_faire','t','t'),
                      ('o2','p',NULL,'t2','2027-01-05','planifiee','t','t'),
                      ('o3','p',NULL,'t3','2027-02-01','terminee','t','t'),
                      ('o4','q',NULL,'t1','2027-01-01','a_faire','t','t');",
        )
        .unwrap();
        let fr = lister(&c, "p", "fr").unwrap();
        let ids: Vec<_> = fr
            .iter()
            .map(|o| (o.id.as_str(), o.titre.as_str()))
            .collect();
        assert_eq!(ids, [("o2", "Only EN"), ("o1", "Nettoyer")]);
        assert_eq!(fr[0].composant, None);
        assert_eq!(fr[1].composant.as_deref(), Some("Toit nord"));
        assert_eq!(lister(&c, "p", "en").unwrap()[1].titre, "Clean");
        assert_eq!(
            (
                fr[0].categorie_id.as_str(),
                fr[0].categorie.as_str(),
                fr[0].niveau.as_str()
            ),
            ("k", "k", "recommandee")
        );
        assert!(lister(&c, "absente", "fr").unwrap().is_empty());
        assert!(lister(&c, "p", "de").is_err());
    }
}
