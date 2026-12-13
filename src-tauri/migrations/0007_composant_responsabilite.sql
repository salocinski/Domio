-- Migration 0007 : responsabilité d'un composant et règles de copropriété par propriété (DOM-020, PRD EPIC-03).
-- composant.responsabilite (0001) porte privative / commune / a_verifier ; « commune à usage restreint »
-- s'exprime par commune + restreint = 1 (le CHECK de 0001 ne peut pas être élargi sans reconstruire la table).
-- regles_copropriete : objet JSON { id_type_composant: code de responsabilité }, validé par l'application ;
-- il fixe la responsabilité par défaut des nouveaux composants de cette propriété.
ALTER TABLE composant ADD COLUMN restreint INTEGER NOT NULL DEFAULT 0 CHECK (restreint IN (0,1));
ALTER TABLE propriete ADD COLUMN regles_copropriete TEXT;
