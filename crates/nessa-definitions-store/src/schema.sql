PRAGMA user_version = 3;

CREATE TABLE definitions (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('agent', 'skill')),
    name TEXT NOT NULL,
    latest INTEGER NOT NULL CHECK (latest > 0),
    in_use INTEGER NOT NULL CHECK (in_use BETWEEN 1 AND latest),
    archived INTEGER NOT NULL CHECK (archived IN (0, 1)),
    changed_at_ms INTEGER NOT NULL,
    look TEXT,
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

CREATE TABLE decisions (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    who TEXT NOT NULL,
    admission TEXT NOT NULL,
    through TEXT NOT NULL,
    call TEXT NOT NULL,
    allowed INTEGER NOT NULL CHECK (allowed IN (0, 1)),
    policies TEXT NOT NULL,
    times INTEGER NOT NULL CHECK (times > 0),
    first_at_ms INTEGER NOT NULL,
    last_at_ms INTEGER NOT NULL,
    PRIMARY KEY (organization, person, who, admission, through, call, allowed, policies)
) STRICT, WITHOUT ROWID;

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
    was_look TEXT,
    look TEXT,
    came_from TEXT,
    UNIQUE (organization, person, who, request)
) STRICT;

CREATE TABLE turns (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    chat TEXT NOT NULL,
    turn TEXT NOT NULL,
    ended_at_ms INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL CHECK (duration_ms >= 0),
    outcome TEXT NOT NULL CHECK (outcome IN ('finished', 'stopped', 'failed')),
    error TEXT,
    model TEXT,
    input_tokens INTEGER,
    output_tokens INTEGER,
    tool_calls INTEGER NOT NULL CHECK (tool_calls >= 0),
    tool_failures INTEGER NOT NULL CHECK (tool_failures >= 0),
    tool_denials INTEGER NOT NULL CHECK (tool_denials >= 0),
    UNIQUE (chat, turn)
) STRICT;

CREATE TABLE turn_uses (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('agent', 'skill')),
    name TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version > 0),
    number INTEGER NOT NULL REFERENCES turns (number),
    PRIMARY KEY (organization, person, kind, name, version, number)
) STRICT, WITHOUT ROWID;

CREATE INDEX turns_of_one ON turn_uses (organization, person, kind, name, number);

CREATE TABLE skill_loads (
    chat TEXT NOT NULL,
    turn TEXT NOT NULL,
    name TEXT NOT NULL,
    times INTEGER NOT NULL CHECK (times > 0),
    PRIMARY KEY (chat, turn, name)
) STRICT, WITHOUT ROWID;
