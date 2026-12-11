-- Migration 0004 : seuil de recours à un professionnel (DOM-025, PRD EPIC-04).
-- Les 5 niveaux = competence (debutant, intermediaire, avance) + recours (aucun, recommande, obligatoire).
-- Pas de reconstruction de tache : on ajoute une colonne plutôt que d'élargir le CHECK de competence.
ALTER TABLE tache ADD COLUMN recours TEXT NOT NULL DEFAULT 'aucun'
  CHECK (recours IN ('aucun','recommande','obligatoire'));
UPDATE tache SET recours = 'recommande' WHERE recours_pro = 1;
-- Critères explicites (quand faire appel à un professionnel), obligatoires dès que recours <> 'aucun'.
ALTER TABLE tache_traduction ADD COLUMN recours_criteres TEXT;
