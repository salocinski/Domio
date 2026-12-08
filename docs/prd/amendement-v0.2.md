# Amendement au PRD — v0.1 → v0.2

- **Date** : 2026-12-08
- **Carte** : DOM-067
- **Cible** : `DOMIO.docx` (PRD v0.1, non versionné dans git) — les modifications ci-dessous sont à reporter dans le document source
- **Fondements** : arbitrage du 2026-12-02 ; [ADR 0001](../adr/0001-sauvegarde-et-restauration.md) ; [ADR 0002](../adr/0002-stack-mobile-backend-infra.md)

## 1. Direction retenue

Application **mobile seule** (iOS et Android). Toutes les données métier vivent sur
l'appareil, dans une base chiffrée. **Aucune logique ni donnée métier côté serveur.**
La synchronisation est abandonnée au profit d'une **sauvegarde par export chiffré à la
demande**. Le compte et l'abonnement sont une fonctionnalité d'entrée **différée** : au
lancement, aucun backend.

## 2. Modifications par section

| § PRD v0.1 | Modification |
|---|---|
| En-tête | Version **0.2**. Statut inchangé (draft). |
| 1.3 Principes | « L'accessibilité des informations même sans connexion Internet » devient « **toutes** les fonctionnalités métier fonctionnent sans connexion ». |
| Notifications (EPIC-5) | Les rappels sont des **notifications locales** planifiées sur l'appareil, sans serveur push. « Paramètres du compte » devient « préférences locales ». |
| **EPIC-10** | Remplacé par **« Données locales, sauvegarde et restauration »** (voir §3). Retrait : journal des modifications, synchronisation bidirectionnelle, idempotence, détection de conflits, reprise de synchronisation, conservation des fichiers jusqu'à confirmation. Retrait aussi : « la première synchronisation nécessite une connexion ». |
| Contenus publiés (§ catalogue) | « versionnés et synchronisables avec les applications mobiles » : le catalogue est **embarqué dans l'application** et mis à jour par les versions de l'application. **Question ouverte** : voir §4. |
| §6 Modèle de données | Retirer l'entité `SyncOperation` (journal de synchronisation). Retirer l'exigence de métadonnées de synchronisation ; conserver les identifiants uniques (UUID) et un numéro de version de schéma, utiles à l'export. |
| **7.1 Architecture** | Application mobile : interface multiplateforme (React Native + Expo), base SQLite chiffrée SQLCipher, fichiers locaux, module d'export/restauration. **Backend : aucun au lancement.** Retraits : API versionnée, logique métier, moteur de planification et catalogue serveur, PostgreSQL, stockage de fichiers, services de notifications, administration web. Reste, plus tard : authentification et abonnement. |
| **7.2 Offline-first** | Remplacé par « **Local-first** » : l'appareil est l'unique référence des données ; le serveur n'en conserve aucune. |
| 7.3 Sécurité | Retirer l'autorisation par utilisateur et l'isolation des propriétés côté serveur. Ajouter : base chiffrée SQLCipher (clé dans le trousseau du système) et archive `.domio` chiffrée avec contrôle d'intégrité (niveau « protection contre la lecture accidentelle », voir ADR 0001 §7). |
| Exigences non fonctionnelles | « Disponibilité : service backend fiable » → sans objet au lancement. « Synchronisation : résistante aux interruptions » → « **Sauvegarde** : l'export et la restauration n'écrivent jamais de fichier partiel et ne corrompent jamais les données locales ». |
| Critères d'acceptation MVP | Remplacer « Les modifications hors connexion sont synchronisées » et « Les conflits sont détectés… » par « **L'utilisateur peut exporter une archive et la restaurer sur un autre appareil sans perte** ». « Les abonnements sont correctement gérés » est différé avec le compte. |
| Indicateurs | Retirer « Taux d'erreur de synchronisation » ; ajouter « Taux d'échec d'export/restauration » (mesure locale, sans donnée personnelle). |
| Risques | Retirer « Modèle de synchronisation » et « Journal de synchronisation » ; ajouter « Perte de données si l'utilisateur n'exporte jamais (rappel à cadence choisie) » et « Un seul appareil actif à la fois ». |
| **§15 Décisions ouvertes** | Retirer « Stack mobile et backend » (décidée, ADR 0002). Conserver : fournisseur d'authentification et de paiement (différés), tarification, période d'essai, limites de stockage (désormais locales), politique d'accès après résiliation, sources documentaires, objectifs de performance. |

## 3. Nouvel EPIC-10 — Données locales, sauvegarde et restauration

**Objectif** : utiliser toutes les fonctionnalités métier sans connexion et ne jamais perdre ses données.

- Base de données locale chiffrée.
- Export à la demande d'une archive `.domio` chiffrée, avec empreintes SHA-256.
- Rappel d'export à cadence choisie (jamais, 7, 14 ou 30 jours), par notification locale.
- Destination choisie via le sélecteur de documents du système ; aucun OAuth ni API de fournisseur.
- Restauration sur un autre appareil ou après réinstallation : **remplacement** des données locales, jamais de fusion, avec export de sécurité préalable automatique.
- Un seul appareil actif à la fois ; ce n'est pas une synchronisation entre appareils.

Détail : ADR 0001 (mise en œuvre : DOM-069).

## 4. Question ouverte

**Mise à jour du catalogue** (65 tâches initiales, guides) : sans serveur, un contenu corrigé n'arrive que par une nouvelle version de l'application. À arbitrer par le propriétaire : acceptable au lancement, ou besoin d'un canal de mise à jour du contenu (ce qui réintroduirait un hébergement de fichiers statiques, sans donnée utilisateur). Impacte DOM-007 et DOM-022.

## 5. Cartes touchées

À réduire ou réviser par le propriétaire : DOM-003, DOM-004, DOM-009 (déjà signalées dans l'ADR 0002), et DOM-012 (observabilité : plantages seulement, sans backend).
