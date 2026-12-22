use nessa_sql::SqlSchema;

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "artifacts",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE scopes(
    scope TEXT PRIMARY KEY,
    gone_at INTEGER);
CREATE TABLE artifacts(
    id TEXT PRIMARY KEY,
    organization TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    made_in TEXT,
    created_at INTEGER NOT NULL,
    change INTEGER NOT NULL CHECK(change > 0),
    newest INTEGER NOT NULL CHECK(newest > 0),
    held INTEGER NOT NULL CHECK(held > 0));
CREATE INDEX artifacts_by_owner ON artifacts(organization, owner_kind, owner, id);
CREATE INDEX artifacts_by_chat ON artifacts(made_in);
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
CREATE INDEX audit_by_chat ON audit(conversation, position);",
    postgres: "CREATE TABLE scopes(
    scope text PRIMARY KEY,
    gone_at bigint);
CREATE TABLE artifacts(
    id text PRIMARY KEY,
    organization text NOT NULL,
    owner_kind text NOT NULL CHECK(owner_kind IN ('person', 'group')),
    owner text NOT NULL,
    name text NOT NULL,
    made_in text,
    created_at bigint NOT NULL,
    change bigint NOT NULL CHECK(change > 0),
    newest bigint NOT NULL CHECK(newest > 0),
    held bigint NOT NULL CHECK(held > 0));
CREATE INDEX artifacts_by_owner ON artifacts(organization, owner_kind, owner, id);
CREATE INDEX artifacts_by_chat ON artifacts(made_in);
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
CREATE INDEX audit_by_chat ON audit(conversation, position);",
};
