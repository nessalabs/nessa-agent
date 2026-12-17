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
PRAGMA user_version = 7;
