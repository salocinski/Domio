//! Calcul des prochaines échéances et génération des occurrences datées (DOM-027), au-dessus de
//! l'applicabilité (DOM-026), des anti-doublons (DOM-028) et des statuts (DOM-034).
//!
//! Règle : échéance suivante = dernière échéance terminée + fréquence de la fiche (fin de mois ramenée
//! au dernier jour, années bissextiles incluses) ; sans historique, ou si le résultat est déjà passé,
//! on part d'aujourd'hui. Une tâche saisonnière est décalée au début de sa saison si la date tombe hors saison.
//! shortcut: saisons météorologiques de l'hémisphère nord (printemps mars-mai, été juin-août, automne
//! septembre-novembre, hiver décembre-février), sans réglage par propriété ; à rendre configurable
//! (région, hémisphère) si le besoin apparaît. La base est l'échéance terminée, pas la date de réalisation.

use crate::moteur_filtre;
use rusqlite::{Connection, params};

type Date = (i32, u32, u32);

fn bissextile(a: i32) -> bool {
    (a % 4 == 0 && a % 100 != 0) || a % 400 == 0
}

fn jours_du_mois(a: i32, m: u32) -> u32 {
    match m {
        2 if bissextile(a) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Date ISO stricte AAAA-MM-JJ, sinon erreur.
fn lire(s: &str) -> Result<Date, String> {
    let invalide = || format!("Date invalide : {s} (AAAA-MM-JJ attendu).");
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(invalide());
    }
    let a: i32 = s[0..4].parse().map_err(|_| invalide())?;
    let m: u32 = s[5..7].parse().map_err(|_| invalide())?;
    let j: u32 = s[8..10].parse().map_err(|_| invalide())?;
    if !(1..=12).contains(&m) || j < 1 || j > jours_du_mois(a, m) {
        return Err(invalide());
    }
    Ok((a, m, j))
}

fn ecrire((a, m, j): Date) -> String {
    format!("{a:04}-{m:02}-{j:02}")
}

/// Jours depuis 1970-01-01 (algorithme civil de H. Hinnant).
fn vers_jours((a, m, j): Date) -> i64 {
    let a = a as i64 - (m <= 2) as i64;
    let ere = a.div_euclid(400);
    let aj = a - ere * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + j as i64 - 1;
    ere * 146097 + aj * 365 + aj / 4 - aj / 100 + doy - 719468
}

fn depuis_jours(n: i64) -> Date {
    let z = n + 719468;
    let ere = z.div_euclid(146097);
    let doe = z - ere * 146097;
    let aj = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * aj + aj / 4 - aj / 100);
    let mp = (5 * doy + 2) / 153;
    let j = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((aj + ere * 400 + (m <= 2) as i64) as i32, m, j)
}

fn ajouter_mois((a, m, j): Date, n: i64) -> Date {
    let total = a as i64 * 12 + (m as i64 - 1) + n;
    let (a, m) = (total.div_euclid(12) as i32, total.rem_euclid(12) as u32 + 1);
    (a, m, j.min(jours_du_mois(a, m)))
}

fn ajouter(d: Date, valeur: i64, unite: &str) -> Result<Date, String> {
    Ok(match unite {
        "jour" => depuis_jours(vers_jours(d) + valeur),
        "semaine" => depuis_jours(vers_jours(d) + 7 * valeur),
        "mois" => ajouter_mois(d, valeur),
        "annee" => ajouter_mois(d, 12 * valeur),
        _ => return Err(format!("Unité de fréquence inconnue : {unite}.")),
    })
}

/// Mois de début de la saison (1-12) et mois couverts.
fn debut_saison(saison: &str) -> Result<u32, String> {
    match saison {
        "printemps" => Ok(3),
        "ete" => Ok(6),
        "automne" => Ok(9),
        "hiver" => Ok(12),
        _ => Err(format!("Saison inconnue : {saison}.")),
    }
}

/// Ramène `d` dans la saison : inchangée si elle y est déjà, sinon début de la prochaine saison.
fn dans_saison(d: Date, saison: Option<&str>) -> Result<Date, String> {
    let Some(s) = saison else { return Ok(d) };
    let debut = debut_saison(s)?;
    if (d.1 + 12 - debut) % 12 < 3 {
        return Ok(d);
    }
    let mut a = d.0;
    if d.1 > debut {
        a += 1;
    }
    Ok((a, debut, 1))
}

/// Prochaine échéance (AAAA-MM-JJ) après `depuis` selon la fréquence et la saison de la fiche.
pub fn prochaine_echeance(
    depuis: &str,
    valeur: i64,
    unite: &str,
    saison: Option<&str>,
) -> Result<String, String> {
    if valeur < 1 {
        return Err("Fréquence invalide.".into());
    }
    Ok(ecrire(dans_saison(
        ajouter(lire(depuis)?, valeur, unite)?,
        saison,
    )?))
}

/// Crée l'occurrence suivante de chaque tâche pertinente sans occurrence ouverte (idempotent).
/// Retourne le nombre d'occurrences créées.
pub fn generer_prochaines(
    c: &Connection,
    propriete_id: &str,
    aujourdhui: &str,
) -> Result<usize, String> {
    let auj = lire(aujourdhui)?;
    moteur_filtre::generer_avec(c, propriete_id, |tx, a| {
        let erreur = |_| "Calcul de l'échéance impossible.".to_string();
        let (valeur, unite, saison): (i64, String, Option<String>) = tx
            .query_row(
                "SELECT frequence_valeur, frequence_unite, saison FROM tache WHERE id = ?1",
                [&a.tache_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(erreur)?;
        let derniere: Option<String> = tx
            .query_row(
                "SELECT MAX(echeance) FROM occurrence
                 WHERE propriete_id = ?1 AND composant_id IS ?2 AND tache_id = ?3 AND statut = 'terminee'",
                params![propriete_id, a.composant_id, a.tache_id],
                |r| r.get(0),
            )
            .map_err(erreur)?;
        if let Some(d) = derniere {
            let suivante = prochaine_echeance(&d, valeur, &unite, saison.as_deref())?;
            if suivante.as_str() >= aujourdhui {
                return Ok(suivante);
            }
        }
        Ok(ecrire(dans_saison(auj, saison.as_deref())?))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn p(d: &str, v: i64, u: &str, s: Option<&str>) -> String {
        prochaine_echeance(d, v, u, s).unwrap()
    }

    #[test]
    fn jours_et_semaines() {
        assert_eq!(p("2027-12-30", 3, "jour", None), "2028-01-02");
        assert_eq!(p("2028-02-27", 2, "jour", None), "2028-02-29");
        assert_eq!(p("2027-01-01", 2, "semaine", None), "2027-01-15");
    }

    #[test]
    fn fin_de_mois_et_bissextile() {
        assert_eq!(p("2027-01-31", 1, "mois", None), "2027-02-28");
        assert_eq!(p("2028-01-31", 1, "mois", None), "2028-02-29");
        assert_eq!(p("2027-11-30", 3, "mois", None), "2028-02-29");
        assert_eq!(p("2028-02-29", 1, "annee", None), "2029-02-28");
        assert_eq!(p("2028-02-29", 4, "annee", None), "2032-02-29");
        assert_eq!(p("2027-12-15", 1, "mois", None), "2028-01-15");
        assert_eq!(p("1900-01-31", 1, "mois", None), "1900-02-28");
    }

    #[test]
    fn tache_saisonniere() {
        // Dans la saison : inchangée ; hors saison : début de la prochaine saison.
        assert_eq!(p("2027-04-01", 1, "mois", Some("printemps")), "2027-05-01");
        assert_eq!(p("2027-05-15", 1, "mois", Some("printemps")), "2028-03-01");
        assert_eq!(p("2027-01-10", 1, "mois", Some("printemps")), "2027-03-01");
        assert_eq!(p("2027-10-10", 1, "mois", Some("hiver")), "2027-12-01");
        assert_eq!(p("2027-12-10", 1, "mois", Some("hiver")), "2028-01-10");
        assert_eq!(p("2027-01-10", 1, "mois", Some("hiver")), "2027-02-10");
        assert_eq!(p("2027-03-10", 1, "mois", Some("hiver")), "2027-12-01");
        assert_eq!(p("2027-05-10", 1, "annee", Some("automne")), "2028-09-01");
    }

    #[test]
    fn entrees_invalides() {
        assert!(prochaine_echeance("2027-02-30", 1, "mois", None).is_err());
        assert!(prochaine_echeance("2027-2-3", 1, "mois", None).is_err());
        assert!(prochaine_echeance("2027-01-01", 0, "mois", None).is_err());
        assert!(prochaine_echeance("2027-01-01", 1, "lustre", None).is_err());
        assert!(prochaine_echeance("2027-01-01", 1, "mois", Some("mousson")).is_err());
    }

    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        c.execute_batch(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES ('k','k',1,'k','k');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','M','maison','t','t');",
        )
        .unwrap();
        for (id, v, u, s) in [
            ("t1", 1, "mois", None),
            ("t2", 1, "annee", Some("printemps")),
        ] {
            c.execute(
                "INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, saison, niveau, competence, applicabilite, responsabilite)
                 VALUES (?1, ?1, 'k', ?2, ?3, ?4, 'recommandee', 'debutant', '{\"toutes_maisons\":true}', 'privative')",
                params![id, v, u, s],
            )
            .unwrap();
        }
        (d, c)
    }

    fn echeance(c: &Connection, t: &str) -> String {
        c.query_row(
            "SELECT echeance FROM occurrence WHERE tache_id = ?1 AND statut <> 'terminee'",
            [t],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn premiere_generation_idempotente_et_saisonniere() {
        let (_d, c) = base();
        assert_eq!(generer_prochaines(&c, "p", "2027-01-31").unwrap(), 2);
        assert_eq!(echeance(&c, "t1"), "2027-01-31");
        assert_eq!(echeance(&c, "t2"), "2027-03-01");
        assert_eq!(generer_prochaines(&c, "p", "2027-02-10").unwrap(), 0);
        assert!(generer_prochaines(&c, "p", "demain").is_err());
    }

    #[test]
    fn suite_apres_terminaison() {
        let (_d, c) = base();
        generer_prochaines(&c, "p", "2027-01-31").unwrap();
        c.execute("UPDATE occurrence SET statut = 'terminee'", [])
            .unwrap();
        // t1 : 31 janvier + 1 mois = 28 février ; t2 : 1er mars 2027 + 1 an = 1er mars 2028.
        assert_eq!(generer_prochaines(&c, "p", "2027-02-01").unwrap(), 2);
        assert_eq!(echeance(&c, "t1"), "2027-02-28");
        assert_eq!(echeance(&c, "t2"), "2028-03-01");
        // Échéance calculée déjà passée : on repart d'aujourd'hui.
        c.execute("UPDATE occurrence SET statut = 'terminee'", [])
            .unwrap();
        assert_eq!(generer_prochaines(&c, "p", "2030-06-15").unwrap(), 2);
        assert_eq!(echeance(&c, "t1"), "2030-06-15");
        assert_eq!(echeance(&c, "t2"), "2031-03-01");
    }
}
