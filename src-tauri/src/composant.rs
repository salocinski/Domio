//! Composants d'une propriété : CRUD et référentiel des types (DOM-019, PRD EPIC-03, ADR 0005).
//! Points d'extension : la responsabilité (DOM-020) et les documents / garanties (DOM-021)
//! s'ajouteront ici sans changer ce contrat ; la colonne `responsabilite` garde sa valeur par défaut.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const STATUTS: [&str; 3] = ["en_service", "a_remplacer", "remplace"];
/// Responsabilités saisissables ; « commune_restreinte » est stockée en commune + restreint = 1.
pub const RESPONSABILITES: [&str; 4] = ["privative", "commune", "commune_restreinte", "a_verifier"];

fn vers_base(code: &str) -> (&str, i64) {
    match code {
        "commune_restreinte" => ("commune", 1),
        c => (c, 0),
    }
}

fn depuis_base(code: String, restreint: i64) -> String {
    if code == "commune" && restreint == 1 {
        "commune_restreinte".into()
    } else {
        code
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saisie {
    /// Ignoré à la modification : le rattachement à la propriété ne change pas.
    pub propriete_id: String,
    pub type_id: String,
    pub libelle: Option<String>,
    pub description: Option<String>,
    pub marque: Option<String>,
    pub modele: Option<String>,
    pub date_installation: Option<String>,
    pub date_remplacement: Option<String>,
    pub duree_vie_ans: Option<i64>,
    pub statut: Option<String>,
    /// Absente : règle de copropriété du type pour la propriété, sinon « a_verifier » (conservée à la modification).
    pub responsabilite: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Composant {
    pub id: String,
    pub propriete_id: String,
    pub type_id: String,
    pub libelle: Option<String>,
    pub description: Option<String>,
    pub marque: Option<String>,
    pub modele: Option<String>,
    pub date_installation: Option<String>,
    pub date_remplacement: Option<String>,
    pub duree_vie_ans: Option<i64>,
    pub statut: String,
    /// Date de remplacement exploitable par le moteur (voir `remplacement_prevu`).
    pub remplacement_prevu: Option<String>,
    pub responsabilite: String,
    /// Alerte de responsabilité : vraie tant que la responsabilité reste « à vérifier ».
    pub alerte_responsabilite: bool,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TypeComposant {
    pub id: String,
    pub code: String,
    pub libelle_fr: String,
    pub libelle_en: String,
}

const COLONNES: &str = "id, propriete_id, type_id, libelle, notes, marque, modele, date_installation, date_remplacement, duree_vie_ans, statut, responsabilite, restreint";

fn depuis_ligne(r: &Row) -> rusqlite::Result<Composant> {
    let mut c = Composant {
        id: r.get(0)?,
        propriete_id: r.get(1)?,
        type_id: r.get(2)?,
        libelle: r.get(3)?,
        description: r.get(4)?,
        marque: r.get(5)?,
        modele: r.get(6)?,
        date_installation: r.get(7)?,
        date_remplacement: r.get(8)?,
        duree_vie_ans: r.get(9)?,
        statut: r.get(10)?,
        remplacement_prevu: None,
        responsabilite: depuis_base(r.get(11)?, r.get(12)?),
        alerte_responsabilite: false,
    };
    c.alerte_responsabilite = c.responsabilite == "a_verifier";
    c.remplacement_prevu = remplacement_prevu(
        c.date_installation.as_deref(),
        c.date_remplacement.as_deref(),
        c.duree_vie_ans,
    );
    Ok(c)
}

fn bissextile(a: i64) -> bool {
    (a % 4 == 0 && a % 100 != 0) || a % 400 == 0
}

/// Jour civil `AAAA-MM-JJ` valide (année 1900 et plus), sinon `None`.
fn jour(s: &str) -> Option<(i64, i64, i64)> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let n = |a: usize, z: usize| -> Option<i64> {
        let p = s.get(a..z)?;
        p.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| p.parse().ok())?
    };
    let (a, m, j) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + i64::from(bissextile(a)),
        _ => return None,
    };
    (a >= 1900 && (1..=max).contains(&j)).then_some((a, m, j))
}

/// Date de remplacement que lit le moteur : la date saisie, sinon l'installation plus la durée
/// de vie indicative (29 février ramené au 28 les années non bissextiles).
pub fn remplacement_prevu(
    installation: Option<&str>,
    remplacement: Option<&str>,
    duree_ans: Option<i64>,
) -> Option<String> {
    if let Some(r) = remplacement {
        return Some(r.into());
    }
    let (a, m, j) = jour(installation?)?;
    let a = a + duree_ans.filter(|d| *d > 0)?;
    let j = if m == 2 && j == 29 && !bissextile(a) {
        28
    } else {
        j
    };
    Some(format!("{a:04}-{m:02}-{j:02}"))
}

pub(crate) fn texte(v: &Option<String>, max: usize, champ: &str) -> Result<Option<String>, String> {
    let v = v.as_deref().map(str::trim).filter(|s| !s.is_empty());
    match v {
        Some(s) if s.chars().count() > max => Err(format!("{champ} : {max} caractères au plus.")),
        _ => Ok(v.map(String::from)),
    }
}

pub(crate) fn date(v: &Option<String>, champ: &str) -> Result<Option<String>, String> {
    match v.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) if jour(s).is_none() => Err(format!("{champ} : date AAAA-MM-JJ attendue.")),
        other => Ok(other.map(String::from)),
    }
}

pub(crate) fn erreur_base<E>(_: E) -> String {
    "Base locale : opération impossible.".into()
}

pub(crate) fn existe_composant(c: &Connection, id: &str) -> Result<bool, String> {
    existe(c, "SELECT 1 FROM composant WHERE id=?1", id)
}

fn existe(c: &Connection, sql: &str, id: &str) -> Result<bool, String> {
    c.query_row(sql, [id], |_| Ok(()))
        .optional()
        .map(|o| o.is_some())
        .map_err(erreur_base)
}

/// Valide la saisie (frontière de confiance) et vérifie que la propriété et le type existent.
fn valider(c: &Connection, s: &Saisie) -> Result<Composant, String> {
    if !existe(c, "SELECT 1 FROM propriete WHERE id=?1", &s.propriete_id)? {
        return Err("Propriété introuvable.".into());
    }
    if !existe(
        c,
        "SELECT 1 FROM type_composant WHERE id=?1 AND retire=0",
        &s.type_id,
    )? {
        return Err("Type de composant : valeur inconnue.".into());
    }
    let statut = s
        .statut
        .as_deref()
        .filter(|x| !x.is_empty())
        .unwrap_or("en_service");
    if !STATUTS.contains(&statut) {
        return Err("Statut : valeur inconnue.".into());
    }
    if s.duree_vie_ans.is_some_and(|d| !(1..=200).contains(&d)) {
        return Err("Durée de vie : valeur entre 1 et 200 ans attendue.".into());
    }
    let responsabilite = match s.responsabilite.as_deref().filter(|x| !x.is_empty()) {
        Some(r) if RESPONSABILITES.contains(&r) => r.to_string(),
        Some(_) => return Err("Responsabilité : valeur inconnue.".into()),
        // Maison individuelle : les règles de copropriété ne s'appliquent pas (DOM-120).
        None if existe(
            c,
            "SELECT 1 FROM propriete WHERE id=?1 AND type_logement='maison'",
            &s.propriete_id,
        )? =>
        {
            "a_verifier".into()
        }
        None => regles(c, &s.propriete_id)?
            .remove(&s.type_id)
            .unwrap_or_else(|| "a_verifier".into()),
    };
    let installation = date(&s.date_installation, "Date d'installation")?;
    let remplacement = date(&s.date_remplacement, "Date de remplacement")?;
    // Les dates AAAA-MM-JJ valides se comparent comme du texte.
    if let (Some(i), Some(r)) = (&installation, &remplacement)
        && r < i
    {
        return Err("Date de remplacement : postérieure à l'installation attendue.".into());
    }
    let mut p = Composant {
        id: String::new(),
        propriete_id: s.propriete_id.clone(),
        type_id: s.type_id.clone(),
        libelle: texte(&s.libelle, 100, "Libellé")?,
        description: texte(&s.description, 2000, "Description")?,
        marque: texte(&s.marque, 100, "Marque")?,
        modele: texte(&s.modele, 100, "Modèle")?,
        date_installation: installation,
        date_remplacement: remplacement,
        duree_vie_ans: s.duree_vie_ans,
        statut: statut.into(),
        remplacement_prevu: None,
        alerte_responsabilite: responsabilite == "a_verifier",
        responsabilite,
    };
    p.remplacement_prevu = remplacement_prevu(
        p.date_installation.as_deref(),
        p.date_remplacement.as_deref(),
        p.duree_vie_ans,
    );
    Ok(p)
}

pub(crate) fn nouvel_id() -> Result<String, String> {
    let mut o = [0u8; 16];
    getrandom::fill(&mut o).map_err(|_| "Génération d'identifiant impossible.".to_string())?;
    Ok(o.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn types(c: &Connection) -> Result<Vec<TypeComposant>, String> {
    let mut st = c
        .prepare("SELECT id, code, libelle_fr, libelle_en FROM type_composant WHERE retire=0 ORDER BY libelle_fr COLLATE NOCASE")
        .map_err(erreur_base)?;
    st.query_map([], |r| {
        Ok(TypeComposant {
            id: r.get(0)?,
            code: r.get(1)?,
            libelle_fr: r.get(2)?,
            libelle_en: r.get(3)?,
        })
    })
    .map_err(erreur_base)?
    .collect::<Result<_, _>>()
    .map_err(erreur_base)
}

pub fn lister(c: &Connection, propriete_id: &str) -> Result<Vec<Composant>, String> {
    let sql =
        format!("SELECT {COLONNES} FROM composant WHERE propriete_id=?1 ORDER BY created_at, id");
    let mut st = c.prepare(&sql).map_err(erreur_base)?;
    st.query_map([propriete_id], depuis_ligne)
        .map_err(erreur_base)?
        .collect::<Result<_, _>>()
        .map_err(erreur_base)
}

pub fn creer(c: &Connection, s: &Saisie) -> Result<Composant, String> {
    let mut p = valider(c, s)?;
    p.id = nouvel_id()?;
    c.execute(
        "INSERT INTO composant (id, propriete_id, type_id, libelle, notes, marque, modele, date_installation, date_remplacement, duree_vie_ans, statut, responsabilite, restreint, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13, strftime('%Y-%m-%dT%H:%M:%SZ','now'), strftime('%Y-%m-%dT%H:%M:%SZ','now'))",
        params![p.id, p.propriete_id, p.type_id, p.libelle, p.description, p.marque, p.modele,
                p.date_installation, p.date_remplacement, p.duree_vie_ans, p.statut,
                vers_base(&p.responsabilite).0, vers_base(&p.responsabilite).1],
    )
    .map_err(erreur_base)?;
    Ok(p)
}

pub fn modifier(c: &Connection, id: &str, s: &Saisie) -> Result<Composant, String> {
    let (propriete_id, actuelle): (String, String) = c
        .query_row(
            "SELECT propriete_id, responsabilite, restreint FROM composant WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, depuis_base(r.get(1)?, r.get(2)?))),
        )
        .optional()
        .map_err(erreur_base)?
        .ok_or("Composant introuvable.")?;
    let saisie = Saisie {
        propriete_id,
        type_id: s.type_id.clone(),
        libelle: s.libelle.clone(),
        description: s.description.clone(),
        marque: s.marque.clone(),
        modele: s.modele.clone(),
        date_installation: s.date_installation.clone(),
        date_remplacement: s.date_remplacement.clone(),
        duree_vie_ans: s.duree_vie_ans,
        statut: s.statut.clone(),
        responsabilite: s
            .responsabilite
            .clone()
            .filter(|x| !x.is_empty())
            .or(Some(actuelle)),
    };
    let mut p = valider(c, &saisie)?;
    p.id = id.into();
    c.execute(
        "UPDATE composant SET type_id=?2, libelle=?3, notes=?4, marque=?5, modele=?6, date_installation=?7,
           date_remplacement=?8, duree_vie_ans=?9, statut=?10, responsabilite=?11, restreint=?12, updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now')
         WHERE id=?1",
        params![p.id, p.type_id, p.libelle, p.description, p.marque, p.modele,
                p.date_installation, p.date_remplacement, p.duree_vie_ans, p.statut,
                vers_base(&p.responsabilite).0, vers_base(&p.responsabilite).1],
    )
    .map_err(erreur_base)?;
    Ok(p)
}

/// Supprime le composant et ses échéances (ON DELETE CASCADE) ; les réalisations sont conservées.
pub fn supprimer(c: &Connection, id: &str) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(erreur_base)?;
    if !crate::corbeille::garder(&tx, "composant", id)? {
        return Err("Composant introuvable.".into());
    }
    tx.execute("DELETE FROM composant WHERE id=?1", [id])
        .map_err(erreur_base)?;
    tx.commit().map_err(erreur_base)
}

/// Règles de copropriété de la propriété : responsabilité par défaut selon le type de composant.
pub fn regles(c: &Connection, propriete_id: &str) -> Result<BTreeMap<String, String>, String> {
    let json: Option<String> = c
        .query_row(
            "SELECT regles_copropriete FROM propriete WHERE id=?1",
            [propriete_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(erreur_base)?
        .ok_or("Propriété introuvable.")?;
    Ok(json
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default())
}

/// Fixe (ou retire, si `responsabilite` est absente) la règle d'un type pour la propriété.
/// Les composants existants ne changent pas : la règle ne vaut que pour les nouveaux.
pub fn definir_regle(
    c: &Connection,
    propriete_id: &str,
    type_id: &str,
    responsabilite: Option<&str>,
) -> Result<BTreeMap<String, String>, String> {
    let mut r = regles(c, propriete_id)?;
    if !existe(
        c,
        "SELECT 1 FROM type_composant WHERE id=?1 AND retire=0",
        type_id,
    )? {
        return Err("Type de composant : valeur inconnue.".into());
    }
    match responsabilite.filter(|x| !x.is_empty()) {
        Some(x) if RESPONSABILITES.contains(&x) => r.insert(type_id.into(), x.into()),
        Some(_) => return Err("Responsabilité : valeur inconnue.".into()),
        None => r.remove(type_id),
    };
    let json = serde_json::to_string(&r).map_err(erreur_base)?;
    c.execute(
        "UPDATE propriete SET regles_copropriete=?2 WHERE id=?1",
        params![propriete_id, json],
    )
    .map_err(erreur_base)?;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, propriete};

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn base() -> (tempfile::TempDir, Connection, String) {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        let p = propriete::creer(
            &c,
            &propriete::Saisie {
                nom: "M".into(),
                type_logement: "maison".into(),
                adresse: None,
                region: None,
                annee_construction: None,
                superficie_m2: None,
                etages: None,
                sous_sol: None,
                terrain_m2: None,
                notes: None,
            },
        )
        .unwrap();
        (d, c, p.id)
    }

    fn saisie(pid: &str) -> Saisie {
        Saisie {
            propriete_id: pid.into(),
            type_id: "tc-toiture".into(),
            libelle: Some(" Toit principal ".into()),
            description: None,
            marque: None,
            modele: None,
            date_installation: None,
            date_remplacement: None,
            duree_vie_ans: None,
            statut: None,
            responsabilite: None,
        }
    }

    #[test]
    fn le_referentiel_est_disponible_et_extensible() {
        let (_d, c, _) = base();
        let n = types(&c).unwrap().len();
        assert!(n >= 10);
        c.execute_batch(
            "INSERT INTO type_composant VALUES ('x','piscine','Piscine','Pool',0);
             INSERT INTO type_composant VALUES ('y','vieux','Vieux','Old',1);",
        )
        .unwrap();
        assert_eq!(types(&c).unwrap().len(), n + 1); // le type retiré est masqué
    }

    #[test]
    fn creation_modification_suppression() {
        let (_d, c, pid) = base();
        let mut s = saisie(&pid);
        s.date_installation = Some("2020-02-29".into());
        s.duree_vie_ans = Some(25);
        s.marque = Some(" Acme ".into());
        let k = creer(&c, &s).unwrap();
        assert_eq!(k.libelle.as_deref(), Some("Toit principal"));
        assert_eq!(k.marque.as_deref(), Some("Acme"));
        assert_eq!(k.statut, "en_service");
        assert_eq!(k.remplacement_prevu.as_deref(), Some("2045-02-28"));
        assert_eq!(lister(&c, &pid).unwrap()[0], k);

        let mut m = saisie("ignoré");
        m.type_id = "tc-chauffage".into();
        m.statut = Some("a_remplacer".into());
        let k2 = modifier(&c, &k.id, &m).unwrap();
        assert_eq!(k2.propriete_id, pid);
        assert_eq!(k2.statut, "a_remplacer");
        assert_eq!(lister(&c, &pid).unwrap()[0], k2);
        let resp: String = c
            .query_row(
                "SELECT responsabilite FROM composant WHERE id=?1",
                [&k.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(resp, "a_verifier");
        assert!(k.alerte_responsabilite && k2.alerte_responsabilite);

        supprimer(&c, &k.id).unwrap();
        assert!(lister(&c, &pid).unwrap().is_empty());
        assert!(supprimer(&c, &k.id).is_err());
        assert!(modifier(&c, &k.id, &m).is_err());
    }

    #[test]
    fn la_validation_refuse_les_valeurs_invalides() {
        let (_d, c, pid) = base();
        let cas: [fn(&mut Saisie); 10] = [
            |s| s.propriete_id = "inconnue".into(),
            |s| s.type_id = "inconnu".into(),
            |s| s.statut = Some("casse".into()),
            |s| s.duree_vie_ans = Some(0),
            |s| s.duree_vie_ans = Some(201),
            |s| s.date_installation = Some("2021-02-29".into()),
            |s| s.date_installation = Some("2021-2-1".into()),
            |s| s.marque = Some("x".repeat(101)),
            |s| {
                s.date_installation = Some("2020-05-01".into());
                s.date_remplacement = Some("2020-04-30".into());
            },
            |s| s.description = Some("x".repeat(2001)),
        ];
        for (i, modif) in cas.iter().enumerate() {
            let mut s = saisie(&pid);
            modif(&mut s);
            assert!(creer(&c, &s).is_err(), "cas {i} accepté à tort");
        }
        assert!(lister(&c, &pid).unwrap().is_empty());
    }

    #[test]
    fn la_responsabilite_est_saisissable_et_alerte_si_a_verifier() {
        let (_d, c, pid) = base();
        let mut s = saisie(&pid);
        s.responsabilite = Some("commune_restreinte".into());
        let k = creer(&c, &s).unwrap();
        assert_eq!(k.responsabilite, "commune_restreinte");
        assert!(!k.alerte_responsabilite);
        assert_eq!(lister(&c, &pid).unwrap()[0], k);
        // Absente à la modification : la valeur est conservée.
        s.responsabilite = None;
        assert_eq!(
            modifier(&c, &k.id, &s).unwrap().responsabilite,
            "commune_restreinte"
        );
        s.responsabilite = Some("privative".into());
        assert_eq!(modifier(&c, &k.id, &s).unwrap().responsabilite, "privative");
        s.responsabilite = Some("autre".into());
        assert!(creer(&c, &s).is_err() && modifier(&c, &k.id, &s).is_err());
    }

    #[test]
    fn les_regles_de_copropriete_s_adaptent_par_propriete() {
        let (_d, c, pid) = base();
        let autre = propriete::creer(
            &c,
            &propriete::Saisie {
                nom: "B".into(),
                type_logement: "condo".into(),
                adresse: None,
                region: None,
                annee_construction: None,
                superficie_m2: None,
                etages: None,
                sous_sol: None,
                terrain_m2: None,
                notes: None,
            },
        )
        .unwrap()
        .id;
        assert!(regles(&c, &pid).unwrap().is_empty());
        definir_regle(&c, &pid, "tc-toiture", Some("commune")).unwrap();
        // Maison individuelle : la règle reste en base mais ne s'applique pas (DOM-120).
        assert_eq!(
            creer(&c, &saisie(&pid)).unwrap().responsabilite,
            "a_verifier"
        );
        c.execute(
            "UPDATE propriete SET type_logement = 'condo' WHERE id = ?1",
            [&pid],
        )
        .unwrap();
        // La règle fixe le défaut des nouveaux composants de ce type, pour cette propriété seulement.
        assert_eq!(creer(&c, &saisie(&pid)).unwrap().responsabilite, "commune");
        assert_eq!(
            creer(&c, &saisie(&autre)).unwrap().responsabilite,
            "a_verifier"
        );
        let mut s = saisie(&pid);
        s.type_id = "tc-chauffage".into();
        assert_eq!(creer(&c, &s).unwrap().responsabilite, "a_verifier");
        // Retrait de la règle ; valeurs invalides refusées.
        assert!(
            definir_regle(&c, &pid, "tc-toiture", None)
                .unwrap()
                .is_empty()
        );
        assert!(definir_regle(&c, &pid, "tc-toiture", Some("x")).is_err());
        assert!(definir_regle(&c, &pid, "inconnu", Some("commune")).is_err());
        assert!(definir_regle(&c, "inconnue", "tc-toiture", Some("commune")).is_err());
    }

    #[test]
    fn le_remplacement_prevu_pour_le_moteur() {
        let p = remplacement_prevu;
        assert_eq!(
            p(Some("2020-03-15"), None, Some(10)).as_deref(),
            Some("2030-03-15")
        );
        assert_eq!(
            p(Some("2020-02-29"), None, Some(1)).as_deref(),
            Some("2021-02-28")
        );
        assert_eq!(
            p(Some("2020-02-29"), None, Some(4)).as_deref(),
            Some("2024-02-29")
        );
        // La date de remplacement saisie l'emporte sur le calcul.
        assert_eq!(
            p(Some("2020-03-15"), Some("2026-01-01"), Some(10)).as_deref(),
            Some("2026-01-01")
        );
        assert_eq!(p(None, None, Some(10)), None);
        assert_eq!(p(Some("2020-03-15"), None, None), None);
    }

    #[test]
    fn la_suppression_de_la_propriete_emporte_les_composants() {
        let (_d, c, pid) = base();
        creer(&c, &saisie(&pid)).unwrap();
        propriete::supprimer(&c, &pid).unwrap();
        let n: i64 = c
            .query_row("SELECT count(*) FROM composant", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }
}
