-- Issues (nessa-issues), who works on them, and their timeline.
-- An issue's number is counted per owner: a person or a group in one
-- organization (nessa-auth `Owner`), stored as `owner_kind` and `owner_id`. `version` moves on by one with
-- every accepted change; a write names the version it read and lands only
-- while that is still the stored one (LocalIssueStore::commit).
-- `change_seq` is the number of the issue's last reader-visible change,
-- taken from its owner's one counter (`issue_meta`) inside the write
-- transaction, one new number per issue a write changes, so numbers follow
-- the order writes land (docs/state/services/gateway/issue-timeline.md).
CREATE TABLE issues (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) BETWEEN 1 AND 256),
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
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
    UNIQUE (organization_id, owner_kind, owner_id, number),
    UNIQUE (organization_id, owner_kind, owner_id, change_seq)
) STRICT;
CREATE INDEX issues_by_change ON issues (organization_id, owner_kind, owner_id, change_seq);
CREATE INDEX issues_by_project ON issues (organization_id, owner_kind, owner_id, project, change_seq);
CREATE INDEX open_issues_by_change ON issues (organization_id, owner_kind, owner_id, change_seq)
    WHERE status NOT IN ('done', 'canceled');
CREATE INDEX open_issues_by_project ON issues (organization_id, owner_kind, owner_id, project, change_seq)
    WHERE status NOT IN ('done', 'canceled');
CREATE INDEX issues_by_number ON issues (organization_id, owner_kind, owner_id, project, number);
CREATE INDEX issues_by_parent ON issues (parent) WHERE parent IS NOT NULL;
-- Each owner's change counter: the newest number handed out. Only a write
-- transaction moves it.
CREATE TABLE issue_meta (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    change_seq INTEGER NOT NULL CHECK (change_seq >= 0),
    PRIMARY KEY (organization_id, owner_kind, owner_id)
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
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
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
-- Where a project takes its issues from (sources.rs). A row is kept for
-- Nessa too, so `source_version` never starts again: it moves on with every
-- change of source, back to an earlier one too, and every sync write names
-- the version it read. A GitHub source names its repository by GitHub's
-- numeric id; `repo_name` is for display. A source made with its project is
-- `pending` until the project exists. The sync fields are this version's.
CREATE TABLE project_sources (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    project TEXT NOT NULL CHECK (length(project) BETWEEN 1 AND 256),
    kind TEXT NOT NULL CHECK (kind IN ('nessa', 'github')),
    state TEXT NOT NULL CHECK (state IN ('pending', 'armed')),
    repo_id INTEGER CHECK (repo_id > 0),
    repo_name TEXT CHECK (length(repo_name) BETWEEN 3 AND 140),
    source_version INTEGER NOT NULL CHECK (source_version > 0),
    -- Every change on GitHub before this time (Unix seconds) has been
    -- applied; a scan lists what changed from it on.
    watermark INTEGER,
    read_count INTEGER NOT NULL DEFAULT 0 CHECK (read_count >= 0),
    -- The scan under way: issues changed since `scan_since`, oldest created
    -- first, `scan_offset` listed entries in. `scan_began` is when it
    -- started, less a margin; `scan_floor` the earliest change it could
    -- not take; `scan_last` the number of the entry it listed last. Each is
    -- null while no scan runs.
    scan_on INTEGER NOT NULL DEFAULT 0 CHECK (scan_on IN (0, 1)),
    scan_since INTEGER,
    scan_began INTEGER,
    scan_offset INTEGER NOT NULL DEFAULT 0 CHECK (scan_offset >= 0),
    scan_floor INTEGER,
    scan_last INTEGER CHECK (scan_last > 0),
    synced_at INTEGER,
    outcome TEXT CHECK (outcome IN ('complete', 'paging', 'not_connected', 'unauthorized',
        'not_found', 'unreachable', 'rate_limited', 'too_many_changes')),
    attempted_at INTEGER,
    swept_at INTEGER,
    sweep_after INTEGER NOT NULL DEFAULT 0 CHECK (sweep_after >= 0),
    pending_since INTEGER,
    CHECK ((kind = 'github') = (repo_id IS NOT NULL AND repo_name IS NOT NULL)),
    CHECK ((state = 'pending') = (pending_since IS NOT NULL)),
    CHECK ((scan_on = 1) = (scan_began IS NOT NULL)),
    PRIMARY KEY (organization_id, owner_kind, owner_id, project)
) STRICT;
CREATE INDEX armed_github_sources ON project_sources (repo_id)
    WHERE kind = 'github' AND state = 'armed';
-- The outside issue each mirror stands for, and what the sync last saw of
-- it. Keyed by GitHub's repository id, so a renamed repository keeps its
-- mirrors; at most one mirror per outside issue in a project.
CREATE TABLE issue_links (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    project TEXT NOT NULL,
    repo_id INTEGER NOT NULL CHECK (repo_id > 0),
    number INTEGER NOT NULL CHECK (number > 0),
    issue TEXT NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('mirror', 'reference')),
    seen TEXT NOT NULL CHECK (seen IN ('open', 'closed', 'gone')),
    -- GitHub's `updated_at` when the sync last looked (Unix seconds).
    seen_updated_at INTEGER NOT NULL,
    body_hash TEXT NOT NULL,
    -- How the mirror names its outside issue, as its issue's `external`
    -- does: the one link of the issue a person may not remove.
    reference TEXT NOT NULL
) STRICT;
CREATE UNIQUE INDEX one_mirror_each ON issue_links (organization_id, owner_kind, owner_id, project, repo_id, number)
    WHERE role = 'mirror';
CREATE INDEX links_by_issue ON issue_links (issue);
-- Every Cedar decision on a thread's read or write of an issue, permit,
-- deny or unavailable, written before the read is answered or the write is
-- tried. Appended and never changed; kept when the issue moves on.
CREATE TABLE policy_decisions (
    seq INTEGER PRIMARY KEY,
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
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
-- The brief owed to each lead assignment: the issue sent to the lead thread
-- as a turn, so it starts work. Written in the transaction that opens the
-- assignment; one that ends it while still owed drops it. The relay in
-- nessa-server sends it once, under a request id named by the assignment,
-- and ends a lead whose conversation is gone
-- (docs/state/services/gateway/issue-lead-brief.md).
CREATE TABLE issue_lead_briefs (
    assignment_id INTEGER PRIMARY KEY NOT NULL,
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    issue TEXT NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
    thread TEXT NOT NULL CHECK (length(thread) BETWEEN 1 AND 256),
    state TEXT NOT NULL CHECK (state IN ('owed', 'sent', 'dropped')),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    generation INTEGER NOT NULL DEFAULT 0 CHECK (generation >= 0),
    next_attempt_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX briefs_due ON issue_lead_briefs (next_attempt_at) WHERE state = 'owed';
-- An older store is recreated, not upgraded (alpha): 4 keys every owner by
-- its kind.
PRAGMA user_version = 4;
