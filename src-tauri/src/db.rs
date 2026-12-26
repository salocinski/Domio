//! Base locale SQLCipher : ouverture, clé, migrations (ADR 0004 et 0005, DOM-46).

use rusqlite::Connection;
use std::path::Path;
use std::time::Duration;

/// Migrations numérotées, appliquées dans l'ordre. Elles n'avancent que : jamais de retour arrière.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_propriete_champs.sql"),
    include_str!("../migrations/0003_tache_fiche.sql"),
    include_str!("../migrations/0004_tache_recours.sql"),
    include_str!("../migrations/0005_propriete_info.sql"),
    include_str!("../migrations/0006_composant_champs.sql"),
    include_str!("../migrations/0007_composant_responsabilite.sql"),
    include_str!("../migrations/0008_composant_documents.sql"),
    include_str!("../migrations/0009_guide_fiche.sql"),
    include_str!("../migrations/0010_intervention.sql"),
    include_str!("../migrations/0012_realisation_intervention.sql"),
    include_str!("../migrations/0013_intervention_suivi.sql"),
    include_str!("../migrations/0014_tache_perso.sql"),
    include_str!("../migrations/0015_frequence_personnalisee.sql"),
    include_str!("../migrations/0016_tache_masquee.sql"),
    include_str!("../migrations/0018_corbeille.sql"),
    include_str!("../migrations/0019_frequence_par_propriete.sql"),
];

pub fn ouvrir(chemin: &Path, cle_hex: &str) -> Result<Connection, String> {
    ouvrir_avec(chemin, cle_hex, MIGRATIONS)
}

fn ouvrir_avec(chemin: &Path, cle_hex: &str, migrations: &[&str]) -> Result<Connection, String> {
    if cle_hex.is_empty() || !cle_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Clé de base invalide.".into());
    }
    let erreur = |_| "Base locale inutilisable.".to_string();
    let conn = Connection::open(chemin).map_err(erreur)?;
    // Forme « clé brute » de SQLCipher : la valeur est validée hexadécimale ci-dessus.
    conn.execute_batch(&format!("PRAGMA key = \"x'{cle_hex}'\";"))
        .map_err(erreur)?;
    // Une clé fausse ou un fichier non chiffré échoue dès la première lecture.
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
        r.get::<_, i64>(0)
    })
    .map_err(|_| "Base illisible : clé incorrecte ou fichier corrompu.".to_string())?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(erreur)?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get::<_, String>(0))
        .map_err(erreur)?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(erreur)?;
    migrer(&conn, chemin, migrations)?;
    Ok(conn)
}

fn migrer(conn: &Connection, chemin: &Path, migrations: &[&str]) -> Result<(), String> {
    let erreur = |_| "Migration de la base impossible.".to_string();
    let version: usize = conn
        .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
        .map_err(erreur)? as usize;
    if version > migrations.len() {
        return Err("Base plus récente que l'application : mettez l'application à jour.".into());
    }
    if version == migrations.len() {
        return Ok(());
    }
    if version > 0 {
        // Copie avant toute migration qui touche des données existantes (ADR 0005 §4).
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .map_err(erreur)?;
        std::fs::copy(
            chemin,
            chemin.with_extension(format!("avant-v{version}.bak")),
        )
        .map_err(|_| "Sauvegarde avant migration impossible.".to_string())?;
    }
    for (i, sql) in migrations.iter().enumerate().skip(version) {
        let lot = format!("BEGIN;\n{sql}\nPRAGMA user_version = {};\nCOMMIT;", i + 1);
        if conn.execute_batch(&lot).is_err() {
            let _ = conn.execute_batch("ROLLBACK;");
            return Err(format!(
                "Migration {:04} en échec : base laissée inchangée.",
                i + 1
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn base() -> (tempfile::TempDir, std::path::PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("domio.db");
        (d, p)
    }

    fn nombre(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn la_migration_initiale_cree_le_schema() {
        let (_d, p) = base();
        let c = ouvrir(&p, CLE).unwrap();
        assert_eq!(nombre(&c, "PRAGMA user_version"), 17);
        assert_eq!(
            nombre(&c, "SELECT count(*) FROM sqlite_master WHERE type='table'"),
            25
        );
        assert_eq!(
            nombre(
                &c,
                "SELECT count(*) FROM meta WHERE cle='catalogue_version'"
            ),
            1
        );
    }

    #[test]
    fn la_reouverture_ne_remigre_pas() {
        let (_d, p) = base();
        drop(ouvrir(&p, CLE).unwrap());
        let c = ouvrir(&p, CLE).unwrap();
        assert_eq!(nombre(&c, "PRAGMA user_version"), 17);
        assert!(!p.with_extension("avant-v1.bak").exists());
    }

    #[test]
    fn la_base_est_chiffree_et_refuse_une_mauvaise_cle() {
        let (_d, p) = base();
        drop(ouvrir(&p, CLE).unwrap());
        let brut = std::fs::read(&p).unwrap();
        assert!(!brut.starts_with(b"SQLite format 3"));
        let autre = "ff".repeat(32);
        assert!(ouvrir(&p, &autre).is_err());
        assert!(ouvrir(&p, "pas-hexa").is_err());
    }

    #[test]
    fn les_donnees_sont_introuvables_en_clair_et_isolees_par_cle() {
        // Deux profils Windows = deux dossiers de données et deux clés (DOM-011).
        let (_da, pa) = base();
        let (_db, pb) = base();
        let cle_b = "ab".repeat(32);
        let a = ouvrir(&pa, CLE).unwrap();
        let b = ouvrir(&pb, &cle_b).unwrap();
        a.execute_batch(
            "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('pa','SecretA','maison','t','t');",
        )
        .unwrap();
        b.execute_batch(
            "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('pb','SecretB','maison','t','t');",
        )
        .unwrap();
        // Chaque base ne voit que ses propres données.
        assert_eq!(
            nombre(&a, "SELECT count(*) FROM propriete WHERE nom='SecretB'"),
            0
        );
        assert_eq!(
            nombre(&b, "SELECT count(*) FROM propriete WHERE nom='SecretA'"),
            0
        );
        // La clé d'un compte n'ouvre pas la base d'un autre.
        assert!(ouvrir(&pb, CLE).is_err());
        assert!(ouvrir(&pa, &cle_b).is_err());
        // Rien de lisible sur disque, journal WAL compris.
        drop((a, b));
        for p in [&pa, &pa.with_extension("db-wal")] {
            if let Ok(brut) = std::fs::read(p) {
                assert!(!brut.windows(7).any(|w| w == b"SecretA"));
            }
        }
    }

    #[test]
    fn aucun_secret_n_est_stocke_en_base() {
        // Le jeton Telegram vit dans le trousseau, jamais dans le schéma (ADR 0004, 0008 ; DOM-059).
        let (_d, p) = base();
        let c = ouvrir(&p, CLE).unwrap();
        let mut st = c
            .prepare("SELECT m.name || '.' || p.name FROM sqlite_master m, pragma_table_info(m.name) p WHERE m.type='table'")
            .unwrap();
        let colonnes: Vec<String> = st
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(!colonnes.is_empty());
        for col in colonnes {
            let l = col.to_lowercase();
            assert!(
                !["jeton", "token", "secret", "password", "mot_de_passe"]
                    .iter()
                    .any(|m| l.contains(m)),
                "colonne suspecte : {col}"
            );
        }
    }

    #[test]
    fn une_base_plus_recente_est_refusee() {
        let (_d, p) = base();
        let c = ouvrir(&p, CLE).unwrap();
        c.execute_batch("PRAGMA user_version = 99;").unwrap();
        drop(c);
        assert!(ouvrir(&p, CLE).unwrap_err().contains("plus récente"));
    }

    #[test]
    fn une_migration_en_echec_est_annulee_apres_sauvegarde() {
        let (_d, p) = base();
        let mauvaise = ["CREATE TABLE a (x INTEGER);", "CREATE TABLE a (x INTEGER);"];
        drop(ouvrir_avec(&p, CLE, &mauvaise[..1]).unwrap());
        let e = ouvrir_avec(&p, CLE, &mauvaise).unwrap_err();
        assert!(e.contains("0002"));
        let c = ouvrir_avec(&p, CLE, &mauvaise[..1]).unwrap();
        assert_eq!(nombre(&c, "PRAGMA user_version"), 1);
        assert!(p.with_extension("avant-v1.bak").exists());
    }

    #[test]
    fn la_frequence_globale_est_reprise_par_propriete() {
        let (_d, p) = base();
        let c = ouvrir_avec(&p, CLE, &MIGRATIONS[..16]).unwrap();
        c.execute_batch(
            r#"INSERT INTO categorie VALUES ('c','ext',1,'Ext','Ext');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES
               ('p','M','maison','t','t'), ('q','C','maison','t','t');
             INSERT INTO tache (id,code,categorie_id,frequence_valeur,frequence_unite,niveau,competence) VALUES
               ('t','x','c',1,'annee','recommandee','debutant');
             INSERT INTO tache (id,code,categorie_id,frequence_valeur,frequence_unite,niveau,competence,propriete_id)
               VALUES ('perso','y','c',1,'mois','recommandee','debutant','p');
             INSERT INTO frequence_personnalisee VALUES ('t',3,'mois','u'), ('perso',2,'jour','u');
             INSERT INTO corbeille (id, genre, supprime_le, contenu) VALUES ('e','propriete','t',
               '{"lignes":[["propriete",{"id":"z","nom":"Z","type_logement":"maison","created_at":"t","updated_at":"t"}]],"liens":[]}');"#,
        )
        .unwrap();
        drop(c);
        let c = ouvrir(&p, CLE).unwrap();
        assert_eq!(
            nombre(
                &c,
                "SELECT count(*) FROM frequence_personnalisee WHERE tache_id='t' AND frequence_valeur=3"
            ),
            2
        );
        assert_eq!(
            nombre(
                &c,
                "SELECT count(*) FROM frequence_personnalisee WHERE tache_id='perso' AND propriete_id='p'"
            ),
            1
        );
        assert_eq!(
            nombre(&c, "SELECT count(*) FROM frequence_personnalisee"),
            3
        );
        // La propriété à la corbeille revient avec le réglage.
        crate::corbeille::restaurer(&c, "e").unwrap();
        assert_eq!(
            nombre(
                &c,
                "SELECT frequence_valeur FROM frequence_personnalisee WHERE propriete_id='z' AND tache_id='t'"
            ),
            3
        );
    }

    #[test]
    fn les_contraintes_du_schema_sont_actives() {
        let (_d, p) = base();
        let c = ouvrir(&p, CLE).unwrap();
        c.execute_batch(
            "INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','Maison','maison','t','t');
             INSERT INTO type_composant VALUES ('tc','t_essai','Toit','Roof',0);
             INSERT INTO categorie VALUES ('c','ext',1,'Ext','Ext');
             INSERT INTO tache (id,code,categorie_id,article_id,frequence_valeur,frequence_unite,saison,niveau,competence,recours_pro,retiree)
               VALUES ('t','x','c',NULL,1,'annee',NULL,'obligatoire','debutant',0,0);
             INSERT INTO composant (id,propriete_id,type_id,responsabilite,created_at,updated_at) VALUES ('co','p','tc','a_verifier','t','t');
             INSERT INTO occurrence VALUES ('o1','p','co','t','2027-01-01',NULL,'a_faire','t','t');",
        )
        .unwrap();
        // Anti-doublon (DOM-028).
        assert!(c
            .execute_batch("INSERT INTO occurrence VALUES ('o2','p','co','t','2027-01-01',NULL,'a_faire','t','t');")
            .is_err());
        // Valeur hors énumération.
        assert!(
            c.execute_batch("UPDATE occurrence SET statut='inconnu';")
                .is_err()
        );
        // La suppression d'une propriété emporte ses composants et échéances.
        c.execute_batch("DELETE FROM propriete WHERE id='p';")
            .unwrap();
        assert_eq!(nombre(&c, "SELECT count(*) FROM composant"), 0);
        assert_eq!(nombre(&c, "SELECT count(*) FROM occurrence"), 0);
    }
}
