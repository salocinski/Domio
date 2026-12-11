# ADR 0007 — Sources documentaires et processus de validation du catalogue

- **Statut** : proposé (à valider par le propriétaire à la fusion de la PR)
- **Date** : 2026-12-11
- **Carte** : DOM-007
- **S'appuie sur** : PRD §1.3, §13, §15, [amendement v0.3](../prd/amendement-v0.3.md) (question « mise à jour du catalogue »), [ADR 0005](0005-schema-base-locale.md) §3.1 et §5
- **Alimente** : DOM-022 (format des fichiers du catalogue), DOM-026 (règles), cartes de rédaction des fiches

## 1. Contexte

La fiabilité des recommandations prime sur toute automatisation (PRD §1.3). Le catalogue (tâches, fiches, règles) est embarqué et livré avec l'application (ADR 0005 §5) : aucun serveur, aucune IA ne produit de contenu à l'exécution. Cette décision fixe d'où viennent les contenus, comment ils sont validés et comment ils vivent. Rien n'est implémenté ici.

## 2. Décision

### 2.1 Sources acceptées

Classées par rang ; une tâche cite au moins une source de rang 1 ou 2, ou une source de rang 3 corroborée par une seconde.

| Rang | Type | Exemples |
|---|---|---|
| 1 | Textes officiels et normes | réglementation en vigueur (ex. entretien des chaudières, ramonage, détecteurs de fumée), normes DTU / NF |
| 2 | Notices constructeur et organismes publics ou professionnels | notice de l'équipement, ADEME, ANAH, fédérations de métier, assureurs |
| 3 | Guides techniques et publications spécialisées identifiés | éditeurs et auteurs nommés, datés |

Refusées : forums, vidéos sans auteur identifiable, contenu généré par IA non vérifié, blogs commerciaux vendant le produit concerné, source sans date ni auteur. Une IA peut aider à rédiger un brouillon, jamais constituer une source ni valider une fiche.

### 2.2 Règles de citation

- Chaque fiche et chaque tâche liée à une exigence de sécurité, une périodicité réglementaire ou une règle chiffrée référence au moins une `source` (tables `source` / `tache_source`, ADR 0005).
- Une source = titre, organisme, URL stable si elle existe, `consultee_le` (date de consultation, AAAA-MM-JJ). Pour un texte : référence exacte (article, édition, millésime).
- Pas de citation longue : reformulation, citation courte entre guillemets seulement si nécessaire ; respect du droit d'auteur, aucun copier-coller de guide tiers.
- Les valeurs chiffrées (fréquence, délai, seuil) citent la source qui les fonde ; en l'absence de source, la valeur est une pratique courante et la fiche le dit (niveau `recommandee` ou `facultative`, jamais `obligatoire`).
- `niveau = obligatoire` exige une source de rang 1 ou 2.
- Tâche sensible (gaz, électricité, combustion, hauteur) : mention `securite` obligatoire et `recours_pro` renseigné.

### 2.3 Circuit de validation éditoriale

Le catalogue est écrit dans des fichiers versionnés dans git (format : DOM-022). Le circuit s'appuie sur la pull request :

1. **Auteur** : rédige ou modifie la fiche ; renseigne sources et date de consultation.
2. **Réviseur** : une personne différente de l'auteur vérifie chaque affirmation contre sa source, la périodicité, le niveau de sécurité et la langue (FR et EN).
3. **Validation** : la fusion de la PR vaut validation. Les métadonnées éditoriales sont portées par chaque fiche dans les fichiers de données : `auteur`, `reviseur`, `valide_le` (AAAA-MM-JJ), `revision` (entier, +1 à chaque modification de fond). Ces champs restent dans les fichiers sources et ne sont pas des colonnes de la base utilisateur (aucun changement de schéma) ; DOM-022 décide s'ils sont aussi importés.
4. **Contenu sensible** (sécurité, obligation légale) : le propriétaire valide lui-même, ou un relecteur compétent désigné par lui.
5. **Contrôle automatique** (à prévoir dans DOM-022) : un test refuse un catalogue où une tâche n'a pas de source, ou dont l'`auteur` égale le `reviseur`.

Équipe actuelle d'une personne : le « réviseur » peut être le propriétaire relisant après un délai d'au moins 24 h ; *shortcut:* auto-relecture tolérée pour le contenu non sensible, à supprimer dès qu'une seconde personne participe.

### 2.4 Mise à jour

- **Canal** : une nouvelle version de l'application. Pas de canal de mise à jour du contenu au lancement (ADR 0005 §5) ; l'amendement v0.3 reste ouvert sur un updater, sans effet sur la présente politique.
- **Version du catalogue** : `meta.catalogue_version`, entier croissant, incrémenté à chaque livraison de contenu modifié ; mentionné dans le journal des modifications.
- **Revue périodique** : chaque fiche est revue au plus tard **24 mois** après `valide_le` ; **12 mois** pour les fiches à contenu réglementaire ou de sécurité.
- **Révision hors cycle** : changement de réglementation, rappel constructeur, erreur signalée. Une erreur de sécurité est corrigée en priorité et publiée dans la version suivante de l'application, sans attendre le lot de contenu.
- **Impact sur l'utilisateur** : une modification de fond sur une tâche déjà planifiée est signalée dans l'application (cartes d'interface) ; les occurrences passées et les réalisations ne sont jamais réécrites.

### 2.5 Dépréciation

- Une fiche ou tâche obsolète n'est jamais supprimée : `retiree = 1` (tâche) ou `retire = 1` (article, composant) ; les `id` restent figés (ADR 0005 §5).
- Une tâche retirée cesse de générer de nouvelles occurrences ; l'historique reste consultable ; les occurrences futures déjà planifiées sont annulées à la mise à jour avec un avis affiché à l'utilisateur.
- Le motif (remplacée par X, réglementation abrogée, hors périmètre) figure dans le journal des modifications du catalogue.
- Une fiche dont la source n'est plus disponible ou plus valable passe en revue hors cycle ; si aucune source valable n'est retrouvée, elle est retirée.

## 3. Conséquences

- DOM-022 doit prévoir dans le format : `sources`, `auteur`, `reviseur`, `valide_le`, `revision` ; et le test de contrôle du §2.3.5.
- Aucun changement de schéma (ADR 0005 suffit : `source`, `tache_source`, `retiree`, `retire`, `catalogue_version`).
- Un journal de modifications du catalogue (fichier dans le dépôt) est tenu à chaque livraison.
- Les cartes de rédaction des 65 tâches initiales appliquent ces règles ; DOM-022 est le premier consommateur.

## 4. Points ouverts pour le propriétaire

1. Valider les périodes de revue (12 / 24 mois).
2. Désigner un relecteur compétent pour les contenus de sécurité, ou accepter l'auto-relecture temporaire (§2.3).
3. Confirmer qu'aucun canal de mise à jour du contenu n'est nécessaire au lancement.
