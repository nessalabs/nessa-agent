PRAGMA user_version = 1;

CREATE TABLE pages (
    account TEXT NOT NULL,
    artifact TEXT NOT NULL,
    making TEXT,
    page TEXT,
    kind TEXT NOT NULL,
    access TEXT NOT NULL,
    moving TEXT,
    chosen_by TEXT NOT NULL,
    was_public INTEGER NOT NULL,
    owner TEXT NOT NULL,
    role TEXT NOT NULL,
    PRIMARY KEY (account, artifact),
    UNIQUE (account, page),
    CHECK ((making IS NULL) <> (page IS NULL))
) STRICT;

CREATE TABLE requests (
    request TEXT PRIMARY KEY,
    account TEXT NOT NULL,
    input TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('new', 'switching', 'published', 'refused')),
    page TEXT,
    revision INTEGER,
    release TEXT,
    from_draft INTEGER NOT NULL DEFAULT 0 CHECK (from_draft IN (0, 1)),
    version INTEGER,
    live_before INTEGER,
    moved INTEGER,
    CHECK ((state IN ('switching', 'published')) = (page IS NOT NULL)),
    CHECK ((page IS NULL) = (revision IS NULL) AND (page IS NULL) = (release IS NULL))
) STRICT;

CREATE TABLE releases (
    account TEXT NOT NULL,
    page TEXT NOT NULL,
    release TEXT NOT NULL,
    artifact TEXT NOT NULL,
    version INTEGER NOT NULL,
    note TEXT,
    PRIMARY KEY (account, page, release)
) STRICT;

CREATE TABLE seen (
    account TEXT PRIMARY KEY,
    count INTEGER NOT NULL
) STRICT;
