PRAGMA user_version = 1;

CREATE TABLE lists (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    PRIMARY KEY (organization, person)
) STRICT;

CREATE TABLE items (
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    place INTEGER NOT NULL,
    id TEXT NOT NULL,
    folder TEXT,
    name TEXT NOT NULL,
    url TEXT,
    PRIMARY KEY (organization, person, place),
    UNIQUE (organization, person, id)
) STRICT;

CREATE TABLE changes (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    organization TEXT NOT NULL,
    person TEXT NOT NULL,
    request TEXT NOT NULL,
    asked TEXT NOT NULL,
    revision INTEGER NOT NULL,
    held TEXT NOT NULL,
    who TEXT NOT NULL,
    chat TEXT,
    turn TEXT,
    at_ms INTEGER NOT NULL,
    steps TEXT NOT NULL,
    UNIQUE (organization, person, who, request)
) STRICT;
