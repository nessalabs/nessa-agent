-- Version 2 to 3: removing an account. Rebuilds the change log so it also
-- takes 'removing' and 'removed' rows, with a removal's sign-out outcome;
-- every row it held is kept as it was.
ALTER TABLE agent_account_changes RENAME TO agent_account_changes_from_2;
DROP INDEX agent_account_changes_request;
DROP INDEX agent_account_changes_key_request;

CREATE TABLE agent_account_changes (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    change TEXT NOT NULL CHECK (
        change IN ('added', 'renamed', 'defaultChosen', 'keySet', 'removing', 'removed')
    ),
    agent TEXT NOT NULL,
    account TEXT NOT NULL,
    principal TEXT NOT NULL,
    role TEXT NOT NULL,
    surface TEXT NOT NULL,
    committed_at_ms INTEGER NOT NULL,
    request_id TEXT,
    kind TEXT CHECK (kind IN ('folder', 'apiKey')),
    label_before TEXT,
    label_after TEXT,
    revision INTEGER,
    default_before TEXT,
    key_fingerprint TEXT CHECK (key_fingerprint IS NULL OR length(key_fingerprint) = 64),
    logout TEXT CHECK (logout IN ('done', 'failed', 'skipped')),
    CHECK ((change IN ('added', 'keySet')) = (request_id IS NOT NULL)),
    CHECK ((change = 'added') = (kind IS NOT NULL)),
    CHECK ((change = 'renamed') = (label_before IS NOT NULL)),
    CHECK ((change IN ('renamed', 'keySet', 'removing')) = (revision IS NOT NULL)),
    CHECK ((change = 'removed') = (logout IS NOT NULL)),
    CHECK ((change = 'keySet') = (key_fingerprint IS NOT NULL)),
    CHECK ((change IN ('defaultChosen', 'keySet', 'removing', 'removed')) OR (label_after IS NOT NULL)),
    CHECK (change = 'defaultChosen' OR default_before IS NULL)
) STRICT;

INSERT INTO agent_account_changes (
    sequence, change, agent, account, principal, role, surface, committed_at_ms,
    request_id, kind, label_before, label_after, revision, default_before,
    key_fingerprint
)
SELECT
    sequence, change, agent, account, principal, role, surface, committed_at_ms,
    request_id, kind, label_before, label_after, revision, default_before,
    key_fingerprint
FROM agent_account_changes_from_2;

DROP TABLE agent_account_changes_from_2;

CREATE UNIQUE INDEX agent_account_changes_request
    ON agent_account_changes (principal, request_id) WHERE change = 'added';

CREATE UNIQUE INDEX agent_account_changes_key_request
    ON agent_account_changes (principal, request_id) WHERE change = 'keySet';

PRAGMA user_version = 3;
