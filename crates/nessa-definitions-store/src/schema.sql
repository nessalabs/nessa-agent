PRAGMA user_version = 1;

CREATE TABLE definitions (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('agent', 'skill')),
    name TEXT NOT NULL,
    latest INTEGER NOT NULL CHECK (latest > 0),
    in_use INTEGER NOT NULL CHECK (in_use BETWEEN 1 AND latest),
    archived INTEGER NOT NULL CHECK (archived IN (0, 1)),
    changed_at_ms INTEGER NOT NULL,
    PRIMARY KEY (organization, person, kind, name)
) STRICT;

CREATE TABLE versions (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version > 0),
    description TEXT NOT NULL,
    digest TEXT NOT NULL,
    note TEXT NOT NULL,
    files TEXT NOT NULL,
    who TEXT NOT NULL,
    at_ms INTEGER NOT NULL,
    PRIMARY KEY (organization, person, kind, name, version),
    FOREIGN KEY (organization, person, kind, name)
        REFERENCES definitions (organization, person, kind, name)
) STRICT;

CREATE TRIGGER versions_are_fixed BEFORE UPDATE ON versions
BEGIN
    SELECT RAISE(ABORT, 'a version never changes');
END;

CREATE TRIGGER versions_stay BEFORE DELETE ON versions
BEGIN
    SELECT RAISE(ABORT, 'a version is never deleted');
END;

CREATE TABLE changes (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    who TEXT NOT NULL,
    request TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    asked TEXT NOT NULL,
    digest TEXT NOT NULL,
    version INTEGER NOT NULL,
    was_latest INTEGER,
    was_in_use INTEGER,
    was_archived INTEGER,
    latest INTEGER NOT NULL,
    in_use INTEGER NOT NULL,
    archived INTEGER NOT NULL,
    at_ms INTEGER NOT NULL,
    UNIQUE (organization, person, who, request)
) STRICT;
