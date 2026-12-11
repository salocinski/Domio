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

pub fn ecrire(nom: &str, valeur: &str) -> Result<(), String> {
    entree(nom)?
        .set_password(valeur)
        .map_err(|_| "Écriture du secret impossible.".to_string())
}
