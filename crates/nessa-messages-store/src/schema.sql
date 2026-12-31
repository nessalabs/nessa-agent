PRAGMA user_version = 1;

CREATE TABLE sends (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    who TEXT NOT NULL,
    chat TEXT NOT NULL,
    request TEXT NOT NULL,
    address TEXT NOT NULL,
    words TEXT NOT NULL,
    asked_ms INTEGER NOT NULL,
    ended_ms INTEGER,
    ended TEXT CHECK (ended IN ('sent', 'not_sent', 'unknown')),
    why TEXT,
    CHECK ((ended IS NULL) = (ended_ms IS NULL)),
    CHECK (why IS NULL OR ended = 'not_sent')
) STRICT;

CREATE INDEX sends_of_a_request ON sends (request, number);
CREATE INDEX sends_of_a_chat ON sends (chat);
