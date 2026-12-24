CREATE TABLE installed_apps (
    app_id TEXT PRIMARY KEY NOT NULL,
    manifest BLOB NOT NULL
) STRICT;

CREATE TABLE installed_app_assets (
    app_id TEXT NOT NULL REFERENCES installed_apps(app_id),
    path TEXT NOT NULL,
    bytes BLOB NOT NULL,
    PRIMARY KEY (app_id, path)
) STRICT;

CREATE TABLE installed_app_mounts (
    app_id TEXT PRIMARY KEY NOT NULL REFERENCES installed_apps(app_id),
    sidebar INTEGER NOT NULL DEFAULT 0 CHECK (sidebar IN (0, 1))
) STRICT;

CREATE TABLE installed_app_setup (
    app_id TEXT PRIMARY KEY NOT NULL REFERENCES installed_apps(app_id),
    install_id TEXT NOT NULL,
    step INTEGER NOT NULL CHECK (step BETWEEN 1 AND 3),
    generation INTEGER NOT NULL CHECK (generation >= 0),
    trust TEXT NOT NULL CHECK (trust IN ('nessa', 'team', 'local')),
    project_id TEXT,
    turned_off TEXT NOT NULL DEFAULT '[]',
    chosen_off TEXT NOT NULL DEFAULT '[]',
    chosen_sidebar INTEGER NOT NULL DEFAULT 0 CHECK (chosen_sidebar IN (0, 1))
) STRICT;

CREATE TABLE team_approved_packages (
    app_id TEXT NOT NULL,
    digest TEXT NOT NULL,
    manifest BLOB NOT NULL,
    PRIMARY KEY (app_id, digest)
) STRICT;

CREATE TABLE team_approved_package_assets (
    app_id TEXT NOT NULL,
    digest TEXT NOT NULL,
    path TEXT NOT NULL,
    bytes BLOB NOT NULL,
    PRIMARY KEY (app_id, digest, path),
    FOREIGN KEY (app_id, digest) REFERENCES team_approved_packages(app_id, digest)
) STRICT;

CREATE TABLE team_approvals_dropped (
    app_id TEXT NOT NULL,
    digest TEXT NOT NULL,
    store_version INTEGER NOT NULL CHECK (store_version >= 1),
    PRIMARY KEY (app_id, digest, store_version)
) STRICT;

CREATE TABLE installed_trust_lowered (
    app_id TEXT NOT NULL,
    install_id TEXT NOT NULL,
    package_version TEXT,
    trust_before TEXT NOT NULL CHECK (trust_before IN ('nessa', 'team', 'local')),
    store_version INTEGER NOT NULL CHECK (store_version >= 1),
    PRIMARY KEY (app_id, store_version)
) STRICT;

CREATE TABLE installed_permissions_renamed (
    app_id TEXT NOT NULL,
    install_id TEXT NOT NULL,
    requested_before TEXT NOT NULL,
    requested_after TEXT NOT NULL,
    turned_off_before TEXT NOT NULL,
    turned_off_after TEXT NOT NULL,
    store_version INTEGER NOT NULL CHECK (store_version >= 1),
    PRIMARY KEY (app_id, store_version)
) STRICT;

CREATE TABLE team_blocked_sources (
    source TEXT PRIMARY KEY NOT NULL
) STRICT;

CREATE TABLE app_endings (
    app_id TEXT PRIMARY KEY NOT NULL,
    operation_id TEXT NOT NULL,
    organization_id TEXT NOT NULL,
    principal_id TEXT NOT NULL,
    credential_id TEXT NOT NULL,
    audience_id TEXT NOT NULL,
    request_id TEXT NOT NULL,
    blocked_source TEXT,
    removed INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0, 1))
) STRICT;

CREATE TABLE team_source_requests (
    organization_id TEXT NOT NULL,
    principal_id TEXT NOT NULL,
    request_id TEXT NOT NULL,
    source TEXT NOT NULL,
    blocked INTEGER NOT NULL CHECK (blocked IN (0, 1)),
    state TEXT NOT NULL DEFAULT 'unfinished'
        CHECK (state IN ('unfinished', 'finished', 'replaced')),
    PRIMARY KEY (organization_id, principal_id, request_id)
) STRICT;

CREATE TABLE team_block_ended (
    organization_id TEXT NOT NULL,
    principal_id TEXT NOT NULL,
    request_id TEXT NOT NULL,
    app_id TEXT NOT NULL,
    PRIMARY KEY (organization_id, principal_id, request_id, app_id)
) STRICT;

CREATE TABLE installed_app_shelves (
    app_id TEXT PRIMARY KEY NOT NULL REFERENCES installed_apps(app_id),
    revision INTEGER NOT NULL CHECK (revision >= 0),
    deletions INTEGER NOT NULL CHECK (deletions >= 0),
    records INTEGER NOT NULL CHECK (records >= 0),
    bytes INTEGER NOT NULL CHECK (bytes >= 0)
) STRICT;

CREATE TABLE installed_app_records (
    app_id TEXT NOT NULL REFERENCES installed_apps(app_id),
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision >= 1),
    chat TEXT,
    PRIMARY KEY (app_id, key),
    UNIQUE (app_id, revision)
) STRICT;

PRAGMA user_version = 10;
