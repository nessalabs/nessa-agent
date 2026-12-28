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
CREATE TABLE org_link_changes (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    organization_id TEXT NOT NULL,
    change TEXT NOT NULL CHECK (change IN ('link', 'replace', 'unlink')),
    keys_before TEXT,
    keys_after TEXT,
    registration_issued_before_ms INTEGER,
    registration_issued_after_ms INTEGER,
    registered_until_after_ms INTEGER,
    shares_removed INTEGER NOT NULL,
    initiator TEXT NOT NULL,
    changed_at_ms INTEGER NOT NULL
) STRICT;
PRAGMA user_version = 4;
