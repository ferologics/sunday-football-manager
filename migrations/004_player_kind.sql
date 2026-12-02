-- What a player row stands for: a regular, a guest from outside the group,
-- or a placeholder for an unknown player whose Elo never changes
CREATE TYPE player_kind AS ENUM ('regular', 'guest', 'placeholder');

ALTER TABLE players ADD COLUMN kind player_kind NOT NULL DEFAULT 'regular';

-- Guests were marked with a "(Orlikfy)" name suffix
UPDATE players SET kind = 'guest' WHERE name ~* '\(orlikfy\)\s*$';

-- Drop the suffix, unless the bare name is empty or taken
-- (by another player, or by another suffixed name that strips to the same)
UPDATE players p
SET name = regexp_replace(p.name, '\s*\(orlikfy\)\s*$', '', 'i')
WHERE p.name ~* '\(orlikfy\)\s*$'
    AND regexp_replace(p.name, '\s*\(orlikfy\)\s*$', '', 'i') <> ''
    AND (
        SELECT count(*) FROM players q
        WHERE regexp_replace(q.name, '\s*\(orlikfy\)\s*$', '', 'i')
            = regexp_replace(p.name, '\s*\(orlikfy\)\s*$', '', 'i')
    ) = 1;
