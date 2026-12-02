-- Other names a player signs up under ("Kuba" for Jakub Gwarda)
ALTER TABLE players ADD COLUMN aliases TEXT[] NOT NULL DEFAULT '{}';
