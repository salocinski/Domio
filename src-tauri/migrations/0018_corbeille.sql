-- Migration 0018 : corbeille des suppressions (DOM-119).
-- Une entrée = l'instantané JSON des lignes supprimées (cascade comprise). Sans clé étrangère : elle survit à la
-- suppression de ses parents. Les fichiers restent sur le disque jusqu'au vidage. Données locales, hors archive.
CREATE TABLE corbeille (
  id TEXT PRIMARY KEY, genre TEXT NOT NULL,
  libelle TEXT, reference TEXT, detail TEXT, -- libellé saisi, sinon tâche ou type de composant à traduire
  supprime_le TEXT NOT NULL, contenu TEXT NOT NULL);
