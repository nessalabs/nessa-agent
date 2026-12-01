ALTER TABLE channels ADD COLUMN twin_of TEXT;
CREATE TABLE channel_places (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    channel TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version >= 0),
    home_box TEXT,
    twins TEXT NOT NULL,
    PRIMARY KEY (organization_id, owner_id, channel)
) STRICT;
CREATE INDEX channel_places_by_home ON channel_places (home_box) WHERE home_box IS NOT NULL;
PRAGMA user_version = 11;
