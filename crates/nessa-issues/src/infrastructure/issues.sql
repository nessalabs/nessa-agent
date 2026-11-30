-- Issues (nessa-issues), who works on them, and their timeline.
-- An issue's number is counted per owner. `version` moves on by one with
-- every accepted change; a write names the version it read and lands only
-- while that is still the stored one (LocalIssueStore::commit).
-- `change_seq` is the number of the issue's last reader-visible change,
-- taken from its owner's one counter (`issue_meta`) inside the write
-- transaction, one new number per issue a write changes, so numbers follow
-- the order writes land (docs/state/services/gateway/issue-timeline.md).
CREATE TABLE issues (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) BETWEEN 1 AND 256),
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    number INTEGER NOT NULL CHECK (number > 0),
    project TEXT NOT NULL CHECK (length(project) BETWEEN 1 AND 256),
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    -- On a mirror whose tracker text was longer than a description holds:
    -- that text's size in bytes. NULL when the description is whole.
    description_source_bytes INTEGER CHECK (description_source_bytes > 0),
    status TEXT NOT NULL CHECK (status IN ('backlog', 'todo', 'working', 'review', 'done', 'canceled')),
    priority TEXT NOT NULL CHECK (priority IN ('none', 'urgent', 'high', 'medium', 'low')),
    -- A JSON array of label strings, in the order given.
    labels TEXT NOT NULL,
    parent TEXT REFERENCES issues (id) ON DELETE SET NULL,
    -- A JSON array of {"source", "reference"} outside issues.
    external TEXT NOT NULL,
    created_by_kind TEXT NOT NULL CHECK (created_by_kind IN ('person', 'thread', 'tracker')),
    created_by TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    version INTEGER NOT NULL CHECK (version >= 0),
    change_seq INTEGER NOT NULL CHECK (change_seq > 0),
    entry_count INTEGER NOT NULL DEFAULT 0 CHECK (entry_count >= 0),
    last_entry_at INTEGER NOT NULL DEFAULT 0,
    -- When a reader last saw it change: a field, an entry, or a child
    -- moving in or out. A closed issue's page cutoff reads it.
    changed_at INTEGER NOT NULL DEFAULT 0,
    -- The outside issue this one mirrors, set once when the sync opens it.
    -- Only a mirror follows its tracker; a link a person added in
    -- `external` is a reference and never closes, reopens or renames it.
    mirror_source TEXT CHECK (mirror_source IN ('github')),
    mirror_reference TEXT,
    CHECK ((mirror_source IS NULL) = (mirror_reference IS NULL)),
    UNIQUE (organization_id, owner_id, number),
    UNIQUE (organization_id, owner_id, change_seq)
) STRICT;
CREATE INDEX issues_by_change ON issues (organization_id, owner_id, change_seq);
CREATE INDEX issues_by_project ON issues (organization_id, owner_id, project, change_seq);
CREATE INDEX open_issues_by_change ON issues (organization_id, owner_id, change_seq)
    WHERE status NOT IN ('done', 'canceled');
CREATE INDEX open_issues_by_project ON issues (organization_id, owner_id, project, change_seq)
    WHERE status NOT IN ('done', 'canceled');
CREATE INDEX issues_by_number ON issues (organization_id, owner_id, project, number);
CREATE INDEX issues_by_parent ON issues (parent) WHERE parent IS NOT NULL;
CREATE UNIQUE INDEX one_mirror_per_outside_issue
    ON issues (organization_id, owner_id, project, mirror_source, mirror_reference)
    WHERE mirror_source IS NOT NULL;
-- Each owner's change counter: the newest number handed out. Only a write
-- transaction moves it.
CREATE TABLE issue_meta (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    change_seq INTEGER NOT NULL CHECK (change_seq >= 0),
    PRIMARY KEY (organization_id, owner_id)
) STRICT;
-- The store's incarnation: minted with the file, so a recreated or
-- restored store is never read as one whose numbers carried on. A restore
-- or a migration that starts numbers again mints a new one.
CREATE TABLE store_meta (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT;
INSERT INTO store_meta (key, value) VALUES ('incarnation', lower(hex(randomblob(16))));
-- Every assignment an issue has had. An open one has no end. The indexes
-- hold at most one open lead per issue and one open place per thread.
-- `assignment_id` names one assignment for good: a comment owed to the
-- lead is owed to it, not to whoever leads later.
CREATE TABLE assignments (
    assignment_id INTEGER PRIMARY KEY AUTOINCREMENT,
    issue TEXT NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    thread TEXT NOT NULL CHECK (length(thread) BETWEEN 1 AND 256),
    role TEXT NOT NULL CHECK (role IN ('lead', 'helper')),
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    end_reason TEXT CHECK (end_reason IN ('handedOff', 'removed', 'closed')),
    CHECK ((ended_at IS NULL) = (end_reason IS NULL))
) STRICT;
CREATE UNIQUE INDEX one_open_lead ON assignments (issue) WHERE role = 'lead' AND ended_at IS NULL;
CREATE UNIQUE INDEX one_open_place ON assignments (issue, thread) WHERE ended_at IS NULL;
CREATE INDEX open_by_thread ON assignments (thread) WHERE ended_at IS NULL;
-- The timeline, appended and never changed. `seq` orders an issue's
-- entries in the order they landed; the wire names an entry by its id.
-- `body` is the entry's JSON.
CREATE TABLE entries (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    issue TEXT NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    author_kind TEXT NOT NULL CHECK (author_kind IN ('person', 'thread', 'tracker')),
    author TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('comment', 'event')),
    body TEXT NOT NULL
) STRICT;
CREATE INDEX entries_by_issue ON entries (issue, seq);
-- A person's comment owed to the lead assignment open when it was written
-- (contract-agents 2.1). Written in the comment's transaction; every
-- transaction that ends that assignment marks its rows `recall`. The
-- relay in nessa-server reads and ends them. Not reader-visible, so no
-- change number.
CREATE TABLE issue_note_outbox (
    entry_id TEXT PRIMARY KEY NOT NULL REFERENCES entries (id) ON DELETE CASCADE,
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    issue TEXT NOT NULL,
    assignment_id INTEGER NOT NULL,
    thread TEXT NOT NULL,
    actor_principal TEXT NOT NULL,
    actor_surface TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('owed', 'left', 'recall', 'dead')),
    next_attempt_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    -- 1 once the relay may have left a note in the assignment's
    -- conversation: a deleted conversation's records no longer say whether
    -- a turn took it, so such a row is never owed again.
    tried INTEGER NOT NULL DEFAULT 0 CHECK (tried IN (0, 1)),
    updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX outbox_due ON issue_note_outbox (state, next_attempt_at);
CREATE INDEX outbox_by_assignment ON issue_note_outbox (assignment_id);
-- Where a project takes its issues from, when that is not Nessa itself:
-- one outside project per Nessa project, and when it was last read.
CREATE TABLE project_sources (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    project TEXT NOT NULL CHECK (length(project) BETWEEN 1 AND 256),
    source TEXT NOT NULL CHECK (source IN ('github')),
    reference TEXT NOT NULL CHECK (length(reference) BETWEEN 1 AND 256),
    synced_at INTEGER,
    PRIMARY KEY (organization_id, owner_id, project)
) STRICT;
-- Every Cedar decision on a thread's read or write of an issue, permit,
-- deny or unavailable, written before the read is answered or the write is
-- tried. Appended and never changed; kept when the issue moves on.
CREATE TABLE policy_decisions (
    seq INTEGER PRIMARY KEY,
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    issue TEXT NOT NULL,
    issue_version INTEGER NOT NULL CHECK (issue_version >= 0),
    thread TEXT NOT NULL CHECK (length(thread) BETWEEN 1 AND 256),
    action TEXT NOT NULL CHECK (action IN ('read', 'post', 'move', 'split')),
    role TEXT NOT NULL CHECK (role IN ('lead', 'helper', 'none')),
    closed INTEGER NOT NULL CHECK (closed IN (0, 1)),
    decision TEXT NOT NULL CHECK (decision IN ('permit', 'deny', 'unavailable')),
    -- A JSON array of the @id of each policy that decided it.
    policy_ids TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;
CREATE INDEX policy_decisions_by_issue ON policy_decisions (issue, seq);
-- Version 1 was the shape before change numbers; it never shipped, so a
-- file at it is refused rather than upgraded.
PRAGMA user_version = 2;
