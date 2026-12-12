-- Migration 0008 : documents et garantie d'un composant (DOM-021, PRD EPIC-03).
-- Les fichiers vivent sous documents/ du dossier de données, adressés par SHA-256 comme les photos
-- (chemin, sha256, taille) : l'archive .domio les exporte avec le même mécanisme. Quotas : document.rs.
-- (Le numéro 0007 est réservé à DOM-020.)
CREATE TABLE composant_document (
  id TEXT PRIMARY KEY,
  composant_id TEXT NOT NULL REFERENCES composant(id) ON DELETE CASCADE,
  nom TEXT NOT NULL, chemin TEXT NOT NULL, sha256 TEXT NOT NULL,
  taille INTEGER NOT NULL CHECK (taille >= 0), created_at TEXT NOT NULL);
CREATE INDEX composant_document_composant ON composant_document(composant_id);

-- Une garantie par composant ; les dates (AAAA-MM-JJ) sont validées par l'application.
CREATE TABLE composant_garantie (
  composant_id TEXT PRIMARY KEY REFERENCES composant(id) ON DELETE CASCADE,
  debut TEXT, fin TEXT NOT NULL, fournisseur TEXT, notes TEXT, updated_at TEXT NOT NULL);
