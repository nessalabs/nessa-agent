use std::{collections::BTreeMap, path::Path};

use nessa_apps_core::generation::Generation;
use nessa_apps_core::setup::SetupStep;
use nessa_apps_core::source::AppSource;
use nessa_apps_core::source_request::{HeldRequest, RequestState, SourceAsk};
use nessa_apps_core::update::VersionTrust;
use nessa_data::local::{
    rusqlite::{
        self, params,
        types::{FromSqlError, ValueRef},
        Connection, OptionalExtension, Transaction,
    },
    OpenError, Schema, Upgrade,
};
use nessa_types::app_identity::{ExtensionAppId, MAX_EXTENSION_APP_ID_BYTES};

use crate::application::version_policy::TeamRules;
use crate::{
    parse_manifest, AppCommand, AppView, PackageError, PackageManifest, VerifiedPackage, MAX_FILES,
    MAX_MANIFEST_BYTES, MAX_PATH_BYTES,
};

const SCHEMA: &str = include_str!("installed_store.sql");

const UPGRADES: &[Upgrade] = &[
    Upgrade::new(
        1,
        "CREATE TABLE installed_app_mounts (
    app_id TEXT PRIMARY KEY NOT NULL REFERENCES installed_apps(app_id),
    sidebar INTEGER NOT NULL DEFAULT 0 CHECK (sidebar IN (0, 1))
) STRICT;

PRAGMA user_version = 2;",
    ),
    Upgrade::new(
        2,
        "CREATE TABLE installed_app_setup (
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

PRAGMA user_version = 3;",
    ),
    Upgrade::new(
        3,
        "CREATE TABLE team_approved_versions (
    app_id TEXT NOT NULL,
    digest TEXT NOT NULL,
    PRIMARY KEY (app_id, digest)
) STRICT;

CREATE TABLE team_blocked_sources (
    source TEXT PRIMARY KEY NOT NULL
) STRICT;

PRAGMA user_version = 4;",
    ),
    Upgrade::new(
        4,
        "CREATE TABLE team_approved_packages (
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

INSERT INTO team_approvals_dropped (app_id, digest)
    SELECT app_id, digest FROM team_approved_versions;

DROP TABLE team_approved_versions;

PRAGMA user_version = 5;",
    ),
    Upgrade::new(
        5,
        "CREATE TABLE app_endings (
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

ALTER TABLE team_approvals_dropped RENAME TO team_approvals_dropped_at_5;

CREATE TABLE team_approvals_dropped (
    app_id TEXT NOT NULL,
    digest TEXT NOT NULL,
    store_version INTEGER NOT NULL CHECK (store_version >= 1),
    PRIMARY KEY (app_id, digest, store_version)
) STRICT;

INSERT INTO team_approvals_dropped (app_id, digest, store_version)
    SELECT app_id, digest, 5 FROM team_approvals_dropped_at_5;

DROP TABLE team_approvals_dropped_at_5;

INSERT INTO team_approvals_dropped (app_id, digest, store_version)
    SELECT app_id, digest, 6 FROM team_approved_packages
    WHERE CASE WHEN json_valid(CAST(manifest AS TEXT))
        THEN json_extract(CAST(manifest AS TEXT), '$.source') IS NULL ELSE 1 END;

DELETE FROM team_approved_package_assets
    WHERE (app_id, digest) IN
        (SELECT app_id, digest FROM team_approvals_dropped WHERE store_version = 6);

DELETE FROM team_approved_packages
    WHERE (app_id, digest) IN
        (SELECT app_id, digest FROM team_approvals_dropped WHERE store_version = 6);

CREATE TABLE installed_trust_lowered (
    app_id TEXT NOT NULL,
    install_id TEXT NOT NULL,
    package_version TEXT,
    trust_before TEXT NOT NULL CHECK (trust_before IN ('nessa', 'team', 'local')),
    store_version INTEGER NOT NULL CHECK (store_version >= 1),
    PRIMARY KEY (app_id, store_version)
) STRICT;

INSERT INTO installed_trust_lowered
        (app_id, install_id, package_version, trust_before, store_version)
    SELECT a.app_id, s.install_id,
           CASE WHEN json_valid(CAST(a.manifest AS TEXT))
               THEN json_extract(CAST(a.manifest AS TEXT), '$.packageVersion') END,
           s.trust, 6
    FROM installed_apps a JOIN installed_app_setup s ON s.app_id = a.app_id
    WHERE s.trust = 'team'
        AND CASE WHEN json_valid(CAST(a.manifest AS TEXT))
            THEN json_extract(CAST(a.manifest AS TEXT), '$.source') IS NULL ELSE 1 END;

UPDATE installed_app_setup SET trust = 'local'
    WHERE app_id IN
        (SELECT app_id FROM installed_trust_lowered WHERE store_version = 6);

PRAGMA user_version = 6;",
    ),
    Upgrade::new(
        6,
        "INSERT INTO team_approvals_dropped (app_id, digest, store_version)
    SELECT app_id, digest, 7 FROM team_approved_packages
    WHERE CASE WHEN json_valid(CAST(manifest AS TEXT))
        THEN json_type(CAST(manifest AS TEXT), '$.place') IS NOT NULL ELSE 0 END;

DELETE FROM team_approved_package_assets
    WHERE (app_id, digest) IN
        (SELECT app_id, digest FROM team_approvals_dropped WHERE store_version = 7);

DELETE FROM team_approved_packages
    WHERE (app_id, digest) IN
        (SELECT app_id, digest FROM team_approvals_dropped WHERE store_version = 7);

INSERT INTO installed_trust_lowered
        (app_id, install_id, package_version, trust_before, store_version)
    SELECT a.app_id, s.install_id,
           json_extract(CAST(a.manifest AS TEXT), '$.packageVersion'), s.trust, 7
    FROM installed_apps a JOIN installed_app_setup s ON s.app_id = a.app_id
    WHERE s.trust = 'team'
        AND CASE WHEN json_valid(CAST(a.manifest AS TEXT))
            THEN json_type(CAST(a.manifest AS TEXT), '$.place') IS NOT NULL ELSE 0 END;

UPDATE installed_app_setup SET trust = 'local'
    WHERE app_id IN
        (SELECT app_id FROM installed_trust_lowered WHERE store_version = 7);

WITH placed AS (
    SELECT app_id, json_remove(CAST(manifest AS TEXT), '$.place') AS bare,
           CASE WHEN json_extract(CAST(manifest AS TEXT), '$.place') = 'sidebar'
                   AND json_extract(CAST(manifest AS TEXT), '$.server') IS NULL
               THEN json_set(json_remove(CAST(manifest AS TEXT), '$.place'), '$.views',
                   json_array(json_object('id', 'main', 'title', substr(app_id, 1, 40),
                       'places', json_array('sidebar', 'pane')))) END AS viewed
    FROM installed_apps
    WHERE CASE WHEN json_valid(CAST(manifest AS TEXT))
        THEN json_type(CAST(manifest AS TEXT), '$.place') IS NOT NULL ELSE 0 END
)
UPDATE installed_apps
    SET manifest = (
        SELECT CAST(
            CASE WHEN length(CAST(viewed AS BLOB)) <= 65536 THEN viewed ELSE bare END
            AS BLOB)
        FROM placed WHERE placed.app_id = installed_apps.app_id)
    WHERE app_id IN (SELECT app_id FROM placed);

PRAGMA user_version = 7;",
    ),
    Upgrade::new(
        7,
        "CREATE TABLE installed_app_shelves (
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

PRAGMA user_version = 8;",
    ),
    Upgrade::new(
        8,
        "CREATE TABLE installed_permissions_renamed (
    app_id TEXT NOT NULL,
    install_id TEXT NOT NULL,
    requested_before TEXT NOT NULL,
    requested_after TEXT NOT NULL,
    turned_off_before TEXT NOT NULL,
    turned_off_after TEXT NOT NULL,
    store_version INTEGER NOT NULL CHECK (store_version >= 1),
    PRIMARY KEY (app_id, store_version)
) STRICT;

CREATE TEMP TABLE right_names (old TEXT NOT NULL, name TEXT);
INSERT INTO right_names VALUES
    ('list', 'sessions.read'), ('read', 'sessions.read'), ('subscribe', 'sessions.read'),
    ('create', 'sessions.change'), ('send', 'sessions.change'), ('stop', 'sessions.change'),
    ('readOthers', 'sessions.read.everywhere'), ('allChats', 'sessions.change.everywhere'),
    ('issues', 'issues.change'), ('allIssues', 'issues.change.everywhere'),
    ('artifacts', 'artifacts.change'), ('records', 'records.change'),
    ('tabs', 'window.change'), ('github', NULL);

INSERT INTO team_approvals_dropped (app_id, digest, store_version)
    SELECT app_id, digest, 9 FROM team_approved_packages
    WHERE CASE WHEN json_valid(CAST(manifest AS TEXT))
        THEN EXISTS (SELECT 1
            FROM json_each(CAST(manifest AS TEXT), '$.requestedCapabilities')
            JOIN right_names ON old = value) ELSE 0 END;

DELETE FROM team_approved_package_assets
    WHERE (app_id, digest) IN
        (SELECT app_id, digest FROM team_approvals_dropped WHERE store_version = 9);

DELETE FROM team_approved_packages
    WHERE (app_id, digest) IN
        (SELECT app_id, digest FROM team_approvals_dropped WHERE store_version = 9);

INSERT INTO installed_trust_lowered
        (app_id, install_id, package_version, trust_before, store_version)
    SELECT a.app_id, s.install_id,
           json_extract(CAST(a.manifest AS TEXT), '$.packageVersion'), s.trust, 9
    FROM installed_apps a JOIN installed_app_setup s ON s.app_id = a.app_id
    WHERE s.trust = 'team' AND CASE WHEN json_valid(CAST(a.manifest AS TEXT))
        THEN EXISTS (SELECT 1
            FROM json_each(CAST(a.manifest AS TEXT), '$.requestedCapabilities')
            JOIN right_names ON old = value) ELSE 0 END;

UPDATE installed_app_setup SET trust = 'local'
    WHERE app_id IN
        (SELECT app_id FROM installed_trust_lowered WHERE store_version = 9);

CREATE TEMP TABLE asked AS
    SELECT a.app_id, CAST(a.manifest AS TEXT) AS was, old.value AS old,
           json_extract(CAST(a.manifest AS TEXT), '$.server') IS NOT NULL AS server
    FROM installed_apps a,
         json_each(CASE WHEN json_valid(CAST(a.manifest AS TEXT))
             THEN CAST(a.manifest AS TEXT) ELSE '{}' END, '$.requestedCapabilities') old
    WHERE old.value IN (SELECT old FROM right_names);

CREATE TEMP TABLE off AS
    SELECT DISTINCT asked.app_id, asked.old
    FROM asked JOIN installed_app_setup s ON s.app_id = asked.app_id, json_each(s.turned_off) o
    WHERE o.value = asked.old;

DELETE FROM off WHERE old IN ('list', 'read', 'subscribe', 'create', 'send', 'stop', 'readOthers')
    AND EXISTS (SELECT 1 FROM asked a WHERE a.app_id = off.app_id
        AND (a.old = 'allChats'
            OR (a.old = 'readOthers' AND off.old IN ('list', 'read', 'subscribe')))
        AND NOT EXISTS (SELECT 1 FROM off o WHERE o.app_id = a.app_id AND o.old = a.old));

CREATE TEMP TABLE held AS
    SELECT app_id, name, max(EXISTS (SELECT 1 FROM off
               WHERE off.app_id = asked.app_id
                 AND (off.old = asked.old
                     OR (off.old = 'tabs' AND name = 'sessions.change'
                         AND NOT EXISTS (SELECT 1 FROM asked a
                             WHERE a.app_id = off.app_id AND a.old = 'allChats'
                               AND NOT EXISTS (SELECT 1 FROM off o
                                   WHERE o.app_id = a.app_id AND o.old = 'allChats')))))) AS off
    FROM asked JOIN right_names USING (old)
    WHERE name IS NOT NULL AND (old != 'allIssues'
        OR EXISTS (SELECT 1 FROM asked i WHERE i.app_id = asked.app_id AND i.old = 'issues'))
    GROUP BY app_id, name;

CREATE TEMP TABLE renamed AS
    SELECT app_id, was,
           CASE WHEN server THEN '[\"records.read\"]' ELSE '[]' END AS least,
           (SELECT json_group_array(name) FROM (SELECT name FROM held
               WHERE held.app_id = asked.app_id ORDER BY name)) AS named,
           (SELECT json_group_array(name) FROM (SELECT name FROM held
               WHERE held.app_id = asked.app_id AND off ORDER BY name)) AS off
    FROM asked GROUP BY app_id;

UPDATE renamed SET named = least, off = least
    WHERE named = '[]'
       OR length(CAST(json_set(was, '$.requestedCapabilities', json(named)) AS BLOB)) > 65536;

INSERT INTO installed_permissions_renamed
    SELECT r.app_id, s.install_id, json_extract(r.was, '$.requestedCapabilities'), r.named,
           s.turned_off, r.off, 9
    FROM renamed r JOIN installed_app_setup s ON s.app_id = r.app_id;

UPDATE installed_app_setup SET
    turned_off = (SELECT off FROM renamed r WHERE r.app_id = installed_app_setup.app_id),
    chosen_off = (SELECT json_group_array(name) FROM (SELECT DISTINCT name
        FROM right_names JOIN json_each(chosen_off) ON old = value
        WHERE name IS NOT NULL ORDER BY name))
    WHERE app_id IN (SELECT app_id FROM renamed);

UPDATE installed_apps SET manifest = (
        SELECT CAST(json_set(was, '$.requestedCapabilities', json(named)) AS BLOB)
        FROM renamed r WHERE r.app_id = installed_apps.app_id)
    WHERE app_id IN (SELECT app_id FROM renamed);

DROP TABLE renamed;
DROP TABLE held;
DROP TABLE off;
DROP TABLE asked;
DROP TABLE right_names;

PRAGMA user_version = 9;",
    ),
    Upgrade::new(
        9,
        "CREATE TEMP TABLE right_names (old TEXT NOT NULL, name TEXT NOT NULL);
INSERT INTO right_names VALUES
    ('chats.read', 'sessions.read'),
    ('chats.read.everywhere', 'sessions.read.everywhere'),
    ('chats.change', 'sessions.change'),
    ('chats.change.everywhere', 'sessions.change.everywhere'),
    ('devices.read.everywhere', 'machines.read.everywhere'),
    ('devices.change.everywhere', 'machines.change.everywhere'),
    ('workspace.read.everywhere', 'window.read.everywhere'),
    ('workspace.change', 'window.change'),
    ('workspace.change.everywhere', 'window.change.everywhere');

INSERT INTO team_approvals_dropped (app_id, digest, store_version)
    SELECT app_id, digest, 10 FROM team_approved_packages
    WHERE CASE WHEN json_valid(CAST(manifest AS TEXT))
        THEN EXISTS (SELECT 1
            FROM json_each(CAST(manifest AS TEXT), '$.requestedCapabilities')
            JOIN right_names ON old = value) ELSE 0 END;

INSERT INTO team_approvals_dropped (app_id, digest, store_version)
    SELECT app_id, digest, 10 FROM team_approved_packages
    WHERE CASE WHEN json_valid(CAST(manifest AS TEXT))
        THEN EXISTS (SELECT 1 FROM json_tree(CAST(manifest AS TEXT), '$.commands')
            WHERE atom = 'chat' AND path LIKE '$.commands[%].on') ELSE 0 END
    AND (app_id, digest) NOT IN
        (SELECT app_id, digest FROM team_approvals_dropped WHERE store_version = 10);

DELETE FROM team_approved_package_assets
    WHERE (app_id, digest) IN
        (SELECT app_id, digest FROM team_approvals_dropped WHERE store_version = 10);

DELETE FROM team_approved_packages
    WHERE (app_id, digest) IN
        (SELECT app_id, digest FROM team_approvals_dropped WHERE store_version = 10);

CREATE TEMP TABLE renamed AS
    SELECT a.app_id, CAST(a.manifest AS TEXT) AS was, s.install_id, s.trust,
           s.turned_off AS off_was,
           (SELECT json_group_array(one) FROM (SELECT coalesce(name, value) AS one
               FROM json_each(CAST(a.manifest AS TEXT), '$.requestedCapabilities')
               LEFT JOIN right_names ON old = value ORDER BY one)) AS named,
           (SELECT json_group_array(one) FROM (SELECT coalesce(name, value) AS one
               FROM json_each(s.turned_off)
               LEFT JOIN right_names ON old = value ORDER BY one)) AS off,
           (SELECT json_group_array(one) FROM (SELECT coalesce(name, value) AS one
               FROM json_each(s.chosen_off)
               LEFT JOIN right_names ON old = value ORDER BY one)) AS chosen
    FROM installed_apps a JOIN installed_app_setup s ON s.app_id = a.app_id
    WHERE CASE WHEN json_valid(CAST(a.manifest AS TEXT))
        THEN EXISTS (SELECT 1
            FROM json_each(CAST(a.manifest AS TEXT), '$.requestedCapabilities')
            JOIN right_names ON old = value) ELSE 0 END;

UPDATE renamed SET named = '[]', off = '[]', chosen = '[]'
    WHERE length(CAST(json_set(was, '$.requestedCapabilities', json(named)) AS BLOB)) > 65536;

INSERT INTO installed_trust_lowered
        (app_id, install_id, package_version, trust_before, store_version)
    SELECT app_id, install_id, json_extract(was, '$.packageVersion'), trust, 10
    FROM renamed WHERE trust = 'team';

UPDATE installed_app_setup SET trust = 'local'
    WHERE app_id IN
        (SELECT app_id FROM installed_trust_lowered WHERE store_version = 10);

INSERT INTO installed_permissions_renamed
    SELECT app_id, install_id, json_extract(was, '$.requestedCapabilities'), named,
           off_was, off, 10
    FROM renamed;

UPDATE installed_app_setup SET
    turned_off = (SELECT off FROM renamed r WHERE r.app_id = installed_app_setup.app_id),
    chosen_off = (SELECT chosen FROM renamed r WHERE r.app_id = installed_app_setup.app_id)
    WHERE app_id IN (SELECT app_id FROM renamed);

UPDATE installed_apps SET manifest = (
        SELECT CAST(json_set(was, '$.requestedCapabilities', json(named)) AS BLOB)
        FROM renamed r WHERE r.app_id = installed_apps.app_id)
    WHERE app_id IN (SELECT app_id FROM renamed);

CREATE TEMP TABLE commanded AS
    SELECT a.app_id, CAST(a.manifest AS TEXT) AS was
    FROM installed_apps a
    WHERE CASE WHEN json_valid(CAST(a.manifest AS TEXT))
        THEN EXISTS (SELECT 1 FROM json_tree(CAST(a.manifest AS TEXT), '$.commands')
            WHERE atom = 'chat' AND path LIKE '$.commands[%].on') ELSE 0 END;

INSERT INTO installed_trust_lowered
        (app_id, install_id, package_version, trust_before, store_version)
    SELECT s.app_id, s.install_id, json_extract(c.was, '$.packageVersion'), s.trust, 10
    FROM commanded c JOIN installed_app_setup s ON s.app_id = c.app_id
    WHERE s.trust = 'team';

UPDATE installed_app_setup SET trust = 'local'
    WHERE trust = 'team' AND app_id IN (SELECT app_id FROM commanded);

UPDATE installed_apps SET manifest = (
        SELECT CAST(json_set(c.was, '$.commands', json((
            SELECT json_group_array(json(one)) FROM (
                SELECT json_set(each.value, '$.on', json((
                    SELECT json_group_array(CASE spot.value WHEN 'chat' THEN 'session'
                        ELSE spot.value END)
                    FROM json_each(each.value, '$.on') spot))) AS one
                FROM json_each(c.was, '$.commands') each ORDER BY each.key)))) AS BLOB)
        FROM commanded c WHERE c.app_id = installed_apps.app_id)
    WHERE app_id IN (SELECT app_id FROM commanded);

DROP TABLE commanded;
DROP TABLE renamed;
DROP TABLE right_names;

PRAGMA user_version = 10;",
    ),
];

pub const MAX_APPROVED_VERSIONS: usize = 256;
pub const MAX_BLOCKED_SOURCES: usize = 256;

/// A private database operation or revalidation failed.
#[derive(Debug)]
pub enum StoreError {
    /// The database could not be opened in its expected schema.
    Open(OpenError),
    /// The database operation failed before it could report success.
    Database(rusqlite::Error),
    /// The app identity already has an installed record.
    AlreadyInstalled,
    /// The exact app identity has no installed record to remove.
    NotInstalled,
    StepOutOfOrder,
    GenerationExhausted,
    Blocked,
    TeamRulesFull,
    InvalidTeamRule,
    /// The store holds an invalid installed app identity.
    InvalidStoredAppId,
    /// The stored manifest and asset bytes failed package validation.
    InvalidPackage(PackageError),
    /// The stored manifest describes a different app than the lookup key.
    AppIdentityMismatch,
    Record(nessa_apps_core::record::RecordRefusal),
    RecordsExhausted,
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

/// Inventory metadata for one installed app. Asset integrity is checked on load.
#[derive(Debug, Eq, PartialEq)]
pub struct InstalledApp {
    app_id: ExtensionAppId,
    package_version: String,
    digest: String,
    source: Option<AppSource>,
    views: Vec<AppView>,
    commands: Vec<AppCommand>,
    keeps_sessions: bool,
    mounted_sidebar: bool,
}

impl InstalledApp {
    /// The exact app identity under which the package is installed.
    pub fn app_id(&self) -> &ExtensionAppId {
        &self.app_id
    }

    /// The package version from the stored manifest.
    pub fn package_version(&self) -> &str {
        &self.package_version
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn source(&self) -> Option<&AppSource> {
        self.source.as_ref()
    }

    pub fn views(&self) -> &[AppView] {
        &self.views
    }

    pub fn commands(&self) -> &[AppCommand] {
        &self.commands
    }

    pub fn keeps_sessions(&self) -> bool {
        self.keeps_sessions
    }

    pub fn mounted_sidebar(&self) -> bool {
        self.mounted_sidebar
    }

    fn of(manifest: &PackageManifest, mounted_sidebar: bool) -> Self {
        Self {
            app_id: manifest.app_id().clone(),
            package_version: manifest.package_version().to_owned(),
            digest: manifest.digest(),
            source: manifest.source().cloned(),
            views: manifest.views().to_vec(),
            commands: manifest.commands().to_vec(),
            keeps_sessions: manifest.keeps_sessions(),
            mounted_sidebar,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppSetup {
    pub install_id: String,
    pub step: SetupStep,
    pub generation: Generation,
    pub trust: VersionTrust,
    pub project_id: Option<String>,
    pub turned_off: Vec<String>,
    pub chosen_off: Vec<String>,
    pub chosen_sidebar: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppsRequester {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
    pub audience_id: String,
    pub request_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppEnding {
    pub app: ExtensionAppId,
    pub operation_id: String,
    pub by: AppsRequester,
    pub blocked_source: Option<AppSource>,
    pub removed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DroppedApproval {
    pub app: ExtensionAppId,
    pub digest: String,
    pub store_version: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoweredTrust {
    pub app: ExtensionAppId,
    pub install_id: String,
    pub package_version: Option<String>,
    pub before: VersionTrust,
    pub store_version: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RenamedPermissions {
    pub app: ExtensionAppId,
    pub install_id: String,
    pub requested: (Vec<String>, Vec<String>),
    pub turned_off: (Vec<String>, Vec<String>),
    pub store_version: u32,
}

const ENDINGS: &str = "SELECT app_id, operation_id, organization_id, principal_id, credential_id,
            audience_id, request_id, blocked_source, removed
     FROM app_endings";

fn ending_of(row: &rusqlite::Row<'_>) -> Result<AppEnding, StoreError> {
    let app: String = row.get(0)?;
    let source: Option<String> = row.get(7)?;
    Ok(AppEnding {
        app: ExtensionAppId::new(app).map_err(|_| StoreError::InvalidStoredAppId)?,
        operation_id: row.get(1)?,
        by: AppsRequester {
            organization_id: row.get(2)?,
            principal_id: row.get(3)?,
            credential_id: row.get(4)?,
            audience_id: row.get(5)?,
            request_id: row.get(6)?,
        },
        blocked_source: source
            .map(AppSource::new)
            .transpose()
            .map_err(|_| StoreError::InvalidTeamRule)?,
        removed: row.get(8)?,
    })
}

fn named_off(turned_off: &[&str]) -> Result<String, StoreError> {
    let mut turned_off = turned_off.to_vec();
    turned_off.sort_unstable();
    turned_off.dedup();
    serde_json::to_string(&turned_off).map_err(|_| StoreError::StepOutOfOrder)
}

fn trust_code(trust: VersionTrust) -> Option<&'static str> {
    match trust {
        VersionTrust::MadeByNessa => Some("nessa"),
        VersionTrust::ApprovedByTeam => Some("team"),
        VersionTrust::Local => Some("local"),
        VersionTrust::Blocked => None,
    }
}

fn trust_from_code(code: &str) -> Option<VersionTrust> {
    match code {
        "nessa" => Some(VersionTrust::MadeByNessa),
        "team" => Some(VersionTrust::ApprovedByTeam),
        "local" => Some(VersionTrust::Local),
        _ => None,
    }
}

/// Private static package storage for a disposable local database.
///
/// The caller supplies a database path inside its private
/// fixture directory. No lifecycle route or authorization is attached here.
pub struct InstalledAppStore {
    pub(super) connection: Connection,
}

impl InstalledAppStore {
    /// Open a disposable store in a private directory.
    ///
    /// # Errors
    ///
    /// Returns a typed database open failure for an unusable path or schema.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let schema = Schema::new(SCHEMA)
            .map_err(StoreError::Open)?
            .with_upgrades(UPGRADES)
            .map_err(StoreError::Open)?
            .with_validation(validate_shape);
        let connection = nessa_data::local::open(path, &schema).map_err(StoreError::Open)?;
        Ok(Self { connection })
    }

    /// Atomically retain a verified package under its canonical app identity.
    ///
    /// # Errors
    ///
    /// Refuses an existing app identity or returns the database failure.
    pub fn install(&mut self, package: &VerifiedPackage) -> Result<(), StoreError> {
        let install_id = format!(
            "{}:{}",
            package.manifest().app_id().as_str(),
            package.digest()
        );
        self.install_with(package, VersionTrust::Local, &install_id, &[], false)
    }

    pub fn install_with(
        &mut self,
        package: &VerifiedPackage,
        trust: VersionTrust,
        install_id: &str,
        turned_off: &[&str],
        sidebar: bool,
    ) -> Result<(), StoreError> {
        let Some(trust) = trust_code(trust) else {
            return Err(StoreError::Blocked);
        };
        let turned_off = named_off(turned_off)?;
        let transaction = self.connection.transaction()?;
        let app_id = package.manifest().app_id().as_str();
        let inserted = transaction.execute(
            "INSERT INTO installed_apps (app_id, manifest) VALUES (?1, ?2)
             ON CONFLICT(app_id) DO NOTHING",
            params![app_id, package.manifest().json()],
        )?;
        if inserted == 0 {
            return Err(StoreError::AlreadyInstalled);
        }
        {
            let mut insert = transaction.prepare(
                "INSERT INTO installed_app_assets (app_id, path, bytes) VALUES (?1, ?2, ?3)",
            )?;
            for (path, bytes) in package.assets() {
                insert.execute(params![app_id, path, bytes])?;
            }
        }
        transaction.execute(
            "INSERT INTO installed_app_setup
                 (app_id, install_id, step, generation, trust, turned_off, chosen_off,
                  chosen_sidebar)
             VALUES (?1, ?2, ?3, 0, ?4, ?5, ?5, ?6)",
            params![
                app_id,
                install_id,
                SetupStep::Row.code(),
                trust,
                turned_off,
                sidebar
            ],
        )?;
        if sidebar {
            transaction.execute(
                "INSERT INTO installed_app_mounts (app_id, sidebar) VALUES (?1, 1)",
                params![app_id],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn update_with(
        &mut self,
        package: &VerifiedPackage,
        install_id: &str,
        turned_off: &[&str],
    ) -> Result<AppSetup, StoreError> {
        let app = package.manifest().app_id();
        let Some(setup) = self.setup(app)? else {
            return Err(StoreError::NotInstalled);
        };
        if setup.install_id != install_id {
            return Err(StoreError::NotInstalled);
        }
        let next = setup
            .generation
            .next()
            .ok_or(StoreError::GenerationExhausted)?;
        let stored = i64::try_from(next.get()).map_err(|_| StoreError::GenerationExhausted)?;
        let turned_off = named_off(turned_off)?;
        let transaction = self.connection.transaction()?;
        let app_id = app.as_str();
        transaction.execute(
            "UPDATE installed_apps SET manifest = ?2 WHERE app_id = ?1",
            params![app_id, package.manifest().json()],
        )?;
        transaction.execute(
            "DELETE FROM installed_app_assets WHERE app_id = ?1",
            [app_id],
        )?;
        {
            let mut insert = transaction.prepare(
                "INSERT INTO installed_app_assets (app_id, path, bytes) VALUES (?1, ?2, ?3)",
            )?;
            for (path, bytes) in package.assets() {
                insert.execute(params![app_id, path, bytes])?;
            }
        }
        transaction.execute(
            "UPDATE installed_app_setup SET turned_off = ?2, generation = ?3 WHERE app_id = ?1",
            params![app_id, turned_off, stored],
        )?;
        transaction.commit()?;
        self.setup(app)?.ok_or(StoreError::NotInstalled)
    }

    pub fn setup(&self, app: &ExtensionAppId) -> Result<Option<AppSetup>, StoreError> {
        let row = self
            .connection
            .query_row(
                "SELECT step, generation, trust, project_id, install_id,
                        turned_off, chosen_off, chosen_sidebar
                 FROM installed_app_setup WHERE app_id = ?1",
                [app.as_str()],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, bool>(7)?,
                    ))
                },
            )
            .optional()?;
        let Some((
            step,
            generation,
            trust,
            project_id,
            install_id,
            turned_off,
            chosen_off,
            chosen_sidebar,
        )) = row
        else {
            return Ok(None);
        };
        let step = u8::try_from(step)
            .ok()
            .and_then(SetupStep::from_code)
            .ok_or(StoreError::StepOutOfOrder)?;
        let generation = u64::try_from(generation)
            .map(Generation::new)
            .map_err(|_| StoreError::GenerationExhausted)?;
        let trust = trust_from_code(&trust).ok_or(StoreError::StepOutOfOrder)?;
        let turned_off: Vec<String> =
            serde_json::from_str(&turned_off).map_err(|_| StoreError::StepOutOfOrder)?;
        let chosen_off: Vec<String> =
            serde_json::from_str(&chosen_off).map_err(|_| StoreError::StepOutOfOrder)?;
        Ok(Some(AppSetup {
            turned_off,
            chosen_off,
            chosen_sidebar,
            install_id,
            step,
            generation,
            trust,
            project_id,
        }))
    }

    pub fn record_step(
        &mut self,
        app: &ExtensionAppId,
        install_id: &str,
        step: SetupStep,
        made: Option<&str>,
    ) -> Result<AppSetup, StoreError> {
        let transaction = self.connection.transaction()?;
        let current: Option<(i64, String)> = transaction
            .query_row(
                "SELECT step, install_id FROM installed_app_setup WHERE app_id = ?1",
                [app.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((current, held)) = current else {
            return Err(StoreError::NotInstalled);
        };
        if held != install_id {
            return Err(StoreError::NotInstalled);
        }
        let code = i64::from(step.code());
        if code != current && code != current + 1 {
            return Err(StoreError::StepOutOfOrder);
        }
        match step {
            SetupStep::Project => transaction.execute(
                "UPDATE installed_app_setup SET step = ?2,
                     project_id = COALESCE(project_id, ?3) WHERE app_id = ?1",
                params![app.as_str(), code, made],
            )?,
            SetupStep::Row | SetupStep::Live => transaction.execute(
                "UPDATE installed_app_setup SET step = ?2 WHERE app_id = ?1",
                params![app.as_str(), code],
            )?,
        };
        transaction.commit()?;
        self.setup(app)?.ok_or(StoreError::NotInstalled)
    }

    pub fn set_turned_off(
        &mut self,
        app: &ExtensionAppId,
        turned_off: &[&str],
    ) -> Result<AppSetup, StoreError> {
        let Some(setup) = self.setup(app)? else {
            return Err(StoreError::NotInstalled);
        };
        let next = setup
            .generation
            .next()
            .ok_or(StoreError::GenerationExhausted)?;
        let stored = i64::try_from(next.get()).map_err(|_| StoreError::GenerationExhausted)?;
        self.connection.execute(
            "UPDATE installed_app_setup SET turned_off = ?2, generation = ?3 WHERE app_id = ?1",
            params![app.as_str(), named_off(turned_off)?, stored],
        )?;
        self.setup(app)?.ok_or(StoreError::NotInstalled)
    }

    pub fn bump_generation(&mut self, app: &ExtensionAppId) -> Result<Generation, StoreError> {
        let Some(setup) = self.setup(app)? else {
            return Err(StoreError::NotInstalled);
        };
        let next = setup
            .generation
            .next()
            .ok_or(StoreError::GenerationExhausted)?;
        let stored = i64::try_from(next.get()).map_err(|_| StoreError::GenerationExhausted)?;
        self.connection.execute(
            "UPDATE installed_app_setup SET generation = ?2 WHERE app_id = ?1",
            params![app.as_str(), stored],
        )?;
        Ok(next)
    }

    /// Read installed app metadata in app ID order from one database snapshot.
    ///
    /// An empty store returns an empty list. Asset bytes are checked on load.
    ///
    /// # Errors
    ///
    /// Returns a database or metadata validation error if inventory cannot be read.
    pub fn inventory(&self) -> Result<Vec<InstalledApp>, StoreError> {
        // SQLite checks lengths before reading the corresponding column payloads.
        let mut query = self.connection.prepare(
            "SELECT CASE WHEN octet_length(a.app_id) <= ?1 THEN a.app_id END,
                        CASE WHEN length(a.manifest) <= ?2 THEN a.manifest END,
                        COALESCE(m.sidebar, 0)
                 FROM installed_apps a
                 LEFT JOIN installed_app_mounts m ON m.app_id = a.app_id
                 ORDER BY a.app_id",
        )?;
        let mut rows = query.query(params![
            MAX_EXTENSION_APP_ID_BYTES as i64,
            MAX_MANIFEST_BYTES as i64
        ])?;
        let mut installed = Vec::new();
        while let Some(row) = rows.next()? {
            let raw_id = row.get_ref(0)?;
            if raw_id == ValueRef::Null {
                return Err(StoreError::InvalidStoredAppId);
            }
            let id = raw_id
                .as_str()
                .map_err(|error| conversion(0, rusqlite::types::Type::Text, error))?;
            // Bound the borrowed column before handing it to the owned ID constructor.
            if id.len() > MAX_EXTENSION_APP_ID_BYTES {
                return Err(StoreError::InvalidStoredAppId);
            }
            // Validate the row key through the canonical identity owner before use.
            let app_id = ExtensionAppId::new(id).map_err(|_| StoreError::InvalidStoredAppId)?;
            let manifest = stored_manifest(row.get_ref(1)?, 1, &app_id)?;
            let sidebar: i64 = row.get(2)?;
            installed.push(InstalledApp::of(&manifest, sidebar != 0));
        }
        Ok(installed)
    }

    pub fn set_mounted(
        &mut self,
        app: &ExtensionAppId,
        sidebar: bool,
    ) -> Result<InstalledApp, StoreError> {
        let transaction = self.connection.transaction()?;
        let app_id = app.as_str();
        let manifest = transaction
            .query_row(
                "SELECT CASE WHEN length(manifest) <= ?2 THEN manifest END
                 FROM installed_apps WHERE app_id = ?1",
                params![app_id, MAX_MANIFEST_BYTES as i64],
                |row| Ok(stored_manifest(row.get_ref(0)?, 0, app)),
            )
            .optional()?;
        let Some(manifest) = manifest.transpose()? else {
            return Err(StoreError::NotInstalled);
        };
        let flag = i64::from(sidebar);
        transaction.execute(
            "INSERT INTO installed_app_mounts (app_id, sidebar) VALUES (?1, ?2)
             ON CONFLICT(app_id) DO UPDATE SET sidebar = excluded.sidebar",
            params![app_id, flag],
        )?;
        transaction.commit()?;
        Ok(InstalledApp::of(&manifest, sidebar))
    }

    pub fn team_rules(&self) -> Result<TeamRules, StoreError> {
        let mut approved = Vec::new();
        {
            let mut query = self.connection.prepare(
                "SELECT app_id, digest FROM team_approved_packages ORDER BY app_id, digest",
            )?;
            let mut rows = query.query([])?;
            while let Some(row) = rows.next()? {
                let app: String = row.get(0)?;
                let app = ExtensionAppId::new(app).map_err(|_| StoreError::InvalidTeamRule)?;
                approved.push((app, row.get::<_, String>(1)?));
            }
        }
        let mut blocked = Vec::new();
        {
            let mut query = self
                .connection
                .prepare("SELECT source FROM team_blocked_sources ORDER BY source")?;
            let mut rows = query.query([])?;
            while let Some(row) = rows.next()? {
                let source: String = row.get(0)?;
                blocked.push(AppSource::new(source).map_err(|_| StoreError::InvalidTeamRule)?);
            }
        }
        Ok(TeamRules::new(approved, blocked))
    }

    pub fn approve(&mut self, package: &VerifiedPackage) -> Result<bool, StoreError> {
        let app_id = package.manifest().app_id().as_str();
        let digest = package.digest();
        let transaction = self.connection.transaction()?;
        let before = transaction
            .query_row(
                "SELECT 1 FROM team_approved_packages WHERE app_id = ?1 AND digest = ?2",
                params![app_id, digest],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if before {
            return Ok(true);
        }
        let held: i64 =
            transaction.query_row("SELECT count(*) FROM team_approved_packages", [], |row| {
                row.get(0)
            })?;
        if usize::try_from(held).map_or(true, |held| held >= MAX_APPROVED_VERSIONS) {
            return Err(StoreError::TeamRulesFull);
        }
        transaction.execute(
            "INSERT INTO team_approved_packages (app_id, digest, manifest) VALUES (?1, ?2, ?3)",
            params![app_id, digest, package.manifest().json()],
        )?;
        {
            let mut insert = transaction.prepare(
                "INSERT INTO team_approved_package_assets (app_id, digest, path, bytes)
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (path, bytes) in package.assets() {
                insert.execute(params![app_id, digest, path, bytes])?;
            }
        }
        transaction.commit()?;
        Ok(false)
    }

    pub fn withdraw(&mut self, app: &ExtensionAppId, digest: &str) -> Result<bool, StoreError> {
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "DELETE FROM team_approved_package_assets WHERE app_id = ?1 AND digest = ?2",
            params![app.as_str(), digest],
        )?;
        let removed = transaction.execute(
            "DELETE FROM team_approved_packages WHERE app_id = ?1 AND digest = ?2",
            params![app.as_str(), digest],
        )?;
        transaction.commit()?;
        Ok(removed > 0)
    }

    pub fn approved_manifests(&self) -> Result<Vec<PackageManifest>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT app_id, digest, CASE WHEN length(manifest) <= ?1 THEN manifest END
             FROM team_approved_packages ORDER BY app_id, digest",
        )?;
        let mut rows = query.query([MAX_MANIFEST_BYTES as i64])?;
        let mut manifests = Vec::new();
        while let Some(row) = rows.next()? {
            let app: String = row.get(0)?;
            let app = ExtensionAppId::new(app).map_err(|_| StoreError::InvalidTeamRule)?;
            let digest: String = row.get(1)?;
            let manifest = stored_manifest(row.get_ref(2)?, 2, &app)?;
            if manifest.digest() != digest {
                return Err(StoreError::AppIdentityMismatch);
            }
            manifests.push(manifest);
        }
        Ok(manifests)
    }

    pub fn load_approved(
        &mut self,
        app: &ExtensionAppId,
        digest: &str,
    ) -> Result<Option<VerifiedPackage>, StoreError> {
        let transaction = self.connection.transaction()?;
        let app_id = app.as_str();
        let manifest = transaction
            .query_row(
                "SELECT CASE WHEN length(manifest) <= ?3 THEN manifest END
                 FROM team_approved_packages WHERE app_id = ?1 AND digest = ?2",
                params![app_id, digest, MAX_MANIFEST_BYTES as i64],
                |row| Ok(stored_manifest(row.get_ref(0)?, 0, app)),
            )
            .optional()?;
        let Some(manifest) = manifest.transpose()? else {
            return Ok(None);
        };
        if manifest.digest() != digest {
            return Err(StoreError::AppIdentityMismatch);
        }
        validate_asset_metadata(
            &transaction,
            &manifest,
            "SELECT CASE WHEN octet_length(path) <= ?2 THEN path END, length(bytes)
             FROM team_approved_package_assets WHERE app_id = ?1 AND digest = ?3 ORDER BY path",
            params![app_id, MAX_PATH_BYTES as i64, digest],
        )?;
        let assets = {
            let mut query = transaction.prepare(
                "SELECT path, bytes FROM team_approved_package_assets
                 WHERE app_id = ?1 AND digest = ?2 ORDER BY path",
            )?;
            let rows = query.query_map(params![app_id, digest], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
            rows.collect::<rusqlite::Result<BTreeMap<_, _>>>()?
        };
        transaction.commit()?;
        let package = manifest
            .verify_held(assets)
            .map_err(StoreError::InvalidPackage)?;
        Ok(Some(package))
    }

    pub fn dropped_approvals(&self) -> Result<Vec<DroppedApproval>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT app_id, digest, store_version FROM team_approvals_dropped
             ORDER BY app_id, digest, store_version",
        )?;
        let mut rows = query.query([])?;
        let mut dropped = Vec::new();
        while let Some(row) = rows.next()? {
            let app: String = row.get(0)?;
            dropped.push(DroppedApproval {
                app: ExtensionAppId::new(app).map_err(|_| StoreError::InvalidTeamRule)?,
                digest: row.get(1)?,
                store_version: row.get(2)?,
            });
        }
        Ok(dropped)
    }

    pub fn forget_dropped(&mut self, dropped: &DroppedApproval) -> Result<(), StoreError> {
        self.connection.execute(
            "DELETE FROM team_approvals_dropped
             WHERE app_id = ?1 AND digest = ?2 AND store_version = ?3",
            params![dropped.app.as_str(), dropped.digest, dropped.store_version],
        )?;
        Ok(())
    }

    pub fn lowered_trust(&self) -> Result<Vec<LoweredTrust>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT app_id, install_id, package_version, trust_before, store_version
             FROM installed_trust_lowered ORDER BY app_id, store_version",
        )?;
        let mut rows = query.query([])?;
        let mut lowered = Vec::new();
        while let Some(row) = rows.next()? {
            let app: String = row.get(0)?;
            let before: String = row.get(3)?;
            lowered.push(LoweredTrust {
                app: ExtensionAppId::new(app).map_err(|_| StoreError::InvalidStoredAppId)?,
                install_id: row.get(1)?,
                package_version: row.get(2)?,
                before: trust_from_code(&before).ok_or(StoreError::InvalidTeamRule)?,
                store_version: row.get(4)?,
            });
        }
        Ok(lowered)
    }

    pub fn forget_lowered(&mut self, lowered: &LoweredTrust) -> Result<(), StoreError> {
        self.connection.execute(
            "DELETE FROM installed_trust_lowered WHERE app_id = ?1 AND store_version = ?2",
            params![lowered.app.as_str(), lowered.store_version],
        )?;
        Ok(())
    }

    pub fn renamed_permissions(&self) -> Result<Vec<RenamedPermissions>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT app_id, install_id, requested_before, requested_after,
                    turned_off_before, turned_off_after, store_version
             FROM installed_permissions_renamed ORDER BY app_id, store_version",
        )?;
        let mut rows = query.query([])?;
        let mut renamed = Vec::new();
        while let Some(row) = rows.next()? {
            let app: String = row.get(0)?;
            let names = |at: usize| -> Result<Vec<String>, StoreError> {
                serde_json::from_str(&row.get::<_, String>(at)?)
                    .map_err(|_| StoreError::StepOutOfOrder)
            };
            renamed.push(RenamedPermissions {
                app: ExtensionAppId::new(app).map_err(|_| StoreError::InvalidStoredAppId)?,
                install_id: row.get(1)?,
                requested: (names(2)?, names(3)?),
                turned_off: (names(4)?, names(5)?),
                store_version: row.get(6)?,
            });
        }
        Ok(renamed)
    }

    pub fn forget_renamed(&mut self, renamed: &RenamedPermissions) -> Result<(), StoreError> {
        self.connection.execute(
            "DELETE FROM installed_permissions_renamed WHERE app_id = ?1 AND store_version = ?2",
            params![renamed.app.as_str(), renamed.store_version],
        )?;
        Ok(())
    }

    pub fn begin_ending(&mut self, ending: &AppEnding) -> Result<(), StoreError> {
        let written = self.connection.execute(
            "INSERT INTO app_endings (app_id, operation_id, organization_id, principal_id,
                                      credential_id, audience_id, request_id, blocked_source)
             SELECT app_id, ?2, ?3, ?4, ?5, ?6, ?7, ?8 FROM installed_apps WHERE app_id = ?1
             ON CONFLICT(app_id) DO UPDATE SET
                 operation_id = excluded.operation_id,
                 organization_id = excluded.organization_id,
                 principal_id = excluded.principal_id,
                 credential_id = excluded.credential_id,
                 audience_id = excluded.audience_id,
                 request_id = excluded.request_id,
                 blocked_source = excluded.blocked_source
             WHERE removed = 0",
            params![
                ending.app.as_str(),
                ending.operation_id,
                ending.by.organization_id,
                ending.by.principal_id,
                ending.by.credential_id,
                ending.by.audience_id,
                ending.by.request_id,
                ending.blocked_source.as_ref().map(AppSource::as_str),
            ],
        )?;
        if written == 0 {
            return Err(StoreError::NotInstalled);
        }
        Ok(())
    }

    pub fn ending(&self, app: &ExtensionAppId) -> Result<Option<AppEnding>, StoreError> {
        self.connection
            .query_row(
                &format!("{ENDINGS} WHERE app_id = ?1"),
                [app.as_str()],
                |row| Ok(ending_of(row)),
            )
            .optional()?
            .transpose()
    }

    pub fn removals_unrecorded(&self) -> Result<Vec<AppEnding>, StoreError> {
        let mut query = self
            .connection
            .prepare(&format!("{ENDINGS} WHERE removed = 1 ORDER BY app_id"))?;
        let mut rows = query.query([])?;
        let mut endings = Vec::new();
        while let Some(row) = rows.next()? {
            endings.push(ending_of(row)?);
        }
        Ok(endings)
    }

    pub fn forget_ending(
        &mut self,
        app: &ExtensionAppId,
        operation_id: &str,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "DELETE FROM app_endings WHERE app_id = ?1 AND operation_id = ?2 AND removed = 1",
            params![app.as_str(), operation_id],
        )?;
        Ok(())
    }

    pub fn source_request(
        &self,
        by: &AppsRequester,
    ) -> Result<Option<HeldRequest<AppSource>>, StoreError> {
        let held: Option<(String, bool, String)> = self
            .connection
            .query_row(
                "SELECT source, blocked, state FROM team_source_requests
                 WHERE organization_id = ?1 AND principal_id = ?2 AND request_id = ?3",
                params![by.organization_id, by.principal_id, by.request_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        held.map(|(source, blocked, state)| {
            Ok(HeldRequest {
                ask: SourceAsk {
                    source: AppSource::new(source).map_err(|_| StoreError::InvalidTeamRule)?,
                    blocked,
                },
                state: match state.as_str() {
                    "unfinished" => RequestState::Unfinished,
                    "finished" => RequestState::Finished,
                    "replaced" => RequestState::Replaced,
                    _ => return Err(StoreError::InvalidTeamRule),
                },
            })
        })
        .transpose()
    }

    pub fn finish_source_request(&mut self, by: &AppsRequester) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE team_source_requests SET state = 'finished'
             WHERE organization_id = ?1 AND principal_id = ?2 AND request_id = ?3",
            params![by.organization_id, by.principal_id, by.request_id],
        )?;
        Ok(())
    }

    pub fn block_ended(&self, by: &AppsRequester) -> Result<Vec<String>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT app_id FROM team_block_ended
             WHERE organization_id = ?1 AND principal_id = ?2 AND request_id = ?3
             ORDER BY app_id",
        )?;
        let rows = query.query_map(
            params![by.organization_id, by.principal_id, by.request_id],
            |row| row.get(0),
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_blocked(
        &mut self,
        source: &AppSource,
        blocked: bool,
        by: &AppsRequester,
    ) -> Result<bool, StoreError> {
        let transaction = self.connection.transaction()?;
        let before = transaction
            .query_row(
                "SELECT 1 FROM team_blocked_sources WHERE source = ?1",
                [source.as_str()],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if blocked && !before {
            let held: i64 =
                transaction.query_row("SELECT count(*) FROM team_blocked_sources", [], |row| {
                    row.get(0)
                })?;
            if usize::try_from(held).map_or(true, |held| held >= MAX_BLOCKED_SOURCES) {
                return Err(StoreError::TeamRulesFull);
            }
            transaction.execute(
                "INSERT INTO team_blocked_sources (source) VALUES (?1)",
                [source.as_str()],
            )?;
        }
        if !blocked && before {
            transaction.execute(
                "DELETE FROM team_blocked_sources WHERE source = ?1",
                [source.as_str()],
            )?;
        }
        transaction.execute(
            "UPDATE team_source_requests SET state = 'replaced'
             WHERE source = ?1 AND blocked <> ?2 AND state = 'unfinished'",
            params![source.as_str(), blocked],
        )?;
        transaction.execute(
            "INSERT INTO team_source_requests
                 (organization_id, principal_id, request_id, source, blocked)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(organization_id, principal_id, request_id) DO NOTHING",
            params![
                by.organization_id,
                by.principal_id,
                by.request_id,
                source.as_str(),
                blocked
            ],
        )?;
        transaction.commit()?;
        Ok(before)
    }

    /// Remove the exact installed app and its assets in one transaction.
    ///
    /// # Errors
    ///
    /// Returns a typed missing-app outcome or a database failure.
    pub fn remove(&mut self, app: &ExtensionAppId) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        let app_id = app.as_str();
        transaction.execute(
            "DELETE FROM installed_app_mounts WHERE app_id = ?1",
            [app_id],
        )?;
        transaction.execute(
            "DELETE FROM installed_app_setup WHERE app_id = ?1",
            [app_id],
        )?;
        transaction.execute(
            "DELETE FROM installed_app_assets WHERE app_id = ?1",
            [app_id],
        )?;
        transaction.execute(
            "DELETE FROM installed_app_records WHERE app_id = ?1",
            [app_id],
        )?;
        transaction.execute(
            "DELETE FROM installed_app_shelves WHERE app_id = ?1",
            [app_id],
        )?;
        if transaction.execute("DELETE FROM installed_apps WHERE app_id = ?1", [app_id])? == 0 {
            return Err(StoreError::NotInstalled);
        }
        transaction.execute(
            "INSERT INTO team_block_ended (organization_id, principal_id, request_id, app_id)
             SELECT organization_id, principal_id, request_id, app_id FROM app_endings
             WHERE app_id = ?1 AND blocked_source IS NOT NULL
             ON CONFLICT DO NOTHING",
            [app_id],
        )?;
        transaction.execute(
            "UPDATE app_endings SET removed = 1 WHERE app_id = ?1",
            [app_id],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn manifest(&self, app: &ExtensionAppId) -> Result<Option<PackageManifest>, StoreError> {
        self.connection
            .query_row(
                "SELECT CASE WHEN length(manifest) <= ?2 THEN manifest END
                 FROM installed_apps WHERE app_id = ?1",
                params![app.as_str(), MAX_MANIFEST_BYTES as i64],
                |row| Ok(stored_manifest(row.get_ref(0)?, 0, app)),
            )
            .optional()?
            .transpose()
    }

    /// Load a package from one snapshot and rerun the headless verifier.
    ///
    /// Returns an empty result when the requested app has no installed record.
    ///
    /// # Errors
    ///
    /// Returns a typed database failure or a stored-package validation failure.
    pub fn load(&mut self, app: &ExtensionAppId) -> Result<Option<VerifiedPackage>, StoreError> {
        let transaction = self.connection.transaction()?;
        let app_id = app.as_str();
        let manifest = transaction
            .query_row(
                "SELECT CASE WHEN length(manifest) <= ?2 THEN manifest END
                 FROM installed_apps WHERE app_id = ?1",
                params![app_id, MAX_MANIFEST_BYTES as i64],
                |row| Ok(stored_manifest(row.get_ref(0)?, 0, app)),
            )
            .optional()?;
        let Some(manifest) = manifest.transpose()? else {
            return Ok(None);
        };
        // Validate metadata first, then fetch only from that same snapshot.
        validate_asset_metadata(
            &transaction,
            &manifest,
            "SELECT CASE WHEN octet_length(path) <= ?2 THEN path END, length(bytes)
             FROM installed_app_assets WHERE app_id = ?1 ORDER BY path",
            params![app_id, MAX_PATH_BYTES as i64],
        )?;
        let assets = {
            let mut query = transaction.prepare(
                "SELECT path, bytes FROM installed_app_assets WHERE app_id = ?1 ORDER BY path",
            )?;
            let rows = query.query_map([app_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<rusqlite::Result<BTreeMap<_, _>>>()?
        };
        transaction.commit()?;
        let package = manifest
            .verify_held(assets)
            .map_err(StoreError::InvalidPackage)?;
        Ok(Some(package))
    }
}

fn validate_asset_metadata(
    transaction: &Transaction<'_>,
    manifest: &PackageManifest,
    metadata: &str,
    keys: impl rusqlite::Params,
) -> Result<(), StoreError> {
    // For stored BLOB columns SQLite obtains length from the record header.
    // The query has no asset payload in its result columns.
    let mut query = transaction.prepare(metadata)?;
    let mut rows = query.query(keys)?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        if count == MAX_FILES {
            return Err(StoreError::InvalidPackage(PackageError::TooManyFiles));
        }
        let value = row.get_ref(0)?;
        if value == ValueRef::Null {
            return Err(StoreError::InvalidPackage(PackageError::InvalidPath));
        }
        let path = value
            .as_str()
            .map_err(|error| conversion(0, rusqlite::types::Type::Text, error))?;
        let length: i64 = row.get(1)?;
        let length = usize::try_from(length)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(1, length))?;
        manifest
            .check_held_asset_size(path, length)
            .map_err(StoreError::InvalidPackage)?;
        count += 1;
    }
    // The composite primary key keeps paths unique for this app.
    if count != manifest.asset_count() {
        return Err(StoreError::InvalidPackage(PackageError::MissingAsset));
    }
    Ok(())
}

fn validate_shape(connection: &Connection) -> Result<(), OpenError> {
    let mut query = connection.prepare(
        "SELECT sql FROM sqlite_schema
         WHERE name NOT GLOB 'sqlite_*'",
    )?;
    // The same definition owns creation and validation. SQLite stores each
    // CREATE statement without its terminating semicolon.
    let mut found = query
        .query_map([], |row| row.get::<_, Option<String>>(0))?
        .map(|sql| sql.map(|sql| sql.map(|sql| sql.replace("\r\n", "\n"))))
        .collect::<Result<Vec<_>, _>>()?;
    let schema = SCHEMA.replace("\r\n", "\n");
    let mut expected = schema
        .split(';')
        .map(str::trim)
        .filter(|statement| statement.starts_with("CREATE TABLE "))
        .map(|statement| Some(statement.to_owned()))
        .collect::<Vec<_>>();
    found.sort_unstable();
    expected.sort_unstable();
    if found == expected {
        return Ok(());
    }
    Err(OpenError::Damaged(
        match found.len().cmp(&expected.len()) {
            std::cmp::Ordering::Less => "installed app schema is incomplete",
            std::cmp::Ordering::Equal => "installed app schema does not match its definition",
            std::cmp::Ordering::Greater => "installed app schema has unexpected entries",
        }
        .into(),
    ))
}

fn stored_manifest(
    value: ValueRef<'_>,
    index: usize,
    app: &ExtensionAppId,
) -> Result<PackageManifest, StoreError> {
    if value == ValueRef::Null {
        return Err(StoreError::InvalidPackage(PackageError::ManifestTooLarge));
    }
    let bytes = value
        .as_blob()
        .map_err(|error| conversion(index, rusqlite::types::Type::Blob, error))?;
    let manifest = parse_manifest(bytes.to_vec()).map_err(StoreError::InvalidPackage)?;
    if manifest.app_id() != app {
        return Err(StoreError::AppIdentityMismatch);
    }
    Ok(manifest)
}

fn conversion(index: usize, kind: rusqlite::types::Type, error: FromSqlError) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(index, kind, Box::new(error))
}
