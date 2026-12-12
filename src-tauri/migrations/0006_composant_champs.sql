-- Migration 0005 : champs d'un composant et types de composants de base (DOM-019, PRD EPIC-03).
-- annee_installation (0001) n'est plus alimentée : date_installation la remplace.
-- Les valeurs de statut et le format des dates (AAAA-MM-JJ) sont validés par l'application ;
-- DOM-020 (responsabilité) et DOM-021 (documents, garanties) s'appuient sur cette table.
ALTER TABLE composant ADD COLUMN marque TEXT;
ALTER TABLE composant ADD COLUMN modele TEXT;
ALTER TABLE composant ADD COLUMN date_installation TEXT;
ALTER TABLE composant ADD COLUMN date_remplacement TEXT;
ALTER TABLE composant ADD COLUMN duree_vie_ans INTEGER CHECK (duree_vie_ans IS NULL OR duree_vie_ans > 0);
ALTER TABLE composant ADD COLUMN statut TEXT NOT NULL DEFAULT 'en_service'
  CHECK (statut IN ('en_service','a_remplacer','remplace'));

-- Référentiel de base ; il s'étend par une nouvelle ligne (ajout au catalogue, id et code figés).
INSERT OR IGNORE INTO type_composant (id, code, libelle_fr, libelle_en) VALUES
  ('tc-toiture','toiture','Toiture','Roof'),
  ('tc-fondation','fondation','Fondation','Foundation'),
  ('tc-revetement','revetement','Revêtement extérieur','Exterior siding'),
  ('tc-fenetres','fenetres','Fenêtres et portes','Windows and doors'),
  ('tc-chauffage','chauffage','Chauffage','Heating'),
  ('tc-climatisation','climatisation','Climatisation','Air conditioning'),
  ('tc-ventilation','ventilation','Ventilation','Ventilation'),
  ('tc-chauffe-eau','chauffe_eau','Chauffe-eau','Water heater'),
  ('tc-plomberie','plomberie','Plomberie','Plumbing'),
  ('tc-electricite','electricite','Panneau et installation électrique','Electrical panel and wiring'),
  ('tc-fosse-septique','fosse_septique','Fosse septique','Septic tank'),
  ('tc-garage','garage','Garage et porte de garage','Garage and garage door'),
  ('tc-terrain','terrain','Terrain et aménagement','Grounds and landscaping'),
  ('tc-electromenager','electromenager','Électroménager','Appliance'),
  ('tc-autre','autre','Autre','Other');
