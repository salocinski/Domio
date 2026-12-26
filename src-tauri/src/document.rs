//! Documents et garantie d'un composant (DOM-021, PRD EPIC-03 et §8.2, ADR 0006 §2.4).
//!
//! Les fichiers sont copiés sous `documents/<sha256>.<ext>` du dossier de données (celui de la base) :
//! même schéma que les photos (chemin, empreinte, taille), donc exportés par l'archive .domio, qui
//! les chiffre. shortcut: les fichiers restent en clair sur le disque (comme les photos) ; chiffrer
//! chaque fichier si le modèle de menace dépasse le vol du disque (ADR 0008 §5).

use crate::archive::{chemin_sur, sha256_hex};
use crate::composant::{date, erreur_base, existe_composant, nouvel_id, texte};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

pub const TAILLE_MAX: u64 = 25 * 1024 * 1024;
pub const PAR_COMPOSANT: i64 = 50;
/// Volume total photos + documents (ADR 0006 §2.4) ; l'interface avertit à 80 %.
pub const VOLUME_MAX: i64 = 2 * 1024 * 1024 * 1024;
/// Liste blanche : aucun exécutable ni script ne peut être importé puis ouvert depuis l'application.
pub const EXTENSIONS: [&str; 8] = ["pdf", "png", "jpg", "jpeg", "webp", "txt", "docx", "xlsx"];

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: String,
    pub composant_id: String,
    pub nom: String,
    pub taille: i64,
    pub created_at: String,
}

pub struct Copie {
    pub nom: String,
    pub chemin: String,
    pub sha256: String,
    pub taille: i64,
}

/// Garantie d'un composant : `fin` est obligatoire à l'enregistrement ; une fin vide retire la garantie.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Garantie {
    pub debut: Option<String>,
    pub fin: Option<String>,
    pub fournisseur: Option<String>,
    pub notes: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dossier {
    pub garantie: Option<Garantie>,
    pub documents: Vec<Document>,
    /// Octets utilisés (photos + documents) et plafond, pour l'avertissement de l'interface.
    pub utilise: i64,
    pub limite: i64,
}

pub(crate) fn volume_utilise(c: &Connection) -> Result<i64, String> {
    c.query_row(
        "SELECT (SELECT COALESCE(SUM(taille),0) FROM photo) + (SELECT COALESCE(SUM(taille),0) FROM composant_document) + (SELECT COALESCE(SUM(taille),0) FROM intervention_photo)",
        [],
        |r| r.get(0),
    )
    .map_err(erreur_base)
}

pub(crate) fn dossier_donnees(c: &Connection) -> Result<PathBuf, String> {
    c.path()
        .and_then(|p| Path::new(p).parent())
        .map(Path::to_path_buf)
        .ok_or_else(|| "Dossier de données introuvable.".to_string())
}

fn exige_composant(c: &Connection, id: &str) -> Result<(), String> {
    if existe_composant(c, id)? {
        Ok(())
    } else {
        Err("Composant introuvable.".into())
    }
}

/// Copie un fichier sous `<sous_dossier>/<sha256>.<ext>` après contrôle du type, de la taille et du volume.
pub fn copier(
    c: &Connection,
    source: &Path,
    sous_dossier: &str,
    exts: &[&str],
) -> Result<Copie, String> {
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| exts.contains(&e.as_str()))
        .ok_or("Type de fichier non pris en charge.")?;
    let nom: String = source
        .file_name()
        .map(|n| n.to_string_lossy().chars().take(200).collect())
        .unwrap_or_default();
    let mut octets = Vec::new();
    std::fs::File::open(source)
        .and_then(|f| f.take(TAILLE_MAX + 1).read_to_end(&mut octets))
        .map_err(|_| "Fichier illisible.".to_string())?;
    if octets.len() as u64 > TAILLE_MAX {
        return Err("Fichier : 25 Mio au plus.".into());
    }
    let taille = octets.len() as i64;
    if volume_utilise(c)? + taille > VOLUME_MAX {
        return Err(
            "Stockage plein (2 Gio) : ajout refusé. Supprimez des documents ou des photos.".into(),
        );
    }
    let sha = sha256_hex(&octets);
    let chemin = format!("{sous_dossier}/{sha}.{ext}");
    let dest = dossier_donnees(c)?.join(&chemin);
    if !dest.exists() {
        std::fs::create_dir_all(dest.parent().ok_or("Chemin invalide.")?)
            .map_err(|_| "Écriture du fichier impossible.".to_string())?;
        let tmp = dest.with_extension("tmp");
        std::fs::write(&tmp, &octets)
            .and_then(|_| std::fs::rename(&tmp, &dest))
            .map_err(|_| "Écriture du fichier impossible.".to_string())?;
    }
    Ok(Copie {
        nom,
        chemin,
        sha256: sha,
        taille,
    })
}

/// Copie le fichier choisi dans le dossier de données après contrôle du type, de la taille et des quotas.
pub fn importer(c: &Connection, composant_id: &str, source: &Path) -> Result<Document, String> {
    exige_composant(c, composant_id)?;
    let n: i64 = c
        .query_row(
            "SELECT count(*) FROM composant_document WHERE composant_id=?1",
            [composant_id],
            |r| r.get(0),
        )
        .map_err(erreur_base)?;
    if n >= PAR_COMPOSANT {
        return Err("Limite atteinte : 50 documents par composant.".into());
    }
    let copie = copier(c, source, "documents", &EXTENSIONS)?;
    let d = Document {
        id: nouvel_id()?,
        composant_id: composant_id.into(),
        nom: copie.nom,
        taille: copie.taille,
        created_at: c
            .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now')", [], |r| {
                r.get(0)
            })
            .map_err(erreur_base)?,
    };
    c.execute(
        "INSERT INTO composant_document (id, composant_id, nom, chemin, sha256, taille, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![d.id, d.composant_id, d.nom, copie.chemin, copie.sha256, d.taille, d.created_at],
    )
    .map_err(erreur_base)?;
    Ok(d)
}

fn chemin_de(c: &Connection, id: &str) -> Result<String, String> {
    c.query_row(
        "SELECT chemin FROM composant_document WHERE id=?1",
        [id],
        |r| r.get(0),
    )
    .optional()
    .map_err(erreur_base)?
    .ok_or_else(|| "Document introuvable.".to_string())
}

/// Chemin absolu du fichier d'un document, pour l'ouvrir avec l'application par défaut de Windows.
pub fn fichier(c: &Connection, id: &str) -> Result<PathBuf, String> {
    let chemin = chemin_de(c, id)?;
    if !chemin_sur(&chemin) {
        return Err("Document introuvable.".into());
    }
    let p = dossier_donnees(c)?.join(chemin);
    if p.is_file() {
        Ok(p)
    } else {
        Err("Fichier du document introuvable sur le disque.".into())
    }
}

/// Met le document à la corbeille ; le fichier reste sur le disque jusqu'au vidage (DOM-119).
pub fn supprimer(c: &Connection, id: &str) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(erreur_base)?;
    if !crate::corbeille::garder(&tx, "document", id)? {
        return Err("Document introuvable.".into());
    }
    tx.execute("DELETE FROM composant_document WHERE id=?1", [id])
        .map_err(erreur_base)?;
    tx.commit().map_err(erreur_base)
}

fn lire_garantie(c: &Connection, composant_id: &str) -> Result<Option<Garantie>, String> {
    c.query_row(
        "SELECT debut, fin, fournisseur, notes FROM composant_garantie WHERE composant_id=?1",
        [composant_id],
        |r| {
            Ok(Garantie {
                debut: r.get(0)?,
                fin: r.get(1)?,
                fournisseur: r.get(2)?,
                notes: r.get(3)?,
            })
        },
    )
    .optional()
    .map_err(erreur_base)
}

pub fn dossier(c: &Connection, composant_id: &str) -> Result<Dossier, String> {
    exige_composant(c, composant_id)?;
    let mut st = c
        .prepare("SELECT id, composant_id, nom, taille, created_at FROM composant_document WHERE composant_id=?1 ORDER BY created_at, id")
        .map_err(erreur_base)?;
    let documents = st
        .query_map([composant_id], |r| {
            Ok(Document {
                id: r.get(0)?,
                composant_id: r.get(1)?,
                nom: r.get(2)?,
                taille: r.get(3)?,
                created_at: r.get(4)?,
            })
        })
        .map_err(erreur_base)?
        .collect::<Result<_, _>>()
        .map_err(erreur_base)?;
    Ok(Dossier {
        garantie: lire_garantie(c, composant_id)?,
        documents,
        utilise: volume_utilise(c)?,
        limite: VOLUME_MAX,
    })
}

/// Enregistre (ou retire, si la fin est vide) la garantie du composant ; valide la saisie.
pub fn enregistrer_garantie(
    c: &Connection,
    composant_id: &str,
    g: &Garantie,
) -> Result<Option<Garantie>, String> {
    exige_composant(c, composant_id)?;
    let Some(fin) = date(&g.fin, "Fin de garantie")? else {
        let tx = c.unchecked_transaction().map_err(erreur_base)?;
        if crate::corbeille::garder(&tx, "garantie", composant_id)? {
            tx.execute(
                "DELETE FROM composant_garantie WHERE composant_id=?1",
                [composant_id],
            )
            .map_err(erreur_base)?;
        }
        tx.commit().map_err(erreur_base)?;
        return Ok(None);
    };
    let debut = date(&g.debut, "Début de garantie")?;
    // Les dates AAAA-MM-JJ valides se comparent comme du texte.
    if debut.as_deref().is_some_and(|d| d > fin.as_str()) {
        return Err("Garantie : le début doit précéder la fin.".into());
    }
    let sortie = Garantie {
        debut,
        fin: Some(fin),
        fournisseur: texte(&g.fournisseur, 100, "Fournisseur")?,
        notes: texte(&g.notes, 500, "Conditions de garantie")?,
    };
    c.execute(
        "INSERT INTO composant_garantie (composant_id, debut, fin, fournisseur, notes, updated_at)
         VALUES (?1,?2,?3,?4,?5, strftime('%Y-%m-%dT%H:%M:%SZ','now'))
         ON CONFLICT(composant_id) DO UPDATE SET debut=?2, fin=?3, fournisseur=?4, notes=?5, updated_at=excluded.updated_at",
        params![composant_id, sortie.debut, sortie.fin, sortie.fournisseur, sortie.notes],
    )
    .map_err(erreur_base)?;
    Ok(Some(sortie))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{composant, db, propriete};

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// Base avec un composant ; le dossier temporaire sert aussi de dossier de données.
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
        let k = composant::creer(
            &c,
            &composant::Saisie {
                propriete_id: p.id,
                type_id: "tc-toiture".into(),
                libelle: None,
                description: None,
                marque: None,
                modele: None,
                date_installation: None,
                date_remplacement: None,
                duree_vie_ans: None,
                statut: None,
                responsabilite: None,
            },
        )
        .unwrap();
        (d, c, k.id)
    }

    fn fichier_test(d: &tempfile::TempDir, nom: &str, contenu: &[u8]) -> PathBuf {
        let p = d.path().join(nom);
        std::fs::write(&p, contenu).unwrap();
        p
    }

    #[test]
    fn ajout_consultation_et_suppression_partagee() {
        let (d, c, k) = base();
        let a = importer(&c, &k, &fichier_test(&d, "Facture.PDF", b"contenu")).unwrap();
        let b = importer(&c, &k, &fichier_test(&d, "copie.pdf", b"contenu")).unwrap();
        assert_eq!(a.nom, "Facture.PDF");
        let liste = dossier(&c, &k).unwrap();
        assert_eq!(liste.documents.len(), 2);
        assert_eq!(liste.utilise, 14);
        assert_eq!(
            std::fs::read(fichier(&c, &a.id).unwrap()).unwrap(),
            b"contenu"
        );
        // Même empreinte : le fichier survit tant qu'un document le référence.
        supprimer(&c, &a.id).unwrap();
        assert!(fichier(&c, &b.id).is_ok());
        supprimer(&c, &b.id).unwrap();
        crate::corbeille::vider(&c).unwrap();
        assert!(
            std::fs::read_dir(d.path().join("documents"))
                .unwrap()
                .next()
                .is_none()
        );
        assert!(supprimer(&c, &b.id).is_err());
    }

    #[test]
    fn types_taille_et_composant_sont_controles() {
        let (d, c, k) = base();
        assert!(importer(&c, &k, &fichier_test(&d, "virus.exe", b"x")).is_err());
        assert!(importer(&c, &k, &fichier_test(&d, "sans_extension", b"x")).is_err());
        let gros = vec![0u8; TAILLE_MAX as usize + 1];
        assert!(
            importer(&c, &k, &fichier_test(&d, "gros.pdf", &gros))
                .unwrap_err()
                .contains("25 Mio")
        );
        assert!(importer(&c, "inconnu", &fichier_test(&d, "a.pdf", b"x")).is_err());
        assert!(importer(&c, &k, &d.path().join("absent.pdf")).is_err());
        assert_eq!(dossier(&c, &k).unwrap().documents.len(), 0);
    }

    #[test]
    fn les_quotas_de_stockage_sont_respectes() {
        let (d, c, k) = base();
        for i in 0..PAR_COMPOSANT {
            importer(
                &c,
                &k,
                &fichier_test(&d, &format!("{i}.txt"), i.to_string().as_bytes()),
            )
            .unwrap();
        }
        assert!(
            importer(&c, &k, &fichier_test(&d, "de_trop.txt", b"z"))
                .unwrap_err()
                .contains("50 documents")
        );
        // Volume total : un document déjà énorme (photos comprises) bloque tout nouvel ajout.
        c.execute("UPDATE composant_document SET taille=?1 WHERE id=(SELECT id FROM composant_document LIMIT 1)", [VOLUME_MAX]).unwrap();
        c.execute("DELETE FROM composant_document WHERE id IN (SELECT id FROM composant_document WHERE taille<?1)", [VOLUME_MAX]).unwrap();
        assert!(
            importer(&c, &k, &fichier_test(&d, "plein.txt", b"z"))
                .unwrap_err()
                .contains("Stockage plein")
        );
    }

    #[test]
    fn la_garantie_est_validee_enregistree_puis_retiree() {
        let (_d, c, k) = base();
        let g = |debut: Option<&str>, fin: Option<&str>| Garantie {
            debut: debut.map(Into::into),
            fin: fin.map(Into::into),
            fournisseur: Some(" Acme ".into()),
            notes: None,
        };
        assert!(enregistrer_garantie(&c, &k, &g(None, Some("2030-02-30"))).is_err());
        assert!(enregistrer_garantie(&c, &k, &g(Some("2031-01-01"), Some("2030-01-01"))).is_err());
        assert!(enregistrer_garantie(&c, "inconnu", &g(None, Some("2030-01-01"))).is_err());
        let ok = enregistrer_garantie(&c, &k, &g(Some("2025-01-01"), Some("2030-01-01")))
            .unwrap()
            .unwrap();
        assert_eq!(ok.fournisseur.as_deref(), Some("Acme"));
        enregistrer_garantie(&c, &k, &g(None, Some("2032-06-01"))).unwrap();
        assert_eq!(
            dossier(&c, &k).unwrap().garantie.unwrap().fin.as_deref(),
            Some("2032-06-01")
        );
        assert_eq!(enregistrer_garantie(&c, &k, &g(None, None)).unwrap(), None);
        assert!(dossier(&c, &k).unwrap().garantie.is_none());
    }

    #[test]
    fn la_suppression_du_composant_emporte_documents_et_garantie() {
        let (d, c, k) = base();
        importer(&c, &k, &fichier_test(&d, "a.pdf", b"x")).unwrap();
        enregistrer_garantie(
            &c,
            &k,
            &Garantie {
                debut: None,
                fin: Some("2030-01-01".into()),
                fournisseur: None,
                notes: None,
            },
        )
        .unwrap();
        composant::supprimer(&c, &k).unwrap();
        for t in ["composant_document", "composant_garantie"] {
            let n: i64 = c
                .query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0);
        }
    }
}
