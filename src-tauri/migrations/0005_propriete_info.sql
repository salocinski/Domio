-- Migration 0005 : informations complémentaires d'une propriété (DOM-018, EPIC-02).
-- Une ligne par rubrique renseignée : l'absence de ligne signifie « non renseigné » et ne bloque rien.
-- Les rubriques autorisées sont validées par l'application (liste dans propriete_info.rs) et par CHECK.
CREATE TABLE propriete_info (
  propriete_id TEXT NOT NULL REFERENCES propriete(id) ON DELETE CASCADE,
  rubrique TEXT NOT NULL CHECK (rubrique IN
    ('toiture','chauffage','ventilation','climatisation','thermopompe','chauffe_eau',
     'fenetres','sanitaires','exterieur')),
  detail TEXT, annee INTEGER, notes TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
  PRIMARY KEY (propriete_id, rubrique));
