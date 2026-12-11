# Domio

Application de bureau Windows d'entretien résidentiel : elle indique au propriétaire quelles tâches d'entretien faire, quand et comment, selon sa propriété et ses composants (toiture, chauffage, plomberie, etc.).

> **Statut : conception, socle en place.** Stack : Tauri 2 (Rust, React, TypeScript), voir l'[ADR 0004](docs/adr/0004-pivot-bureau-telegram.md) (remplace l'ADR 0002). Le socle ne contient pas encore de fonctionnalité (voir `kanban.html`).

## Développer

Prérequis : Node, Rust (cible MSVC), les Build Tools Visual Studio et **Strawberry Perl** placé avant le Perl de Git dans le `PATH` (SQLCipher compile OpenSSL depuis les sources ; la première compilation prend plusieurs minutes).

```
npm install
npm run tauri dev     # lancer l'application
npm run lint          # ESLint et Prettier
npm run typecheck && npm test
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

## Fonctionnalités visées (MVP)

- Gestion de plusieurs propriétés et de leurs composants.
- Catalogue bilingue (FR/EN) de 65 tâches initiales réparties en 9 catégories, avec fiches complètes : fréquence, saison, matériel, sécurité, sources.
- Moteur de règles : applicabilité par propriété et composants, échéances calculées, niveaux obligatoire, recommandée ou facultative.
- Planificateur (calendrier mensuel, saisonnier, liste), rappels et historique des interventions (durée, coûts, photos).
- Guides consultables hors connexion.
- Abonnement in-app (iOS et Android).

## Principes

- **Mobile seul, données locales** : la base est chiffrée sur l'appareil et rien n'est envoyé à un serveur. Le serveur se limite au compte et à la vérification de l'abonnement.
- **Sauvegarde par export** : archive `.domio` chiffrée, à la demande ou à cadence choisie, restaurable sur un autre appareil. Voir [ADR 0001](docs/adr/0001-sauvegarde-et-restauration.md) et l'[amendement du PRD v0.2](docs/prd/amendement-v0.2.md).
- **Notifications de développement** : les agents préviennent le propriétaire par un bot Telegram (outillage, hors produit). Voir [ADR 0003](docs/adr/0003-notifications-developpement-telegram.md).
- **Conformité** : Loi 25 (Québec).
- **Évolutions prévues** : assistant IA, météo dynamique, collaboration (V2) ; annuaire de professionnels, domotique (V3).

### Confidentialité de la sauvegarde

Le chiffrement de l'archive `.domio` **protège d'une ouverture accidentelle, pas
d'un attaquant déterminé** : la clé est embarquée dans l'application et peut être
extraite du binaire. L'intégrité de l'archive est vérifiée avant toute
restauration ; une archive corrompue est refusée. La protection du téléphone
lui-même est assurée séparément par le chiffrement du système et SQLCipher. Le
niveau de sensibilité retenu, les menaces couvertes et non couvertes, ainsi que
l'estimation au titre de la Loi 25 sont consignés dans
l'[ADR 0001](docs/adr/0001-sauvegarde-et-restauration.md).

## Organisation du dépôt

| Chemin | Contenu |
|---|---|
| `docs/adr/` | Décisions d'architecture |
| `kanban.html` | Tableau de suivi (cartes `DOM-n`), géré par ATLAS |
| `.atlas/` | Cache du tableau (généré, ne pas éditer) |

## Contribuer

Langue de travail : français (code, commentaires, commits, documentation). Tout travail part d'une carte du tableau, sur une branche `feat/DOM-n`, avec des commits courts `Type - DOM-nnn : …` et une PR relue avant fusion.
