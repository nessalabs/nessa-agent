PRAGMA user_version = 2;

CREATE TABLE workflows (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    name TEXT NOT NULL,
    body TEXT NOT NULL,
    changed_at_ms INTEGER NOT NULL,
    maker TEXT NOT NULL,
    keep TEXT NOT NULL CHECK (keep IN ('kept', 'until_done', 'leaving')),
    next_ms INTEGER,
    failed INTEGER NOT NULL,
    off TEXT CHECK (off IN ('not_allowed', 'unfinished', 'failing', 'daily_limit')),
    PRIMARY KEY (organization, person, id),
    CHECK (off IS NULL OR next_ms IS NULL)
) STRICT;

CREATE INDEX workflows_armed ON workflows (next_ms) WHERE next_ms IS NOT NULL;

CREATE TABLE runs (
    place INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    workflow TEXT NOT NULL,
    revision INTEGER NOT NULL,
    body TEXT NOT NULL,
    input TEXT NOT NULL,
    standing TEXT NOT NULL CHECK (standing IN ('open', 'stopping', 'done', 'failed', 'stopped')),
    tries INTEGER NOT NULL CHECK (tries > 0),
    begun_by TEXT NOT NULL,
    begun_at_ms INTEGER NOT NULL,
    due_ms INTEGER,
    ended_at_ms INTEGER,
    FOREIGN KEY (organization, person, workflow)
        REFERENCES workflows (organization, person, id) ON DELETE CASCADE
) STRICT;

CREATE INDEX runs_of_a_workflow ON runs (organization, person, workflow, place);
CREATE INDEX runs_looked_after ON runs (place) WHERE standing IN ('open', 'stopping');

CREATE TABLE answers (
    run TEXT NOT NULL REFERENCES runs (id) ON DELETE CASCADE,
    step TEXT NOT NULL,
    yes INTEGER NOT NULL CHECK (yes IN (0, 1)),
    PRIMARY KEY (run, step)
) STRICT;

CREATE TABLE engine_runs (
    run TEXT PRIMARY KEY REFERENCES runs (id) ON DELETE CASCADE,
    execution TEXT NOT NULL UNIQUE,
    definition BLOB NOT NULL,
    snapshot TEXT NOT NULL,
    revision INTEGER NOT NULL,
    epoch INTEGER NOT NULL,
    tries INTEGER NOT NULL
) STRICT;

CREATE TABLE events (
    place INTEGER PRIMARY KEY AUTOINCREMENT,
    at_ms INTEGER NOT NULL,
    kind TEXT NOT NULL,
    by_whom TEXT,
    request TEXT,
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    workflow TEXT NOT NULL,
    run TEXT,
    detail TEXT NOT NULL
) STRICT;

CREATE INDEX events_of_a_run ON events (run) WHERE run IS NOT NULL;
CREATE INDEX events_of_a_workflow ON events (organization, person, workflow, place);
CREATE INDEX events_of_due_starts ON events (organization, person, json_extract(detail, '$.due'))
    WHERE kind = 'started';
