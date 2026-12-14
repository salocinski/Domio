-- Migration 0013 : photos et commentaires d'une intervention (DOM-040, PRD EPIC-08 et EPIC-10).
-- Rattachés à l'occurrence : ils suivent l'intervention puis la réalisation (realisation.occurrence_id, 0012),
-- donc restent consultables depuis l'historique. Fichiers sous photos/ du dossier de données, adressés par
-- SHA-256 comme composant_document (0008) ; ils restent donc disponibles hors connexion et dans l'archive .domio.
CREATE TABLE intervention_commentaire (
  id TEXT PRIMARY KEY,
  occurrence_id TEXT NOT NULL REFERENCES occurrence(id) ON DELETE CASCADE,
  texte TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE INDEX intervention_commentaire_occurrence ON intervention_commentaire(occurrence_id);

CREATE TABLE intervention_photo (
  id TEXT PRIMARY KEY,
  occurrence_id TEXT NOT NULL REFERENCES occurrence(id) ON DELETE CASCADE,
  nom TEXT NOT NULL, chemin TEXT NOT NULL, sha256 TEXT NOT NULL,
  taille INTEGER NOT NULL CHECK (taille >= 0), created_at TEXT NOT NULL);
CREATE INDEX intervention_photo_occurrence ON intervention_photo(occurrence_id);
