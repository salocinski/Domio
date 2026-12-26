//! Tâches personnelles (DOM-115) : des lignes de `tache` propres à une propriété, qui empruntent ensuite
//! le moteur, le planificateur, les rappels et l'historique des fiches du catalogue.
//! Modification et suppression (DOM-122) : réservées aux tâches personnelles, la suppression passe par la corbeille.

use crate::composant::nouvel_id;
use crate::moteur_filtre::echeance_suivante;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

const TITRE_MAX: usize = 200;
const FREQUENCE_MAX: i64 = 999;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saisie {
    pub propriete_id: String,
    pub titre: String,
    pub categorie_id: String,
    pub frequence_valeur: i64,
    pub frequence_unite: String,
    pub saison: Option<String>,
}

#[derive(Serialize)]
pub struct Categorie {
    pub id: String,
    pub libelle: String,
}

pub fn categories(c: &Connection, langue: &str) -> Result<Vec<Categorie>, String> {
    let erreur = |_| "Lecture des catégories impossible.".to_string();
    let mut st = c
        .prepare(
            "SELECT id, CASE ?1 WHEN 'en' THEN libelle_en ELSE libelle_fr END
             FROM categorie ORDER BY ordre, id",
        )
        .map_err(erreur)?;
    st.query_map([langue], |r| {
        Ok(Categorie {
            id: r.get(0)?,
            libelle: r.get(1)?,
        })
    })
    .map_err(erreur)?
    .collect::<Result<_, _>>()
    .map_err(erreur)
}

/// Première échéance (AAAA-MM-JJ). Sans saison : aujourd'hui + fréquence. Avec saison : aujourd'hui si elle est
/// en cours, sinon le 1er jour de la prochaine (saisons du planificateur : mars, juin, septembre, décembre).
/// shortcut: les échéances suivantes suivent la seule fréquence, comme au catalogue ; une fréquence courte
/// peut donc sortir de la saison. Borner la génération à la saison si le besoin apparaît.
fn premiere_echeance(c: &Connection, s: &Saisie, aujourdhui: &str) -> rusqlite::Result<String> {
    let debut: Option<u32> = match s.saison.as_deref() {
        Some("printemps") => Some(3),
        Some("ete") => Some(6),
        Some("automne") => Some(9),
        Some("hiver") => Some(12),
        _ => None,
    };
    let Some(debut) = debut else {
        let (n, unite) = match s.frequence_unite.as_str() {
            "jour" => (s.frequence_valeur, "days"),
            "semaine" => (s.frequence_valeur * 7, "days"),
            "mois" => (s.frequence_valeur, "months"),
            _ => (s.frequence_valeur, "years"),
        };
        return c.query_row(
            "SELECT date(?1, ?2)",
            [aujourdhui, &format!("+{n} {unite}")],
            |r| r.get(0),
        );
    };
    let (annee, mois): (i32, u32) = c.query_row(
        "SELECT CAST(strftime('%Y', ?1) AS INTEGER), CAST(strftime('%m', ?1) AS INTEGER)",
        [aujourdhui],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if (mois + 12 - debut) % 12 < 3 {
        return Ok(aujourdhui.to_string());
    }
    let annee = if debut > mois { annee } else { annee + 1 };
    Ok(format!("{annee:04}-{debut:02}-01"))
}

/// Crée la tâche et sa première occurrence, en une transaction. Retourne l'identifiant de la tâche.
pub fn creer(c: &Connection, s: &Saisie) -> Result<String, String> {
    let aujourdhui: String = c
        .query_row("SELECT date('now','localtime')", [], |r| r.get(0))
        .map_err(|_| "Enregistrement de la tâche impossible.".to_string())?;
    creer_le(c, s, &aujourdhui)
}

/// Contrôle la saisie (propriété et catégorie comprises) ; retourne le titre nettoyé.
fn valider<'a>(c: &Connection, s: &'a Saisie) -> Result<&'a str, String> {
    let titre = s.titre.trim();
    if titre.is_empty() || titre.chars().count() > TITRE_MAX {
        return Err("Titre obligatoire (200 caractères maximum).".into());
    }
    if !(1..=FREQUENCE_MAX).contains(&s.frequence_valeur)
        || !["jour", "semaine", "mois", "annee"].contains(&s.frequence_unite.as_str())
    {
        return Err("Fréquence invalide (1 à 999 jours, semaines, mois ou années).".into());
    }
    if s.saison
        .as_deref()
        .is_some_and(|v| !["printemps", "ete", "automne", "hiver"].contains(&v))
    {
        return Err("Saison inconnue.".into());
    }
    let erreur = |_| "Enregistrement de la tâche impossible.".to_string();
    let existe = |sql: &str, id: &str| -> Result<bool, String> {
        c.query_row(sql, [id], |r| r.get(0)).map_err(erreur)
    };
    if !existe(
        "SELECT EXISTS(SELECT 1 FROM propriete WHERE id = ?1)",
        &s.propriete_id,
    )? {
        return Err("Propriété introuvable.".into());
    }
    if !existe(
        "SELECT EXISTS(SELECT 1 FROM categorie WHERE id = ?1)",
        &s.categorie_id,
    )? {
        return Err("Catégorie inconnue.".into());
    }
    Ok(titre)
}

fn creer_le(c: &Connection, s: &Saisie, aujourdhui: &str) -> Result<String, String> {
    let titre = valider(c, s)?;
    let erreur = |_| "Enregistrement de la tâche impossible.".to_string();
    // Préfixe réservé : aucun identifiant ni code du catalogue ne peut entrer en collision.
    let id = format!("perso-{}", nouvel_id()?);
    let tx = c.unchecked_transaction().map_err(erreur)?;
    tx.execute(
        "INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, saison, niveau,
             competence, applicabilite, responsabilite, propriete_id)
         VALUES (?1, ?1, ?2, ?3, ?4, ?5, 'recommandee', 'debutant', '{\"toutes_maisons\":true}', 'privative', ?6)",
        params![
            id,
            s.categorie_id,
            s.frequence_valeur,
            s.frequence_unite,
            s.saison,
            s.propriete_id
        ],
    )
    .map_err(erreur)?;
    // Le titre saisi vaut dans les deux langues (les rappels lisent la traduction FR).
    tx.execute(
        "INSERT INTO tache_traduction (tache_id, langue, titre, instructions)
         VALUES (?1, 'fr', ?2, ''), (?1, 'en', ?2, '')",
        [id.as_str(), titre],
    )
    .map_err(erreur)?;
    let echeance = premiere_echeance(&tx, s, aujourdhui).map_err(erreur)?;
    tx.execute(
        "INSERT INTO occurrence (id, propriete_id, tache_id, echeance, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%SZ','now'), strftime('%Y-%m-%dT%H:%M:%SZ','now'))",
        params![nouvel_id()?, s.propriete_id, id, echeance],
    )
    .map_err(erreur)?;
    tx.commit().map_err(erreur)?;
    Ok(id)
}

const INTROUVABLE: &str = "Tâche personnelle introuvable.";

/// Valeurs actuelles d'une tâche personnelle ; la fréquence est celle appliquée. Le catalogue est refusé.
pub fn lire(c: &Connection, tache_id: &str) -> Result<Saisie, String> {
    c.query_row(
        "SELECT t.propriete_id,
             (SELECT titre FROM tache_traduction WHERE tache_id = t.id AND langue = 'fr'),
             t.categorie_id, f.frequence_valeur, f.frequence_unite, t.saison
         FROM tache t JOIN tache_frequence_effective f ON f.id = t.id AND f.propriete_id = t.propriete_id
         WHERE t.id = ?1",
        [tache_id],
        |r| {
            Ok(Saisie {
                propriete_id: r.get(0)?,
                titre: r.get(1)?,
                categorie_id: r.get(2)?,
                frequence_valeur: r.get(3)?,
                frequence_unite: r.get(4)?,
                saison: r.get(5)?,
            })
        },
    )
    .optional()
    .map_err(|_| "Lecture de la tâche impossible.".to_string())?
    .ok_or_else(|| INTROUVABLE.to_string())
}

/// Renomme et modifie une tâche personnelle. Si la saison ou la fréquence change, seules les échéances à
/// venir « à faire » sont recalculées (comme DOM-116) : retards, dates choisies et historique ne bougent pas.
pub fn modifier(c: &Connection, tache_id: &str, s: &Saisie) -> Result<(), String> {
    let aujourdhui: String = c
        .query_row("SELECT date('now','localtime')", [], |r| r.get(0))
        .map_err(|_| "Enregistrement de la tâche impossible.".to_string())?;
    modifier_le(c, tache_id, s, &aujourdhui)
}

fn modifier_le(c: &Connection, tache_id: &str, s: &Saisie, aujourdhui: &str) -> Result<(), String> {
    let titre = valider(c, s)?;
    let erreur = |_| "Enregistrement de la tâche impossible.".to_string();
    let tx = c.unchecked_transaction().map_err(erreur)?;
    let avant = lire(&tx, tache_id)?;
    if avant.propriete_id != s.propriete_id {
        return Err(INTROUVABLE.into());
    }
    tx.execute(
        "UPDATE tache SET categorie_id = ?2, frequence_valeur = ?3, frequence_unite = ?4, saison = ?5
         WHERE id = ?1",
        params![
            tache_id,
            s.categorie_id,
            s.frequence_valeur,
            s.frequence_unite,
            s.saison
        ],
    )
    .map_err(erreur)?;
    // La fréquence saisie devient celle de la tâche : le réglage de DOM-116 n'a plus lieu d'être.
    tx.execute(
        "DELETE FROM frequence_personnalisee WHERE tache_id = ?1",
        [tache_id],
    )
    .map_err(erreur)?;
    tx.execute(
        "UPDATE tache_traduction SET titre = ?2 WHERE tache_id = ?1",
        [tache_id, titre],
    )
    .map_err(erreur)?;

    let saison_changee = avant.saison != s.saison;
    let frequence_changee = (avant.frequence_valeur, &avant.frequence_unite)
        != (s.frequence_valeur, &s.frequence_unite);
    if saison_changee || frequence_changee {
        let jamais_faite: bool = tx
            .query_row(
                "SELECT NOT EXISTS(SELECT 1 FROM realisation WHERE tache_id = ?1)",
                [tache_id],
                |r| r.get(0),
            )
            .map_err(erreur)?;
        // Une tâche saisonnière jamais réalisée reste calée sur sa saison.
        let echeance = if saison_changee || (s.saison.is_some() && jamais_faite) {
            premiere_echeance(&tx, s, aujourdhui).map_err(erreur)?
        } else {
            echeance_suivante(&tx, &s.propriete_id, tache_id)?.max(aujourdhui.to_string())
        };
        // OR IGNORE : une occurrence déjà à cette date (index unique) reste telle quelle.
        tx.execute(
            "UPDATE OR IGNORE occurrence SET echeance = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
             WHERE tache_id = ?1 AND statut = 'a_faire' AND echeance >= ?3",
            [tache_id, &echeance, aujourdhui],
        )
        .map_err(erreur)?;
    }
    tx.commit().map_err(erreur)
}

/// Met la tâche, ses échéances et son historique à la corbeille (DOM-119) puis les supprime.
pub fn supprimer(c: &Connection, tache_id: &str) -> Result<(), String> {
    let erreur = |_| "Suppression de la tâche impossible.".to_string();
    let tx = c.unchecked_transaction().map_err(erreur)?;
    // `garder` ne trouve que les tâches personnelles : une fiche du catalogue est refusée ici.
    if !crate::corbeille::garder(&tx, "tache", tache_id)? {
        return Err(INTROUVABLE.into());
    }
    // Ces deux tables n'ont pas de cascade depuis `tache` ; le reste suit.
    for sql in [
        "DELETE FROM realisation WHERE tache_id = ?1",
        "DELETE FROM occurrence WHERE tache_id = ?1",
        "DELETE FROM tache WHERE id = ?1",
    ] {
        tx.execute(sql, [tache_id]).map_err(erreur)?;
    }
    tx.commit().map_err(erreur)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalogue, corbeille, db, guide, moteur_filtre, planificateur, realisation};

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let mut c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        catalogue::importer_embarque(&mut c).unwrap();
        c.execute_batch(
            "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at)
             VALUES ('p','M','maison','2020-01-01','t'), ('q','N','maison','2020-01-01','t');",
        )
        .unwrap();
        (d, c)
    }

    fn saisie(c: &Connection) -> Saisie {
        Saisie {
            propriete_id: "p".into(),
            titre: "  Nettoyer le spa ".into(),
            categorie_id: categories(c, "fr").unwrap()[0].id.clone(),
            frequence_valeur: 2,
            frequence_unite: "semaine".into(),
            saison: None,
        }
    }

    fn nombre(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn suit_le_meme_moteur_pour_sa_seule_propriete_et_survit_au_reimport() {
        let (_d, mut c) = base();
        let id = creer_le(&c, &saisie(&c), "2027-01-10").unwrap();
        let vue = planificateur::lister(&c, "p", "en").unwrap();
        assert_eq!(
            (vue[0].titre.as_str(), vue[0].echeance.as_str()),
            ("Nettoyer le spa", "2027-01-24")
        );
        assert!(planificateur::lister(&c, "q", "fr").unwrap().is_empty());
        let a_la_tache = |c: &Connection, p: &str| {
            moteur_filtre::pertinentes(c, p)
                .unwrap()
                .iter()
                .any(|a| a.tache_id == id)
        };
        assert!(a_la_tache(&c, "p") && !a_la_tache(&c, "q"));
        assert!(guide::lister(&c, "fr").unwrap().iter().all(|g| g.id != id));
        assert!(guide::lire(&c, &id, "fr").is_err());

        // Historique : la réalisation replanifie à « réalisée le + fréquence ».
        let fait = |propriete: &str| realisation::Saisie {
            propriete_id: propriete.into(),
            tache_id: Some(id.clone()),
            libelle: None,
            realisee_le: "2026-01-01".into(),
            duree_min: None,
            cout_cents: None,
            commentaire: None,
        };
        assert!(realisation::creer(&c, &fait("q")).is_err());
        realisation::creer(&c, &fait("p")).unwrap();
        assert_eq!(
            planificateur::lister(&c, "p", "fr").unwrap()[0].echeance,
            "2026-01-15"
        );

        // Réimport d'un catalogue plus récent : la tâche personnelle reste intacte.
        c.execute_batch("UPDATE meta SET valeur = '0' WHERE cle = 'catalogue_version'")
            .unwrap();
        catalogue::importer_embarque(&mut c).unwrap();
        assert_eq!(
            nombre(
                &c,
                "SELECT count(*) FROM tache WHERE propriete_id = 'p' AND retiree = 0 AND frequence_valeur = 2"
            ),
            1
        );

        // La suppression de la propriété emporte la tâche, ses textes et ses occurrences.
        c.execute("DELETE FROM propriete WHERE id = 'p'", [])
            .unwrap();
        assert_eq!(
            nombre(&c, "SELECT count(*) FROM tache WHERE id LIKE 'perso-%'"),
            0
        );
        assert_eq!(
            nombre(
                &c,
                "SELECT count(*) FROM tache_traduction WHERE tache_id LIKE 'perso-%'"
            ),
            0
        );
    }

    fn echeance(c: &Connection) -> String {
        c.query_row(
            "SELECT echeance FROM occurrence WHERE tache_id LIKE 'perso-%' AND statut <> 'terminee'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn modifier_renomme_et_recalcule_les_echeances_a_venir() {
        let (_d, mut c) = base();
        let id = creer_le(&c, &saisie(&c), "2090-01-10").unwrap();
        c.execute(
            "INSERT INTO frequence_personnalisee VALUES ('p', ?1, 9, 'mois', 't')",
            [&id],
        )
        .unwrap();
        assert_eq!(lire(&c, &id).unwrap().frequence_valeur, 9);
        let autre = categories(&c, "fr").unwrap()[1].id.clone();
        let mut s = Saisie {
            titre: " Vidanger le spa ".into(),
            categorie_id: autre.clone(),
            saison: Some("ete".into()),
            ..saisie(&c)
        };
        modifier_le(&c, &id, &s, "2090-01-10").unwrap();
        let apres = lire(&c, &id).unwrap();
        assert_eq!(
            (apres.titre, apres.categorie_id, apres.frequence_valeur),
            ("Vidanger le spa".to_string(), autre, 2)
        );
        assert_eq!(
            planificateur::lister(&c, "p", "en").unwrap()[0].titre,
            "Vidanger le spa"
        );
        assert_eq!(echeance(&c), "2090-06-01");
        // Une date choisie à la main ne bouge pas quand seul le titre change.
        c.execute("UPDATE occurrence SET echeance = '2090-07-07'", [])
            .unwrap();
        s.titre = "Spa".into();
        modifier_le(&c, &id, &s, "2090-01-10").unwrap();
        assert_eq!(echeance(&c), "2090-07-07");
        // Le réimport du catalogue au démarrage n'écrase rien.
        c.execute_batch("UPDATE meta SET valeur = '0' WHERE cle = 'catalogue_version'")
            .unwrap();
        catalogue::importer_embarque(&mut c).unwrap();
        assert_eq!(lire(&c, &id).unwrap().titre, "Spa");
    }

    #[test]
    fn supprimer_puis_restaurer_rend_la_tache_ses_echeances_et_son_historique() {
        let (_d, c) = base();
        let id = creer_le(&c, &saisie(&c), "2026-01-01").unwrap();
        realisation::creer(
            &c,
            &realisation::Saisie {
                propriete_id: "p".into(),
                tache_id: Some(id.clone()),
                libelle: None,
                realisee_le: "2026-01-01".into(),
                duree_min: None,
                cout_cents: None,
                commentaire: None,
            },
        )
        .unwrap();
        c.execute(
            "INSERT INTO frequence_personnalisee VALUES ('p', ?1, 9, 'mois', 't')",
            [&id],
        )
        .unwrap();
        c.execute("INSERT INTO tache_masquee VALUES ('p', ?1, 't')", [&id])
            .unwrap();
        let etat = |c: &Connection| {
            [
                "tache WHERE propriete_id IS NOT NULL",
                "tache_traduction WHERE tache_id LIKE 'perso-%'",
                "occurrence",
                "realisation",
                "frequence_personnalisee",
                "tache_masquee",
            ]
            .map(|t| nombre(c, &format!("SELECT count(*) FROM {t}")))
        };
        let dates = |c: &Connection| -> String {
            c.query_row(
                "SELECT group_concat(echeance || statut, ',') FROM
                     (SELECT echeance, statut FROM occurrence ORDER BY echeance)",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };
        let (avant, dates_avant) = (etat(&c), dates(&c));
        supprimer(&c, &id).unwrap();
        assert_eq!(etat(&c), [0; 6]);
        let entree = &corbeille::lister(&c, "en").unwrap()[0];
        assert_eq!(
            (entree.genre.as_str(), entree.titre.as_deref()),
            ("tache", Some("Nettoyer le spa"))
        );
        corbeille::restaurer(&c, &entree.id).unwrap();
        assert_eq!((etat(&c), dates(&c)), (avant, dates_avant));
    }

    #[test]
    fn une_tache_du_catalogue_ne_se_modifie_ni_ne_se_supprime() {
        let (_d, c) = base();
        let id: String = c
            .query_row("SELECT id FROM tache ORDER BY id LIMIT 1", [], |r| r.get(0))
            .unwrap();
        let avant = nombre(&c, "SELECT count(*) FROM tache");
        assert!(lire(&c, &id).is_err());
        assert!(modifier(&c, &id, &saisie(&c)).is_err());
        assert!(supprimer(&c, &id).is_err());
        assert_eq!(nombre(&c, "SELECT count(*) FROM tache"), avant);
        assert!(corbeille::lister(&c, "fr").unwrap().is_empty());
        // Ni par une autre propriété, ni avec une saisie invalide.
        let perso = creer(&c, &saisie(&c)).unwrap();
        for s in [
            Saisie {
                propriete_id: "q".into(),
                ..saisie(&c)
            },
            Saisie {
                titre: " ".into(),
                ..saisie(&c)
            },
        ] {
            assert!(modifier(&c, &perso, &s).is_err());
        }
        assert_eq!(lire(&c, &perso).unwrap().titre, "Nettoyer le spa");
    }

    #[test]
    fn la_saison_fixe_la_premiere_echeance() {
        let (_d, c) = base();
        for (saison, jour, attendu) in [
            ("ete", "2027-01-10", "2027-06-01"),
            ("ete", "2027-07-15", "2027-07-15"),
            ("ete", "2027-09-01", "2028-06-01"),
            ("hiver", "2027-02-28", "2027-02-28"),
            ("hiver", "2027-05-01", "2027-12-01"),
        ] {
            let s = Saisie {
                saison: Some(saison.into()),
                ..saisie(&c)
            };
            assert_eq!(premiere_echeance(&c, &s, jour).unwrap(), attendu);
        }
    }

    #[test]
    fn les_saisies_invalides_sont_refusees_sans_rien_ecrire() {
        let (_d, c) = base();
        let cas: [fn(&mut Saisie); 8] = [
            |s| s.titre = "   ".into(),
            |s| s.titre = "a".repeat(201),
            |s| s.frequence_valeur = 0,
            |s| s.frequence_valeur = 1000,
            |s| s.frequence_unite = "heure".into(),
            |s| s.saison = Some("mousson".into()),
            |s| s.propriete_id = "absente".into(),
            |s| s.categorie_id = "absente".into(),
        ];
        for modifier in cas {
            let mut s = saisie(&c);
            modifier(&mut s);
            assert!(creer(&c, &s).is_err());
        }
        assert_eq!(
            nombre(
                &c,
                "SELECT count(*) FROM tache WHERE propriete_id IS NOT NULL"
            ),
            0
        );
    }
}
