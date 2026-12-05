# ADR 0002 — Stack mobile, backend et infrastructure

- **Statut** : proposé (à valider par le propriétaire à la fusion de la PR)
- **Date** : 2026-12-05
- **Portée** : application mobile iOS et Android, lisière serveur
- **Cartes** : DOM-001 (présent document) ; contraintes issues de DOM-067, DOM-068, DOM-069
- **Remplace** : PRD §7.1 (API versionnée, PostgreSQL, stockage de fichiers, notifications push)

## 1. Contexte

La direction arbitrée est « mobile seul » : toutes les données métier vivent sur
l'appareil, la sauvegarde est un export chiffré à la demande
([ADR 0001](0001-sauvegarde-et-restauration.md)), et le serveur se limite au compte
et à la vérification de l'abonnement. Le PRD §7.1 prévoyait une API versionnée,
PostgreSQL, un stockage de fichiers et des notifications : ces briques tombent.

Contraintes techniques imposées par l'ADR 0001 :

- base locale chiffrée **SQLCipher**, clé dans le trousseau du système ;
- **XChaCha20-Poly1305** par blocs de 1 Mio, SHA-256, lecture/écriture en flux ;
- sélecteur de documents du système (SAF sur Android, feuille de partage sur iOS) ;
- notifications **locales** pour le rappel de sauvegarde et les échéances ;
- données conformes à la Loi 25 (Québec).

## 2. Décision

| Domaine | Choix | Raison |
|---|---|---|
| Mobile | **React Native + Expo (dev client / prebuild), TypeScript** | une base de code pour iOS et Android ; stack TypeScript déjà celle du dépôt (CI, outillage) ; modules natifs nécessaires disponibles |
| Base locale | **SQLite chiffré SQLCipher** via `op-sqlite` (build SQLCipher) | SQLCipher exigé par l'ADR 0001 ; accès synchrone rapide ; migrations versionnées (`schema_version`) |
| Clé de base | trousseau iOS / Keystore Android via `expo-secure-store` | clé liée à l'appareil, jamais exportée |
| Cryptographie archive | **libsodium** (`react-native-libsodium`) : XChaCha20-Poly1305 et SHA-256 | primitives exactes de l'ADR 0001, pas de crypto maison |
| Fichiers et sélecteur | `expo-document-picker`, `expo-file-system` (SAF), feuille de partage | aucun OAuth ni API de fournisseur cloud |
| Notifications | **locales uniquement** (`expo-notifications`) | rappels planifiés sur l'appareil ; aucun serveur push, aucun jeton d'appareil collecté |
| Compte et abonnement | **différés** : l'authentification sera une fonctionnalité d'entrée ajoutée plus tard | l'application fonctionne sans compte ; fournisseur et paiement laissés à **DOM-002** |
| Backend | **aucun à ce stade** | aucune donnée ni logique côté serveur ; langage (Rust ou TypeScript) à trancher quand le compte sera implémenté |
| Hébergement | **aucun à ce stade** ; à choisir avec le backend, en région canadienne (Loi 25) | rien à héberger tant qu'il n'y a ni compte ni abonnement |
| Stockage de fichiers serveur | **aucun** | photos locales ; archives déposées par l'utilisateur via le sélecteur système |
| Observabilité | rapports de plantage **Sentry** sans donnée personnelle (pas d'adresse, pas de photo, pas de contenu métier), consentement requis | détecter les plantages sans exfiltrer de données ; détail dans DOM-012 |
| CI | GitHub Actions (déjà en place, DOM-073) | existant |

## 3. Alternatives écartées

- **Flutter** : bon rendu, mais Dart sort de la stack TypeScript du dépôt et SQLCipher/libsodium y demandent autant de plugins natifs.
- **Natif (Swift + Kotlin)** : deux bases de code, coût double pour un produit à données locales sans gain décisif.
- **PowerSync / synchronisation** : abandonnée (arbitrage 2026-12-02).
- **API métier + PostgreSQL + S3** : contredit « aucune donnée métier côté serveur ».
- **Notifications push (FCM/APNs)** : inutiles, les rappels sont planifiables localement ; évite aussi la collecte de jetons.

## 4. Conséquences

- Aucun compte au lancement : l'accès n'est pas contrôlé côté serveur. À l'arrivée du compte, prévoir l'écran d'entrée, la vérification d'abonnement et le choix du backend (un service Rust minimal reste une option).
- Le périmètre de DOM-009 (« architecture API versionnée, PostgreSQL et stockage de fichiers ») doit être **réduit** à zéro pour le moment, puis à la lisière compte/abonnement ; DOM-003 et DOM-004 (modèle de données, offline-first) se réduisent au schéma local. À arbitrer par le propriétaire.
- Un **dev client Expo** est requis (SQLCipher et libsodium ne tournent pas dans Expo Go).
- Les notifications locales iOS plafonnent à 64 planifiées : le moteur de rappels doit replanifier à l'ouverture.
- Pas de sauvegarde automatique en arrière-plan : assumé (ADR 0001).

## 5. Questions ouvertes

- **DOM-002** : fournisseur d'authentification et de paiement, à traiter quand le compte sera planifié ; il conditionne le choix du backend et de l'hébergement.
- Versions exactes d'Expo SDK et de React Native à figer au scaffold, avec vérification que `op-sqlite` SQLCipher et `react-native-libsodium` supportent la version choisie.
- Politique de consentement pour Sentry (Loi 25), à traiter dans DOM-011.
