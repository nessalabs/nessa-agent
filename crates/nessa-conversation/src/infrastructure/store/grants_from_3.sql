CREATE TABLE org_links (
    slot INTEGER PRIMARY KEY CHECK (slot = 1),
    organization_id TEXT NOT NULL,
    organization_name TEXT NOT NULL,
    keys TEXT NOT NULL,
    registration TEXT NOT NULL,
    registration_issued_at_ms INTEGER NOT NULL,
    registered_until_ms INTEGER NOT NULL,
    relay TEXT,
    linked_by TEXT NOT NULL,
    linked_at_ms INTEGER NOT NULL
) STRICT;
PRAGMA user_version = 4;
