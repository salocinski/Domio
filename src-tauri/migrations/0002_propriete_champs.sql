-- Migration 0002 : champs initiaux d'une propriété (DOM-016, ADR 0005 §« à fixer avec DOM-016 »).
-- Les valeurs autorisées (type_logement, region, sous_sol) sont validées par l'application :
-- SQLite ne permet pas d'ajouter une contrainte CHECK à une colonne existante.
ALTER TABLE propriete ADD COLUMN adresse TEXT;
ALTER TABLE propriete ADD COLUMN etages INTEGER CHECK (etages IS NULL OR etages > 0);
ALTER TABLE propriete ADD COLUMN sous_sol TEXT CHECK (sous_sol IS NULL OR sous_sol IN ('aucun','non_fini','fini'));
ALTER TABLE propriete ADD COLUMN terrain_m2 INTEGER CHECK (terrain_m2 IS NULL OR terrain_m2 > 0);
