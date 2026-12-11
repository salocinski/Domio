//! Journal local (ADR 0008) : une ligne `secondes_unix<TAB>code` par évènement.
//! Aucun contenu métier, adresse, jeton ni message d'erreur réseau : codes fixes seulement.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const MAX_OCTETS: u64 = 256 * 1024;
static CHEMIN: OnceLock<PathBuf> = OnceLock::new();

/// Fixe l'emplacement du journal et installe la capture des plantages (panics).
pub fn init(dossier: &Path) {
    if CHEMIN.set(dossier.join("domio.journal")).is_err() {
        return;
    }
    std::panic::set_hook(Box::new(|_| consigner("plantage")));
}

/// N'échoue jamais : un journal indisponible ne doit pas bloquer l'application (ADR 0004).
pub fn consigner(code: &str) {
    if let Some(chemin) = CHEMIN.get() {
        let _ = ecrire(chemin, code);
    }
}

fn ecrire(chemin: &Path, code: &str) -> std::io::Result<()> {
    // shortcut: une seule archive (.1) conservée, suffisant pour un journal de codes ; à revoir si besoin d'historique.
    if std::fs::metadata(chemin).is_ok_and(|m| m.len() > MAX_OCTETS) {
        std::fs::rename(chemin, chemin.with_extension("journal.1"))?;
    }
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(chemin)?;
    writeln!(f, "{t}\t{code}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ajoute_une_ligne_et_fait_tourner_le_fichier() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("domio.journal");
        ecrire(&p, "a").unwrap();
        ecrire(&p, "b").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap().lines().count(), 2);
        std::fs::write(&p, vec![b'x'; MAX_OCTETS as usize + 1]).unwrap();
        ecrire(&p, "c").unwrap();
        assert!(d.path().join("domio.journal.1").exists());
        assert_eq!(std::fs::read_to_string(&p).unwrap().lines().count(), 1);
    }
}
