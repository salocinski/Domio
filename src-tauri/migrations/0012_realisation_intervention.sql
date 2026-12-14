-- Migration 0012 : clôture d'une intervention (DOM-039, PRD EPIC-08).
-- La table realisation (0001) porte déjà date effective, durée réelle et coût total.
-- Un enregistrement indépendant par intervention : une occurrence = une intervention = au plus une réalisation.
CREATE UNIQUE INDEX realisation_occurrence ON realisation(occurrence_id) WHERE occurrence_id IS NOT NULL;
