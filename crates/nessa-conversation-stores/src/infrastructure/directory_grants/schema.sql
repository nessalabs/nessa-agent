-- Directory grants (#1458): which paired subject may use which one folder on
-- this computer. One row per subject that holds or held a grant: a revoked
-- subject keeps its row with no resource, so it stays constrained.
-- `revision` is the change that last set the row.
CREATE TABLE directory_resources (
    id INTEGER PRIMARY KEY,
    environment TEXT NOT NULL,
    canonical_path TEXT NOT NULL,
    UNIQUE (environment, canonical_path)
) STRICT;

-- `capabilities` is the read (1), write (2) and exec (4) bits.
-- `command_rules` is the ordered matcher list, as JSON data.
CREATE TABLE directory_grants (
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

-- Every share and revoke as the owner made it, committed with the row it
-- set. Never changed or removed. A retried request is answered from it.
CREATE TABLE directory_grant_changes (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    subject_kind TEXT NOT NULL,
    subject_id TEXT NOT NULL,
    before TEXT NOT NULL,
    after TEXT NOT NULL,
    initiator TEXT NOT NULL,
    surface TEXT NOT NULL,
    request TEXT NOT NULL,
    changed_at_ms INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX directory_grant_changes_request
    ON directory_grant_changes (initiator, surface, request);

-- Every directory decision, allowed or refused, written before the call is
-- answered. Never changed or removed.
CREATE TABLE directory_decisions (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    subject_kind TEXT NOT NULL,
    subject_id TEXT NOT NULL,
    revision INTEGER,
    operation TEXT NOT NULL CHECK (operation IN ('read', 'write', 'exec', 'tool', 'manage')),
    target TEXT NOT NULL,
    allowed INTEGER NOT NULL CHECK (allowed IN (0, 1)),
    policy_ids TEXT NOT NULL,
    reason TEXT,
    approval TEXT,
    conversation TEXT NOT NULL,
    call TEXT NOT NULL,
    initiator TEXT NOT NULL,
    surface TEXT NOT NULL,
    decided_at_ms INTEGER NOT NULL
) STRICT;
PRAGMA user_version = 2;
