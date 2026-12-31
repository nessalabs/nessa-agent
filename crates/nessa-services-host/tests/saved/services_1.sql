PRAGMA user_version = 1;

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
    UNIQUE (chat, name)
) STRICT;

CREATE TABLE journal (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    chat TEXT NOT NULL,
    name TEXT NOT NULL,
    run INTEGER,
    by TEXT NOT NULL,
    what TEXT NOT NULL,
    at_ms INTEGER NOT NULL
) STRICT;

INSERT INTO services VALUES
    ('11111111-1111-4111-8111-111111111111', '00000000-0000-4000-8000-000000000001', 'web', 'true', '/', NULL, 1, 'stopped', 0),
    ('22222222-2222-4222-8222-222222222222', '00000000-0000-4000-8000-000000000002', 'web', 'true', '/', NULL, 1, 'stopped', 0);

INSERT INTO journal (chat, name, run, by, what, at_ms) VALUES
    ('00000000-0000-4000-8000-000000000002', 'web', 1, '{"kind":"itself"}', '{"kind":"startAsked"}', 3),
    ('00000000-0000-4000-8000-000000000001', 'web', 1, '{"kind":"itself"}', '{"kind":"startAsked"}', 1),
    ('00000000-0000-4000-8000-000000000001', 'web', 1, '{"kind":"itself"}', '{"kind":"removed"}', 1),
    ('00000000-0000-4000-8000-000000000001', 'web', 1, '{"kind":"itself"}', '{"kind":"refused"}', 1),
    ('00000000-0000-4000-8000-000000000001', 'web', NULL, '{"kind":"itself"}', '{"kind":"refused"}', 1),
    ('00000000-0000-4000-8000-000000000001', 'web', 1, '{"kind":"itself"}', '{"kind":"startAsked"}', 5),
    ('00000000-0000-4000-8000-000000000001', 'web', 1, '{"kind":"itself"}', '{"kind":"stopAsked"}', 9),
    ('00000000-0000-4000-8000-000000000001', 'api', 1, '{"kind":"itself"}', '{"kind":"removed"}', 1);
