CREATE TABLE resource_shares (
    organization_id TEXT NOT NULL,
    resource_kind TEXT NOT NULL CHECK (resource_kind IN ('channel', 'conversation', 'issue')),
    resource_id TEXT NOT NULL,
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('person', 'group')),
    subject_id TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('read', 'read+comment', 'read+comment+drive')),
    ends_at_ms INTEGER,
    revision INTEGER NOT NULL REFERENCES resource_share_changes (sequence),
    shared_by TEXT NOT NULL,
    shared_at_ms INTEGER NOT NULL,
    PRIMARY KEY (organization_id, resource_kind, resource_id, subject_kind, subject_id)
) STRICT;
CREATE INDEX resource_shares_subject
    ON resource_shares (organization_id, subject_kind, subject_id, resource_kind, resource_id);
CREATE TABLE resource_share_changes (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    organization_id TEXT NOT NULL,
    resource_kind TEXT NOT NULL,
    resource_id TEXT NOT NULL,
    subject_kind TEXT NOT NULL,
    subject_id TEXT NOT NULL,
    role_before TEXT,
    role_after TEXT,
    ends_before INTEGER,
    ends_after INTEGER,
    applied INTEGER NOT NULL CHECK (applied IN (0, 1)),
    revision_after INTEGER,
    initiator TEXT NOT NULL,
    request TEXT NOT NULL,
    changed_at_ms INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX resource_share_changes_request
    ON resource_share_changes (organization_id, resource_kind, resource_id, initiator, request);
PRAGMA user_version = 3;
