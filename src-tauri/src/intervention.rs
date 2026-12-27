//! Interventions (DOM-038) : démarrer depuis une occurrence planifiée, consulter les instructions de la
//! fiche du catalogue, interrompre puis reprendre.
//! Clôture (DOM-039) : `terminer` crée la réalisation (date effective, durée, coûts), termine l'occurrence et
//! retire l'intervention, en une transaction.
//! Clôture (DOM-042) : la prochaine occurrence est recalculée depuis la date effective selon la fréquence de la
//! tâche ; l'ancienne reste en historique (statut `terminee`) et aucune occurrence ouverte n'est dupliquée.

use crate::composant::nouvel_id;
use crate::moteur_report::date_valide;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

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

/// Saisie de clôture ; durée en minutes, coûts en centimes. Tout est revalidé côté Rust.
#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Saisie {
    /// Date effective AAAA-MM-JJ (pas dans le futur).
    pub realisee_le: String,
    pub duree_min: Option<i64>,
    /// Coût total (matériel et prestation compris).
    pub cout_cents: Option<i64>,
    pub commentaire: Option<String>,
}

const VALEUR_MAX: i64 = 100_000_000;

/// Termine l'intervention : enregistre la réalisation indépendante et clôt l'occurrence. Retourne l'id de la réalisation.
pub fn terminer(c: &Connection, id: &str, s: &Saisie) -> Result<String, String> {
    let tx = c
        .unchecked_transaction()
        .map_err(|_| "Enregistrement impossible.".to_string())?;
    let rid = terminer_dans(&tx, id, s)?;
    tx.commit()
        .map_err(|_| "Enregistrement de la réalisation impossible.".to_string())?;
    Ok(rid)
}

/// `terminer` sans transaction propre : l'appelant doit en avoir ouvert une (DOM-109).
pub(crate) fn terminer_dans(c: &Connection, id: &str, s: &Saisie) -> Result<String, String> {
    if !date_valide(c, &s.realisee_le) {
        return Err("Date effective invalide (AAAA-MM-JJ attendu).".into());
    }
    let futur: bool = c
        .query_row(
            "SELECT ?1 > date('now','localtime')",
            [&s.realisee_le],
            |r| r.get(0),
        )
        .map_err(|_| "Lecture de la date impossible.".to_string())?;
    if futur {
        return Err("La date effective ne peut pas être dans le futur.".into());
    }
    for v in [s.duree_min, s.cout_cents].into_iter().flatten() {
        if !(0..=VALEUR_MAX).contains(&v) {
            return Err("Durée ou coût invalide (entier positif attendu).".into());
        }
    }
    let commentaire = s
        .commentaire
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    if commentaire.is_some_and(|t| t.chars().count() > 2000) {
        return Err("Commentaire trop long (2000 caractères maximum).".into());
    }
    let (occurrence_id, propriete_id, tache_id): (String, String, String) = c
        .query_row(
            "SELECT o.id, o.propriete_id, o.tache_id FROM intervention i
             JOIN occurrence o ON o.id = i.occurrence_id WHERE i.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| "Intervention introuvable.".to_string())?;
    let rid = nouvel_id()?;
    let echec = |_| "Enregistrement de la réalisation impossible.".to_string();
    c.execute(
        &format!(
            "INSERT INTO realisation (id, propriete_id, occurrence_id, tache_id, realisee_le, duree_min,
                 cout_cents, commentaire, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, {MAJ}, {MAJ})"
        ),
        params![rid, propriete_id, occurrence_id, tache_id, s.realisee_le, s.duree_min, s.cout_cents, commentaire],
    )
    .map_err(echec)?;
    c.execute(
        &format!("UPDATE occurrence SET statut = 'terminee', updated_at = {MAJ} WHERE id = ?1"),
        [&occurrence_id],
    )
    .map_err(echec)?;
    // Prochaine échéance = date effective + fréquence ; ignorée si la tâche a déjà une occurrence ouverte
    // (ou une occurrence à cette date : index `occurrence_unique`).
    c.execute(
        &format!(
            "INSERT OR IGNORE INTO occurrence (id, propriete_id, composant_id, tache_id, echeance, created_at, updated_at)
             SELECT ?2, o.propriete_id, o.composant_id, o.tache_id,
                    CASE t.frequence_unite
                      WHEN 'jour' THEN date(?3, '+' || t.frequence_valeur || ' days')
                      WHEN 'semaine' THEN date(?3, '+' || (t.frequence_valeur * 7) || ' days')
                      WHEN 'mois' THEN date(?3, '+' || t.frequence_valeur || ' months')
                      ELSE date(?3, '+' || t.frequence_valeur || ' years') END,
                    {MAJ}, {MAJ}
             FROM occurrence o JOIN tache_frequence_effective t ON t.id = o.tache_id AND t.propriete_id = o.propriete_id
             WHERE o.id = ?1 AND NOT EXISTS (
               SELECT 1 FROM occurrence x WHERE x.propriete_id = o.propriete_id AND x.composant_id IS o.composant_id
                 AND x.tache_id = o.tache_id AND x.statut <> 'terminee')"
        ),
        params![occurrence_id, nouvel_id()?, s.realisee_le],
    )
    .map_err(echec)?;
    c.execute("DELETE FROM intervention WHERE id = ?1", [id])
        .map_err(echec)?;
    Ok(rid)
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

    fn saisie(date: &str) -> Saisie {
        Saisie {
            realisee_le: date.into(),
            ..Default::default()
        }
    }

    #[test]
    fn termine_et_cree_une_realisation_independante() {
        let (_d, c) = base();
        let id = demarrer(&c, "o1").unwrap();
        let s = Saisie {
            duree_min: Some(45),
            cout_cents: Some(1250),
            commentaire: Some("  RAS  ".into()),
            ..saisie("2026-01-05")
        };
        let rid = terminer(&c, &id, &s).unwrap();
        let (occ, date, duree, cout, com): (String, String, i64, i64, String) = c
            .query_row(
                "SELECT occurrence_id, realisee_le, duree_min, cout_cents, commentaire
                 FROM realisation WHERE id = ?1",
                [&rid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!(
            (occ.as_str(), date.as_str(), duree, cout, com.as_str()),
            ("o1", "2026-01-05", 45, 1250, "RAS")
        );
        let statut: String = c
            .query_row("SELECT statut FROM occurrence WHERE id='o1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(statut, "terminee");
        assert!(lister(&c, "fr").unwrap().is_empty());
        // L'intervention est close : pas de seconde réalisation.
        assert!(terminer(&c, &id, &saisie("2026-01-05")).is_err());
    }

    #[test]
    fn refuse_les_saisies_invalides_sans_rien_ecrire() {
        let (_d, c) = base();
        let id = demarrer(&c, "o1").unwrap();
        let invalides = [
            saisie("pas-une-date"),
            saisie("2999-01-01"),
            Saisie {
                duree_min: Some(-1),
                ..saisie("2026-01-05")
            },
            Saisie {
                cout_cents: Some(VALEUR_MAX + 1),
                ..saisie("2026-01-05")
            },
            Saisie {
                commentaire: Some("x".repeat(2001)),
                ..saisie("2026-01-05")
            },
        ];
        for s in &invalides {
            assert!(terminer(&c, &id, s).is_err(), "{s:?}");
        }
        assert!(terminer(&c, "absente", &saisie("2026-01-05")).is_err());
        let n: i64 = c
            .query_row("SELECT count(*) FROM realisation", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
        assert_eq!(lister(&c, "fr").unwrap().len(), 1);
    }

    fn echeances(c: &Connection, statut_ouvert: bool) -> Vec<String> {
        let cond = if statut_ouvert { "<>" } else { "=" };
        let mut st = c
            .prepare(&format!(
                "SELECT echeance FROM occurrence WHERE statut {cond} 'terminee' ORDER BY echeance"
            ))
            .unwrap();
        st.query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect()
    }

    #[test]
    fn recalcule_la_prochaine_occurrence_sans_doublon() {
        let (_d, c) = base();
        // o2 (terminée) ne bloque pas ; o1 est la seule ouverte.
        let id = demarrer(&c, "o1").unwrap();
        terminer(&c, &id, &saisie("2026-01-15")).unwrap();
        // Fréquence 1 mois depuis la date effective ; l'ancienne occurrence reste en historique.
        assert_eq!(echeances(&c, true), vec!["2026-02-15"]);
        assert_eq!(echeances(&c, false), vec!["2027-01-10", "2027-02-10"]);
        // Une occurrence ouverte existe déjà : clôturer à nouveau ne crée pas de doublon.
        c.execute("INSERT INTO occurrence (id, propriete_id, tache_id, echeance, statut, created_at, updated_at)
                   VALUES ('o9','p','t1','2030-01-01','planifiee','t','t')", []).unwrap();
        let id2 = demarrer(&c, "o9").unwrap();
        terminer(&c, &id2, &saisie("2026-03-01")).unwrap();
        assert_eq!(echeances(&c, true), vec!["2026-02-15"]);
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
