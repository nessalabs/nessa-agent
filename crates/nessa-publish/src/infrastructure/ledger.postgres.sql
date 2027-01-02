CREATE TABLE pages (
    account text NOT NULL,
    artifact text NOT NULL,
    making text,
    page text,
    kind text NOT NULL,
    access text NOT NULL,
    moving text,
    chosen_by text NOT NULL,
    was_public bigint NOT NULL CHECK (was_public IN (0, 1)),
    owner text NOT NULL,
    role text NOT NULL,
    PRIMARY KEY (account, artifact),
    UNIQUE (account, page),
    CHECK ((making IS NULL) <> (page IS NULL))
);

CREATE TABLE requests (
    request text PRIMARY KEY,
    account text NOT NULL,
    input text NOT NULL,
    state text NOT NULL CHECK (state IN ('new', 'switching', 'published', 'refused')),
    page text,
    revision bigint,
    release text,
    from_draft bigint NOT NULL DEFAULT 0 CHECK (from_draft IN (0, 1)),
    version bigint,
    live_before bigint,
    moved bigint,
    CHECK ((state IN ('switching', 'published')) = (page IS NOT NULL)),
    CHECK ((page IS NULL) = (revision IS NULL) AND (page IS NULL) = (release IS NULL))
);

CREATE TABLE releases (
    account text NOT NULL,
    page text NOT NULL,
    release text NOT NULL,
    artifact text NOT NULL,
    version bigint NOT NULL,
    note text,
    PRIMARY KEY (account, page, release)
);

CREATE TABLE seen (
    account text PRIMARY KEY,
    count bigint NOT NULL
);

CREATE TABLE IF NOT EXISTS pages_audit (
    id text COLLATE "C" PRIMARY KEY,
    observed_at_ms bigint NOT NULL,
    operation_id text NOT NULL,
    body text NOT NULL
);

CREATE INDEX IF NOT EXISTS pages_audit_by_time ON pages_audit (observed_at_ms, id);
