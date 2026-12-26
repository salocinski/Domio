//! Photos et commentaires horodatés d'une intervention (DOM-040), consultables depuis l'historique.
//! Rattachés à l'occurrence : la réalisation créée à la clôture (DOM-039) garde le même `occurrence_id`.
//! shortcut: tables non exportées dans l'archive .domio (archive.rs inchangé) : à ajouter à TABLES et au traitement
//! des blobs avant de compter sur la sauvegarde pour ces photos/commentaires ; une restauration les efface.
//! shortcut: pas de modification ni de suppression d'un commentaire ou d'une photo ; ajouter si le besoin apparaît.

use crate::composant::{erreur_base, nouvel_id};
use crate::document::{Copie, copier};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const EXTENSIONS_PHOTO: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
const COMMENTAIRE_MAX: usize = 2000;
const PAR_OCCURRENCE: i64 = 50;
const MAJ: &str = "strftime('%Y-%m-%dT%H:%M:%SZ','now')";

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Commentaire {
    pub id: String,
    pub texte: String,
    pub created_at: String,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    pub id: String,
    pub nom: String,
    pub taille: i64,
    pub created_at: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Suivi {
    pub commentaires: Vec<Commentaire>,
    pub photos: Vec<Photo>,
}

/// Réalisation de l'historique ; `occurrence_id` absent pour une réalisation saisie hors planning.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Historique {
    pub id: String,
    pub occurrence_id: Option<String>,
    pub propriete_id: String,
    pub tache_id: Option<String>,
    pub propriete: String,
    pub titre: Option<String>,
    pub realisee_le: String,
    pub duree_min: Option<i64>,
    pub cout_cents: Option<i64>,
    pub commentaire: Option<String>,
}

fn exige_occurrence(c: &Connection, id: &str) -> Result<(), String> {
    let ok: bool = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM occurrence WHERE id = ?1)",
            [id],
            |r| r.get(0),
        )
        .map_err(erreur_base)?;
    if ok {
        Ok(())
    } else {
        Err("Occurrence introuvable.".into())
    }
}

fn compter(c: &Connection, table: &str, occurrence_id: &str) -> Result<i64, String> {
    c.query_row(
        &format!("SELECT count(*) FROM {table} WHERE occurrence_id = ?1"),
        [occurrence_id],
        |r| r.get(0),
    )
    .map_err(erreur_base)
}

fn horodatage(c: &Connection) -> Result<String, String> {
    c.query_row(&format!("SELECT {MAJ}"), [], |r| r.get(0))
        .map_err(erreur_base)
}

/// Ajoute un commentaire horodaté (texte rogné, non vide, 2000 caractères au plus).
pub fn commenter(c: &Connection, occurrence_id: &str, texte: &str) -> Result<Commentaire, String> {
    let texte = texte.trim();
    if texte.is_empty() {
        return Err("Commentaire vide.".into());
    }
    if texte.chars().count() > COMMENTAIRE_MAX {
        return Err("Commentaire trop long (2000 caractères maximum).".into());
    }
    exige_occurrence(c, occurrence_id)?;
    if compter(c, "intervention_commentaire", occurrence_id)? >= PAR_OCCURRENCE * 4 {
        return Err("Limite atteinte : 200 commentaires par intervention.".into());
    }
    let k = Commentaire {
        id: nouvel_id()?,
        texte: texte.into(),
        created_at: horodatage(c)?,
    };
    c.execute(
        "INSERT INTO intervention_commentaire (id, occurrence_id, texte, created_at) VALUES (?1,?2,?3,?4)",
        params![k.id, occurrence_id, k.texte, k.created_at],
    )
    .map_err(erreur_base)?;
    Ok(k)
}

/// Copie la photo choisie dans le dossier de données (type, taille et volume contrôlés) et la rattache.
pub fn ajouter_photo(c: &Connection, occurrence_id: &str, source: &Path) -> Result<Photo, String> {
    exige_occurrence(c, occurrence_id)?;
    if compter(c, "intervention_photo", occurrence_id)? >= PAR_OCCURRENCE {
        return Err("Limite atteinte : 50 photos par intervention.".into());
    }
    let Copie {
        nom,
        chemin,
        sha256,
        taille,
    } = copier(c, source, "photos", &EXTENSIONS_PHOTO)?;
    let p = Photo {
        id: nouvel_id()?,
        nom,
        taille,
        created_at: horodatage(c)?,
    };
    c.execute(
        "INSERT INTO intervention_photo (id, occurrence_id, nom, chemin, sha256, taille, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![p.id, occurrence_id, p.nom, chemin, sha256, p.taille, p.created_at],
    )
    .map_err(erreur_base)?;
    Ok(p)
}

pub fn supprimer_commentaire(c: &Connection, id: &str) -> Result<(), String> {
    match c
        .execute("DELETE FROM intervention_commentaire WHERE id = ?1", [id])
        .map_err(erreur_base)?
    {
        0 => Err("Commentaire introuvable.".into()),
        _ => Ok(()),
    }
}

/// Retire la photo ; le fichier n'est effacé que si aucune autre photo ne le partage.
pub fn supprimer_photo(c: &Connection, id: &str) -> Result<(), String> {
    let chemin: String = c
        .query_row(
            "DELETE FROM intervention_photo WHERE id = ?1 RETURNING chemin",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(erreur_base)?
        .ok_or("Photo introuvable.")?;
    let reste: i64 = c
        .query_row(
            "SELECT count(*) FROM intervention_photo WHERE chemin = ?1",
            [&chemin],
            |r| r.get(0),
        )
        .map_err(erreur_base)?;
    if reste == 0 && crate::archive::chemin_sur(&chemin) {
        let _ = std::fs::remove_file(crate::document::dossier_donnees(c)?.join(chemin));
    }
    Ok(())
}

/// Chemin absolu de la photo, pour l'ouvrir avec l'application par défaut ; le chemin vient de la base.
pub fn fichier_photo(c: &Connection, id: &str) -> Result<PathBuf, String> {
    let chemin: String = c
        .query_row(
            "SELECT chemin FROM intervention_photo WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(erreur_base)?
        .ok_or("Photo introuvable.")?;
    if !crate::archive::chemin_sur(&chemin) {
        return Err("Photo introuvable.".into());
    }
    let p = crate::document::dossier_donnees(c)?.join(chemin);
    if p.is_file() {
        Ok(p)
    } else {
        Err("Fichier de la photo introuvable sur le disque.".into())
    }
}

/// Commentaires (du plus ancien au plus récent) et photos d'une occurrence.
pub fn lire(c: &Connection, occurrence_id: &str) -> Result<Suivi, String> {
    let mut st = c
        .prepare("SELECT id, texte, created_at FROM intervention_commentaire WHERE occurrence_id = ?1 ORDER BY created_at, id")
        .map_err(erreur_base)?;
    let commentaires = st
        .query_map([occurrence_id], |r| {
            Ok(Commentaire {
                id: r.get(0)?,
                texte: r.get(1)?,
                created_at: r.get(2)?,
            })
        })
        .map_err(erreur_base)?
        .collect::<Result<_, _>>()
        .map_err(erreur_base)?;
    let mut st = c
        .prepare("SELECT id, nom, taille, created_at FROM intervention_photo WHERE occurrence_id = ?1 ORDER BY created_at, id")
        .map_err(erreur_base)?;
    let photos = st
        .query_map([occurrence_id], |r| {
            Ok(Photo {
                id: r.get(0)?,
                nom: r.get(1)?,
                taille: r.get(2)?,
                created_at: r.get(3)?,
            })
        })
        .map_err(erreur_base)?
        .collect::<Result<_, _>>()
        .map_err(erreur_base)?;
    Ok(Suivi {
        commentaires,
        photos,
    })
}

/// Filtres facultatifs de l'historique ; `du`/`au` sont des dates AAAA-MM-JJ incluses.
#[derive(Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Filtre {
    pub propriete_id: Option<String>,
    pub tache_id: Option<String>,
    pub du: Option<String>,
    pub au: Option<String>,
}

fn date_valide(d: &Option<String>) -> Result<(), String> {
    match d.as_deref() {
        None => Ok(()),
        Some(s)
            if s.len() == 10
                && s.bytes().enumerate().all(|(i, b)| {
                    if i == 4 || i == 7 {
                        b == b'-'
                    } else {
                        b.is_ascii_digit()
                    }
                }) =>
        {
            Ok(())
        }
        _ => Err("Date de filtre invalide (AAAA-MM-JJ attendu).".into()),
    }
}

/// Les 100 dernières réalisations filtrées, les plus récentes d'abord ; titre dans la langue demandée sinon l'autre.
pub fn historique(c: &Connection, langue: &str, f: &Filtre) -> Result<Vec<Historique>, String> {
    date_valide(&f.du)?;
    date_valide(&f.au)?;
    let (langue, autre) = match langue {
        "fr" => ("fr", "en"),
        "en" => ("en", "fr"),
        _ => return Err("Langue non prise en charge.".into()),
    };
    let mut st = c
        .prepare(
            "SELECT r.id, r.occurrence_id, r.propriete_id, r.tache_id, p.nom, COALESCE(r.libelle, tr.titre, tx.titre, t.code), r.realisee_le,
                    r.duree_min, r.cout_cents, r.commentaire
             FROM realisation r
             JOIN propriete p ON p.id = r.propriete_id
             LEFT JOIN tache t ON t.id = r.tache_id
             LEFT JOIN tache_traduction tr ON tr.tache_id = t.id AND tr.langue = ?1
             LEFT JOIN tache_traduction tx ON tx.tache_id = t.id AND tx.langue = ?2
             WHERE (?3 IS NULL OR r.propriete_id = ?3) AND (?4 IS NULL OR r.tache_id = ?4)
               AND (?5 IS NULL OR substr(r.realisee_le,1,10) >= ?5) AND (?6 IS NULL OR substr(r.realisee_le,1,10) <= ?6)
             ORDER BY r.realisee_le DESC, r.id LIMIT 100",
        )
        .map_err(erreur_base)?;
    st.query_map(
        params![langue, autre, f.propriete_id, f.tache_id, f.du, f.au],
        |r| {
            Ok(Historique {
                id: r.get(0)?,
                occurrence_id: r.get(1)?,
                propriete_id: r.get(2)?,
                tache_id: r.get(3)?,
                propriete: r.get(4)?,
                titre: r.get(5)?,
                realisee_le: r.get(6)?,
                duree_min: r.get(7)?,
                cout_cents: r.get(8)?,
                commentaire: r.get(9)?,
            })
        },
    )
    .map_err(erreur_base)?
    .collect::<Result<_, _>>()
    .map_err(erreur_base)
}

/// Dépenses d'une année, d'une propriété et d'une catégorie ; `total_cents` est absent si aucun coût n'est saisi.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Depense {
    pub annee: String,
    pub propriete_id: String,
    pub propriete: String,
    pub categorie: Option<String>,
    pub total_cents: Option<i64>,
    pub sans_cout: i64,
}

/// Bilan de toutes les réalisations (DOM-106), sans la limite d'affichage de l'historique.
pub fn depenses(c: &Connection, langue: &str) -> Result<Vec<Depense>, String> {
    if !matches!(langue, "fr" | "en") {
        return Err("Langue non prise en charge.".into());
    }
    let mut st = c
        .prepare(
            "SELECT substr(r.realisee_le,1,4), r.propriete_id, p.nom,
                    CASE ?1 WHEN 'fr' THEN k.libelle_fr ELSE k.libelle_en END,
                    SUM(r.cout_cents), COUNT(*) - COUNT(r.cout_cents)
             FROM realisation r
             JOIN propriete p ON p.id = r.propriete_id
             LEFT JOIN tache t ON t.id = r.tache_id
             LEFT JOIN categorie k ON k.id = t.categorie_id
             GROUP BY 1, 2, 4
             ORDER BY 1 DESC, 3, 4",
        )
        .map_err(erreur_base)?;
    st.query_map([langue], |r| {
        Ok(Depense {
            annee: r.get(0)?,
            propriete_id: r.get(1)?,
            propriete: r.get(2)?,
            categorie: r.get(3)?,
            total_cents: r.get(4)?,
            sans_cout: r.get(5)?,
        })
    })
    .map_err(erreur_base)?
    .collect::<Result<_, _>>()
    .map_err(erreur_base)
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
             INSERT INTO tache_traduction (tache_id, langue, titre, instructions) VALUES ('t1','fr','Nettoyer','i'), ('t1','en','Clean','i');
             INSERT INTO occurrence (id, propriete_id, tache_id, echeance, statut, created_at, updated_at)
               VALUES ('o1','p','t1','2027-01-10','planifiee','t','t');",
        )
        .unwrap();
        (d, c)
    }

    #[test]
    fn depenses_par_annee_propriete_et_categorie() {
        let (_d, c) = base();
        for (id, tache, date, cout) in [
            ("r1", Some("t1"), "2026-01-05", Some(1500)),
            ("r2", Some("t1"), "2026-02-05", None),
            ("r3", None, "2026-03-05", Some(200)),
            ("r4", Some("t1"), "2025-03-05", None),
        ] {
            c.execute(
                "INSERT INTO realisation (id, propriete_id, tache_id, realisee_le, cout_cents, created_at, updated_at)
                 VALUES (?1,'p',?2,?3,?4,'t','t')",
                params![id, tache, date, cout],
            )
            .unwrap();
        }
        let l = depenses(&c, "fr").unwrap();
        let vu: Vec<_> = l
            .iter()
            .map(|d| {
                (
                    d.annee.as_str(),
                    d.categorie.as_deref(),
                    d.total_cents,
                    d.sans_cout,
                )
            })
            .collect();
        assert_eq!(
            vu,
            [
                ("2026", None, Some(200), 0),
                ("2026", Some("k"), Some(1500), 1),
                ("2025", Some("k"), None, 1),
            ]
        );
        assert!(depenses(&c, "de").is_err());
    }

    #[test]
    fn commentaires_horodates_et_valides() {
        let (_d, c) = base();
        let k = commenter(&c, "o1", "  Joint remplacé  ").unwrap();
        assert_eq!(k.texte, "Joint remplacé");
        assert!(k.created_at.ends_with('Z') && k.created_at.len() == 20);
        commenter(&c, "o1", "Deuxième").unwrap();
        assert_eq!(lire(&c, "o1").unwrap().commentaires.len(), 2);
        for mauvais in ["   ".to_string(), "x".repeat(2001)] {
            assert!(commenter(&c, "o1", &mauvais).is_err());
        }
        assert!(commenter(&c, "absente", "x").is_err());
        assert_eq!(lire(&c, "o1").unwrap().commentaires.len(), 2);
    }

    #[test]
    fn photo_copiee_localement_et_filtree() {
        let (d, c) = base();
        let src = d.path().join("vue.JPG");
        std::fs::write(&src, b"octets-photo").unwrap();
        let p = ajouter_photo(&c, "o1", &src).unwrap();
        assert_eq!((p.nom.as_str(), p.taille), ("vue.JPG", 12));
        let f = fichier_photo(&c, &p.id).unwrap();
        assert!(f.starts_with(d.path().join("photos")));
        assert_eq!(std::fs::read(f).unwrap(), b"octets-photo");
        assert_eq!(lire(&c, "o1").unwrap().photos.len(), 1);
        let exe = d.path().join("virus.exe");
        std::fs::write(&exe, b"x").unwrap();
        assert!(ajouter_photo(&c, "o1", &exe).is_err());
        assert!(ajouter_photo(&c, "absente", &src).is_err());
        assert!(fichier_photo(&c, "absente").is_err());
        assert_eq!(lire(&c, "o1").unwrap().photos.len(), 1);
    }

    #[test]
    fn supprime_un_commentaire_et_une_photo_avec_son_fichier() {
        let (d, c) = base();
        let k = commenter(&c, "o1", "à retirer").unwrap();
        let src = d.path().join("vue.png");
        std::fs::write(&src, b"png").unwrap();
        let p = ajouter_photo(&c, "o1", &src).unwrap();
        let jumelle = ajouter_photo(&c, "o1", &src).unwrap();
        let fichier = fichier_photo(&c, &p.id).unwrap();
        supprimer_commentaire(&c, &k.id).unwrap();
        supprimer_photo(&c, &p.id).unwrap();
        assert!(fichier.is_file(), "fichier encore partagé");
        supprimer_photo(&c, &jumelle.id).unwrap();
        assert!(!fichier.exists());
        let s = lire(&c, "o1").unwrap();
        assert!(s.commentaires.is_empty() && s.photos.is_empty());
        assert!(supprimer_commentaire(&c, &k.id).is_err());
        assert!(supprimer_photo(&c, &p.id).is_err());
    }

    #[test]
    fn les_ecritures_hors_connexion_survivent_a_la_fermeture() {
        // DOM-047 : tout est validé dans la base locale avant toute autre étape ; rouverte, elle contient tout.
        let (d, c) = base();
        let src = d.path().join("vue.png");
        std::fs::write(&src, b"png").unwrap();
        crate::intervention::demarrer(&c, "o1").unwrap();
        crate::moteur_report::modifier_echeance(&c, "o1", "2027-02-01").unwrap();
        commenter(&c, "o1", "noté sans réseau").unwrap();
        ajouter_photo(&c, "o1", &src).unwrap();
        drop(c);
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        let s = lire(&c, "o1").unwrap();
        assert_eq!((s.commentaires.len(), s.photos.len()), (1, 1));
        assert_eq!(crate::intervention::lister(&c, "fr").unwrap().len(), 1);
        let e: String = c
            .query_row("SELECT echeance FROM occurrence WHERE id='o1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(e, "2027-02-01");
        assert!(fichier_photo(&c, &s.photos[0].id).unwrap().is_file());
    }

    #[test]
    fn historique_garde_le_suivi_apres_cloture() {
        let (_d, c) = base();
        let iv = crate::intervention::demarrer(&c, "o1").unwrap();
        commenter(&c, "o1", "en cours").unwrap();
        let s = crate::intervention::Saisie {
            realisee_le: "2026-01-05".into(),
            ..Default::default()
        };
        crate::intervention::terminer(&c, &iv, &s).unwrap();
        let h = historique(&c, "fr", &Filtre::default()).unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!(
            (h[0].titre.as_deref(), h[0].propriete.as_str()),
            (Some("Nettoyer"), "Maison")
        );
        let occ = h[0].occurrence_id.as_deref().unwrap();
        assert_eq!(lire(&c, occ).unwrap().commentaires[0].texte, "en cours");
        assert_eq!(
            historique(&c, "en", &Filtre::default()).unwrap()[0]
                .titre
                .as_deref(),
            Some("Clean")
        );
        assert!(historique(&c, "de", &Filtre::default()).is_err());
    }

    #[test]
    fn historique_filtre_par_propriete_tache_et_dates() {
        let (_d, c) = base();
        c.execute_batch(
            "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p2','Studio','appartement','t','t');
             INSERT INTO realisation (id, propriete_id, tache_id, realisee_le, cout_cents, created_at, updated_at)
               VALUES ('r1','p','t1','2026-01-05',1500,'t','t'), ('r2','p2',NULL,'2026-03-10',NULL,'t','t');",
        )
        .unwrap();
        let tous = historique(&c, "fr", &Filtre::default()).unwrap();
        assert_eq!(
            tous.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(),
            ["r2", "r1"]
        );
        assert_eq!(tous[1].cout_cents, Some(1500));
        let par = |f: Filtre| historique(&c, "fr", &f).unwrap().len();
        assert_eq!(
            par(Filtre {
                propriete_id: Some("p2".into()),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            par(Filtre {
                tache_id: Some("t1".into()),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            par(Filtre {
                du: Some("2026-02-01".into()),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            par(Filtre {
                au: Some("2026-01-05".into()),
                ..Default::default()
            }),
            1
        );
        assert!(
            historique(
                &c,
                "fr",
                &Filtre {
                    du: Some("hier".into()),
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
}
