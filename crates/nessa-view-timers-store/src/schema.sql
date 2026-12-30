PRAGMA user_version = 1;

CREATE TABLE timers (
    chat TEXT NOT NULL,
    view TEXT NOT NULL,
    label TEXT NOT NULL,
    length_ms INTEGER NOT NULL CHECK (length_ms > 0),
    revision INTEGER NOT NULL CHECK (revision > 0),
    standing TEXT NOT NULL CHECK (standing IN ('running', 'paused', 'cancelled', 'finished')),
    ends_ms INTEGER,
    left_ms INTEGER,
    at_ms INTEGER,
    closed INTEGER NOT NULL CHECK (closed IN (0, 1)),
    PRIMARY KEY (chat, view),
    CHECK ((standing IN ('running', 'finished')) = (ends_ms IS NOT NULL)),
    CHECK ((standing IN ('paused', 'cancelled')) = (left_ms IS NOT NULL)),
    CHECK ((standing IN ('cancelled', 'finished')) = (at_ms IS NOT NULL))
) STRICT;

CREATE INDEX timers_running ON timers (ends_ms) WHERE standing = 'running';
CREATE INDEX timers_rung ON timers (at_ms) WHERE standing = 'finished';

CREATE TABLE changes (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    chat TEXT NOT NULL,
    view TEXT NOT NULL,
    cause TEXT NOT NULL,
    who TEXT,
    request TEXT,
    before TEXT,
    after TEXT,
    at_ms INTEGER NOT NULL,
    UNIQUE (chat, view, who, request, cause)
) STRICT;
