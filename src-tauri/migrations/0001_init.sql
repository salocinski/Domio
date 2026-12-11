-- Migration 0001 : schéma initial (ADR 0005, DOM-46).
-- Catalogue : lecture seule, remplacé par les mises à jour de l'application.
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

INSERT INTO meta (cle, valeur) VALUES ('catalogue_version', '0');

-- Données utilisateur : exportées dans l'archive.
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
