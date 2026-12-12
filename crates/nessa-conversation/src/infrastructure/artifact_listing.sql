-- The Library's listing of every chat's artifacts (`artifact_listing.rs`,
-- docs/state/services/gateway/artifact-index.md). A copy of the session
-- snapshots, written only by the drain. The file is a cache: one of another
-- version, or one SQLite cannot read, is removed and made again, and a new
-- file marks every chat owed before anything reads it (`seeded`).

-- The file's identity, whether every chat has been marked owed in it, and
-- its two sequences. A cursor carries the incarnation, so one from a file
-- that was made again is refused.
CREATE TABLE listing_identity (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    incarnation TEXT NOT NULL,
    seeded INTEGER NOT NULL CHECK (seeded IN (0, 1)),
    last_seq INTEGER NOT NULL CHECK (last_seq >= 0),
    last_token INTEGER NOT NULL CHECK (last_token >= 0)
) STRICT;
INSERT INTO listing_identity (id, incarnation, seeded, last_seq, last_token)
VALUES (1, lower(hex(randomblob(16))), 0, 0, 0);

-- A chat whose rows may be behind its snapshot, with the token of the last
-- write that marked it. Cleared by a drain only while it holds the token
-- that drain read.
CREATE TABLE artifact_owed (
    conversation TEXT PRIMARY KEY NOT NULL,
    token INTEGER NOT NULL
) STRICT;
CREATE INDEX artifact_owed_token ON artifact_owed (token);

-- One row per artifact: its newest version. `seq` is unique and only grows;
-- an unchanged head keeps its seq across drains.
CREATE TABLE artifact_listing (
    conversation TEXT NOT NULL,
    artifact TEXT NOT NULL,
    name TEXT NOT NULL,
    name_folded TEXT NOT NULL,
    media_type TEXT NOT NULL,
    size INTEGER NOT NULL CHECK (size > 0),
    version INTEGER NOT NULL CHECK (version > 0),
    digest TEXT NOT NULL,
    recorded_at_ms INTEGER NOT NULL,
    actor_kind TEXT NOT NULL CHECK (actor_kind IN ('agent', 'person')),
    turn TEXT,
    seq INTEGER NOT NULL UNIQUE,
    PRIMARY KEY (conversation, artifact)
) STRICT;
PRAGMA user_version = 1;
