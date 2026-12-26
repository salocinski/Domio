-- Migration 0015 : fréquence d'une tâche du catalogue choisie par l'utilisateur (DOM-116).
-- Table séparée de `tache` : le réimport du catalogue au démarrage ne l'écrase jamais. Une ligne par tâche
-- modifiée, valable pour toutes les propriétés ; l'absence de ligne signifie « fréquence du catalogue ».
CREATE TABLE frequence_personnalisee (
  tache_id TEXT PRIMARY KEY REFERENCES tache(id) ON DELETE CASCADE,
  frequence_valeur INTEGER NOT NULL CHECK (frequence_valeur BETWEEN 1 AND 999),
  frequence_unite TEXT NOT NULL CHECK (frequence_unite IN ('jour','semaine','mois','annee')),
  updated_at TEXT NOT NULL);

-- Fréquence à appliquer pour calculer une échéance.
CREATE VIEW tache_frequence_effective AS
  SELECT t.id,
         COALESCE(f.frequence_valeur, t.frequence_valeur) AS frequence_valeur,
         COALESCE(f.frequence_unite, t.frequence_unite) AS frequence_unite
  FROM tache t LEFT JOIN frequence_personnalisee f ON f.tache_id = t.id;
