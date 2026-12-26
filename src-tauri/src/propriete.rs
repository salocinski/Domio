//! Propriétés : création, modification, suppression et liste (DOM-016, schéma ADR 0005).
//! Seuls le nom et le type de logement sont obligatoires : configuration progressive (DOM-018).

use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

pub const TYPES_LOGEMENT: [&str; 4] = ["maison", "jumelee", "rangee", "condo"];
pub const SOUS_SOLS: [&str; 3] = ["aucun", "non_fini", "fini"];
/// Régions administratives du Québec (codes officiels 01 à 17).
pub const REGIONS: [&str; 17] = [
    "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12", "13", "14", "15", "16",
    "17",
];

/// Saisie de l'utilisateur : tout vient de l'interface et est donc revalidé ici.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saisie {
    pub nom: String,
    pub type_logement: String,
    pub adresse: Option<String>,
    pub region: Option<String>,
    pub annee_construction: Option<i64>,
    pub superficie_m2: Option<i64>,
    pub etages: Option<i64>,
    pub sous_sol: Option<String>,
    pub terrain_m2: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Propriete {
    pub id: String,
    pub nom: String,
    pub type_logement: String,
    pub adresse: Option<String>,
    pub region: Option<String>,
    pub annee_construction: Option<i64>,
    pub superficie_m2: Option<i64>,
    pub etages: Option<i64>,
    pub sous_sol: Option<String>,
    pub terrain_m2: Option<i64>,
    pub notes: Option<String>,
}

const COLONNES: &str = "id, nom, type_logement, adresse, region, annee_construction, superficie_m2, etages, sous_sol, terrain_m2, notes";

fn depuis_ligne(r: &Row) -> rusqlite::Result<Propriete> {
    Ok(Propriete {
        id: r.get(0)?,
        nom: r.get(1)?,
        type_logement: r.get(2)?,
        adresse: r.get(3)?,
        region: r.get(4)?,
        annee_construction: r.get(5)?,
        superficie_m2: r.get(6)?,
        etages: r.get(7)?,
        sous_sol: r.get(8)?,
        terrain_m2: r.get(9)?,
        notes: r.get(10)?,
    })
}

/// Texte facultatif : espaces retirés, vide devient absent, longueur bornée.
pub(crate) fn texte(v: &Option<String>, max: usize, champ: &str) -> Result<Option<String>, String> {
    let v = v.as_deref().map(str::trim).filter(|s| !s.is_empty());
    match v {
        Some(s) if s.chars().count() > max => Err(format!("{champ} : {max} caractères au plus.")),
        _ => Ok(v.map(String::from)),
    }
}

pub(crate) fn borne(
    v: Option<i64>,
    min: i64,
    max: i64,
    champ: &str,
) -> Result<Option<i64>, String> {
    match v {
        Some(n) if !(min..=max).contains(&n) => {
            Err(format!("{champ} : valeur entre {min} et {max} attendue."))
        }
        _ => Ok(v),
    }
}

fn dans_liste(v: &Option<String>, liste: &[&str], champ: &str) -> Result<Option<String>, String> {
    match v.as_deref().filter(|s| !s.is_empty()) {
        Some(s) if !liste.contains(&s) => Err(format!("{champ} : valeur inconnue.")),
        other => Ok(other.map(String::from)),
    }
}

/// Année civile courante (UTC), sans dépendance de dates.
pub(crate) fn annee_courante() -> i64 {
    let s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    1970 + s / 31_556_952
}

/// Valide et normalise la saisie ; renvoie la propriété sans identifiant.
pub fn valider(s: &Saisie) -> Result<Propriete, String> {
    let nom = s.nom.trim();
    if nom.is_empty() {
        return Err("Nom : obligatoire.".into());
    }
    if nom.chars().count() > 100 {
        return Err("Nom : 100 caractères au plus.".into());
    }
    if !TYPES_LOGEMENT.contains(&s.type_logement.as_str()) {
        return Err("Type de logement : valeur inconnue.".into());
    }
    Ok(Propriete {
        id: String::new(),
        nom: nom.into(),
        type_logement: s.type_logement.clone(),
        adresse: texte(&s.adresse, 200, "Adresse")?,
        region: dans_liste(&s.region, &REGIONS, "Région")?,
        annee_construction: borne(
            s.annee_construction,
            1600,
            annee_courante(),
            "Année de construction",
        )?,
        superficie_m2: borne(s.superficie_m2, 1, 100_000, "Superficie")?,
        etages: borne(s.etages, 1, 20, "Étages")?,
        sous_sol: dans_liste(&s.sous_sol, &SOUS_SOLS, "Sous-sol")?,
        terrain_m2: borne(s.terrain_m2, 1, 100_000_000, "Terrain")?,
        notes: texte(&s.notes, 2000, "Notes")?,
    })
}

pub(crate) fn erreur_base<E>(_: E) -> String {
    "Base locale : opération impossible.".into()
}

fn nouvel_id() -> Result<String, String> {
    let mut o = [0u8; 16];
    getrandom::fill(&mut o).map_err(|_| "Génération d'identifiant impossible.".to_string())?;
    Ok(o.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn lister(c: &Connection) -> Result<Vec<Propriete>, String> {
    let sql = format!("SELECT {COLONNES} FROM propriete ORDER BY nom COLLATE NOCASE, created_at");
    let mut st = c.prepare(&sql).map_err(erreur_base)?;
    st.query_map([], depuis_ligne)
        .map_err(erreur_base)?
        .collect::<Result<_, _>>()
        .map_err(erreur_base)
}

pub fn creer(c: &Connection, s: &Saisie) -> Result<Propriete, String> {
    let mut p = valider(s)?;
    p.id = nouvel_id()?;
    c.execute(
        "INSERT INTO propriete (id, nom, type_logement, adresse, region, annee_construction, superficie_m2, etages, sous_sol, terrain_m2, notes, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11, strftime('%Y-%m-%dT%H:%M:%SZ','now'), strftime('%Y-%m-%dT%H:%M:%SZ','now'))",
        params![p.id, p.nom, p.type_logement, p.adresse, p.region, p.annee_construction,
                p.superficie_m2, p.etages, p.sous_sol, p.terrain_m2, p.notes],
    )
    .map_err(erreur_base)?;
    Ok(p)
}

pub fn modifier(c: &Connection, id: &str, s: &Saisie) -> Result<Propriete, String> {
    let mut p = valider(s)?;
    p.id = id.into();
    let n = c
        .execute(
            "UPDATE propriete SET nom=?2, type_logement=?3, adresse=?4, region=?5, annee_construction=?6,
               superficie_m2=?7, etages=?8, sous_sol=?9, terrain_m2=?10, notes=?11,
               updated_at=strftime('%Y-%m-%dT%H:%M:%SZ','now')
             WHERE id=?1",
            params![p.id, p.nom, p.type_logement, p.adresse, p.region, p.annee_construction,
                    p.superficie_m2, p.etages, p.sous_sol, p.terrain_m2, p.notes],
        )
        .map_err(erreur_base)?;
    if n == 0 {
        return Err("Propriété introuvable.".into());
    }
    Ok(p)
}

/// Supprime la propriété ; ses composants, échéances et réalisations partent avec (ON DELETE CASCADE).
pub fn supprimer(c: &Connection, id: &str) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(erreur_base)?;
    if !crate::corbeille::garder(&tx, "propriete", id)? {
        return Err("Propriété introuvable.".into());
    }
    tx.execute("DELETE FROM propriete WHERE id=?1", [id])
        .map_err(erreur_base)?;
    tx.commit().map_err(erreur_base)
}

/// Synthèse d'une propriété pour le tableau de bord consolidé (DOM-017).
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Synthese {
    pub id: String,
    pub nom: String,
    pub type_logement: String,
    pub composants: i64,
    /// Échéances non terminées.
    pub a_faire: i64,
    /// Échéances non terminées dont la date est passée.
    pub en_retard: i64,
}

/// Une ligne par propriété, tri identique à `lister`. Compte en SQL : pas de chargement des échéances.
pub fn synthese(c: &Connection) -> Result<Vec<Synthese>, String> {
    let mut st = c
        .prepare(
            "SELECT p.id, p.nom,
               (SELECT count(*) FROM composant WHERE propriete_id = p.id),
               (SELECT count(*) FROM occurrence o WHERE propriete_id = p.id AND statut <> 'terminee'
                  AND NOT EXISTS(SELECT 1 FROM tache_masquee_effective m WHERE m.propriete_id = o.propriete_id AND m.tache_id = o.tache_id)),
               (SELECT count(*) FROM occurrence o WHERE propriete_id = p.id AND statut <> 'terminee' AND echeance < date('now')
                  AND NOT EXISTS(SELECT 1 FROM tache_masquee_effective m WHERE m.propriete_id = o.propriete_id AND m.tache_id = o.tache_id)),
               p.type_logement
             FROM propriete p ORDER BY p.nom COLLATE NOCASE, p.created_at",
        )
        .map_err(erreur_base)?;
    st.query_map([], |r| {
        Ok(Synthese {
            id: r.get(0)?,
            nom: r.get(1)?,
            composants: r.get(2)?,
            a_faire: r.get(3)?,
            en_retard: r.get(4)?,
            type_logement: r.get(5)?,
        })
    })
    .map_err(erreur_base)?
    .collect::<Result<_, _>>()
    .map_err(erreur_base)
}

#[cfg(test)]
pub fn lire(c: &Connection, id: &str) -> Option<Propriete> {
    use rusqlite::OptionalExtension;
    let sql = format!("SELECT {COLONNES} FROM propriete WHERE id=?1");
    c.query_row(&sql, [id], depuis_ligne).optional().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn saisie(nom: &str) -> Saisie {
        Saisie {
            nom: nom.into(),
            type_logement: "maison".into(),
            adresse: None,
            region: None,
            annee_construction: None,
            superficie_m2: None,
            etages: None,
            sous_sol: None,
            terrain_m2: None,
            notes: None,
        }
    }

    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        (d, c)
    }

    #[test]
    fn creation_modification_suppression() {
        let (_d, c) = base();
        let mut s = saisie("  Chalet  ");
        s.adresse = Some(" 1 rue A ".into());
        s.region = Some("03".into());
        s.annee_construction = Some(1985);
        s.sous_sol = Some("fini".into());
        let p = creer(&c, &s).unwrap();
        assert_eq!(p.nom, "Chalet");
        assert_eq!(lire(&c, &p.id).unwrap(), p);
        assert_eq!(lister(&c).unwrap().len(), 1);

        let mut m = saisie("Maison");
        m.type_logement = "condo".into();
        let p2 = modifier(&c, &p.id, &m).unwrap();
        assert_eq!(lire(&c, &p.id).unwrap(), p2);
        assert_eq!(p2.adresse, None);

        supprimer(&c, &p.id).unwrap();
        assert!(lire(&c, &p.id).is_none());
        assert!(supprimer(&c, &p.id).is_err());
        assert!(modifier(&c, &p.id, &m).is_err());
    }

    #[test]
    fn la_validation_refuse_les_valeurs_invalides() {
        let (_d, c) = base();
        let cas: [fn(&mut Saisie); 11] = [
            |s| s.nom = "   ".into(),
            |s| s.nom = "x".repeat(101),
            |s| s.type_logement = "chateau".into(),
            |s| s.region = Some("99".into()),
            |s| s.sous_sol = Some("cave".into()),
            |s| s.annee_construction = Some(1500),
            |s| s.annee_construction = Some(annee_courante() + 1),
            |s| s.superficie_m2 = Some(0),
            |s| s.etages = Some(-1),
            |s| s.terrain_m2 = Some(0),
            |s| s.adresse = Some("x".repeat(201)),
        ];
        for (i, modif) in cas.iter().enumerate() {
            let mut s = saisie("Maison");
            modif(&mut s);
            assert!(creer(&c, &s).is_err(), "cas {i} accepté à tort");
        }
        assert!(lister(&c).unwrap().is_empty());
    }

    #[test]
    fn les_types_de_logement_prevus_sont_acceptes() {
        for t in TYPES_LOGEMENT {
            let mut s = saisie("M");
            s.type_logement = t.into();
            assert!(valider(&s).is_ok());
        }
    }

    #[test]
    fn la_synthese_consolide_chaque_propriete() {
        let (_d, c) = base();
        let a = creer(&c, &saisie("Alpha")).unwrap();
        let b = creer(&c, &saisie("Beta")).unwrap();
        c.execute_batch(&format!(
            "INSERT INTO type_composant (id, code, libelle_fr, libelle_en) VALUES ('tc','toit','Toit','Roof');
             INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES ('c','ext',1,'Ext','Ext');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence)
               VALUES ('t','x','c',1,'annee','obligatoire','debutant');
             INSERT INTO composant (id, propriete_id, type_id, created_at, updated_at) VALUES ('co','{a}','tc','t','t');
             INSERT INTO occurrence (id, propriete_id, composant_id, tache_id, echeance, statut, created_at, updated_at) VALUES ('o1','{a}','co','t','2000-01-01','a_faire','t','t');
             INSERT INTO occurrence (id, propriete_id, composant_id, tache_id, echeance, statut, created_at, updated_at) VALUES ('o2','{a}','co','t','2000-02-01','terminee','t','t');
             INSERT INTO occurrence (id, propriete_id, composant_id, tache_id, echeance, statut, created_at, updated_at) VALUES ('o3','{a}','co','t','2999-01-01','planifiee','t','t');",
            a = a.id
        ))
        .unwrap();
        let s = synthese(&c).unwrap();
        assert_eq!(
            (
                s[0].nom.as_str(),
                s[0].composants,
                s[0].a_faire,
                s[0].en_retard
            ),
            ("Alpha", 1, 2, 1)
        );
        assert_eq!(
            (
                s[1].id.as_str(),
                s[1].composants,
                s[1].a_faire,
                s[1].en_retard
            ),
            (b.id.as_str(), 0, 0, 0)
        );
    }

    #[test]
    fn la_suppression_d_une_propriete_n_atteint_pas_les_autres() {
        // Isolation des propriétés (PRD §7.3, DOM-059) : la cascade reste cantonnée à la propriété visée.
        let (_d, c) = base();
        let a = creer(&c, &saisie("A")).unwrap();
        let b = creer(&c, &saisie("B")).unwrap();
        c.execute_batch(&format!(
            "INSERT INTO type_composant (id, code, libelle_fr, libelle_en) VALUES ('tc','t_iso','Toit','Roof');
             INSERT INTO composant (id,propriete_id,type_id,responsabilite,created_at,updated_at) VALUES ('ca','{}','tc','a_verifier','t','t'),('cb','{}','tc','a_verifier','t','t');",
            a.id, b.id
        ))
        .unwrap();
        supprimer(&c, &a.id).unwrap();
        let restants: Vec<String> = c
            .prepare("SELECT propriete_id FROM composant")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(restants, vec![b.id]);
    }

    #[test]
    fn la_suppression_emporte_les_composants() {
        let (_d, c) = base();
        let p = creer(&c, &saisie("M")).unwrap();
        c.execute_batch(&format!(
            "INSERT INTO type_composant (id, code, libelle_fr, libelle_en) VALUES ('tc','t_essai','Toit','Roof');
             INSERT INTO composant (id,propriete_id,type_id,responsabilite,created_at,updated_at) VALUES ('co','{}','tc','a_verifier','t','t');",
            p.id
        ))
        .unwrap();
        supprimer(&c, &p.id).unwrap();
        let n: i64 = c
            .query_row("SELECT count(*) FROM composant", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }
}
