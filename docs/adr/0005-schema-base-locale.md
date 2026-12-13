# ADR 0005 — Schéma de la base locale

- **Statut** : proposé (à valider par le propriétaire à la fusion de la PR)
- **Date** : 2026-12-11
- **Carte** : DOM-003
- **S'appuie sur** : [ADR 0004](0004-pivot-bureau-telegram.md) (Tauri, SQLCipher, local-first, un seul utilisateur), [amendement PRD v0.3](../prd/amendement-v0.3.md), PRD §6
- **Alimente** : DOM-016, 019, 022, 026, 046, 047, 069

## 1. Contexte

Le PRD §6 liste 18 entités conçues pour un serveur avec comptes et synchronisation. Depuis les
ADR 0001 et 0004 : un seul utilisateur, une base locale unique sur le PC, aucun compte, aucune
synchronisation. Cette ADR fixe le schéma de cette base (SQLite chiffré par SQLCipher).

## 2. Décisions

| # | Décision | Raison |
|---|---|---|
| 1 | **Entités retirées** : `User`, `Subscription`, `SyncOperation`, `Notification` | pas de compte, de paiement ni de synchronisation ; les messages Telegram sont envoyés puis oubliés |
| 2 | **`UserPreference`** devient une table clé-valeur `preference` | un seul utilisateur, quelques réglages |
| 3 | **Deux familles de tables** : *catalogue* (lecture seule, fourni par l'application) et *données utilisateur* | le catalogue se met à jour avec l'application, pas l'utilisateur ; il reste hors de l'archive (§5) |
| 4 | **Identifiants** : UUID v7 en `TEXT`, clé primaire partout | triables par date, stables dans l'export, pas de clé auto-incrémentée à réconcilier |
| 5 | **Suppression physique** avec `ON DELETE CASCADE` | sans synchronisation, aucune pierre tombale n'est utile ; l'interface confirme avant de supprimer une propriété |
| 6 | **Versionnement du schéma** : `PRAGMA user_version`, migrations SQL numérotées embarquées, appliquées en transaction | voir §4 |
| 7 | **Types** : dates d'échéance et de réalisation en `TEXT` `AAAA-MM-JJ` (jour civil, sans fuseau) ; horodatages `created_at` et `updated_at` en ISO 8601 UTC ; coûts en **cents** entiers (CAD) ; durées en minutes entières | pas de décalage de fuseau sur une échéance ; aucun flottant pour l'argent |
| 8 | **Énumérations** en `TEXT` avec `CHECK` ; clés étrangères actives (`PRAGMA foreign_keys = ON`) | contraintes portées par la base |
| 9 | **Langues** : `fr` et `en` ; textes longs dans des tables de traduction (PRD), libellés courts en colonnes `_fr` et `_en` | une troisième langue demandera une migration (voir `shortcut` ci-dessous) |
| 10 | **Photos** : fichiers dans le dossier de données de l'application, la base garde le chemin relatif, l'empreinte SHA-256 et la taille | la base reste petite ; l'archive les embarque (ADR 0001) |
| 11 | **Accès concurrent** : `journal_mode = WAL`, `busy_timeout = 5000` ; le mode `--notify` ouvre la base en lecture seule | l'interface et le Planificateur de tâches peuvent tourner en même temps (ADR 0004) |

## 3. Schéma

Correspondance avec le PRD : `propriete` = Property, `composant` = PropertyComponent,
`type_composant` = ComponentType, `categorie` = MaintenanceCategory, `tache` = MaintenanceTask,
`tache_traduction` = MaintenanceTaskTranslation, `regle` = MaintenanceRule,
`occurrence` = MaintenanceOccurrence, `realisation` = MaintenanceRecord,
`photo` = MaintenancePhoto, `article` et `article_traduction` = KnowledgeArticle et sa traduction,
`source` = SourceReference.

### 3.1 Catalogue (lecture seule, remplacé par les mises à jour de l'application)

```sql
CREATE TABLE meta (cle TEXT PRIMARY KEY, valeur TEXT NOT NULL);  -- catalogue_version, ...

CREATE TABLE type_composant (
  id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE,
  libelle_fr TEXT NOT NULL, libelle_en TEXT NOT NULL, retire INTEGER NOT NULL DEFAULT 0);

CREATE TABLE categorie (
  id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE, ordre INTEGER NOT NULL,
  libelle_fr TEXT NOT NULL, libelle_en TEXT NOT NULL);

CREATE TABLE source (
  id TEXT PRIMARY KEY, titre TEXT NOT NULL, organisme TEXT, url TEXT, consultee_le TEXT);

CREATE TABLE article (id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE, retire INTEGER NOT NULL DEFAULT 0);
CREATE TABLE article_traduction (
  article_id TEXT NOT NULL REFERENCES article(id), langue TEXT NOT NULL CHECK (langue IN ('fr','en')),
  titre TEXT NOT NULL, corps TEXT NOT NULL, PRIMARY KEY (article_id, langue));

CREATE TABLE tache (
  id TEXT PRIMARY KEY, code TEXT NOT NULL UNIQUE,
  categorie_id TEXT NOT NULL REFERENCES categorie(id),
  article_id TEXT REFERENCES article(id),
  frequence_valeur INTEGER NOT NULL CHECK (frequence_valeur > 0),
  frequence_unite TEXT NOT NULL CHECK (frequence_unite IN ('jour','semaine','mois','annee')),
  saison TEXT CHECK (saison IN ('printemps','ete','automne','hiver')),
  niveau TEXT NOT NULL CHECK (niveau IN ('obligatoire','recommandee','facultative')),
  competence TEXT NOT NULL CHECK (competence IN ('debutant','intermediaire','avance')),
  recours_pro INTEGER NOT NULL DEFAULT 0 CHECK (recours_pro IN (0,1)),
  retiree INTEGER NOT NULL DEFAULT 0 CHECK (retiree IN (0,1)));
CREATE TABLE tache_traduction (
  tache_id TEXT NOT NULL REFERENCES tache(id), langue TEXT NOT NULL CHECK (langue IN ('fr','en')),
  titre TEXT NOT NULL, instructions TEXT NOT NULL, materiel TEXT, securite TEXT,
  PRIMARY KEY (tache_id, langue));
CREATE TABLE tache_source (
  tache_id TEXT NOT NULL REFERENCES tache(id), source_id TEXT NOT NULL REFERENCES source(id),
  PRIMARY KEY (tache_id, source_id));
CREATE TABLE regle (
  id TEXT PRIMARY KEY, tache_id TEXT NOT NULL REFERENCES tache(id),
  type_composant_id TEXT REFERENCES type_composant(id),
  condition_json TEXT NOT NULL CHECK (json_valid(condition_json)));
```

### 3.2 Données utilisateur (exportées dans l'archive)

```sql
CREATE TABLE preference (cle TEXT PRIMARY KEY, valeur TEXT NOT NULL);
  -- langue, cadence_envoi, heure_envoi, telegram_chat_id, consentement_telegram, rappel_export

CREATE TABLE propriete (
  id TEXT PRIMARY KEY, nom TEXT NOT NULL, type_logement TEXT NOT NULL,
  region TEXT, annee_construction INTEGER, superficie_m2 INTEGER, notes TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
  -- seul le nom et le type sont obligatoires : configuration progressive (DOM-018)

CREATE TABLE composant (
  id TEXT PRIMARY KEY, propriete_id TEXT NOT NULL REFERENCES propriete(id) ON DELETE CASCADE,
  type_id TEXT NOT NULL REFERENCES type_composant(id), libelle TEXT,
  annee_installation INTEGER, notes TEXT,
  responsabilite TEXT NOT NULL DEFAULT 'a_verifier'
    CHECK (responsabilite IN ('privative','commune','a_verifier')),
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL);

CREATE TABLE occurrence (
  id TEXT PRIMARY KEY, propriete_id TEXT NOT NULL REFERENCES propriete(id) ON DELETE CASCADE,
  composant_id TEXT REFERENCES composant(id) ON DELETE CASCADE,
  tache_id TEXT NOT NULL REFERENCES tache(id),
  echeance TEXT NOT NULL, reportee_depuis TEXT,
  statut TEXT NOT NULL DEFAULT 'a_faire'
    CHECK (statut IN ('a_faire','planifiee','terminee','reportee')),
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE UNIQUE INDEX occurrence_unique
  ON occurrence(propriete_id, IFNULL(composant_id, ''), tache_id, echeance);  -- anti-doublon (DOM-028)
CREATE INDEX occurrence_echeance ON occurrence(statut, echeance);

CREATE TABLE realisation (
  id TEXT PRIMARY KEY, propriete_id TEXT NOT NULL REFERENCES propriete(id) ON DELETE CASCADE,
  occurrence_id TEXT REFERENCES occurrence(id) ON DELETE SET NULL,
  tache_id TEXT REFERENCES tache(id), libelle TEXT,
  realisee_le TEXT NOT NULL, duree_min INTEGER CHECK (duree_min >= 0),
  cout_cents INTEGER CHECK (cout_cents >= 0), commentaire TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL);

CREATE TABLE photo (
  id TEXT PRIMARY KEY, realisation_id TEXT NOT NULL REFERENCES realisation(id) ON DELETE CASCADE,
  chemin TEXT NOT NULL, sha256 TEXT NOT NULL, taille INTEGER NOT NULL, created_at TEXT NOT NULL);
```

Les occurrences supprimées avec leur composant n'effacent pas les réalisations : l'historique des
travaux est conservé (`ON DELETE SET NULL`).

## 4. Versionnement et migrations

- `PRAGMA user_version` porte la version du schéma ; les migrations sont des fichiers SQL
  numérotés (`0001_init.sql`, …), embarqués dans le binaire, **avancent seulement** et
  s'exécutent en une transaction.
- **Sauvegarde avant migration** : copie de la base avant toute migration qui modifie des
  données utilisateur ; en cas d'échec, retour à la copie et message clair.
- Une base **plus récente** que l'application est refusée (pas de rétrogradation).
- L'archive `.domio` porte `schema_version` et `catalogue_version` (ADR 0001) : une archive
  plus ancienne est migrée à la restauration ; **une archive plus récente est refusée**.

## 5. Catalogue et mise à jour

- Le catalogue est livré sous forme de fichiers de données embarqués (format fixé par
  DOM-022). Au démarrage, si `meta.catalogue_version` est plus ancienne que celle de
  l'application, il est **réimporté en une transaction** : ajout ou mise à jour par `id`
  et `code`.
- **Aucune suppression** : une tâche ou un composant disparu du catalogue passe à `retiree` ou
  `retire`, car des occurrences et des réalisations peuvent s'y référer. Les `id` du catalogue
  sont figés dans les fichiers de données et ne changent jamais.
- Les tables du catalogue sont **exclues de l'archive** : elles se reconstruisent à partir de
  l'application.

## 6. Ouverture prévue aux membres, rôles et permissions (V2)

Rien n'est créé maintenant (confirmé avec DOM-017 : plusieurs propriétés par installation locale, sans compte, et aucune table propriétaire ou membre n'est nécessaire). La V2 ajoutera par migration une table `membre` et une colonne
`propriete.proprietaire_id`, avec les rôles et permissions. Les UUID et l'absence de clé
auto-incrémentée permettent de joindre ces données sans remapper les identifiants existants.
Cela suppose un backend, donc une nouvelle décision à ce moment-là.

## 7. Conséquences

- DOM-016, 019 et 046 peuvent créer la migration `0001_init.sql` à partir du §3.
- DOM-069 (archive) exporte les seules tables du §3.2, les photos et `meta`.
- DOM-022 fixe le format des fichiers de données du catalogue ; DOM-026 fixe la grammaire de `condition_json`.
- `shortcut:` deux langues fixes (`fr`, `en`) : une troisième exige une migration des `CHECK` ; à reprendre si une langue est ajoutée.
- `shortcut:` `condition_json` des règles non typée en base ; à structurer quand DOM-026 aura figé les cas.

## 8. Questions ouvertes

- Liste des `type_logement` et des `region` (régions administratives du Québec) : fixées par DOM-016 : `type_logement` = `maison`, `jumelee`, `rangee`, `condo` ; `region` = codes `01` à `17` ; `sous_sol` = `aucun`, `non_fini`, `fini` (migration 0002, validées par l'application).
- Index supplémentaires : à mesurer avec de vraies données (DOM-012).
- Besoin d'un journal local des envois Telegram pour l'indicateur « taux d'échec » : écarté ici, à rouvrir avec DOM-060 si l'indicateur est retenu.
