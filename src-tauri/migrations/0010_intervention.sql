-- Migration 0010 : interventions en cours ou interrompues (DOM-038, PRD EPIC-08).
-- Une intervention = une occurrence démarrée ; elle est reprenable tant que l'occurrence n'est pas terminée.
CREATE TABLE intervention (
  id TEXT PRIMARY KEY,
  occurrence_id TEXT NOT NULL REFERENCES occurrence(id) ON DELETE CASCADE,
  statut TEXT NOT NULL DEFAULT 'en_cours' CHECK (statut IN ('en_cours','interrompue')),
  demarree_le TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE UNIQUE INDEX intervention_occurrence ON intervention(occurrence_id);  -- une seule à la fois par occurrence
