PRAGMA user_version = 2;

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
