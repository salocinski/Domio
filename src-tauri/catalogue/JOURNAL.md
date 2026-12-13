# Journal des modifications du catalogue

Tenu à chaque livraison de contenu (ADR 0007 §3).

## Version 1 — 2026-12-12 (DOM-023)

- Ajout des 65 tâches initiales (`taches.json`) dans les 9 catégories du PRD (EPIC-04), FR et EN.
- Sources : 29 pages consultées le 2026-12-12 (rang 1/2 : Québec.ca, Santé Canada, Hydro-Québec, Bureau d'assurance du Canada, Ville de Québec ; rang 3 : CAA-Québec, Protégez-Vous).
- Contenu en attente de validation du propriétaire (fusion de la PR) ; périodicités chiffrées reprises des sources citées par fiche.

## Version 1 (complétée) — 2026-12-12 (DOM-024)

- Fiches complétées : consigne de sécurité (FR/EN) sur les 65 tâches, matériel renseigné partout (« aucun » explicite), applicabilité non vide sur les 65 (clé provisoire `toutes_maisons` pour les tâches valables partout).
- `saison` absente = tâche valable toute l'année (fréquence courte ou pluriannuelle).
- Test de complétude ajouté (`catalogue.rs`).
- À valider par le propriétaire : consignes de sécurité (ADR 0007 §4, contenu sensible) ; périodicités ; clés d'applicabilité (`type_composant`, `toutes_maisons`, `electromenager_raccorde`, `arbre`) à aligner sur DOM-026.
