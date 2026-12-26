-- Migration 0014 : tâches personnelles (DOM-115).
-- Une tâche personnelle est une ligne de `tache` rattachée à sa propriété : elle suit donc le même moteur,
-- planificateur, rappels et historique. NULL = fiche du catalogue (le réimport ne touche que celles-ci, par id).
ALTER TABLE tache ADD COLUMN propriete_id TEXT REFERENCES propriete(id) ON DELETE CASCADE;
-- tache_traduction (0001) n'a pas de cascade : sans ce déclencheur, supprimer la propriété échouerait.
CREATE TRIGGER tache_perso_traductions BEFORE DELETE ON tache WHEN OLD.propriete_id IS NOT NULL
BEGIN
  DELETE FROM tache_traduction WHERE tache_id = OLD.id;
END;
