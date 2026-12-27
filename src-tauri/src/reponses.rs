//! Réponses « fait » / « reporter » aux rappels Telegram (DOM-109), sans serveur : lues par `getUpdates`
//! au lancement de l'application et avant chaque récapitulatif planifié. Telegram ne les garde que 24 h.
//!
//! Une réponse n'est traitée qu'une fois : son `update_id` est inscrit dans la même transaction que son
//! effet (application et tâche planifiée peuvent tourner ensemble), puis acquitté par `offset`. La clé
//! commence par `telegram` : une restauration de sauvegarde ne l'efface pas (voir `archive::TABLES`).

use crate::moteur_report::reporter;
use crate::{CONVERSATION, JETON, db, intervention, journal, secrets, telegram};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::Value;
use std::path::Path;

const JOURS_REPORT: u32 = 7;
/// Début de l'identifiant d'occurrence repris dans les commandes du récapitulatif.
pub const LONGUEUR_CODE: usize = 8;
/// Un message récent d'une autre conversation privée peut être un code de liaison en cours : pas acquitté.
const DELAI_LIAISON_S: i64 = 3600;

#[derive(Debug, PartialEq)]
enum Action {
    Fait,
    Reporter,
}

fn commande(texte: &str) -> Option<(Action, &str)> {
    let t = texte.trim();
    let (action, code) = if let Some(c) = t.strip_prefix("/fait_") {
        (Action::Fait, c)
    } else {
        (Action::Reporter, t.strip_prefix("/reporter_")?)
    };
    let valide =
        code.len() == LONGUEUR_CODE && code.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    valide.then_some((action, code))
}

/// Applique l'action à l'unique occurrence ouverte (et non masquée) désignée par le code.
fn agir(c: &Connection, action: &Action, code: &str, envoye_le: i64) -> Result<String, String> {
    let erreur = |_| "Traitement de la réponse impossible.".to_string();
    let trouvees: Vec<(String, String, String)> = c
        .prepare(
            "SELECT o.id, tt.titre, o.echeance FROM occurrence o
             JOIN tache_traduction tt ON tt.tache_id = o.tache_id AND tt.langue = 'fr'
             WHERE substr(o.id, 1, ?2) = ?1 AND o.statut IN ('a_faire','planifiee','reportee')
               AND NOT EXISTS(SELECT 1 FROM tache_masquee_effective m
                              WHERE m.propriete_id = o.propriete_id AND m.tache_id = o.tache_id)",
        )
        .map_err(erreur)?
        .query_map(params![code, LONGUEUR_CODE as i64], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .map_err(erreur)?
        .collect::<Result<_, _>>()
        .map_err(erreur)?;
    let [(id, titre, echeance)] = trouvees.as_slice() else {
        return Err(format!("Tâche {code} introuvable ou déjà terminée."));
    };
    // Jour de la réponse (et non du traitement), jamais dans le futur.
    let jour: String = c
        .query_row(
            "SELECT min(date(?1, 'unixepoch', 'localtime'), date('now','localtime'))",
            [envoye_le],
            |r| r.get(0),
        )
        .map_err(erreur)?;
    match action {
        Action::Fait => {
            let existante: Option<String> = c
                .query_row(
                    "SELECT id FROM intervention WHERE occurrence_id = ?1",
                    [id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(erreur)?;
            let i = match existante {
                Some(i) => i,
                None => intervention::demarrer(c, id)?,
            };
            let saisie = intervention::Saisie {
                realisee_le: jour.clone(),
                ..Default::default()
            };
            intervention::terminer_dans(c, &i, &saisie)?;
            Ok(format!("« {titre} » : terminée le {jour}."))
        }
        Action::Reporter => {
            // Une semaine après l'échéance, ou après la réponse si la tâche est déjà en retard.
            let nouvelle: String = c
                .query_row(
                    "SELECT date(max(?1, ?2), '+' || ?3 || ' days')",
                    params![echeance, jour, JOURS_REPORT],
                    |r| r.get(0),
                )
                .map_err(erreur)?;
            reporter(c, id, &nouvelle)?;
            Ok(format!("« {titre} » : reportée au {nouvelle}."))
        }
    }
}

/// Traite une réponse au plus une fois. `None` : déjà traitée. Le booléen dit si la base a changé.
fn traiter(
    c: &Connection,
    update_id: i64,
    envoye_le: i64,
    action: &Action,
    code: &str,
) -> Result<Option<(bool, String)>, rusqlite::Error> {
    let tx = Transaction::new_unchecked(c, TransactionBehavior::Immediate)?;
    // Telegram ne garantit pas des identifiants croissants après une semaine : on les retient un à un.
    let nouvelle = tx.execute(
        "INSERT OR IGNORE INTO preference (cle, valeur) VALUES ('telegram_reponse:' || ?1, strftime('%s','now'))",
        [update_id],
    )?;
    if nouvelle == 0 {
        return Ok(None);
    }
    tx.execute(
        "DELETE FROM preference WHERE cle LIKE 'telegram_reponse:%'
           AND CAST(valeur AS INTEGER) < CAST(strftime('%s','now','-30 days') AS INTEGER)",
        [],
    )?;
    tx.execute_batch("SAVEPOINT action")?;
    let resultat = match agir(&tx, action, code, envoye_le) {
        Ok(m) => (true, m),
        Err(m) => {
            tx.execute_batch("ROLLBACK TO action")?;
            (false, m)
        }
    };
    tx.execute_batch("RELEASE action")?;
    tx.commit()?;
    Ok(Some(resultat))
}

/// Lit, applique et acquitte les réponses de la seule conversation liée, puis les confirme par un message.
/// Retourne le nombre d'occurrences modifiées.
pub fn lire(
    c: &Connection,
    client: &telegram::Client,
    conversation: i64,
) -> Result<usize, &'static str> {
    let maintenant = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let mut offset = None;
    let mut retours = Vec::new();
    let mut modifiees = 0;
    let mut issue = Ok(());
    // Borne : 1000 messages par passage, le reste au suivant.
    'lots: for _ in 0..10 {
        let Ok(maj) = client.mises_a_jour_depuis(offset) else {
            issue = Err("reponses_reseau");
            break;
        };
        let Some(lot) = maj.pointer("/result").and_then(Value::as_array) else {
            break;
        };
        let (mut suivant, mut retenu) = (None, None);
        for u in lot {
            let Some(id) = u.get("update_id").and_then(Value::as_i64) else {
                continue;
            };
            suivant = suivant.max(Some(id + 1));
            let Some(m) = u.get("message") else { continue };
            if m.pointer("/chat/type").and_then(Value::as_str) != Some("private") {
                continue;
            }
            let envoye_le = m.get("date").and_then(Value::as_i64).unwrap_or(0);
            if m.pointer("/chat/id").and_then(Value::as_i64) != Some(conversation) {
                if envoye_le > maintenant - DELAI_LIAISON_S {
                    retenu = retenu.or(Some(id));
                }
                continue;
            }
            let Some((action, code)) = m.get("text").and_then(Value::as_str).and_then(commande)
            else {
                continue;
            };
            match traiter(c, id, envoye_le, &action, code) {
                Ok(Some((change, message))) => {
                    modifiees += usize::from(change);
                    retours.push(message);
                }
                Ok(None) => {}
                Err(_) => {
                    // Pas d'acquittement : la réponse sera relue au prochain passage.
                    issue = Err("reponses_base");
                    break 'lots;
                }
            }
        }
        if let Some(r) = retenu {
            // Acquitte seulement ce qui précède le message retenu.
            let _ = client.mises_a_jour_depuis(Some(r));
            break;
        }
        if suivant.is_none() {
            break;
        }
        offset = suivant;
    }
    if !retours.is_empty() {
        retours.truncate(30);
        let texte = format!("Domio :\n{}", retours.join("\n"));
        // La confirmation est facultative : la base est déjà à jour.
        let texte: String = texte.chars().take(4000).collect();
        if client.envoyer(conversation, &texte).is_err() {
            journal::consigner("reponses_confirmation_echec");
        }
    }
    issue.map(|()| modifiees)
}

/// Client et conversation liée, s'ils sont configurés.
pub fn liaison() -> Option<(telegram::Client, i64)> {
    let jeton = secrets::lire(JETON).ok().flatten()?;
    let conversation = secrets::lire(CONVERSATION).ok().flatten()?.parse().ok()?;
    Some((telegram::Client::new(&jeton), conversation))
}

/// Au lancement de l'application : connexion propre, pour ne pas bloquer l'interface pendant le réseau.
pub fn au_lancement(dossier: &Path) -> Result<usize, String> {
    let Some((client, conversation)) = liaison() else {
        return Ok(0);
    };
    let chemin = dossier.join("domio.db");
    let c = db::ouvrir(&chemin, &secrets::cle_base(true)?)?;
    lire(&c, &client, conversation).map_err(|code| {
        journal::consigner(code);
        "Lecture des réponses Telegram impossible.".to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    const CLE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn base() -> (tempfile::TempDir, Connection) {
        let d = tempfile::tempdir().unwrap();
        let c = db::ouvrir(&d.path().join("domio.db"), CLE).unwrap();
        c.execute_batch(
            "INSERT INTO categorie (id, code, ordre, libelle_fr, libelle_en) VALUES ('k','k',1,'k','k');
             INSERT INTO propriete (id, nom, type_logement, created_at, updated_at) VALUES ('p','M','maison','t','t');
             INSERT INTO tache (id, code, categorie_id, frequence_valeur, frequence_unite, niveau, competence)
               VALUES ('t1','c1','k',1,'mois','recommandee','debutant'), ('t2','c2','k',1,'annee','recommandee','debutant');
             INSERT INTO tache_traduction (tache_id, langue, titre, instructions)
               VALUES ('t1','fr','Filtre','x'), ('t2','fr','Toit','x');
             INSERT INTO occurrence (id, propriete_id, tache_id, echeance, created_at, updated_at) VALUES
               ('aaaaaaaa1111','p','t1','2020-01-01','t','t'),
               ('bbbbbbbb2222','p','t2','2999-01-01','t','t');",
        )
        .unwrap();
        (d, c)
    }

    fn un(c: &Connection, sql: &str) -> String {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn message(id: i64, conversation: i64, date: i64, texte: &str) -> Value {
        json!({"update_id": id, "message": {
            "date": date, "text": texte, "chat": {"id": conversation, "type": "private"}}})
    }

    /// Faux Telegram : sert les réponses dans l'ordre et rapporte chaque requête reçue.
    fn serveur(corps: Vec<Value>) -> (telegram::Client, mpsc::Receiver<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/botSECRET", l.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for v in corps {
                let (mut s, _) = l.accept().unwrap();
                let mut tampon = [0u8; 4096];
                let n = s.read(&mut tampon).unwrap();
                tx.send(String::from_utf8_lossy(&tampon[..n]).into_owned())
                    .unwrap();
                let v = v.to_string();
                write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{v}", v.len()).unwrap();
            }
        });
        (telegram::Client::avec_base(&base), rx)
    }

    #[test]
    fn commandes_reconnues_et_refusees() {
        assert_eq!(
            commande(" /fait_0123abcd "),
            Some((Action::Fait, "0123abcd"))
        );
        assert_eq!(
            commande("/reporter_0123abcd"),
            Some((Action::Reporter, "0123abcd"))
        );
        for t in [
            "fait",
            "/fait_",
            "/fait_0123abc",
            "/fait_0123abcde",
            "/fait_%_%_%_%_",
        ] {
            assert_eq!(commande(t), None, "{t}");
        }
    }

    #[test]
    fn fait_et_reporter_une_seule_fois_pour_la_seule_conversation_liee() {
        let (_d, c) = base();
        // 2026-06-15 12:00 UTC.
        let d = 1_781_524_800;
        let lot = json!({"result": [
            message(10, 99, d, "/fait_aaaaaaaa"),
            message(11, 42, d, "/fait_aaaaaaaa"),
            message(12, 42, d, "/reporter_bbbbbbbb"),
        ]});
        let (client, rx) = serveur(vec![
            lot.clone(),
            json!({"result": []}),
            json!({"ok": true}),
        ]);
        assert_eq!(lire(&c, &client, 42), Ok(2));
        assert!(rx.recv().unwrap().contains("getUpdates?limit=100 "));
        assert!(rx.recv().unwrap().contains("offset=13"));
        assert!(rx.recv().unwrap().contains("sendMessage"));
        assert_eq!(
            un(
                &c,
                "SELECT statut || ' ' || realisee_le FROM occurrence o JOIN realisation r ON r.occurrence_id = o.id"
            ),
            "terminee 2026-06-15"
        );
        assert_eq!(
            un(
                &c,
                "SELECT echeance FROM occurrence WHERE tache_id='t1' AND statut='a_faire'"
            ),
            "2026-07-15"
        );
        let report = "SELECT statut || ' ' || echeance FROM occurrence WHERE id='bbbbbbbb2222'";
        assert_eq!(un(&c, report), "reportee 2999-01-08");

        // Relu (acquittement perdu) : aucun effet, aucun message.
        let (client, _rx) = serveur(vec![lot, json!({"result": []})]);
        assert_eq!(lire(&c, &client, 42), Ok(0));
        assert_eq!(un(&c, report), "reportee 2999-01-08");
        // La clé survit à une restauration (préfixe exclu de l'archive).
        assert_eq!(
            un(
                &c,
                "SELECT CAST(count(*) AS TEXT) FROM preference WHERE cle LIKE 'telegram%'"
            ),
            "2"
        );
    }

    #[test]
    fn un_echec_ne_laisse_rien_a_moitie_et_un_code_de_liaison_reste_en_attente() {
        let (_d, c) = base();
        // Code inconnu : signalé, rien ne change.
        let r = traiter(&c, 1, 0, &Action::Fait, "cccccccc")
            .unwrap()
            .unwrap();
        assert!(!r.0);
        // Deux occurrences pour le même code : refus.
        c.execute_batch(
            "INSERT INTO occurrence (id, propriete_id, tache_id, echeance, created_at, updated_at)
             VALUES ('aaaaaaaa9999','p','t2','2030-01-01','t','t')",
        )
        .unwrap();
        assert!(
            !traiter(&c, 2, 0, &Action::Fait, "aaaaaaaa")
                .unwrap()
                .unwrap()
                .0
        );
        assert_eq!(
            un(&c, "SELECT CAST(count(*) AS TEXT) FROM realisation"),
            "0"
        );

        let maintenant = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let lot = json!({"result": [
            message(20, 7, maintenant, "CODE123"),
            message(21, 42, maintenant, "salut"),
        ]});
        let (client, rx) = serveur(vec![lot, json!({"result": []})]);
        assert_eq!(lire(&c, &client, 42), Ok(0));
        rx.recv().unwrap();
        assert!(rx.recv().unwrap().contains("offset=20"));
    }
}
