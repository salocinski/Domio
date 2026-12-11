-- Migration 0002 : champs de fiche du catalogue (DOM-022, ADR 0005 et 0007).
-- « difficulté » = colonne competence existante ; matériel, instructions et sécurité sont dans tache_traduction.
ALTER TABLE tache ADD COLUMN duree_minutes INTEGER CHECK (duree_minutes > 0);
ALTER TABLE tache ADD COLUMN applicabilite TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(applicabilite));
ALTER TABLE tache ADD COLUMN responsabilite TEXT NOT NULL DEFAULT 'a_verifier'
  CHECK (responsabilite IN ('privative','commune','a_verifier'));
ALTER TABLE tache ADD COLUMN valide_le TEXT;                        -- AAAA-MM-JJ
ALTER TABLE tache ADD COLUMN version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1);
