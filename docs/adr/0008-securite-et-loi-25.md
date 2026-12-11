# ADR 0008 — Socle de sécurité et conformité Loi 25

- **Statut** : accepté
- **Carte** : DOM-011
- **S'appuie sur** : ADR 0004, 0005, 0006 ; PRD v0.3 §7.3
- **Source** : PRD §7.3, §10

## 1. Modèle de menace (v0.3 : application de bureau, sans compte ni backend)

Aucun compte applicatif : le « compte » est le **profil Windows** de l'utilisateur. L'isolation
entre comptes repose sur trois éléments propres à chaque profil : le dossier de données
(`app_data_dir`), la clé SQLCipher (Gestionnaire d'informations d'identification du profil) et
les secrets Telegram. Les profils de l'authentification, de l'autorisation et des sessions
applicatives (PRD §7.3) sont **sans objet** tant qu'il n'y a ni compte ni serveur ; ils
deviennent obligatoires si le partage entre utilisateurs ou un backend sont réintroduits.

| Exigence PRD §7.3 | Mécanisme | Preuve |
|---|---|---|
| Isolation entre comptes | dossier + clé par profil Windows ; une clé n'ouvre que sa base | test `les_donnees_sont_introuvables_en_clair_et_isolees_par_cle` (db.rs) |
| Isolation des propriétés | `propriete_id` obligatoire + `ON DELETE CASCADE` (ADR 0005) | test `les_contraintes_du_schema_sont_actives` |
| Données locales chiffrées | SQLCipher, clé brute 256 bits aléatoire (`getrandom`) | tests `la_base_est_chiffree…`, `sqlcipher_est_embarque` |
| Communications chiffrées | seul appel réseau : `https://api.telegram.org` ; CSP du webview sans accès réseau | assertion de compilation dans `telegram.rs` ; CSP `tauri.conf.json` |
| Secrets | jeton et clé dans le Gestionnaire d'informations d'identification, jamais en base, archive ni journaux | `secrets.rs` ; test d'absence du jeton dans les erreurs (`telegram.rs`) |
| Journalisation | locale, sans donnée personnelle ni secret (DOM-012) | revue de PR (§4) |

## 2. Loi 25 : obligations retenues

- **Minimisation** : aucune donnée collectée hors du PC ; Telegram limité à titre de tâche,
  échéance, nom court de la propriété (ADR 0004 §5).
- **Consentement** : envoi Telegram désactivé par défaut, consentement explicite préalable
  (carte d'envoi Telegram ; hors périmètre de cette carte, voir §5).
- **Transfert hors Québec** : Telegram est hors Canada et sans chiffrement de bout en bout ;
  le texte de consentement doit le dire.
- **Accès, portabilité, effacement** : export `.domio` gratuit et sans limite ; « Effacer mes
  données » supprime base, fichiers et clé (ADR 0006 §2.3).
- **Incident de confidentialité** : aucun serveur donc pas de fuite centralisée ; un jeton de bot
  exposé se révoque via BotFather. Un registre des incidents est tenu hors application par le
  propriétaire du produit.

## 3. Hors périmètre de cette carte

Fonction « Effacer mes données », écran de consentement, texte de politique de confidentialité,
signature du binaire : cartes à ouvrir (ADR 0006 §4).

## 4. Intégration au processus de développement

Le modèle de PR contient une case **Loi 25** : toute PR qui collecte, stocke, journalise ou
envoie une donnée personnelle précise la finalité, la minimisation et l'effet sur §2, ou
indique « sans objet ». Les revues vérifient : pas de secret ni de donnée personnelle dans les
journaux, les erreurs, l'archive ou la base ; tout nouvel appel réseau est en HTTPS.

## 5. Limites connues

- Un autre logiciel tournant sous le **même profil Windows** peut lire le Gestionnaire
  d'informations d'identification : la protection vise le vol du disque ou du fichier, pas un
  logiciel malveillant déjà exécuté en tant que l'utilisateur.
- Pas de verrouillage applicatif : l'ouverture de la session Windows suffit.
