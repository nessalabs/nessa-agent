use std::{collections::BTreeMap, path::Path};

use nessa_apps_core::generation::Generation;
use nessa_apps_core::setup::SetupStep;
use nessa_apps_core::update::VersionTrust;
use nessa_local_database::{
    rusqlite::{
        self, params,
        types::{FromSqlError, ValueRef},
        Connection, OptionalExtension, Transaction,
    },
    OpenError, Schema, Upgrade,
};
use nessa_types::app_identity::{ExtensionAppId, MAX_EXTENSION_APP_ID_BYTES};

use crate::{
    parse_manifest, PackageError, PackageManifest, VerifiedPackage, MAX_FILES, MAX_MANIFEST_BYTES,
    MAX_PATH_BYTES,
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
    step INTEGER NOT NULL CHECK (step BETWEEN 1 AND 4),
    generation INTEGER NOT NULL CHECK (generation >= 0),
    trust TEXT NOT NULL CHECK (trust IN ('nessa', 'team', 'local')),
    project_id TEXT,
    conversation_id TEXT,
    turned_off TEXT NOT NULL DEFAULT '[]'
) STRICT;

PRAGMA user_version = 3;",
    ),
];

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
    /// A setup step was recorded out of order, or for a blocked trust.
    StepOutOfOrder,
    /// The install generation cannot move any further.
    GenerationExhausted,
    /// The store holds an invalid installed app identity.
    InvalidStoredAppId,
    /// The stored manifest and asset bytes failed package validation.
    InvalidPackage(PackageError),
    /// The stored manifest describes a different app than the lookup key.
    AppIdentityMismatch,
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

    pub fn mounted_sidebar(&self) -> bool {
        self.mounted_sidebar
    }
}

/// Where one installed app's setup stands, and its install generation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppSetup {
    pub install_id: String,
    pub step: SetupStep,
    pub generation: Generation,
    pub trust: VersionTrust,
    pub project_id: Option<String>,
    pub conversation_id: Option<String>,
    /// The permissions the person turned off after setup, by name.
    pub turned_off: Vec<String>,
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
    connection: Connection,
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
        let connection = nessa_local_database::open(path, &schema).map_err(StoreError::Open)?;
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
        self.install_with(package, VersionTrust::Local, &install_id)
    }

    /// Install as [`Self::install`] does, recording the setup's first step
    /// and the version's trust in the same transaction.
    ///
    /// # Errors
    ///
    /// Refuses a blocked version or an existing app identity, or returns the
    /// database failure.
    pub fn install_with(
        &mut self,
        package: &VerifiedPackage,
        trust: VersionTrust,
        install_id: &str,
    ) -> Result<(), StoreError> {
        let Some(trust) = trust_code(trust) else {
            return Err(StoreError::StepOutOfOrder);
        };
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
            "INSERT INTO installed_app_setup (app_id, install_id, step, generation, trust)
             VALUES (?1, ?2, ?3, 0, ?4)",
            params![app_id, install_id, SetupStep::Row.code(), trust],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Where `app`'s setup stands, or nothing when it is not installed.
    ///
    /// # Errors
    ///
    /// Returns the database failure or a damaged row.
    pub fn setup(&self, app: &ExtensionAppId) -> Result<Option<AppSetup>, StoreError> {
        let row = self
            .connection
            .query_row(
                "SELECT step, generation, trust, project_id, conversation_id, install_id,
                        turned_off
                 FROM installed_app_setup WHERE app_id = ?1",
                [app.as_str()],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, Option<String>>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((step, generation, trust, project_id, conversation_id, install_id, turned_off)) =
            row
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
        Ok(Some(AppSetup {
            turned_off,
            install_id,
            step,
            generation,
            trust,
            project_id,
            conversation_id,
        }))
    }

    /// Record that `app`'s setup reached `step`, with the project or the
    /// conversation that step made. A step is recorded only once, in order:
    /// recording the step already recorded with the same ids is a no-op.
    ///
    /// # Errors
    ///
    /// Refuses a step out of order, a missing app, or returns the database
    /// failure.
    pub fn record_step(
        &mut self,
        app: &ExtensionAppId,
        step: SetupStep,
        made: Option<&str>,
    ) -> Result<AppSetup, StoreError> {
        let transaction = self.connection.transaction()?;
        let current: Option<i64> = transaction
            .query_row(
                "SELECT step FROM installed_app_setup WHERE app_id = ?1",
                [app.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        let Some(current) = current else {
            return Err(StoreError::NotInstalled);
        };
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
            SetupStep::Own => transaction.execute(
                "UPDATE installed_app_setup SET step = ?2,
                     conversation_id = COALESCE(conversation_id, ?3) WHERE app_id = ?1",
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

    /// Turn `permission` off, or back on, for `app`, and move its install
    /// generation on in the same transaction: the credential issued under
    /// the old generation is revoked by the caller before the next is
    /// issued.
    ///
    /// # Errors
    ///
    /// Refuses a missing app or an exhausted generation, or returns the
    /// database failure.
    pub fn set_permission(
        &mut self,
        app: &ExtensionAppId,
        permission: &str,
        on: bool,
    ) -> Result<AppSetup, StoreError> {
        let Some(setup) = self.setup(app)? else {
            return Err(StoreError::NotInstalled);
        };
        let mut turned_off: Vec<String> = setup
            .turned_off
            .into_iter()
            .filter(|name| name != permission)
            .collect();
        if !on {
            turned_off.push(permission.to_owned());
            turned_off.sort();
        }
        let next = setup
            .generation
            .next()
            .ok_or(StoreError::GenerationExhausted)?;
        let stored = i64::try_from(next.get()).map_err(|_| StoreError::GenerationExhausted)?;
        let text = serde_json::to_string(&turned_off).map_err(|_| StoreError::StepOutOfOrder)?;
        self.connection.execute(
            "UPDATE installed_app_setup SET turned_off = ?2, generation = ?3 WHERE app_id = ?1",
            params![app.as_str(), text, stored],
        )?;
        self.setup(app)?.ok_or(StoreError::NotInstalled)
    }

    /// Move `app`'s install generation on by one, as a permission change or
    /// an approved update does.
    ///
    /// # Errors
    ///
    /// Refuses a missing app or an exhausted generation, or returns the
    /// database failure.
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
            installed.push(InstalledApp {
                app_id,
                package_version: manifest.package_version().to_owned(),
                mounted_sidebar: sidebar != 0,
            });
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
        Ok(InstalledApp {
            app_id: app.clone(),
            package_version: manifest.package_version().to_owned(),
            mounted_sidebar: sidebar,
        })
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
        if transaction.execute("DELETE FROM installed_apps WHERE app_id = ?1", [app_id])? == 0 {
            return Err(StoreError::NotInstalled);
        }
        transaction.commit()?;
        Ok(())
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
        validate_asset_metadata(&transaction, &manifest)?;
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
) -> Result<(), StoreError> {
    // For stored BLOB columns SQLite obtains length from the record header.
    // The query has no asset payload in its result columns.
    let mut query = transaction.prepare(
        "SELECT CASE WHEN octet_length(path) <= ?2 THEN path END, length(bytes)
         FROM installed_app_assets WHERE app_id = ?1 ORDER BY path",
    )?;
    let mut rows = query.query(params![manifest.app_id().as_str(), MAX_PATH_BYTES as i64])?;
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
         WHERE name NOT GLOB 'sqlite_*'
         ORDER BY sql",
    )?;
    let mut rows = query.query([])?;
    // The same definition owns creation and validation. SQLite stores each
    // CREATE statement without its terminating semicolon.
    let mut expected = SCHEMA
        .split(';')
        .map(str::trim)
        .filter(|statement| statement.starts_with("CREATE TABLE "))
        .collect::<Vec<_>>();
    expected.sort_unstable();
    for definition in expected {
        let Some(row) = rows.next()? else {
            return Err(OpenError::Damaged(
                "installed app schema is incomplete".into(),
            ));
        };
        let found: Option<String> = row.get(0)?;
        if found.as_deref() != Some(definition) {
            return Err(OpenError::Damaged(
                "installed app schema does not match its definition".into(),
            ));
        }
    }
    if rows.next()?.is_some() {
        return Err(OpenError::Damaged(
            "installed app schema has unexpected entries".into(),
        ));
    }
    Ok(())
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
