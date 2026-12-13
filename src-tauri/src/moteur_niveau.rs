//! Niveaux justifiés des tâches applicables (DOM-029, PRD EPIC-03/04, ADR 0007 §2.2).
//!
//! Chaque tâche applicable garde son niveau du catalogue (obligatoire, recommandée, facultative) et reçoit
//! une justification : une clé i18n (préfixe `nivj.`, FR/EN dans l'interface) et les sources citées.
//! Une tâche sans source n'est jamais présentée comme justifiée : la clé devient `nivj.sans_source`.
//! shortcut: le rang de la source (ADR 0007 : rang 1 ou 2 pour « obligatoire ») n'est pas stocké en base ;
//! il reste contrôlé à la publication du catalogue (test de catalogue.rs). À stocker si les sources s'éditent.

use crate::moteur;
use rusqlite::Connection;
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SourceCitee {
    pub titre: String,
    pub organisme: Option<String>,
    pub url: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NiveauJustifie {
    #[serde(flatten)]
    pub applicable: moteur::Applicable,
    pub niveau: String,
    /// Clé i18n de la justification (FR/EN dans `src/i18n.tsx`).
    pub justification: String,
    pub justifiee: bool,
    pub sources: Vec<SourceCitee>,
}

fn rang(niveau: &str) -> u8 {
    match niveau {
        "obligatoire" => 0,
        "recommandee" => 1,
        _ => 2,
    }
}

/// Clé de justification d'un niveau selon la présence de sources.
fn cle(niveau: &str, avec_source: bool) -> String {
    if avec_source {
        format!("nivj.{niveau}")
    } else {
        "nivj.sans_source".into()
    }
}

/// Tâches applicables avec niveau et justification, obligatoires d'abord (puis ordre du moteur).
pub fn niveaux_justifies(
    c: &Connection,
    propriete_id: &str,
) -> Result<Vec<NiveauJustifie>, String> {
    let erreur = |_| "Lecture du catalogue impossible.".to_string();
    let mut sortie = vec![];
    for applicable in moteur::taches_applicables(c, propriete_id)? {
        let niveau: String = c
            .query_row(
                "SELECT niveau FROM tache WHERE id = ?1",
                [&applicable.tache_id],
                |r| r.get(0),
            )
            .map_err(erreur)?;
        let sources = c
            .prepare(
                "SELECT s.titre, s.organisme, s.url FROM tache_source ts JOIN source s ON s.id = ts.source_id
                 WHERE ts.tache_id = ?1 ORDER BY s.titre, s.id",
            )
            .map_err(erreur)?
            .query_map([&applicable.tache_id], |r| {
                Ok(SourceCitee {
                    titre: r.get(0)?,
                    organisme: r.get(1)?,
                    url: r.get(2)?,
                })
            })
            .map_err(erreur)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(erreur)?;
        sortie.push(NiveauJustifie {
            justification: cle(&niveau, !sources.is_empty()),
            justifiee: !sources.is_empty(),
            niveau,
            sources,
            applicable,
        });
    }
    sortie.sort_by_key(|n| rang(&n.niveau)); // tri stable : l'ordre du moteur est conservé à niveau égal
    Ok(sortie)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    #[test]
    fn chaque_niveau_est_justifie_par_ses_sources_et_les_obligatoires_passent_d_abord() {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        c.execute_batch(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES ('k','k',1,'k','k');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','M','maison','t','t');
             INSERT INTO source (id, titre, organisme, url) VALUES ('s1','Règlement','Ville','https://ville.example');",
        )
        .unwrap();
        for (id, niveau) in [
            ("a", "facultative"),
            ("b", "obligatoire"),
            ("c", "recommandee"),
            ("d", "obligatoire"),
        ] {
            c.execute(
                "INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence, applicabilite)
                 VALUES (?1, ?1, 'k', 1, 'mois', ?2, 'debutant', '{\"toutes_maisons\":true}')",
                rusqlite::params![id, niveau],
            )
            .unwrap();
        }
        // d (obligatoire) n'a aucune source : signalée comme non justifiée, niveau conservé.
        for t in ["a", "b", "c"] {
            c.execute(
                "INSERT INTO tache_source (tache_id, source_id) VALUES (?1, 's1')",
                [t],
            )
            .unwrap();
        }
        let r = niveaux_justifies(&c, "p").unwrap();
        let vu: Vec<(&str, &str, bool)> = r
            .iter()
            .map(|n| {
                (
                    n.applicable.code.as_str(),
                    n.justification.as_str(),
                    n.justifiee,
                )
            })
            .collect();
        assert_eq!(
            vu,
            [
                ("b", "nivj.obligatoire", true),
                ("d", "nivj.sans_source", false),
                ("c", "nivj.recommandee", true),
                ("a", "nivj.facultative", true)
            ]
        );
        assert_eq!(r[0].sources[0].titre, "Règlement");
        assert!(r[1].sources.is_empty() && r[1].niveau == "obligatoire");
        assert!(niveaux_justifies(&c, "absente").is_err());
    }
}
