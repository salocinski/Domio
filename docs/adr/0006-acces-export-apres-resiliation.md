# ADR 0006 — Accès et export des données après résiliation

- **Statut** : accepté (points validés par le propriétaire le 2026-12-11) — **étude seule**, mise en place reportée au dernier jalon
- **Date** : 2026-12-11
- **Carte** : DOM-006
- **S'appuie sur** : [ADR 0001](0001-sauvegarde-et-restauration.md), [ADR 0004](0004-pivot-bureau-telegram.md), [ADR 0005](0005-schema-base-locale.md)
- **Source** : PRD §7.3, §8.3, §15

## 1. Contexte

Domio est local-first : la base SQLCipher et les fichiers sont sur le PC de l'utilisateur ;
aucun serveur ne les détient (ADR 0004). Aucun compte ni paiement n'existe aujourd'hui
(DOM-002 repoussée). La politique doit pourtant être fixée **avant toute commercialisation**
(PRD §8.3) pour qu'un abonnement futur ne prenne jamais les données en otage.

« Résiliation » couvre : résiliation volontaire, expiration d'essai, échec de paiement.

## 2. Décision

### 2.1 Accès après résiliation

| Capacité | Après résiliation |
|---|---|
| Lecture (propriétés, composants, tâches, historique, documents) | **maintenue, sans limite de durée** |
| **Export** archive `.domio` chiffrée (ADR 0001) | **maintenu, sans limite de durée** ; jamais payant |
| Restauration d'une archive | maintenue (c'est de la lecture/portabilité de ses propres données) |
| Création, modification, nouvelles occurrences, pièces jointes | **suspendues** (lecture seule) |
| Marquer une tâche terminée | suspendu |
| Rappels Telegram | **arrêtés** (service actif seulement) ; le jeton reste modifiable/supprimable |
| Suppression de ses données | **toujours disponible** (§2.3) |

Réactivation : le réabonnement rétablit l'écriture sans perte ni migration.

Aucune donnée n'est effacée ni verrouillée par la résiliation : le chiffrement SQLCipher
et la clé (Gestionnaire d'informations d'identification Windows) restent à l'utilisateur.

### 2.2 Conservation

| Donnée | Lieu | Durée |
|---|---|---|
| Base, documents, archives | PC de l'utilisateur | tant que l'utilisateur les garde ; l'éditeur n'y a pas accès |
| Compte (courriel, identifiant, état d'abonnement) — *futur* | serveur d'authentification | **30 jours** après résiliation (délai de reprise), puis suppression ou anonymisation |
| Pièces de facturation — *futur* | fournisseur de paiement | durée légale de conservation comptable/fiscale (6 ans, à confirmer), sans donnée Domio |
| Jeton Telegram | Gestionnaire d'identification Windows | supprimé à la demande ou à la suppression des données |

L'éditeur ne conserve **aucune donnée d'usage ni de contenu** : rien à purger côté serveur
au-delà du compte.

### 2.3 Suppression et Loi 25

- **Effacer mes données** (paramètres) : supprime la base, les fichiers, la clé SQLCipher,
  le jeton Telegram, la tâche planifiée ; confirmation explicite ; propose un export
  préalable. Désinstaller l'application sans cette étape laisse les données : la
  désinstallation affiche/documente la marche à suivre.
- **Compte** (futur) : demande de suppression traitée sous **30 jours** ; confirmation écrite.
- **Portabilité** : l'archive `.domio` est un format structuré et courant (droit à la
  portabilité, Loi 25, art. 27) ; gratuite, sans condition d'abonnement.
- **Minimisation** : pas de collecte hors compte ; Telegram reste soumis aux limites de
  l'ADR 0004 §5.
- Les exports déjà écrits par l'utilisateur sont sous son contrôle ; la suppression ne
  peut pas les atteindre (à indiquer dans l'écran de confirmation).

## 3. Conséquences

**Périmètre** : aucune commercialisation prévue pour le moment. Ce document est une étude ; aucun processus (lecture seule, « Effacer mes données », purge de compte, politique de confidentialité) n'est mis en place avant le **dernier jalon**. Les points ouverts du §4 (durée comptable de 6 ans, arrêt des rappels Telegram, période de grâce) sont validés tels que proposés.

- Le contrôle d'état d'abonnement doit être un **mode lecture seule** applicatif, jamais un
  verrou de base ni une purge. À implémenter avec l'abonnement (DOM-055 à 057).
- À créer : fonction « Effacer mes données » (carte à ouvrir ; se rattache à DOM-011
  conformité Loi 25) et texte de politique de confidentialité reprenant §2.
- DOM-005 (tarification, essai) doit reprendre la même règle à l'expiration de l'essai.

## 4. Questions ouvertes

- Durée de conservation comptable exacte (conseil juridique/fiscal) ; régime de la clientèle hors Québec.
- Rappels Telegram d'un compte résilié : arrêt immédiat (retenu) ou fin de période payée.
- Période de grâce après échec de paiement avant lecture seule.
