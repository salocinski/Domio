//! Corbeille (DOM-119) : avant une suppression, les lignes concernées (cascade comprise) sont copiées en JSON ;
//! la restauration les réinsère sans jamais écraser une donnée existante. Les fichiers ne sont effacés qu'au vidage.

use crate::archive::{chemin_sur, json_de, valeur_sql};
use crate::realisation::{bases, recalculer};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Tables dont les lignes désignent un fichier du dossier de données.
const TABLES_FICHIERS: [&str; 3] = ["composant_document", "intervention_photo", "photo"];

fn erreur_base(_: rusqlite::Error) -> String {
    "Opération sur la corbeille impossible.".to_string()
}

#[derive(Serialize, Deserialize, Default)]
struct Contenu {
    lignes: Vec<(String, Map<String, Value>)>,
    /// (réalisation, occurrence) : liens mis à NULL par la suppression d'un composant.
    liens: Vec<(String, String)>,
}

/// (table, filtre sur ?1), parents avant enfants.
fn portee(genre: &str) -> Vec<(&'static str, String)> {
    // Suivi rattaché aux occurrences choisies.
    let suivi = |occurrences: &str| {
        [
            "intervention",
            "intervention_commentaire",
            "intervention_photo",
        ]
        .map(|t| (t, format!("occurrence_id IN ({occurrences})")))
    };
    let seule = |t, f: &str| (t, f.to_string());
    match genre {
        "propriete" => {
            let composants = "composant_id IN (SELECT id FROM composant WHERE propriete_id=?1)";
            let perso = "tache_id IN (SELECT id FROM tache WHERE propriete_id=?1)";
            let mut p = vec![
                seule("propriete", "id=?1"),
                seule("propriete_info", "propriete_id=?1"),
                seule("composant", "propriete_id=?1"),
                seule("composant_garantie", composants),
                seule("composant_document", composants),
                seule("tache", "propriete_id=?1"),
                seule("tache_traduction", perso),
                seule("frequence_personnalisee", "propriete_id=?1"),
                seule("tache_masquee", "propriete_id=?1"),
                seule("occurrence", "propriete_id=?1"),
                seule("realisation", "propriete_id=?1"),
                seule(
                    "photo",
                    "realisation_id IN (SELECT id FROM realisation WHERE propriete_id=?1)",
                ),
            ];
            p.extend(suivi("SELECT id FROM occurrence WHERE propriete_id=?1"));
            p
        }
        "tache" => {
            let occurrences = "SELECT id FROM occurrence WHERE tache_id=?1";
            let mut p = vec![
                seule("tache", "id=?1"),
                seule("tache_traduction", "tache_id=?1"),
                seule("frequence_personnalisee", "tache_id=?1"),
                seule("tache_masquee", "tache_id=?1"),
                seule("occurrence", "tache_id=?1"),
                seule("realisation", "tache_id=?1"),
                seule(
                    "photo",
                    "realisation_id IN (SELECT id FROM realisation WHERE tache_id=?1)",
                ),
            ];
            p.extend(suivi(occurrences));
            p
        }
        "composant" => {
            let mut p = vec![
                seule("composant", "id=?1"),
                seule("composant_garantie", "composant_id=?1"),
                seule("composant_document", "composant_id=?1"),
                seule("occurrence", "composant_id=?1"),
            ];
            p.extend(suivi("SELECT id FROM occurrence WHERE composant_id=?1"));
            p
        }
        "intervention" => {
            let occurrence = "SELECT occurrence_id FROM realisation WHERE id=?1";
            let mut p = vec![
                ("occurrence", format!("id IN ({occurrence})")),
                seule("realisation", "id=?1"),
                seule("photo", "realisation_id=?1"),
            ];
            p.extend(suivi(occurrence));
            p
        }
        "document" => vec![seule("composant_document", "id=?1")],
        "photo" => vec![seule("intervention_photo", "id=?1")],
        "commentaire" => vec![seule("intervention_commentaire", "id=?1")],
        "garantie" => vec![seule("composant_garantie", "composant_id=?1")],
        "info" => vec![seule(
            "propriete_info",
            "propriete_id || '/' || rubrique = ?1",
        )],
        _ => Vec::new(),
    }
}

/// Libellé saisi, référence à traduire et précision affichés dans la liste.
fn etiquette(genre: &str) -> &'static str {
    match genre {
        "propriete" => "SELECT nom, NULL, NULL FROM propriete WHERE id=?1",
        // Tâche personnelle seulement : le catalogue n'a pas de propriété.
        "tache" => {
            "SELECT tr.titre, NULL, p.nom FROM tache t JOIN propriete p ON p.id=t.propriete_id JOIN tache_traduction tr ON tr.tache_id=t.id AND tr.langue='fr' WHERE t.id=?1"
        }
        "composant" => {
            "SELECT c.libelle, c.type_id, p.nom FROM composant c JOIN propriete p ON p.id=c.propriete_id WHERE c.id=?1"
        }
        "intervention" => {
            "SELECT COALESCE(r.libelle, (SELECT tr.titre FROM tache_traduction tr JOIN tache t ON t.id=tr.tache_id WHERE t.id=r.tache_id AND t.propriete_id IS NOT NULL AND tr.langue='fr')), r.tache_id, substr(r.realisee_le, 1, 10) FROM realisation r WHERE r.id=?1"
        }
        "document" => "SELECT nom, NULL, NULL FROM composant_document WHERE id=?1",
        "photo" => "SELECT nom, NULL, NULL FROM intervention_photo WHERE id=?1",
        "commentaire" => {
            "SELECT substr(texte, 1, 80), NULL, NULL FROM intervention_commentaire WHERE id=?1"
        }
        "garantie" => {
            "SELECT c.libelle, c.type_id, NULL FROM composant_garantie g JOIN composant c ON c.id=g.composant_id WHERE g.composant_id=?1"
        }
        _ => {
            "SELECT i.rubrique, NULL, p.nom FROM propriete_info i JOIN propriete p ON p.id=i.propriete_id WHERE i.propriete_id || '/' || i.rubrique = ?1"
        }
    }
}

/// Copie dans la corbeille ce qui va être supprimé ; `false` si l'élément n'existe pas.
/// L'appelant supprime ensuite, dans la même transaction.
pub fn garder(c: &Connection, genre: &str, id: &str) -> Result<bool, String> {
    let Some((libelle, reference, detail)) = c
        .query_row(etiquette(genre), [id], |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })
        .optional()
        .map_err(erreur_base)?
    else {
        return Ok(false);
    };
    let mut contenu = Contenu::default();
    for (table, filtre) in portee(genre) {
        let mut st = c
            .prepare(&format!("SELECT * FROM {table} WHERE {filtre}"))
            .map_err(erreur_base)?;
        let noms: Vec<String> = st.column_names().iter().map(|n| n.to_string()).collect();
        let mut lignes = st.query([id]).map_err(erreur_base)?;
        while let Some(l) = lignes.next().map_err(erreur_base)? {
            let mut d = Map::new();
            for (i, nom) in noms.iter().enumerate() {
                let v = l.get_ref(i).map_err(erreur_base)?;
                d.insert(nom.clone(), json_de(v).map_err(|e| e.texte())?);
            }
            contenu.lignes.push((table.to_string(), d));
        }
    }
    if genre == "composant" {
        contenu.liens = c
            .prepare(
                "SELECT r.id, r.occurrence_id FROM realisation r
                 JOIN occurrence o ON o.id = r.occurrence_id WHERE o.composant_id = ?1",
            )
            .map_err(erreur_base)?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(erreur_base)?
            .collect::<Result<_, _>>()
            .map_err(erreur_base)?;
    }
    let json = serde_json::to_string(&contenu).map_err(|_| "Mise à la corbeille impossible.")?;
    c.execute(
        "INSERT INTO corbeille (id, genre, libelle, reference, detail, supprime_le, contenu)
         VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%SZ','now'), ?5)",
        params![genre, libelle, reference, detail, json],
    )
    .map_err(erreur_base)?;
    Ok(true)
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Entree {
    pub id: String,
    pub genre: String,
    pub titre: Option<String>,
    pub detail: Option<String>,
    pub supprime_le: String,
}

/// La plus récente d'abord.
pub fn lister(c: &Connection, langue: &str) -> Result<Vec<Entree>, String> {
    c.prepare(
        "SELECT id, genre, COALESCE(libelle,
             (SELECT titre FROM tache_traduction WHERE tache_id = reference
              ORDER BY langue = ?1 DESC LIMIT 1),
             (SELECT CASE ?1 WHEN 'en' THEN libelle_en ELSE libelle_fr END
              FROM type_composant WHERE id = reference)),
           detail, supprime_le
         FROM corbeille ORDER BY rowid DESC",
    )
    .map_err(erreur_base)?
    .query_map([langue], |r| {
        Ok(Entree {
            id: r.get(0)?,
            genre: r.get(1)?,
            titre: r.get(2)?,
            detail: r.get(3)?,
            supprime_le: r.get(4)?,
        })
    })
    .map_err(erreur_base)?
    .collect::<Result<_, _>>()
    .map_err(erreur_base)
}

fn refus(e: rusqlite::Error) -> String {
    match e.sqlite_error().map(|x| x.extended_code) {
        Some(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY) => {
            "Restaurez d'abord l'élément parent (propriété, tâche, composant ou intervention)."
                .into()
        }
        Some(rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY)
        | Some(rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE) => {
            "Restauration impossible : cet élément existe déjà.".into()
        }
        _ => erreur_base(e),
    }
}

/// Réinsère l'entrée en une transaction et la retire de la corbeille ; en cas de refus, rien ne change.
pub fn restaurer(c: &Connection, id: &str) -> Result<(), String> {
    let (genre, json): (String, String) = c
        .query_row(
            "SELECT genre, contenu FROM corbeille WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(erreur_base)?
        .ok_or("Élément introuvable dans la corbeille.")?;
    let mut contenu: Contenu =
        serde_json::from_str(&json).map_err(|_| "Élément de la corbeille illisible.")?;
    let tx = c.unchecked_transaction().map_err(erreur_base)?;
    // Intervention : les échéances ouvertes ont été recalculées à la suppression, on les recalcule au retour.
    let texte =
        |d: &Map<String, Value>, k: &str| d.get(k).and_then(Value::as_str).map(str::to_string);
    let sujet = contenu
        .lignes
        .iter()
        .find(|(t, _)| genre == "intervention" && t == "realisation")
        .and_then(|(_, d)| {
            Some((
                texte(d, "propriete_id")?,
                texte(d, "tache_id")?,
                texte(d, "realisee_le")?,
            ))
        });
    let avant = match &sujet {
        Some((p, t, _)) => bases(&tx, p, t)?,
        None => Vec::new(),
    };
    for (table, d) in &mut contenu.lignes {
        // L'échéance recalculée peut occuper la date de l'occurrence terminée : celle-ci prend sa date effective.
        if let (true, Some((_, _, le))) = (table == "occurrence" && !avant.is_empty(), &sujet) {
            let prise: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM occurrence WHERE propriete_id=?1
                       AND composant_id IS ?2 AND tache_id=?3 AND echeance=?4)",
                    params![
                        texte(d, "propriete_id"),
                        texte(d, "composant_id"),
                        texte(d, "tache_id"),
                        texte(d, "echeance")
                    ],
                    |r| r.get(0),
                )
                .map_err(erreur_base)?;
            if prise {
                d.insert(
                    "echeance".into(),
                    le.chars().take(10).collect::<String>().into(),
                );
            }
        }
        let valeurs = d
            .values()
            .map(valeur_sql)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.texte())?;
        let sql = format!(
            "INSERT INTO {table} ({}) VALUES ({})",
            d.keys().map(String::as_str).collect::<Vec<_>>().join(","),
            vec!["?"; d.len()].join(",")
        );
        tx.execute(&sql, params_from_iter(valeurs)).map_err(refus)?;
    }
    for (realisation, occurrence) in &contenu.liens {
        tx.execute(
            "UPDATE realisation SET occurrence_id=?2 WHERE id=?1 AND occurrence_id IS NULL",
            [realisation, occurrence],
        )
        .map_err(refus)?;
    }
    if let Some((p, t, _)) = &sujet {
        recalculer(&tx, p, t, &avant)?;
    }
    tx.execute("DELETE FROM corbeille WHERE id=?1", [id])
        .map_err(erreur_base)?;
    tx.commit().map_err(erreur_base)
}

/// Suppression définitive : vide la corbeille puis efface les fichiers que plus rien ne désigne.
pub fn vider(c: &Connection) -> Result<(), String> {
    let contenus: Vec<String> = c
        .prepare("SELECT contenu FROM corbeille")
        .map_err(erreur_base)?
        .query_map([], |r| r.get(0))
        .map_err(erreur_base)?
        .collect::<Result<_, _>>()
        .map_err(erreur_base)?;
    c.execute("DELETE FROM corbeille", [])
        .map_err(erreur_base)?;
    let dossier = crate::document::dossier_donnees(c)?;
    for json in contenus {
        let contenu: Contenu = serde_json::from_str(&json).unwrap_or_default();
        for (table, d) in contenu.lignes {
            let Some(chemin) = d.get("chemin").and_then(Value::as_str) else {
                continue;
            };
            if !TABLES_FICHIERS.contains(&table.as_str()) || !chemin_sur(chemin) {
                continue;
            }
            let utilise: bool = c
                .query_row(
                    "SELECT EXISTS(SELECT chemin FROM composant_document WHERE chemin=?1
                       UNION ALL SELECT chemin FROM intervention_photo WHERE chemin=?1
                       UNION ALL SELECT chemin FROM photo WHERE chemin=?1)",
                    [chemin],
                    |r| r.get(0),
                )
                .map_err(erreur_base)?;
            if !utilise {
                let _ = std::fs::remove_file(dossier.join(chemin));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, propriete, realisation};

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        c.execute_batch(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES ('k','k',1,'k','k');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence)
               VALUES ('t','t','k',1,'mois','recommandee','debutant');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at)
               VALUES ('p','Maison','maison','2026-01-01T00:00:00Z','t');
             INSERT INTO composant (id, propriete_id, type_id, created_at, updated_at)
               VALUES ('c','p','tc-toiture','t','t');
             INSERT INTO composant_document VALUES ('d','c','facture.pdf','documents/f.pdf','x',1,'t');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence, propriete_id)
               VALUES ('perso','perso','k',1,'an' || 'nee','recommandee','debutant','p');
             INSERT INTO tache_traduction (tache_id, langue, titre, instructions) VALUES ('perso','fr','Ma tâche','');
             INSERT INTO occurrence (id, propriete_id, composant_id, tache_id, echeance, statut, created_at, updated_at)
               VALUES ('o','p','c','t','2026-02-01','terminee','t','t'),
                      ('o2','p','c','t','2026-03-05','a_faire','t','t');
             INSERT INTO realisation (id, propriete_id, occurrence_id, tache_id, realisee_le, created_at, updated_at)
               VALUES ('r','p','o','t','2026-02-05','t','t');
             INSERT INTO intervention_commentaire VALUES ('k1','o','ok','t');",
        )
        .unwrap();
        std::fs::create_dir_all(d.path().join("documents")).unwrap();
        std::fs::write(d.path().join("documents/f.pdf"), b"x").unwrap();
        (d, c)
    }

    fn lignes(c: &Connection) -> Vec<i64> {
        [
            "propriete",
            "composant",
            "composant_document",
            "tache",
            "tache_traduction",
            "occurrence",
            "realisation",
            "intervention_commentaire",
        ]
        .map(|t| {
            c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))
                .unwrap()
        })
        .to_vec()
    }

    fn dernier(c: &Connection) -> String {
        lister(c, "fr").unwrap()[0].id.clone()
    }

    fn texte(c: &Connection, sql: &str) -> String {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn une_propriete_revient_avec_sa_cascade_et_ses_fichiers() {
        let (d, c) = base();
        let avant = lignes(&c);
        propriete::supprimer(&c, "p").unwrap();
        assert_eq!(lignes(&c), [0, 0, 0, 1, 0, 0, 0, 0]);
        assert!(d.path().join("documents/f.pdf").exists());
        restaurer(&c, &dernier(&c)).unwrap();
        assert_eq!(lignes(&c), avant);
        assert!(lister(&c, "fr").unwrap().is_empty());
    }

    #[test]
    fn un_composant_retrouve_le_lien_de_ses_realisations() {
        let (_d, c) = base();
        let avant = lignes(&c);
        crate::composant::supprimer(&c, "c").unwrap();
        assert_eq!(lister(&c, "en").unwrap()[0].genre, "composant");
        assert!(lister(&c, "en").unwrap()[0].titre.is_some());
        restaurer(&c, &dernier(&c)).unwrap();
        assert_eq!(lignes(&c), avant);
        assert_eq!(texte(&c, "SELECT occurrence_id FROM realisation"), "o");
    }

    #[test]
    fn un_enfant_ne_revient_pas_sans_son_parent() {
        let (_d, c) = base();
        crate::document::supprimer(&c, "d").unwrap();
        let document = dernier(&c);
        propriete::supprimer(&c, "p").unwrap();
        let e = restaurer(&c, &document).unwrap_err();
        assert!(e.contains("parent"), "{e}");
        assert_eq!(lister(&c, "fr").unwrap().len(), 2);
        restaurer(&c, &dernier(&c)).unwrap();
        restaurer(&c, &document).unwrap();
    }

    #[test]
    fn une_intervention_supprimee_revient_et_l_echeance_suit() {
        let (_d, c) = base();
        let avant = lignes(&c);
        let echeance = "SELECT echeance FROM occurrence WHERE id='o2'";
        // Échéance recalculée depuis la création : elle prend la date de l'occurrence supprimée.
        c.execute("UPDATE propriete SET created_at='2026-01-01'", [])
            .unwrap();
        realisation::supprimer(&c, "r").unwrap();
        assert_eq!(texte(&c, echeance), "2026-02-01");
        restaurer(&c, &dernier(&c)).unwrap();
        assert_eq!(lignes(&c), avant);
        assert_eq!(texte(&c, echeance), "2026-03-05");
    }

    #[test]
    fn une_garantie_et_une_rubrique_videes_reviennent() {
        let (_d, c) = base();
        c.execute_batch(
            "INSERT INTO composant_garantie (composant_id, fin, updated_at) VALUES ('c','2030-01-01','t');
             INSERT INTO propriete_info (propriete_id, rubrique, detail, created_at, updated_at)
               VALUES ('p','toiture','bardeaux','t','t');",
        )
        .unwrap();
        for (genre, id) in [("garantie", "c"), ("info", "p/toiture")] {
            assert!(garder(&c, genre, id).unwrap());
        }
        c.execute_batch("DELETE FROM composant_garantie; DELETE FROM propriete_info;")
            .unwrap();
        for e in lister(&c, "fr").unwrap() {
            restaurer(&c, &e.id).unwrap();
        }
        assert_eq!(
            texte(&c, "SELECT fin FROM composant_garantie"),
            "2030-01-01"
        );
        assert_eq!(texte(&c, "SELECT detail FROM propriete_info"), "bardeaux");
    }

    #[test]
    fn vider_efface_les_fichiers_devenus_orphelins_seulement() {
        let (d, c) = base();
        c.execute_batch(
            "INSERT INTO composant_document VALUES ('d2','c','copie.pdf','documents/f.pdf','x',1,'t');",
        )
        .unwrap();
        crate::document::supprimer(&c, "d").unwrap();
        vider(&c).unwrap();
        assert!(d.path().join("documents/f.pdf").exists());
        crate::document::supprimer(&c, "d2").unwrap();
        vider(&c).unwrap();
        assert!(!d.path().join("documents/f.pdf").exists());
        assert!(lister(&c, "fr").unwrap().is_empty());
    }
}
