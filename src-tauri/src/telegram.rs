//! Client minimal de l'API Bot de Telegram (DOM-82).
//!
//! Le jeton figure dans l'URL des appels : aucune erreur remontée à l'appelant ne doit
//! contenir cette URL (voir `Erreur`, qui ne conserve jamais le texte de l'erreur HTTP).

use serde_json::{Value, json};
use std::time::Duration;

const API: &str = "https://api.telegram.org";
const _: () = assert!(
    API.as_bytes()[4] == b's',
    "Telegram : HTTPS obligatoire (DOM-011)"
);

#[derive(Debug, PartialEq)]
pub enum Erreur {
    JetonInvalide,
    WebhookActif,
    Reseau,
    Reponse,
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Erreur::JetonInvalide => "Jeton invalide ou révoqué.",
            Erreur::WebhookActif => {
                "Un webhook est actif sur ce bot : supprimez-le (BotFather ou setWebhook) pour lier la conversation."
            }
            Erreur::Reseau => "Telegram est injoignable (réseau ou délai dépassé).",
            Erreur::Reponse => "Réponse inattendue de Telegram.",
        })
    }
}

pub struct Client {
    base: String,
    agent: ureq::Agent,
}

impl Client {
    pub fn new(jeton: &str) -> Self {
        Self::avec_base(&format!("{API}/bot{jeton}"))
    }

    pub(crate) fn avec_base(base: &str) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into();
        Client {
            base: base.to_string(),
            agent,
        }
    }

    fn lire(res: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, Erreur> {
        match res {
            Ok(mut r) => r
                .body_mut()
                .read_json::<Value>()
                .map_err(|_| Erreur::Reponse),
            Err(ureq::Error::StatusCode(401 | 404)) => Err(Erreur::JetonInvalide),
            Err(ureq::Error::StatusCode(409)) => Err(Erreur::WebhookActif),
            Err(ureq::Error::StatusCode(_)) => Err(Erreur::Reponse),
            Err(_) => Err(Erreur::Reseau),
        }
    }

    /// Nom d'utilisateur du bot (`@nom`), ce qui valide aussi le jeton.
    pub fn bot(&self) -> Result<String, Erreur> {
        let v = Self::lire(self.agent.get(&format!("{}/getMe", self.base)).call())?;
        nom_du_bot(&v).ok_or(Erreur::Reponse)
    }

    pub fn mises_a_jour(&self) -> Result<Value, Erreur> {
        self.mises_a_jour_depuis(None)
    }

    /// Avec `offset`, Telegram oublie les mises à jour antérieures (acquittement).
    pub fn mises_a_jour_depuis(&self, offset: Option<i64>) -> Result<Value, Erreur> {
        let suite = offset.map_or(String::new(), |o| format!("&offset={o}"));
        Self::lire(
            self.agent
                .get(&format!("{}/getUpdates?limit=100{suite}", self.base))
                .call(),
        )
    }

    pub fn envoyer(&self, conversation: i64, texte: &str) -> Result<(), Erreur> {
        let corps = json!({ "chat_id": conversation, "text": texte });
        Self::lire(
            self.agent
                .post(&format!("{}/sendMessage", self.base))
                .send_json(corps),
        )
        .map(|_| ())
    }
}

fn nom_du_bot(v: &Value) -> Option<String> {
    v.pointer("/result/username")?
        .as_str()
        .map(|u| format!("@{u}"))
}

/// Conversation privée dont le dernier message contient le code de liaison.
/// Exiger le code évite qu'un tiers qui écrit au bot ne devienne le destinataire.
pub fn conversation_liee(mises_a_jour: &Value, code: &str) -> Option<i64> {
    if code.is_empty() {
        return None;
    }
    mises_a_jour
        .pointer("/result")?
        .as_array()?
        .iter()
        .rev()
        .filter_map(|u| u.get("message"))
        .find(|m| {
            m.pointer("/chat/type").and_then(Value::as_str) == Some("private")
                && m.get("text")
                    .and_then(Value::as_str)
                    .is_some_and(|t| t.contains(code))
        })
        .and_then(|m| m.pointer("/chat/id")?.as_i64())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn serveur(statut: &str, corps: &str) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = l.local_addr().unwrap();
        let reponse = format!(
            "HTTP/1.1 {statut}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}",
            corps.len()
        );
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut tampon = [0u8; 1024];
            let _ = s.read(&mut tampon);
            s.write_all(reponse.as_bytes()).unwrap();
        });
        format!("http://{adresse}/botSECRET")
    }

    #[test]
    fn nom_du_bot_est_extrait() {
        let v = json!({"ok": true, "result": {"username": "domio_bot"}});
        assert_eq!(nom_du_bot(&v).as_deref(), Some("@domio_bot"));
        assert_eq!(nom_du_bot(&json!({"ok": false})), None);
    }

    #[test]
    fn conversation_exige_le_code_et_une_conversation_privee() {
        let v = json!({"result": [
            {"message": {"chat": {"id": 1, "type": "private"}, "text": "salut"}},
            {"message": {"chat": {"id": 2, "type": "group"}, "text": "ABC123"}},
            {"message": {"chat": {"id": 3, "type": "private"}, "text": "/start ABC123"}},
        ]});
        assert_eq!(conversation_liee(&v, "ABC123"), Some(3));
        assert_eq!(conversation_liee(&v, "ZZZ999"), None);
        assert_eq!(conversation_liee(&v, ""), None);
    }

    #[test]
    fn jeton_refuse_donne_une_erreur_sans_le_jeton() {
        let c = Client::avec_base(&serveur("401 Unauthorized", "{}"));
        let e = c.bot().unwrap_err();
        assert_eq!(e, Erreur::JetonInvalide);
        assert!(!e.to_string().contains("SECRET"));
    }

    #[test]
    fn webhook_actif_est_reconnu() {
        let c = Client::avec_base(&serveur("409 Conflict", "{}"));
        assert_eq!(c.mises_a_jour().unwrap_err(), Erreur::WebhookActif);
    }

    #[test]
    fn bot_valide_est_lu_depuis_la_reponse() {
        let c = Client::avec_base(&serveur(
            "200 OK",
            r#"{"ok":true,"result":{"username":"x_bot"}}"#,
        ));
        assert_eq!(c.bot().unwrap(), "@x_bot");
    }

    #[test]
    fn reseau_injoignable() {
        let c = Client::avec_base("http://127.0.0.1:1/botSECRET");
        assert_eq!(c.bot().unwrap_err(), Erreur::Reseau);
    }
}
