# Amendement au PRD — v0.2 → v0.3

- **Date** : 2026-12-10
- **Carte** : DOM-078
- **Cible** : `DOMIO.docx` (PRD, non versionné dans git) — les modifications ci-dessous sont à reporter dans le document source, à la suite de [l'amendement v0.2](amendement-v0.2.md)
- **Fondements** : [ADR 0004](../adr/0004-pivot-bureau-telegram.md) (remplace l'[ADR 0002](../adr/0002-stack-mobile-backend-infra.md)) ; [ADR 0001](../adr/0001-sauvegarde-et-restauration.md), à réviser (DOM-079)

## 1. Direction retenue

Application **de bureau Windows**, pour **un seul utilisateur**, qui communique avec lui par
des **messages d'un bot Telegram**. Toutes les données métier restent sur le PC, dans une base
chiffrée. **Aucun backend, aucun compte, aucun paiement ni facturation** : ces
fonctionnalités sont repoussées. Le partage entre utilisateurs est repoussé aussi.

Ce qui ne change pas par rapport à la v0.2 : local-first, sauvegarde par export chiffré à la
demande, catalogue embarqué dans l'application.

## 2. Modifications par section

| § PRD v0.2 | Modification |
|---|---|
| En-tête | Version **0.3**. Statut inchangé (draft). |
| Périmètre, plateformes | « Mobile seul (iOS et Android) » devient « **application de bureau Windows** (10 et 11) ». macOS et Linux : hors périmètre. |
| Utilisateurs | **Un seul utilisateur** pour le moment. Collaboration et partage de propriétés (V2) inchangés, hors MVP. |
| 1.3 Principes | Inchangé : toutes les fonctionnalités métier fonctionnent sans connexion. Seul l'envoi des messages Telegram requiert Internet. |
| Notifications (EPIC-5) | Les rappels deviennent des **messages Telegram** envoyés par le bot de l'utilisateur, en **récapitulatif quotidien ou hebdomadaire** (cadence et heure au choix). Contenu : tâches à venir, en retard ou de priorité élevée. Plus de notification locale mobile ni de plafond de planification. |
| Préférences | « Préférences locales » : cadence, heure d'envoi, consentement Telegram, langue. Aucun paramètre de compte. |
| **Nouvel EPIC — Canal Telegram** | Voir §3. |
| **EPIC-10** | Inchangé dans son principe. Adaptations Windows : destination via la boîte de dialogue de fichiers native ; clé de base dans le Gestionnaire d'informations d'identification Windows. Le rappel d'export se fait par message Telegram. Détail : DOM-079. |
| Abonnement, compte | **Hors MVP**, repoussés. Les EPIC Comptes et Abonnement sont suspendus. |
| §6 Modèle de données | Inchangé par rapport à la v0.2. Ajouter, côté préférences : cadence d'envoi, heure, identifiant de conversation Telegram. **Le jeton du bot n'est pas dans la base.** |
| **7.1 Architecture** | Application de bureau : **Tauri 2** (cœur Rust, interface React + TypeScript), base SQLite chiffrée SQLCipher, fichiers locaux, module d'export/restauration. Mode sans fenêtre `--notify`, lancé par le **Planificateur de tâches Windows**. **Backend : aucun.** |
| 7.2 Local-first | Inchangé : le PC est l'unique référence des données. |
| 7.3 Sécurité | Retirer le trousseau mobile. Ajouter : jeton du bot dans le Gestionnaire d'informations d'identification Windows, jamais dans la base, l'archive `.domio` ni les journaux. Messages Telegram sobres (voir §4). |
| Exigences non fonctionnelles | Ajouter : **Envoi** — le mode `--notify` ne bloque jamais, expire vite et consigne l'échec localement. **Rattrapage** — un envoi manqué (PC éteint) part au prochain allumage. |
| Critères d'acceptation MVP | Ajouter : « L'utilisateur lie son bot, teste l'envoi et reçoit le récapitulatif planifié. » Le critère d'export et de restauration reste. « Les abonnements sont correctement gérés » reste différé. |
| Indicateurs | Ajouter « Taux d'échec d'envoi Telegram » (mesure locale, sans donnée personnelle). |
| Risques | Ajouter : « Aucun rappel si le PC reste éteint » ; « Telegram non chiffré de bout en bout et hors Canada (Loi 25) » ; « Jeton du bot exposé ou régénéré » ; « Le Planificateur de tâches peut être désactivé par l'utilisateur ». |
| **§15 Décisions ouvertes** | Retirer « Fournisseur d'authentification et de paiement » (DOM-002, repoussé). Conserver : tarification, période d'essai, politique d'accès après résiliation (repoussées avec le paiement), sources documentaires, objectifs de performance. Ajouter : cadence par défaut, signature et distribution du binaire, mise à jour de l'application. |

## 3. Nouvel EPIC — Canal Telegram

**Objectif** : prévenir l'utilisateur à temps, sans que l'application reste ouverte.

- **Paramètres** : champ jeton, bouton « Vérifier le bot » (validation du jeton, liaison de la conversation après un `/start`), bouton « Tester l'envoi ».
- **Consentement explicite** avant tout envoi ; envoi **désactivé par défaut**.
- **Planification** : tâche Windows créée par l'application, quotidienne ou hebdomadaire, avec rattrapage d'un démarrage manqué.
- **Messages** : récapitulatif des tâches du jour ou de la semaine, des retards et des priorités élevées.
- **Erreurs** : retour clair (jeton invalide, conversation non liée, réseau absent).

Détail : ADR 0004.

## 4. Confidentialité des messages

Telegram conserve l'historique et les messages de bot ne sont pas chiffrés de bout en bout.
Autorisé : titre de tâche, échéance, nom court de la propriété. **Interdit** : adresse
complète, photos, montants, contenu libre saisi par l'utilisateur.

## 5. Questions ouvertes

- **Mise à jour du catalogue et de l'application** : sans serveur, un contenu corrigé arrive par une nouvelle version. Faut-il un mécanisme de mise à jour automatique (Tauri updater, qui demande un hébergement de fichiers) ? Impacte DOM-007 et DOM-022.
- **Observabilité** (DOM-012) : le rapport de plantages Sentry de l'ADR 0002 est à reconsidérer ; sans backend, un journal local peut suffire.
- **Cadence par défaut** et heure d'envoi.

## 6. Cartes touchées

À faire, chacune dans une carte séparée : révision de l'ADR 0001 (DOM-079), socle Tauri à la
place de DOM-076, réécriture des cartes 8, 43 à 45 et 61 pour le bureau, suspension des cartes
13 à 15 et 55 à 57 (compte, paiement). DOM-003, DOM-004, DOM-009 et DOM-012 restent à réduire.
