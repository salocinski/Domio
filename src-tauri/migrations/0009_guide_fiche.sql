-- Migration 0009 : structure de fiche guide (DOM-035, PRD EPIC-07).
-- Étapes = instructions ; précautions = securite ; matériel, durée, difficulté et critères de recours existent déjà.
-- Ajouts : description et objectif (facultatifs), erreurs fréquentes (obligatoires à la publication, vérifié par catalogue.rs).
ALTER TABLE tache_traduction ADD COLUMN description TEXT;
ALTER TABLE tache_traduction ADD COLUMN objectif TEXT;
ALTER TABLE tache_traduction ADD COLUMN erreurs_frequentes TEXT;
