-- Migration 0016 : tâches du catalogue masquées par l'utilisateur, par propriété (DOM-117).
-- Table séparée de `tache` : le réimport du catalogue au démarrage ne l'écrase jamais. Aucune échéance
-- n'est supprimée : les lectures les écartent, la réactivation les fait donc réapparaître telles quelles.
CREATE TABLE tache_masquee (
  propriete_id TEXT NOT NULL REFERENCES propriete(id) ON DELETE CASCADE,
  tache_id TEXT NOT NULL REFERENCES tache(id) ON DELETE CASCADE,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (propriete_id, tache_id));

-- Tâches jamais masquables : sécurité (catégories dédiées, niveau ou recours obligatoire) et, en
-- copropriété divise, tâches dont la responsabilité d'une échéance ouverte n'est pas privative.
CREATE VIEW tache_protegee AS
  SELECT p.id AS propriete_id, t.id AS tache_id
  FROM propriete p CROSS JOIN tache t JOIN categorie c ON c.id = t.categorie_id
  WHERE t.propriete_id IS NULL -- les tâches personnelles (DOM-115) restent toujours masquables
    AND (c.code IN ('electricite_securite','interieur_prevention')
      OR t.niveau = 'obligatoire' OR t.recours = 'obligatoire'
      OR (p.type_logement = 'condo' AND EXISTS (
            SELECT 1 FROM occurrence o LEFT JOIN composant co ON co.id = o.composant_id
            WHERE o.propriete_id = p.id AND o.tache_id = t.id AND o.statut <> 'terminee'
              AND COALESCE(co.responsabilite, t.responsabilite) <> 'privative')));

-- Masquages à appliquer : une tâche devenue protégée (catalogue, type de logement) redevient visible.
CREATE VIEW tache_masquee_effective AS
  SELECT m.propriete_id, m.tache_id FROM tache_masquee m
  WHERE NOT EXISTS (SELECT 1 FROM tache_protegee g
                    WHERE g.propriete_id = m.propriete_id AND g.tache_id = m.tache_id);
