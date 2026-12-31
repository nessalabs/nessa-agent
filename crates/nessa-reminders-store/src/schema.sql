PRAGMA user_version = 1;

CREATE TABLE lists (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    PRIMARY KEY (organization, person)
) STRICT;

CREATE TABLE reminders (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    chat TEXT NOT NULL,
    until_ms INTEGER,
    set_at INTEGER NOT NULL,
    PRIMARY KEY (organization, person, chat)
) STRICT;

CREATE INDEX reminders_of_a_chat ON reminders (organization, chat);

CREATE TABLE changes (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    who TEXT NOT NULL,
    cause TEXT NOT NULL CHECK (cause IN ('asked', 'answered', 'deleted')),
    request TEXT NOT NULL,
    asked TEXT NOT NULL,
    revision INTEGER NOT NULL,
    chat TEXT NOT NULL,
    was_kept INTEGER NOT NULL CHECK (was_kept IN (0, 1)),
    was_until_ms INTEGER,
    at_ms INTEGER NOT NULL,
    UNIQUE (organization, person, who, cause, request)
) STRICT;
