//! Moteur d'applicabilité (DOM-026, PRD EPIC-03/04) : quelles tâches du catalogue s'appliquent à une propriété.
//!
//! Chaque tâche porte une condition (`tache.applicabilite`, objet JSON). Toutes les clés doivent être
//! satisfaites (ET) ; une valeur tableau signifie « l'une des valeurs » (OU). Clés reconnues :
//! - `toutes_maisons`: true  : valable pour toute propriété (false : jamais) ;
//! - `type_composant`: code fin du catalogue (voir `types_pour`) ou code de type de base ; la tâche
//!   est générée une fois par composant correspondant (hors composants « remplacé ») ;
//! - `type_logement`, `region`, `sous_sol`: valeur(s) de la propriété ;
//! - `annee_min`, `annee_max`: bornes incluses de l'année de construction.
//!
//! Une donnée de propriété non renseignée ne bloque rien (configuration progressive, DOM-018) : la
//! condition est alors réputée satisfaite. Une condition vide ou inconnue n'est jamais applicable.
//! Le moteur ne filtre pas la responsabilité : il la retourne, DOM-028 décide de la génération.

use crate::propriete::{self, Propriete};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;

/// Code fin du catalogue -> types de base (`type_composant.code`) qui le portent.
/// shortcut: un composant « Toiture » déclenche toutes les tâches de toit (cheminée, toit plat…) ;
/// à affiner par sous-type de composant quand le référentiel s'étendra.
const TYPES: &[(&str, &[&str])] = &[
    ("gouttieres", &["toiture"]),
    ("toit", &["toiture"]),
    ("combles", &["toiture"]),
    ("cheminee", &["toiture"]),
    ("toit_plat", &["toiture"]),
    ("fondation", &["fondation"]),
    ("puisard", &["fondation"]),
    ("margelle", &["fondation"]),
    ("drain_plancher", &["fondation"]),
    ("clapet_antiretour", &["fondation", "plomberie"]),
    ("sous_sol", &["fondation"]),
    ("vide_sanitaire", &["fondation"]),
    ("parement", &["revetement"]),
    ("parement_maconnerie", &["revetement"]),
    ("fenetre", &["fenetres"]),
    ("porte", &["fenetres"]),
    ("garage", &["garage"]),
    ("thermopompe", &["chauffage", "climatisation"]),
    ("climatiseur", &["climatisation"]),
    ("fournaise_air_pulse", &["chauffage"]),
    ("chauffage_combustion", &["chauffage"]),
    ("chauffage_eau_chaude", &["chauffage"]),
    ("secheuse", &["electromenager"]),
    ("electromenager_raccorde", &["electromenager"]),
    ("vrc", &["ventilation"]),
    ("chauffe_eau", &["chauffe_eau"]),
    ("robinet_exterieur", &["plomberie"]),
    ("avertisseur_fumee", &["electricite"]),
    ("avertisseur_co", &["electricite"]),
    ("prise_exterieure", &["electricite"]),
    ("panneau_electrique", &["electricite"]),
    ("terrasse", &["terrain"]),
    ("entree_asphalte", &["terrain"]),
    ("piscine", &["terrain"]),
    ("arbre", &["terrain"]),
    ("bbq", &["autre"]),
    ("extincteur", &["autre"]),
];

const TYPES_DE_BASE: [&str; 15] = [
    "toiture",
    "fondation",
    "revetement",
    "fenetres",
    "chauffage",
    "climatisation",
    "ventilation",
    "chauffe_eau",
    "plomberie",
    "electricite",
    "fosse_septique",
    "garage",
    "terrain",
    "electromenager",
    "autre",
];

/// Types de base correspondant à un code de condition ; vide si le code est inconnu.
fn types_pour(code: &str) -> Vec<&str> {
    if let Some((_, t)) = TYPES.iter().find(|(c, _)| *c == code) {
        t.to_vec()
    } else if TYPES_DE_BASE.contains(&code) {
        vec![code]
    } else {
        vec![]
    }
}

/// Composant tel que le voit le moteur.
pub struct Comp {
    pub id: String,
    /// Code du type de base (`type_composant.code`).
    pub code: String,
    pub responsabilite: String,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Applicable {
    pub tache_id: String,
    pub code: String,
    /// Composant visé ; absent pour une tâche qui vise la propriété entière.
    pub composant_id: Option<String>,
    /// Responsabilité du composant, sinon celle par défaut de la fiche.
    pub responsabilite: String,
}

/// Valeurs d'une clé : une chaîne ou un tableau non vide de chaînes.
fn valeurs<'a>(cle: &str, v: &'a Value) -> Result<Vec<&'a str>, String> {
    let liste: Vec<&str> = match v {
        Value::String(s) => vec![s],
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    };
    let attendu = v.as_array().map_or(1, Vec::len);
    if liste.is_empty() || liste.len() != attendu {
        return Err(format!(
            "Condition « {cle} » : texte ou liste de textes attendu."
        ));
    }
    Ok(liste)
}

fn annee(cle: &str, v: &Value) -> Result<i64, String> {
    v.as_i64()
        .ok_or_else(|| format!("Condition « {cle} » : année attendue."))
}

/// Contrôle la forme d'une condition (clés, types des valeurs, codes de type connus).
pub fn valider_condition(cond: &Value) -> Result<(), String> {
    evaluer_avec(cond, None, &[]).map(|_| ())
}

/// Composants visés par la condition : `[None]` pour la propriété entière, vide si non applicable.
pub fn evaluer(cond: &Value, p: &Propriete, comps: &[Comp]) -> Result<Vec<Option<usize>>, String> {
    evaluer_avec(cond, Some(p), comps)
}

/// Sans propriété (validation seule), seules les formes sont contrôlées.
fn evaluer_avec(
    cond: &Value,
    p: Option<&Propriete>,
    comps: &[Comp],
) -> Result<Vec<Option<usize>>, String> {
    let objet = cond
        .as_object()
        .filter(|o| !o.is_empty())
        .ok_or("Condition vide ou invalide.")?;
    let mut applicable = true;
    let mut visees: Option<Vec<usize>> = None;
    for (cle, v) in objet {
        let ok = match cle.as_str() {
            "toutes_maisons" => v
                .as_bool()
                .ok_or("Condition « toutes_maisons » : booléen attendu.")?,
            "type_composant" => {
                let codes = valeurs(cle, v)?;
                if let Some(inconnu) = codes.iter().find(|c| types_pour(c).is_empty()) {
                    return Err(format!("Type de composant inconnu : {inconnu}."));
                }
                let v: Vec<usize> = (0..comps.len())
                    .filter(|i| {
                        codes
                            .iter()
                            .any(|c| types_pour(c).contains(&comps[*i].code.as_str()))
                    })
                    .collect();
                let non_vide = !v.is_empty();
                visees = Some(v);
                non_vide
            }
            "type_logement" | "region" | "sous_sol" => {
                let attendues = valeurs(cle, v)?;
                let reelle = p.and_then(|p| match cle.as_str() {
                    "type_logement" => Some(p.type_logement.as_str()),
                    "region" => p.region.as_deref(),
                    _ => p.sous_sol.as_deref(),
                });
                reelle.is_none_or(|r| attendues.contains(&r))
            }
            "annee_min" | "annee_max" => {
                let borne = annee(cle, v)?;
                p.and_then(|p| p.annee_construction).is_none_or(|a| {
                    if cle == "annee_min" {
                        a >= borne
                    } else {
                        a <= borne
                    }
                })
            }
            _ => return Err(format!("Condition inconnue : {cle}.")),
        };
        applicable &= ok;
    }
    if !applicable {
        return Ok(vec![]);
    }
    Ok(match visees {
        Some(v) => v.into_iter().map(Some).collect(),
        None => vec![None],
    })
}

fn composants(c: &Connection, propriete_id: &str) -> Result<Vec<Comp>, String> {
    let erreur = |_| "Lecture des composants impossible.".to_string();
    let mut st = c
        .prepare(
            "SELECT c.id, t.code, c.responsabilite FROM composant c JOIN type_composant t ON t.id = c.type_id
             WHERE c.propriete_id = ?1 AND c.statut <> 'remplace' ORDER BY c.created_at, c.id",
        )
        .map_err(erreur)?;
    st.query_map([propriete_id], |r| {
        Ok(Comp {
            id: r.get(0)?,
            code: r.get(1)?,
            responsabilite: r.get(2)?,
        })
    })
    .map_err(erreur)?
    .collect::<Result<_, _>>()
    .map_err(erreur)
}

/// Tâches applicables à une propriété, par ordre de code puis de composant.
/// shortcut: une condition invalide est ignorée (tâche non applicable) plutôt que de bloquer toute la
/// liste ; le catalogue livré est contrôlé par test, à remonter dans un journal avec DOM-028.
pub fn taches_applicables(c: &Connection, propriete_id: &str) -> Result<Vec<Applicable>, String> {
    let p = propriete::lister(c)?
        .into_iter()
        .find(|p| p.id == propriete_id)
        .ok_or("Propriété introuvable.")?;
    let comps = composants(c, propriete_id)?;
    let erreur = |_| "Lecture du catalogue impossible.".to_string();
    let mut st = c
        .prepare(
            "SELECT id, code, applicabilite, responsabilite FROM tache
             WHERE retiree = 0 AND (propriete_id IS NULL OR propriete_id = ?1) ORDER BY code",
        )
        .map_err(erreur)?;
    let lignes = st
        .query_map([propriete_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(erreur)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(erreur)?;
    // Maison individuelle : pas de copropriété, toute tâche est à la charge du propriétaire (DOM-120).
    // La responsabilité saisie reste en base et revient si le type de logement change.
    let maison = p.type_logement == "maison";
    let mut sortie = vec![];
    for (id, code, json, resp) in lignes {
        let Ok(cond) = serde_json::from_str::<Value>(&json) else {
            continue;
        };
        let Ok(cibles) = evaluer(&cond, &p, &comps) else {
            continue;
        };
        for cible in cibles {
            sortie.push(Applicable {
                tache_id: id.clone(),
                code: code.clone(),
                composant_id: cible.map(|i| comps[i].id.clone()),
                responsabilite: if maison {
                    "privative".into()
                } else {
                    cible.map_or_else(|| resp.clone(), |i| comps[i].responsabilite.clone())
                },
            });
        }
    }
    Ok(sortie)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use serde_json::json;

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn prop() -> Propriete {
        Propriete {
            id: "p".into(),
            nom: "M".into(),
            type_logement: "condo".into(),
            adresse: None,
            region: Some("03".into()),
            annee_construction: Some(1985),
            superficie_m2: None,
            etages: None,
            sous_sol: None,
            terrain_m2: None,
            notes: None,
        }
    }

    fn comp(id: &str, code: &str) -> Comp {
        Comp {
            id: id.into(),
            code: code.into(),
            responsabilite: "privative".into(),
        }
    }

    fn ev(c: Value, comps: &[Comp]) -> Vec<Option<usize>> {
        evaluer(&c, &prop(), comps).unwrap()
    }

    #[test]
    fn les_conditions_de_propriete_se_combinent_en_et_et_les_tableaux_en_ou() {
        assert_eq!(ev(json!({"toutes_maisons": true}), &[]), vec![None]);
        assert!(ev(json!({"toutes_maisons": false}), &[]).is_empty());
        assert_eq!(
            ev(json!({"type_logement": ["maison", "condo"]}), &[]),
            vec![None]
        );
        assert!(ev(json!({"type_logement": "maison"}), &[]).is_empty());
        assert!(ev(json!({"type_logement": "condo", "region": "04"}), &[]).is_empty());
        assert_eq!(
            ev(json!({"annee_min": 1985, "annee_max": 1985}), &[]),
            vec![None]
        );
        assert!(ev(json!({"annee_max": 1984}), &[]).is_empty());
    }

    #[test]
    fn une_donnee_non_renseignee_ne_bloque_rien() {
        // sous_sol est absent de la propriété ; l'année aussi une fois retirée.
        assert_eq!(ev(json!({"sous_sol": "fini"}), &[]), vec![None]);
        let mut p = prop();
        p.annee_construction = None;
        assert_eq!(
            evaluer(&json!({"annee_min": 2000}), &p, &[]).unwrap(),
            vec![None]
        );
    }

    #[test]
    fn une_tache_de_composant_vise_chaque_composant_correspondant() {
        let comps = [
            comp("a", "toiture"),
            comp("b", "chauffage"),
            comp("c", "toiture"),
        ];
        assert_eq!(
            ev(json!({"type_composant": "toit"}), &comps),
            vec![Some(0), Some(2)]
        );
        assert_eq!(
            ev(
                json!({"type_composant": ["toit", "fournaise_air_pulse"]}),
                &comps
            )
            .len(),
            3
        );
        assert_eq!(
            ev(json!({"type_composant": "chauffage"}), &comps),
            vec![Some(1)]
        ); // code de base
        assert!(ev(json!({"type_composant": "piscine"}), &comps).is_empty());
        // Un critère de propriété non satisfait annule aussi les composants.
        assert!(
            ev(
                json!({"type_composant": "toit", "type_logement": "maison"}),
                &comps
            )
            .is_empty()
        );
    }

    #[test]
    fn une_condition_invalide_est_refusee() {
        for c in [
            json!({}),
            json!(null),
            json!({"inconnue": true}),
            json!({"type_composant": "licorne"}),
            json!({"type_composant": []}),
            json!({"type_composant": ["toit", 3]}),
            json!({"region": 3}),
            json!({"annee_min": "x"}),
            json!({"toutes_maisons": "oui"}),
        ] {
            assert!(valider_condition(&c).is_err(), "{c}");
        }
        assert!(valider_condition(&json!({"type_composant": "toit", "annee_min": 1900})).is_ok());
    }

    #[test]
    fn toutes_les_conditions_du_catalogue_sont_valides_et_leurs_types_connus() {
        let lot: Value = serde_json::from_str(include_str!("../catalogue/taches.json")).unwrap();
        let fiches = lot["fiches"].as_array().unwrap();
        assert_eq!(fiches.len(), 65);
        for f in fiches {
            valider_condition(&f["applicabilite"])
                .unwrap_or_else(|e| panic!("{} : {e}", f["code"]));
        }
        for (_, types) in TYPES {
            assert!(types.iter().all(|t| TYPES_DE_BASE.contains(t)));
        }
    }

    #[test]
    fn les_taches_applicables_d_une_propriete_suivent_ses_composants() {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        c.execute_batch(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES ('k','k',1,'k','k');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','M','jumelee','t','t');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('q','N','condo','t','t');",
        )
        .unwrap();
        for (id, ap, retiree) in [
            ("t1", r#"{"toutes_maisons":true}"#, 0),
            ("t2", r#"{"type_composant":"toit"}"#, 0),
            ("t3", r#"{"type_composant":"piscine"}"#, 0),
            ("t4", r#"{"toutes_maisons":true}"#, 1),
            ("t5", r#"{"bidon":1}"#, 0),
            ("t6", r#"{"type_logement":"jumelee"}"#, 0),
        ] {
            c.execute(
                "INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence, applicabilite, retiree)
                 VALUES (?1, ?1, 'k', 1, 'mois', 'recommandee', 'debutant', ?2, ?3)",
                rusqlite::params![id, ap, retiree],
            )
            .unwrap();
        }
        for (id, type_id, statut, resp) in [
            ("c1", "tc-toiture", "en_service", "privative"),
            ("c2", "tc-toiture", "remplace", "privative"),
            ("c3", "tc-toiture", "a_remplacer", "commune"),
        ] {
            c.execute(
                "INSERT INTO composant (id, propriete_id, type_id, statut, responsabilite, created_at, updated_at)
                 VALUES (?1, 'p', ?2, ?3, ?4, 't', 't')",
                rusqlite::params![id, type_id, statut, resp],
            )
            .unwrap();
        }
        let res = taches_applicables(&c, "p").unwrap();
        let vu: Vec<(&str, Option<&str>)> = res
            .iter()
            .map(|a| (a.code.as_str(), a.composant_id.as_deref()))
            .collect();
        assert_eq!(
            vu,
            [
                ("t1", None),
                ("t2", Some("c1")),
                ("t2", Some("c3")),
                ("t6", None)
            ]
        );
        assert_eq!(res[2].responsabilite, "commune");
        // Condo sans composant : seule la tâche valable partout.
        let res = taches_applicables(&c, "q").unwrap();
        assert_eq!(res.len(), 1);
        assert!(taches_applicables(&c, "absente").is_err());
    }
}
