# Réalignement du tableau sur le PRD v0.3

- **Date** : 2026-12-10
- **Carte** : DOM-080
- **Cible** : `kanban.html` (tableau hors git, modifié via l'outil ATLAS)
- **Fondements** : [amendement v0.3](amendement-v0.3.md) (DOM-078, PR #9) ; [ADR 0004](../adr/0004-pivot-bureau-telegram.md) (DOM-077, PR #8)

## 1. Objet

Appliquer le pivot « application de bureau Windows, notifications Telegram, sans compte ni
paiement » aux cartes du tableau. Suite de [DOM-075](realignement-cartes-v0.2.md).

## 2. Carte close

| Carte | Motif et remplacement |
|---|---|
| DOM-076 | Socle Expo abandonné (ADR 0004). Remplacée par DOM-081. |

## 3. Cartes créées

| Carte | Sujet | Dépend de |
|---|---|---|
| DOM-081 | Socle Tauri 2 : Rust, React, TypeScript, lint, tests et CI | — |
| DOM-082 | Canal Telegram, paramètres : jeton, vérification du bot, test d'envoi | DOM-081 |
| DOM-083 | Canal Telegram, mode `--notify` et planification Windows | DOM-081, DOM-082 |

## 4. Dépendances corrigées

| Carte | Avant | Après |
|---|---|---|
| DOM-016 | DOM-003, DOM-076 | DOM-003, DOM-081 |
| DOM-046 | DOM-003, DOM-076 | DOM-003, DOM-081 |
| DOM-069 | DOM-003, DOM-068, DOM-076 | DOM-003, DOM-068, DOM-081 |
| DOM-043 | DOM-027 | DOM-027, DOM-082, DOM-083 |

## 5. Cartes annotées (note `[PRD v0.3]`)

- **Requalifiées** : DOM-008 (maquettes bureau), DOM-011 (jeton, consentement), DOM-012 (performance locale, observabilité), DOM-015 (préférences locales), DOM-043 et DOM-044 (rappels et résumé par Telegram), DOM-045 (remplacée par la planification Windows, à fermer si redondante), DOM-046 (base pilotée par Rust), DOM-061 (installateur Windows), DOM-069 (socle Tauri, DOM-079).
- **Suspendues** : DOM-013 et DOM-014 (compte), DOM-055 (utilisateurs et abonnements), DOM-056 et DOM-057 (paiement, achats mobiles).
- **À réviser ou supprimer par le propriétaire** : DOM-053 et DOM-054 (administration web, hors périmètre).

## 6. Points ouverts, hors périmètre de cette carte

- Révision de l'ADR 0001 pour Windows : DOM-079.
- DOM-005 et DOM-006 (tarification, accès après résiliation) restent différées avec le paiement.
- DOM-045 : à fermer ou à fusionner dans DOM-083, au choix du propriétaire.
- Mise à jour du catalogue et de l'application, observabilité : questions ouvertes de l'amendement §5.
