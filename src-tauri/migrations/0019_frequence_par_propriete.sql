-- Migration 0019 : la fréquence choisie vaut pour une propriété (DOM-123).
-- Les réglages globaux (0015) sont recopiés sur chaque propriété existante ; une tâche personnelle
-- ne l'est que sur la sienne.
CREATE TABLE frequence_propriete (
  propriete_id TEXT NOT NULL REFERENCES propriete(id) ON DELETE CASCADE,
  tache_id TEXT NOT NULL REFERENCES tache(id) ON DELETE CASCADE,
  frequence_valeur INTEGER NOT NULL CHECK (frequence_valeur BETWEEN 1 AND 999),
  frequence_unite TEXT NOT NULL CHECK (frequence_unite IN ('jour','semaine','mois','annee')),
  updated_at TEXT NOT NULL,
  PRIMARY KEY (propriete_id, tache_id));

INSERT INTO frequence_propriete
  SELECT p.id, f.tache_id, f.frequence_valeur, f.frequence_unite, f.updated_at
  FROM frequence_personnalisee f JOIN tache t ON t.id = f.tache_id
       JOIN propriete p ON t.propriete_id IS NULL OR t.propriete_id = p.id;

-- Propriétés déjà à la corbeille (DOM-119) : leurs lignes reçoivent la propriété, et les réglages du
-- catalogue (absents de l'instantané) y sont ajoutés pour ne pas être perdus à la restauration.
UPDATE corbeille SET contenu = json_set(contenu, '$.lignes', json((
  SELECT json_group_array(json(ligne)) FROM (
    SELECT CASE WHEN json_extract(l.value, '$[0]') = 'frequence_personnalisee'
                THEN json_set(l.value, '$[1].propriete_id', (SELECT json_extract(x.value, '$[1].id') FROM json_each(corbeille.contenu, '$.lignes') x
                 WHERE json_extract(x.value, '$[0]') = 'propriete'))
                ELSE l.value END AS ligne
    FROM json_each(corbeille.contenu, '$.lignes') l
    UNION ALL
    SELECT json_array('frequence_personnalisee', json_object(
             'propriete_id', (SELECT json_extract(x.value, '$[1].id') FROM json_each(corbeille.contenu, '$.lignes') x
                 WHERE json_extract(x.value, '$[0]') = 'propriete'), 'tache_id', f.tache_id,
             'frequence_valeur', f.frequence_valeur, 'frequence_unite', f.frequence_unite,
             'updated_at', f.updated_at))
    FROM frequence_personnalisee f JOIN tache t ON t.id = f.tache_id
    WHERE t.propriete_id IS NULL))))
WHERE genre = 'propriete';

DROP VIEW tache_frequence_effective;
DROP TABLE frequence_personnalisee;
ALTER TABLE frequence_propriete RENAME TO frequence_personnalisee;

-- Fréquence à appliquer pour calculer une échéance, par propriété.
CREATE VIEW tache_frequence_effective AS
  SELECT p.id AS propriete_id, t.id,
         COALESCE(f.frequence_valeur, t.frequence_valeur) AS frequence_valeur,
         COALESCE(f.frequence_unite, t.frequence_unite) AS frequence_unite
  FROM propriete p CROSS JOIN tache t
       LEFT JOIN frequence_personnalisee f ON f.propriete_id = p.id AND f.tache_id = t.id;
