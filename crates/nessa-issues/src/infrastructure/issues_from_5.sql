ALTER TABLE project_sources ADD COLUMN provider_checkpoint TEXT
    CHECK (provider_checkpoint IS NULL OR provider_registration IS NOT NULL);
CREATE TABLE provider_receipts (
    operation TEXT PRIMARY KEY,
    registration TEXT NOT NULL,
    source_version INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    credential_id TEXT NOT NULL
) STRICT;
PRAGMA user_version = 6;
