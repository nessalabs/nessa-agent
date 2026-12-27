CREATE TABLE directory_grants_2 (
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('principal', 'receiver', 'project')),
    subject_id TEXT NOT NULL,
    resource_id INTEGER REFERENCES directory_resources (id),
    capabilities INTEGER CHECK (capabilities BETWEEN 1 AND 7),
    command_rules TEXT,
    revision INTEGER NOT NULL REFERENCES directory_grant_changes (sequence),
    PRIMARY KEY (subject_kind, subject_id),
    CHECK ((resource_id IS NULL) = (capabilities IS NULL)),
    CHECK ((resource_id IS NULL) = (command_rules IS NULL))
) STRICT;
INSERT INTO directory_grants_2 SELECT * FROM directory_grants;
DROP TABLE directory_grants;
ALTER TABLE directory_grants_2 RENAME TO directory_grants;
PRAGMA user_version = 2;
