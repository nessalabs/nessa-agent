-- Issues kept from an MCP issue provider (docs/state/services/gateway/
-- provider-mirror-sync.md, ProviderMirrorSync.tla). A mirror is an ordinary
-- issue row; these tables hold what ties it to the provider's item.
--
-- One row per scope the provider attested in provider_open, for this
-- source version. `epoch` moves on with every scan the scope starts, so a
-- page fetched before it can never commit after it. `cursor` is where the
-- change feed goes on from; `scan_cursor` is the scan's own while
-- `scanning`. Rows go when the source changes or the scope is released.
CREATE TABLE provider_scopes (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    project TEXT NOT NULL,
    registration TEXT NOT NULL CHECK (length(registration) BETWEEN 1 AND 256),
    scope TEXT NOT NULL CHECK (length(scope) BETWEEN 1 AND 2048),
    source_version INTEGER NOT NULL CHECK (source_version > 0),
    epoch INTEGER NOT NULL CHECK (epoch > 0),
    cursor TEXT CHECK (length(cursor) <= 4096),
    scanning INTEGER NOT NULL CHECK (scanning IN (0, 1)),
    scan_cursor TEXT CHECK (length(scan_cursor) <= 4096),
    CHECK (scanning = 1 OR scan_cursor IS NULL),
    PRIMARY KEY (organization_id, owner_kind, owner_id, project, registration, scope)
) STRICT;
-- One row per handle the provider has named in this project, for good: the
-- issue id minted for a handle is its id from then on (IdsAreStable). A
-- link `shared` = 0 is a withdrawn mirror: its issue stays, out of every
-- list, until a later put shares it again. `issue` is NULL for a handle
-- first seen in a superseded read, which has no content yet. `native` is
-- the provider's extras as it sent them.
CREATE TABLE provider_links (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    project TEXT NOT NULL,
    registration TEXT NOT NULL CHECK (length(registration) BETWEEN 1 AND 256),
    handle TEXT NOT NULL CHECK (length(handle) BETWEEN 1 AND 2048),
    issue TEXT UNIQUE REFERENCES issues (id) ON DELETE CASCADE,
    scope TEXT NOT NULL CHECK (length(scope) BETWEEN 1 AND 2048),
    item TEXT NOT NULL CHECK (length(item) BETWEEN 1 AND 2048),
    version TEXT NOT NULL CHECK (length(version) BETWEEN 1 AND 2048),
    native TEXT CHECK (length(CAST(native AS BLOB)) <= 65536),
    url TEXT CHECK (length(url) <= 2048),
    -- The provider's own name for the item's workflow state.
    state TEXT CHECK (length(state) <= 2048),
    -- The provider's normalized status when it last changed, so only a change
    -- the provider made moves the issue's status.
    status TEXT CHECK (status IN ('backlog', 'todo', 'working', 'review', 'done', 'canceled')),
    shared INTEGER NOT NULL CHECK (shared IN (0, 1)),
    closed_at INTEGER,
    CHECK ((shared = 1) = (closed_at IS NULL)),
    CHECK (shared = 0 OR issue IS NOT NULL),
    PRIMARY KEY (organization_id, owner_kind, owner_id, project, registration, handle)
) STRICT;
CREATE UNIQUE INDEX one_shared_address ON provider_links
    (organization_id, owner_kind, owner_id, project, registration, scope, item) WHERE shared = 1;
CREATE INDEX provider_links_by_scope ON provider_links
    (organization_id, owner_kind, owner_id, project, registration, scope) WHERE shared = 1;
-- The handles a full scan has listed so far, keyed by the scan's epoch. The
-- final page's transaction withdraws every shared mirror of the scope the
-- scan did not list, saves the cursor and deletes these rows.
CREATE TABLE provider_scan_items (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    project TEXT NOT NULL,
    registration TEXT NOT NULL,
    scope TEXT NOT NULL,
    epoch INTEGER NOT NULL,
    handle TEXT NOT NULL,
    PRIMARY KEY (organization_id, owner_kind, owner_id, project, registration, scope, epoch, handle)
) STRICT;
-- One receipt per comment or reaction sent to a provider, written before the
-- request leaves (docs/state/services/gateway/provider-writes.md and
-- provider-reactions.md). `run` names the gateway process that sent it: a
-- receipt still `sent` under another run lost its reply to a restart and is
-- unknown, never resent. At most one reaction per target is in flight.
CREATE TABLE provider_writes (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    project TEXT NOT NULL,
    registration TEXT NOT NULL CHECK (length(registration) BETWEEN 1 AND 256),
    intent TEXT NOT NULL CHECK (length(intent) BETWEEN 1 AND 256),
    run TEXT NOT NULL CHECK (length(run) BETWEEN 1 AND 256),
    handle TEXT NOT NULL CHECK (length(handle) BETWEEN 1 AND 2048),
    scope TEXT NOT NULL CHECK (length(scope) BETWEEN 1 AND 2048),
    version TEXT NOT NULL CHECK (length(version) BETWEEN 1 AND 2048),
    writer TEXT NOT NULL CHECK (length(writer) BETWEEN 1 AND 256),
    -- The ids of the policies that decided the write, as a JSON array.
    decided_by TEXT NOT NULL CHECK (json_valid(decided_by)),
    kind TEXT NOT NULL CHECK (kind IN ('comment', 'react')),
    -- For a reaction: '' is the issue itself, otherwise the comment's key.
    target TEXT CHECK (length(target) <= 2048),
    reaction TEXT CHECK (length(reaction) BETWEEN 1 AND 32),
    wanted INTEGER CHECK (wanted IN (0, 1)),
    state TEXT NOT NULL CHECK (state IN ('sent', 'applied', 'denied', 'failed', 'unknown')),
    -- The comment's key once applied, or the provider's failure code.
    outcome TEXT CHECK (length(outcome) <= 2048),
    at INTEGER NOT NULL,
    settled_at INTEGER,
    CHECK ((kind = 'comment') = (target IS NULL AND reaction IS NULL AND wanted IS NULL)),
    CHECK (kind = 'comment' OR (target IS NOT NULL AND reaction IS NOT NULL AND wanted IS NOT NULL)),
    CHECK ((state = 'sent') = (settled_at IS NULL)),
    PRIMARY KEY (organization_id, owner_kind, owner_id, project, registration, intent)
) STRICT;
CREATE UNIQUE INDEX one_reaction_in_flight ON provider_writes
    (organization_id, owner_kind, owner_id, project, registration, handle, target)
    WHERE kind = 'react' AND state = 'sent';
PRAGMA user_version = 7;
