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
    PRIMARY KEY (app_id, digest)
) STRICT;

CREATE TABLE team_blocked_sources (
    source TEXT PRIMARY KEY NOT NULL
) STRICT;

PRAGMA user_version = 5;
