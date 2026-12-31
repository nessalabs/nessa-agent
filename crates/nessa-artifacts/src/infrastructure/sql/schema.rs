use nessa_data::{SqlSchema, SqlStep};

const TO_SECOND: SqlStep = SqlStep {
    from: 1,
    sqlite: "CREATE INDEX IF NOT EXISTS artifacts_by_project ON artifacts(project, id);
CREATE INDEX IF NOT EXISTS comment_threads_by_resolved ON comment_threads(artifact, resolved);
CREATE INDEX IF NOT EXISTS audit_by_artifact_action ON audit(artifact, action, principal, request);
PRAGMA user_version = 2;",
    postgres:
        "CREATE INDEX IF NOT EXISTS artifacts_by_project ON artifacts(project, id);
CREATE INDEX IF NOT EXISTS comment_threads_by_resolved ON comment_threads(artifact, resolved);
CREATE INDEX IF NOT EXISTS audit_by_artifact_action ON audit(artifact, action, principal, request);",
};

const TO_THIRD: SqlStep = SqlStep {
    from: 2,
    sqlite: "CREATE INDEX IF NOT EXISTS artifacts_by_org_seq ON artifacts(organization, seq);
CREATE INDEX IF NOT EXISTS artifacts_by_org_recent ON artifacts(organization, recent_at, seq);
PRAGMA user_version = 3;",
    postgres: "CREATE INDEX IF NOT EXISTS artifacts_by_org_seq ON artifacts(organization, seq);
CREATE INDEX IF NOT EXISTS artifacts_by_org_recent ON artifacts(organization, recent_at, seq);",
};

const TO_FOURTH: SqlStep = SqlStep {
    from: 3,
    sqlite: "CREATE INDEX IF NOT EXISTS folders_by_org_seq ON folders(organization, seq);
CREATE INDEX IF NOT EXISTS folders_by_org_project_seq ON folders(organization, project, seq);
PRAGMA user_version = 4;",
    postgres: "CREATE INDEX IF NOT EXISTS folders_by_org_seq ON folders(organization, seq);
CREATE INDEX IF NOT EXISTS folders_by_org_project_seq ON folders(organization, project, seq);",
};

const TO_FIFTH: SqlStep = SqlStep {
    from: 4,
    sqlite: "CREATE TABLE IF NOT EXISTS owner_quotas(
    organization TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner TEXT NOT NULL,
    held INTEGER NOT NULL CHECK(held >= 0),
    PRIMARY KEY(organization, owner_kind, owner));
CREATE TABLE IF NOT EXISTS chat_quotas(
    conversation TEXT PRIMARY KEY,
    held INTEGER NOT NULL CHECK(held >= 0));
INSERT INTO owner_quotas(organization, owner_kind, owner, held)
SELECT organization, owner_kind, owner, CAST(SUM(held) AS BIGINT)
FROM artifacts
GROUP BY organization, owner_kind, owner
ON CONFLICT(organization, owner_kind, owner) DO UPDATE SET held = excluded.held;
INSERT INTO chat_quotas(conversation, held)
SELECT made_in, CAST(SUM(held) AS BIGINT)
FROM artifacts
WHERE made_in IS NOT NULL
GROUP BY made_in
ON CONFLICT(conversation) DO UPDATE SET held = excluded.held;
PRAGMA user_version = 5;",
    postgres: "CREATE TABLE IF NOT EXISTS owner_quotas(
    organization text NOT NULL,
    owner_kind text NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner text NOT NULL,
    held bigint NOT NULL CHECK(held >= 0),
    PRIMARY KEY(organization, owner_kind, owner));
CREATE TABLE IF NOT EXISTS chat_quotas(
    conversation text PRIMARY KEY,
    held bigint NOT NULL CHECK(held >= 0));
INSERT INTO owner_quotas(organization, owner_kind, owner, held)
SELECT organization, owner_kind, owner, CAST(SUM(held) AS BIGINT)
FROM artifacts
GROUP BY organization, owner_kind, owner
ON CONFLICT(organization, owner_kind, owner) DO UPDATE SET held = excluded.held;
INSERT INTO chat_quotas(conversation, held)
SELECT made_in, CAST(SUM(held) AS BIGINT)
FROM artifacts
WHERE made_in IS NOT NULL
GROUP BY made_in
ON CONFLICT(conversation) DO UPDATE SET held = excluded.held;",
};

const TO_SIXTH: SqlStep = SqlStep {
    from: 5,
    sqlite: "ALTER TABLE comment_threads ADD COLUMN anchor_start_relpos BLOB;
ALTER TABLE comment_threads ADD COLUMN anchor_end_relpos BLOB;
PRAGMA user_version = 6;",
    postgres: "ALTER TABLE comment_threads ADD COLUMN IF NOT EXISTS anchor_start_relpos bytea;
ALTER TABLE comment_threads ADD COLUMN IF NOT EXISTS anchor_end_relpos bytea;",
};

const TO_SEVENTH: SqlStep = SqlStep {
    from: 6,
    sqlite: "CREATE TABLE IF NOT EXISTS kept_pages(
    person TEXT NOT NULL,
    artifact TEXT NOT NULL,
    version INTEGER NOT NULL CHECK(version > 0),
    title TEXT NOT NULL,
    place INTEGER NOT NULL,
    PRIMARY KEY(person, artifact));
CREATE INDEX IF NOT EXISTS kept_pages_by_artifact ON kept_pages(artifact);
PRAGMA user_version = 7;",
    postgres: "CREATE TABLE IF NOT EXISTS kept_pages(
    person text NOT NULL,
    artifact text NOT NULL,
    version bigint NOT NULL CHECK(version > 0),
    title text NOT NULL,
    place bigint NOT NULL,
    PRIMARY KEY(person, artifact));
CREATE INDEX IF NOT EXISTS kept_pages_by_artifact ON kept_pages(artifact);",
};

const TO_EIGHTH: SqlStep = SqlStep {
    from: 7,
    sqlite: "CREATE TABLE IF NOT EXISTS artifact_events(
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    origin TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('change', 'removed')),
    artifact_id TEXT,
    created_at_ms INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS artifact_events_by_created_at ON artifact_events(created_at_ms);
CREATE TABLE IF NOT EXISTS artifact_event_watermark(
    id INTEGER PRIMARY KEY CHECK(id = 1),
    xid INTEGER NOT NULL,
    seq INTEGER NOT NULL);
PRAGMA user_version = 8;",
    postgres: "CREATE TABLE IF NOT EXISTS artifact_events(
    seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    origin text NOT NULL,
    kind text NOT NULL CHECK(kind IN ('change', 'removed')),
    artifact_id text,
    created_at_ms bigint NOT NULL,
    xid xid8 NOT NULL DEFAULT pg_current_xact_id());
CREATE INDEX IF NOT EXISTS artifact_events_by_created_at ON artifact_events(created_at_ms);
CREATE INDEX IF NOT EXISTS artifact_events_by_xid_seq ON artifact_events(xid, seq);
CREATE TABLE IF NOT EXISTS artifact_event_watermark(
    id bigint PRIMARY KEY CHECK(id = 1),
    xid xid8 NOT NULL,
    seq bigint NOT NULL);",
};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "artifacts",
    sqlite: "PRAGMA user_version = 8;
CREATE TABLE scopes(
    scope TEXT PRIMARY KEY,
    gone_at INTEGER);
CREATE TABLE artifacts(
    id TEXT PRIMARY KEY,
    organization TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner TEXT NOT NULL,
    app TEXT NOT NULL,
    name TEXT NOT NULL,
    name_folded TEXT NOT NULL,
    renamed INTEGER NOT NULL CHECK(renamed IN (0, 1)),
    folder TEXT,
    project TEXT,
    made_in TEXT,
    created_at INTEGER NOT NULL,
    change INTEGER NOT NULL CHECK(change > 0),
    newest INTEGER NOT NULL CHECK(newest > 0),
    held INTEGER NOT NULL CHECK(held > 0),
    seq INTEGER NOT NULL UNIQUE,
    recent_at INTEGER NOT NULL);
CREATE INDEX artifacts_by_recent ON artifacts(recent_at, seq);
CREATE INDEX artifacts_by_owner ON artifacts(organization, owner_kind, owner, id);
CREATE INDEX artifacts_by_chat ON artifacts(made_in);
CREATE INDEX artifacts_by_folder ON artifacts(folder, id);
CREATE INDEX artifacts_by_project ON artifacts(project, id);
CREATE INDEX artifacts_by_org_seq ON artifacts(organization, seq);
CREATE INDEX artifacts_by_org_recent ON artifacts(organization, recent_at, seq);
CREATE TABLE folders(
    id TEXT PRIMARY KEY,
    organization TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    inside TEXT,
    project TEXT,
    change INTEGER NOT NULL CHECK(change > 0),
    seq INTEGER NOT NULL UNIQUE);
CREATE INDEX folders_by_owner ON folders(organization, owner_kind, owner, id);
CREATE INDEX folders_by_project ON folders(project, seq);
CREATE INDEX folders_by_org_seq ON folders(organization, seq);
CREATE INDEX folders_by_org_project_seq ON folders(organization, project, seq);
CREATE TABLE library_receipts(
    principal TEXT NOT NULL,
    request TEXT NOT NULL,
    ask TEXT NOT NULL,
    position INTEGER NOT NULL,
    item TEXT NOT NULL,
    name TEXT NOT NULL,
    folder TEXT,
    project TEXT,
    change INTEGER NOT NULL,
    applied INTEGER NOT NULL CHECK(applied IN (0, 1)),
    PRIMARY KEY(principal, request),
    UNIQUE(principal, position));
CREATE TABLE folder_audit(
    position INTEGER PRIMARY KEY,
    folder TEXT NOT NULL,
    change INTEGER NOT NULL,
    action TEXT NOT NULL,
    principal TEXT NOT NULL,
    surface TEXT NOT NULL,
    request TEXT NOT NULL,
    at INTEGER NOT NULL,
    before_text TEXT,
    after_text TEXT);
CREATE INDEX folder_audit_by_folder ON folder_audit(folder, position);
CREATE TABLE versions(
    artifact TEXT NOT NULL,
    number INTEGER NOT NULL CHECK(number > 0),
    blob TEXT NOT NULL UNIQUE,
    digest TEXT NOT NULL,
    media_type TEXT NOT NULL,
    size INTEGER NOT NULL CHECK(size > 0),
    source TEXT NOT NULL CHECK(source IN ('lease', 'person', 'app')),
    lease TEXT,
    turn TEXT,
    app TEXT,
    recorded_at INTEGER NOT NULL,
    replaced TEXT,
    comment TEXT,
    heading TEXT,
    heading_folded TEXT,
    PRIMARY KEY(artifact, number));
CREATE TABLE version_people(
    artifact TEXT NOT NULL,
    number INTEGER NOT NULL,
    position INTEGER NOT NULL,
    principal TEXT NOT NULL,
    surface TEXT NOT NULL,
    request TEXT NOT NULL,
    PRIMARY KEY(artifact, number, position));
CREATE TABLE links(
    conversation TEXT NOT NULL,
    artifact TEXT NOT NULL,
    name TEXT,
    linked_at INTEGER NOT NULL,
    PRIMARY KEY(conversation, artifact),
    UNIQUE(conversation, name));
CREATE INDEX links_by_artifact ON links(artifact);
CREATE INDEX versions_by_digest ON versions(digest, artifact);
CREATE TABLE opened(
    person TEXT NOT NULL,
    artifact TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY(person, artifact));
CREATE INDEX opened_by_time ON opened(person, at);
CREATE INDEX opened_by_artifact ON opened(artifact);
CREATE TABLE kept_pages(
    person TEXT NOT NULL,
    artifact TEXT NOT NULL,
    version INTEGER NOT NULL CHECK(version > 0),
    title TEXT NOT NULL,
    place INTEGER NOT NULL,
    PRIMARY KEY(person, artifact));
CREATE INDEX kept_pages_by_artifact ON kept_pages(artifact);
CREATE TABLE comment_threads(
    artifact TEXT NOT NULL,
    id TEXT NOT NULL,
    position INTEGER NOT NULL,
    version INTEGER NOT NULL CHECK(version > 0),
    quote TEXT,
    prefix TEXT,
    suffix TEXT,
    anchor_start_relpos BLOB,
    anchor_end_relpos BLOB,
    author_kind TEXT NOT NULL CHECK(author_kind IN ('person', 'agent')),
    author_person TEXT NOT NULL,
    author_surface TEXT NOT NULL,
    author_execution TEXT,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    resolved INTEGER NOT NULL CHECK(resolved IN (0, 1)),
    PRIMARY KEY(artifact, id),
    UNIQUE(artifact, position));
CREATE INDEX comment_threads_by_resolved ON comment_threads(artifact, resolved);
CREATE TABLE comment_replies(
    artifact TEXT NOT NULL,
    thread TEXT NOT NULL,
    id TEXT NOT NULL,
    position INTEGER NOT NULL,
    author_kind TEXT NOT NULL CHECK(author_kind IN ('person', 'agent')),
    author_person TEXT NOT NULL,
    author_surface TEXT NOT NULL,
    author_execution TEXT,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY(artifact, id),
    UNIQUE(artifact, thread, position));
CREATE TABLE comment_receipts(
    artifact TEXT NOT NULL,
    principal TEXT NOT NULL,
    request TEXT NOT NULL,
    thread TEXT NOT NULL,
    reply TEXT,
    ask TEXT NOT NULL,
    PRIMARY KEY(artifact, principal, request));
CREATE TABLE link_receipts(
    artifact TEXT NOT NULL,
    principal TEXT NOT NULL,
    request TEXT NOT NULL,
    action TEXT NOT NULL,
    conversation TEXT NOT NULL,
    position INTEGER NOT NULL,
    change INTEGER NOT NULL,
    applied INTEGER NOT NULL CHECK(applied IN (0, 1)),
    PRIMARY KEY(artifact, principal, request),
    UNIQUE(artifact, position));
CREATE TABLE comment_authors(principal TEXT PRIMARY KEY);
CREATE TABLE comment_writes(
    principal TEXT NOT NULL,
    at INTEGER NOT NULL);
CREATE INDEX comment_writes_by_author ON comment_writes(principal, at);
CREATE TABLE receipts(
    scope TEXT NOT NULL,
    principal TEXT NOT NULL,
    request TEXT NOT NULL,
    ask TEXT NOT NULL,
    position INTEGER NOT NULL,
    artifact TEXT NOT NULL,
    version INTEGER NOT NULL,
    change INTEGER NOT NULL,
    PRIMARY KEY(scope, principal, request),
    UNIQUE(scope, position));
CREATE TABLE removed_blobs(blob TEXT PRIMARY KEY);
CREATE TABLE audit(
    position INTEGER PRIMARY KEY,
    artifact TEXT NOT NULL,
    change INTEGER NOT NULL,
    action TEXT NOT NULL,
    conversation TEXT,
    chat_deleted INTEGER NOT NULL CHECK(chat_deleted IN (0, 1)),
    principal TEXT NOT NULL,
    surface TEXT NOT NULL,
    request TEXT NOT NULL,
    at INTEGER NOT NULL,
    before_text TEXT,
    after_text TEXT);
CREATE INDEX audit_by_artifact ON audit(artifact, position);
CREATE INDEX audit_by_chat ON audit(conversation, position);
CREATE INDEX audit_by_artifact_action ON audit(artifact, action, principal, request);
CREATE TABLE owner_quotas(
    organization TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner TEXT NOT NULL,
    held INTEGER NOT NULL CHECK(held >= 0),
    PRIMARY KEY(organization, owner_kind, owner));
CREATE TABLE chat_quotas(
    conversation TEXT PRIMARY KEY,
    held INTEGER NOT NULL CHECK(held >= 0));
CREATE TABLE artifact_events(
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    origin TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('change', 'removed')),
    artifact_id TEXT,
    created_at_ms INTEGER NOT NULL);
CREATE INDEX artifact_events_by_created_at ON artifact_events(created_at_ms);
CREATE TABLE artifact_event_watermark(
    id INTEGER PRIMARY KEY CHECK(id = 1),
    xid INTEGER NOT NULL,
    seq INTEGER NOT NULL);",
    postgres: "CREATE TABLE scopes(
    scope text PRIMARY KEY,
    gone_at bigint);
CREATE TABLE artifacts(
    id text PRIMARY KEY,
    organization text NOT NULL,
    owner_kind text NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner text NOT NULL,
    app text NOT NULL,
    name text NOT NULL,
    name_folded text NOT NULL,
    renamed bigint NOT NULL CHECK(renamed IN (0, 1)),
    folder text,
    project text,
    made_in text,
    created_at bigint NOT NULL,
    change bigint NOT NULL CHECK(change > 0),
    newest bigint NOT NULL CHECK(newest > 0),
    held bigint NOT NULL CHECK(held > 0),
    seq bigint NOT NULL UNIQUE,
    recent_at bigint NOT NULL);
CREATE INDEX artifacts_by_recent ON artifacts(recent_at, seq);
CREATE INDEX artifacts_by_owner ON artifacts(organization, owner_kind, owner, id);
CREATE INDEX artifacts_by_chat ON artifacts(made_in);
CREATE INDEX artifacts_by_folder ON artifacts(folder, id);
CREATE INDEX artifacts_by_project ON artifacts(project, id);
CREATE INDEX artifacts_by_org_seq ON artifacts(organization, seq);
CREATE INDEX artifacts_by_org_recent ON artifacts(organization, recent_at, seq);
CREATE TABLE folders(
    id text PRIMARY KEY,
    organization text NOT NULL,
    owner_kind text NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner text NOT NULL,
    name text NOT NULL,
    inside text,
    project text,
    change bigint NOT NULL CHECK(change > 0),
    seq bigint NOT NULL UNIQUE);
CREATE INDEX folders_by_owner ON folders(organization, owner_kind, owner, id);
CREATE INDEX folders_by_project ON folders(project, seq);
CREATE INDEX folders_by_org_seq ON folders(organization, seq);
CREATE INDEX folders_by_org_project_seq ON folders(organization, project, seq);
CREATE TABLE library_receipts(
    principal text NOT NULL,
    request text NOT NULL,
    ask text NOT NULL,
    position bigint NOT NULL,
    item text NOT NULL,
    name text NOT NULL,
    folder text,
    project text,
    change bigint NOT NULL,
    applied bigint NOT NULL CHECK(applied IN (0, 1)),
    PRIMARY KEY(principal, request),
    UNIQUE(principal, position));
CREATE TABLE folder_audit(
    position bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    folder text NOT NULL,
    change bigint NOT NULL,
    action text NOT NULL,
    principal text NOT NULL,
    surface text NOT NULL,
    request text NOT NULL,
    at bigint NOT NULL,
    before_text text,
    after_text text);
CREATE INDEX folder_audit_by_folder ON folder_audit(folder, position);
CREATE TABLE versions(
    artifact text NOT NULL,
    number bigint NOT NULL CHECK(number > 0),
    blob text NOT NULL UNIQUE,
    digest text NOT NULL,
    media_type text NOT NULL,
    size bigint NOT NULL CHECK(size > 0),
    source text NOT NULL CHECK(source IN ('lease', 'person', 'app')),
    lease text,
    turn text,
    app text,
    recorded_at bigint NOT NULL,
    replaced text,
    comment text,
    heading text,
    heading_folded text,
    PRIMARY KEY(artifact, number));
CREATE TABLE version_people(
    artifact text NOT NULL,
    number bigint NOT NULL,
    position bigint NOT NULL,
    principal text NOT NULL,
    surface text NOT NULL,
    request text NOT NULL,
    PRIMARY KEY(artifact, number, position));
CREATE TABLE links(
    conversation text NOT NULL,
    artifact text NOT NULL,
    name text,
    linked_at bigint NOT NULL,
    PRIMARY KEY(conversation, artifact),
    UNIQUE(conversation, name));
CREATE INDEX links_by_artifact ON links(artifact);
CREATE INDEX versions_by_digest ON versions(digest, artifact);
CREATE TABLE opened(
    person text NOT NULL,
    artifact text NOT NULL,
    at bigint NOT NULL,
    PRIMARY KEY(person, artifact));
CREATE INDEX opened_by_time ON opened(person, at);
CREATE INDEX opened_by_artifact ON opened(artifact);
CREATE TABLE kept_pages(
    person text NOT NULL,
    artifact text NOT NULL,
    version bigint NOT NULL CHECK(version > 0),
    title text NOT NULL,
    place bigint NOT NULL,
    PRIMARY KEY(person, artifact));
CREATE INDEX kept_pages_by_artifact ON kept_pages(artifact);
CREATE TABLE comment_threads(
    artifact text NOT NULL,
    id text NOT NULL,
    position bigint NOT NULL,
    version bigint NOT NULL CHECK(version > 0),
    quote text,
    prefix text,
    suffix text,
    anchor_start_relpos bytea,
    anchor_end_relpos bytea,
    author_kind text NOT NULL CHECK(author_kind IN ('person', 'agent')),
    author_person text NOT NULL,
    author_surface text NOT NULL,
    author_execution text,
    body text NOT NULL,
    created_at bigint NOT NULL,
    resolved bigint NOT NULL CHECK(resolved IN (0, 1)),
    PRIMARY KEY(artifact, id),
    UNIQUE(artifact, position));
CREATE INDEX comment_threads_by_resolved ON comment_threads(artifact, resolved);
CREATE TABLE comment_replies(
    artifact text NOT NULL,
    thread text NOT NULL,
    id text NOT NULL,
    position bigint NOT NULL,
    author_kind text NOT NULL CHECK(author_kind IN ('person', 'agent')),
    author_person text NOT NULL,
    author_surface text NOT NULL,
    author_execution text,
    body text NOT NULL,
    created_at bigint NOT NULL,
    PRIMARY KEY(artifact, id),
    UNIQUE(artifact, thread, position));
CREATE TABLE comment_receipts(
    artifact text NOT NULL,
    principal text NOT NULL,
    request text NOT NULL,
    thread text NOT NULL,
    reply text,
    ask text NOT NULL,
    PRIMARY KEY(artifact, principal, request));
CREATE TABLE link_receipts(
    artifact text NOT NULL,
    principal text NOT NULL,
    request text NOT NULL,
    action text NOT NULL,
    conversation text NOT NULL,
    position bigint NOT NULL,
    change bigint NOT NULL,
    applied bigint NOT NULL CHECK(applied IN (0, 1)),
    PRIMARY KEY(artifact, principal, request),
    UNIQUE(artifact, position));
CREATE TABLE comment_authors(principal text PRIMARY KEY);
CREATE TABLE comment_writes(
    principal text NOT NULL,
    at bigint NOT NULL);
CREATE INDEX comment_writes_by_author ON comment_writes(principal, at);
CREATE TABLE receipts(
    scope text NOT NULL,
    principal text NOT NULL,
    request text NOT NULL,
    ask text NOT NULL,
    position bigint NOT NULL,
    artifact text NOT NULL,
    version bigint NOT NULL,
    change bigint NOT NULL,
    PRIMARY KEY(scope, principal, request),
    UNIQUE(scope, position));
CREATE TABLE removed_blobs(blob text PRIMARY KEY);
CREATE TABLE audit(
    position bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    artifact text NOT NULL,
    change bigint NOT NULL,
    action text NOT NULL,
    conversation text,
    chat_deleted bigint NOT NULL CHECK(chat_deleted IN (0, 1)),
    principal text NOT NULL,
    surface text NOT NULL,
    request text NOT NULL,
    at bigint NOT NULL,
    before_text text,
    after_text text);
CREATE INDEX audit_by_artifact ON audit(artifact, position);
CREATE INDEX audit_by_chat ON audit(conversation, position);
CREATE INDEX audit_by_artifact_action ON audit(artifact, action, principal, request);
CREATE TABLE owner_quotas(
    organization text NOT NULL,
    owner_kind text NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner text NOT NULL,
    held bigint NOT NULL CHECK(held >= 0),
    PRIMARY KEY(organization, owner_kind, owner));
CREATE TABLE chat_quotas(
    conversation text PRIMARY KEY,
    held bigint NOT NULL CHECK(held >= 0));
CREATE TABLE artifact_events(
    seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    origin text NOT NULL,
    kind text NOT NULL CHECK(kind IN ('change', 'removed')),
    artifact_id text,
    created_at_ms bigint NOT NULL,
    xid xid8 NOT NULL DEFAULT pg_current_xact_id());
CREATE INDEX artifact_events_by_created_at ON artifact_events(created_at_ms);
CREATE INDEX artifact_events_by_xid_seq ON artifact_events(xid, seq);
CREATE TABLE artifact_event_watermark(
    id bigint PRIMARY KEY CHECK(id = 1),
    xid xid8 NOT NULL,
    seq bigint NOT NULL);",
    steps: &[
        TO_SECOND, TO_THIRD, TO_FOURTH, TO_FIFTH, TO_SIXTH, TO_SEVENTH, TO_EIGHTH,
    ],
};
