# ADR 0004 — Pivot : application bureau Windows et notifications Telegram

- **Statut** : proposé (à valider par le propriétaire à la fusion de la PR)
- **Date** : 2026-12-10
- **Carte** : DOM-077
- **Remplace** : [ADR 0002](0002-stack-mobile-backend-infra.md) (stack mobile)
- **Révise** : [ADR 0001](0001-sauvegarde-et-restauration.md) (contexte mobile, voir §6)
- **Prépare** : DOM-002 (compte et paiement, repoussés)

## 1. Contexte

Le PRD v0.2 retenait une application **mobile seule**. Le propriétaire change de direction :
Domio devient une **application de bureau Windows classique**, qui communique avec
l'utilisateur par des **messages d'un bot Telegram**. Usage actuel : **un seul utilisateur**.
Le partage entre utilisateurs est repoussé.

Décisions de DOM-002 conservées : **aucun compte** et **aucun paiement ni facturation**
pour le moment.

## 2. Décision

| Domaine | Choix | Raison |
|---|---|---|
| Coque bureau | **Tauri 2** (cœur Rust, interface React + TypeScript) | binaire léger, démarrage rapide pour un lancement quotidien |
| Données | SQLite chiffré (SQLCipher via `rusqlite`), clé dans le **Gestionnaire d'informations d'identification Windows** | local-first conservé |
| Notifications | **Bot Telegram**, envoi depuis l'application vers l'utilisateur | remplace les notifications locales mobiles |
| Planification | **Planificateur de tâches Windows**, déclencheur quotidien ou hebdomadaire | l'application n'a pas à rester ouverte |
| Compte, paiement | **aucun**, repoussés | DOM-002 |
| Backend, hébergement | **aucun**, pas de relais | un seul utilisateur, jeton saisi par lui |

## 3. Mode sans fenêtre

`domio.exe --notify` : lit la base, calcule les échéances du jour ou de la semaine, envoie
le message Telegram, puis quitte, sans ouvrir l'interface.

- La tâche planifiée est créée par l'application (`schtasks`), avec l'option « exécuter dès
  que possible après un démarrage manqué » : PC éteint à l'heure prévue, le message part au
  prochain allumage.
- Le mode `--notify` ne doit jamais bloquer ni échouer bruyamment : délai court, code de
  sortie explicite, échec consigné localement.

## 4. Configuration du bot (paramètres)

| Élément | Comportement |
|---|---|
| Champ **jeton** | saisi par l'utilisateur, stocké dans le Gestionnaire d'informations d'identification Windows |
| Bouton **Vérifier le bot** | `getMe` valide le jeton ; `getUpdates` retrouve l'identifiant de conversation après un `/start` ; affiche le bot et le compte liés |
| Bouton **Tester l'envoi** | `sendMessage` d'un message de test, avec un retour clair (jeton invalide, conversation non liée, réseau) |

- Le jeton n'est **jamais** dans SQLite, dans l'archive `.domio` ni dans les journaux.
- `getUpdates` ne fonctionne que sans webhook sur le bot (défaut).
- Jeton régénéré dans BotFather : il faut le ressaisir.

## 5. Confidentialité (Loi 25)

Telegram n'est pas hébergé au Canada et ses messages de bot ne sont **pas chiffrés de bout
en bout**. Les messages restent sobres : titre de tâche, échéance, propriété par son nom
court. **Interdits** : adresse complète, photos, montants, contenu libre saisi par
l'utilisateur. L'envoi est **désactivé par défaut** et exige un consentement explicite dans
les paramètres.

## 6. Conséquences

- **ADR 0002 remplacé** : Expo, `op-sqlite`, `expo-notifications`, dev client et plafond de
  64 notifications iOS tombent.
- **ADR 0001** : le principe (archive `.domio` chiffrée, intégrité SHA-256, export à la
  demande) reste, mais le trousseau mobile, le sélecteur Android (SAF) et la feuille de
  partage sont à remplacer par leurs équivalents Windows. À revoir dans une carte dédiée.
- **PRD** : amendement v0.3 à rédiger (mobile → bureau, notifications Telegram).
- **Cartes** : DOM-076 (socle Expo) à remplacer par un socle Tauri ; 8, 43 à 45 et 61 à
  réécrire pour le bureau ; 13 à 15, 55 à 57 repoussées (compte, paiement).
- Évolution multi-utilisateur : un relais portant le jeton du bot serait nécessaire. Non
  traité ici.

## 7. Questions ouvertes

- Versions de Tauri, Rust et React à figer au scaffold, et vérifier que `rusqlite` avec
  SQLCipher compile sur la chaîne Windows visée.
- Cadence par défaut (quotidienne ou hebdomadaire) et heure d'envoi.
- Signature du binaire et distribution (installateur MSI ou NSIS).
