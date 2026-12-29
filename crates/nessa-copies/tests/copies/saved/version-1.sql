PRAGMA user_version = 1;
CREATE TABLE standings(
    account TEXT PRIMARY KEY,
    person TEXT,
    revision INTEGER NOT NULL,
    phase TEXT NOT NULL CHECK(phase IN ('off', 'starting', 'on', 'stopping')),
    asked_at INTEGER,
    run INTEGER,
    start_request TEXT,
    last_copied INTEGER,
    CHECK(asked_at IS NULL OR run IS NULL),
    CHECK((asked_at IS NULL) = (start_request IS NULL)));
CREATE TABLE versions(
    account TEXT PRIMARY KEY,
    newest INTEGER NOT NULL,
    forgotten INTEGER NOT NULL);
CREATE TABLE items(
    account TEXT NOT NULL,
    artifact TEXT NOT NULL,
    key_id TEXT,
    there TEXT NOT NULL CHECK(there IN ('no', 'maybe', 'leaving')),
    says INTEGER,
    trouble TEXT CHECK(trouble IN ('failed', 'full', 'not_removed')),
    tried INTEGER,
    again INTEGER NOT NULL CHECK(again IN (0, 1)),
    left_out INTEGER NOT NULL CHECK(left_out IN (0, 1)),
    leaving_for TEXT CHECK(leaving_for IN ('left_out', 'artifact_gone')),
    version INTEGER NOT NULL,
    PRIMARY KEY(account, artifact));
CREATE TABLE receipts(
    principal TEXT NOT NULL,
    request TEXT NOT NULL,
    what TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY(principal, request));
CREATE INDEX receipts_by_age ON receipts(at);
CREATE TABLE seen(
    owner TEXT NOT NULL,
    gateway TEXT NOT NULL,
    artifact TEXT NOT NULL,
    revision INTEGER NOT NULL,
    PRIMARY KEY(owner, gateway, artifact));
CREATE TABLE events(
    seq INTEGER PRIMARY KEY,
    account TEXT,
    artifact TEXT,
    asked TEXT,
    was TEXT NOT NULL,
    became TEXT NOT NULL,
    cause TEXT NOT NULL,
    organization TEXT,
    principal TEXT,
    credential TEXT,
    at INTEGER NOT NULL);
CREATE INDEX events_by_account ON events(account, seq);
INSERT INTO standings VALUES
    ('account_me', 'person', 3, 'on', NULL, 7, NULL, 40),
    ('other', 'person', 2, 'stopping', NULL, 4, NULL, NULL);
INSERT INTO versions VALUES ('account_me', 5, 2);
INSERT INTO items VALUES
    ('account_me', 'sent', 'key_1', 'maybe', 9, NULL, NULL, 0, 0, NULL, 3),
    ('account_me', 'kept_here', 'key_2', 'leaving', 4, 'not_removed', NULL, 1, 1, 'left_out', 5);
INSERT INTO seen VALUES ('account_me', 'desk', 'sent', 9);
