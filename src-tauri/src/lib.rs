#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application Tauri");
}

#[cfg(test)]
mod tests {
    // Vérifie que le moteur SQLite embarqué est bien SQLCipher (DOM-81).
    #[test]
    fn sqlcipher_est_embarque() {
        let c = rusqlite::Connection::open_in_memory().unwrap();
        let v: String = c
            .query_row("PRAGMA cipher_version", [], |r| r.get(0))
            .unwrap();
        assert!(!v.is_empty());
    }
}
