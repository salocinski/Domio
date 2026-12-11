//! Stockage des secrets Telegram dans le Gestionnaire d'informations d'identification Windows.
//! Le jeton n'est jamais écrit en base, dans l'archive ni dans les journaux (ADR 0004).
//!
//! shortcut: l'identifiant de conversation est rangé ici faute de base locale (DOM-46) ;
//! à déplacer dans `preference` quand elle existera.

use keyring::Entry;

const SERVICE: &str = "ca.domio.app";

fn entree(nom: &str) -> Result<Entry, String> {
    Entry::new(SERVICE, nom)
        .map_err(|_| "Gestionnaire d'informations d'identification indisponible.".to_string())
}

pub fn lire(nom: &str) -> Result<Option<String>, String> {
    match entree(nom)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err("Lecture du secret impossible.".to_string()),
    }
}

const CLE_BASE: &str = "base_cle";

/// Clé de la base locale. Créée au premier lancement ; si la base existe mais pas sa clé,
/// on refuse d'en inventer une (cela rendrait les données illisibles sans prévenir).
pub fn cle_base(base_existe: bool) -> Result<String, String> {
    if let Some(cle) = lire(CLE_BASE)? {
        return Ok(cle);
    }
    if base_existe {
        return Err("Clé de la base introuvable : restaurez une archive .domio.".to_string());
    }
    let mut octets = [0u8; 32];
    getrandom::fill(&mut octets).map_err(|_| "Génération de la clé impossible.".to_string())?;
    let cle: String = octets.iter().map(|b| format!("{b:02x}")).collect();
    ecrire(CLE_BASE, &cle)?;
    Ok(cle)
}

pub fn ecrire(nom: &str, valeur: &str) -> Result<(), String> {
    entree(nom)?
        .set_password(valeur)
        .map_err(|_| "Écriture du secret impossible.".to_string())
}
