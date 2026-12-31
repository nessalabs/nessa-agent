PRAGMA user_version = 3;

CREATE TABLE services (
    id TEXT NOT NULL PRIMARY KEY,
    chat TEXT NOT NULL,
    name TEXT NOT NULL,
    command TEXT NOT NULL,
    folder TEXT NOT NULL,
    port INTEGER CHECK (port BETWEEN 1 AND 65535),
    run INTEGER NOT NULL CHECK (run > 0),
    state TEXT NOT NULL,
    left_over INTEGER NOT NULL CHECK (left_over IN (0, 1)),
    started_at_ms INTEGER NOT NULL DEFAULT 0 CHECK (started_at_ms >= 0),
    UNIQUE (chat, name)
) STRICT;

CREATE TABLE journal (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    chat TEXT NOT NULL,
    name TEXT NOT NULL,
    run INTEGER,
    by TEXT NOT NULL,
    what TEXT NOT NULL,
    at_ms INTEGER NOT NULL,
    service TEXT
) STRICT;
