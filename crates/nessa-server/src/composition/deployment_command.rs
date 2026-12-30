use super::operator_secret::{
    record, refused, settle_owed, OperatorSecret, Owed, Settled, Written,
};
use crate::{core::RunError, env::DeploymentDatabase};
use nessa_aws_setup::infrastructure::GATEWAY_SETUP;
use nessa_deployment::application::{
    AdminError, AuditEvent, AuditSink, DeploymentAdministration, Initiator, SchemaVersion,
    DEPLOYMENT_BOAT_KEY_SET, DEPLOYMENT_RECREATED, DEPLOYMENT_SANDBOX_CA_IMPORTED,
};
use nessa_deployment::DeploymentId;
use nessa_gateway_host::cli::entrypoint::{DeploymentCommand, DEPLOYMENT_HELP};
use nessa_sandbox::application::SandboxSecrets;
use std::io::Write;

const AUDIT_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

fn line(version: &SchemaVersion) -> String {
    let found = version.found.unwrap_or(version.expected);
    let state = if version.matches() {
        format!("version {found}, ok")
    } else if version.conflicts() {
        format!("version {found}, this build needs {}", version.expected)
    } else {
        format!(
            "not made yet, the first start makes version {}",
            version.expected
        )
    };
    format!("{}.{}: {state}\n", version.schema, version.component)
}

pub(crate) fn report(deployment: &DeploymentId, versions: &[SchemaVersion]) -> String {
    let mut text = format!("deployment {}\n", deployment.as_str());
    for version in versions {
        text.push_str(&line(version));
    }
    text
}

pub(crate) async fn check(
    deployment: &DeploymentId,
    administration: &dyn DeploymentAdministration,
    out: &mut dyn Write,
) -> Result<(), RunError> {
    let versions = administration
        .schema_report()
        .await
        .map_err(|error| refused(&error))?;
    let _ = out.write_all(report(deployment, &versions).as_bytes());
    if versions.iter().any(SchemaVersion::conflicts) {
        return Err(refused(&AdminError::Mismatch(versions)));
    }
    Ok(())
}

pub(crate) async fn recreate(
    confirm: &str,
    administration: &dyn DeploymentAdministration,
    audit: &dyn AuditSink,
    initiator: Option<Initiator>,
    out: &mut dyn Write,
) -> Result<(), RunError> {
    let initiator = initiator.ok_or_else(|| {
        refused(&"this operating system account has no login name to record as the one who recreated the deployment")
    })?;
    let confirm =
        DeploymentId::new(confirm).map_err(|_| refused(&AdminError::NotThisDeployment))?;
    let recreated = administration
        .recreate(&confirm)
        .await
        .map_err(|error| refused(&error))?;
    let mut event = AuditEvent::new(DEPLOYMENT_RECREATED, initiator)
        .with("deployment", confirm.as_str())
        .with("cause", "nessa deployment recreate")
        .with("epoch", recreated.after.epoch.get().to_string())
        .with("store", recreated.after.store.to_string());
    if let Some(before) = recreated.before {
        event = event
            .with("epoch_before", before.epoch.get().to_string())
            .with("store_before", before.store.to_string());
    }
    let unwritten = |error: &dyn std::fmt::Display| {
        refused(&format!(
            "the deployment WAS recreated (epoch {}), but its audit record was not written: {error}",
            recreated.after.epoch.get()
        ))
    };
    match nessa_timer::clock::timeout(AUDIT_WAIT, audit.record(&event)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(unwritten(&error)),
        Err(_) => return Err(unwritten(&"the audit store did not answer in time")),
    }
    let _ = writeln!(
        out,
        "deployment {} was recreated: its records are gone and its next start begins a new store at a higher epoch",
        confirm.as_str()
    );
    Ok(())
}

const IMPORT_CAUSE: &str = "nessa deployment import-sandbox-ca";

pub(crate) struct RootImport<'a> {
    pub(crate) deployment: &'a DeploymentId,
    pub(crate) epoch: nessa_deployment::Epoch,
    pub(crate) cert: &'a str,
    pub(crate) key: &'a str,
    pub(crate) now: std::time::SystemTime,
    pub(crate) initiator: Option<Initiator>,
    pub(crate) if_absent: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SecretFile {
    Certificate,
    Key,
}

impl std::fmt::Display for SecretFile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Certificate => "certificate",
            Self::Key => "key",
        })
    }
}

pub(crate) trait SecretFiles: Send + Sync {
    fn read(&self, file: SecretFile, path: &str) -> Result<zeroize::Zeroizing<String>, String>;
}

struct DiskSecretFiles;

impl SecretFiles for DiskSecretFiles {
    fn read(&self, _: SecretFile, path: &str) -> Result<zeroize::Zeroizing<String>, String> {
        std::fs::read_to_string(path)
            .map(zeroize::Zeroizing::new)
            .map_err(|error| error.to_string())
    }
}

struct SandboxRoot;

impl OperatorSecret for SandboxRoot {
    type Set = nessa_sandbox::infrastructure::ImportedRoot;
    const NAME: &'static str = "sandbox root CA";
    const VERB: &'static str = "imported";
    const CAUSE: &'static str = IMPORT_CAUSE;
    const ACTION: &'static str = DEPLOYMENT_SANDBOX_CA_IMPORTED;

    fn stored(secrets: &dyn SandboxSecrets) -> Result<Owed<Self::Set>, String> {
        use nessa_sandbox::infrastructure::StoredRoot;
        Ok(
            match nessa_sandbox::infrastructure::stored_root(secrets)
                .map_err(|error| error.to_string())?
            {
                StoredRoot::Absent => Owed::Absent,
                StoredRoot::Recorded => Owed::Recorded,
                StoredRoot::Unrecorded(earlier) => Owed::Unrecorded(earlier),
                StoredRoot::Unreadable(why) => Owed::Unreadable(why),
            },
        )
    }

    fn written(set: &Self::Set) -> Written {
        Written {
            fingerprint: set.fingerprint.clone(),
            initiator: set.by.initiator.clone(),
            epoch: set.by.epoch,
            replaced: set.replaced.clone(),
        }
    }

    fn described(set: &Self::Set, event: AuditEvent) -> AuditEvent {
        event.with("not_after", set.not_after_secs.to_string())
    }

    fn recorded(secrets: &dyn SandboxSecrets, fingerprint: &str) -> Result<(), String> {
        nessa_sandbox::infrastructure::import_recorded(secrets, fingerprint)
            .map_err(|error| error.to_string())
    }
}

pub(crate) async fn import_root(
    import: RootImport<'_>,
    files: &dyn SecretFiles,
    secrets: &dyn nessa_sandbox::application::SandboxSecrets,
    audit: &dyn AuditSink,
    out: &mut dyn Write,
) -> Result<(), RunError> {
    if let Settled::Kept =
        settle_owed::<SandboxRoot>(import.deployment, import.if_absent, secrets, audit, out).await?
    {
        return Ok(());
    }
    let initiator = import.initiator.ok_or_else(|| {
        refused(&"this operating system account has no login name to record as the one who imported the sandbox root CA; nothing was changed")
    })?;
    let read = |file: SecretFile, path: &str| {
        files.read(file, path).map_err(|error| {
            refused(&format!(
                "the {file} file {path} was not read: {error}; nothing was changed"
            ))
        })
    };
    let cert_pem = read(SecretFile::Certificate, import.cert)?;
    let key_pem = read(SecretFile::Key, import.key)?;
    let previous_cert_pem = secrets
        .read(&nessa_sandbox::application::sandbox_root_ca())
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| {
            value
                .get("certPem")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        });
    let imported = nessa_sandbox::infrastructure::import_root(
        secrets,
        &cert_pem,
        &key_pem,
        import.now,
        &nessa_sandbox::infrastructure::ImportedBy {
            initiator: initiator.as_str().to_owned(),
            epoch: import.epoch.get(),
        },
    )
    .map_err(|error| refused(&format!("{error}; nothing was changed")))?;
    record::<SandboxRoot>(import.deployment, &imported, secrets, audit).await?;
    if let (Some(replaced), Some(previous_cert_pem)) = (&imported.replaced, previous_cert_pem) {
        if *replaced != imported.fingerprint {
            super::egress::record_retiring_root(secrets, &previous_cert_pem, import.now);
        }
    }
    let _ = writeln!(
        out,
        "the sandbox root CA {} was imported for deployment {}{}",
        imported.fingerprint,
        import.deployment.as_str(),
        match &imported.replaced {
            Some(replaced) if *replaced != imported.fingerprint => format!(
                "; it replaces {replaced}, whose sandbox certificates stay valid for at most a day"
            ),
            _ => String::new(),
        }
    );
    Ok(())
}

async fn under_lease(
    what: &str,
    work: impl AsyncFnOnce(
        &DeploymentId,
        nessa_deployment::Epoch,
        &dyn SandboxSecrets,
        &dyn AuditSink,
    ) -> Result<(), RunError>,
) -> Result<(), RunError> {
    let config = crate::env::Environment::from_system()?;
    let shared = config.shared_deployment().ok_or_else(|| {
        refused(&"this gateway has no shared deployment (NESSA_DEPLOYMENT_DATABASE_URL is not set)")
    })?;
    let database = DeploymentDatabase {
        database_url: shared.database_url.clone(),
        deployment: shared.deployment.clone(),
    };
    let leader = super::leader::lead_now(&config).await?;
    let done = async {
        let secrets = super::stores::secrets::DeploymentSecrets::compose(&config, &leader)
            .await?
            .ok_or_else(|| refused(&"the secrets store is not open"))?;
        work(
            &shared.deployment,
            leader.epoch(),
            secrets.sandbox_secrets().as_ref(),
            &SharedAudit(&database),
        )
        .await
    }
    .await;
    let released = leader.release().await;
    match (done, released) {
        (Ok(()), Err(error)) => Err(refused(&format!(
            "the {what} is stored, but the deployment's lease was not released: {error}. Wait for the lease to run out before you start its replicas"
        ))),
        (done, _) => done,
    }
}

fn operator() -> Option<Initiator> {
    super::account_name::login().and_then(|login| Initiator::operator(&login))
}

async fn import(
    cert: &str,
    key: &str,
    if_absent: bool,
    out: &mut dyn Write,
) -> Result<(), RunError> {
    under_lease(
        "sandbox root CA",
        async |deployment, epoch, secrets, audit| {
            import_root(
                RootImport {
                    deployment,
                    epoch,
                    cert,
                    key,
                    now: nessa_timer::clock::wall_now(),
                    initiator: operator(),
                    if_absent,
                },
                &DiskSecretFiles,
                secrets,
                audit,
                out,
            )
            .await
        },
    )
    .await
}

const BOAT_KEY_CAUSE: &str = "nessa deployment set-boat-key";

struct BoatKey;

impl OperatorSecret for BoatKey {
    type Set = nessa_sandbox::infrastructure::SetKey;
    const NAME: &'static str = "Boat API key";
    const VERB: &'static str = "set";
    const CAUSE: &'static str = BOAT_KEY_CAUSE;
    const ACTION: &'static str = DEPLOYMENT_BOAT_KEY_SET;

    fn stored(secrets: &dyn SandboxSecrets) -> Result<Owed<Self::Set>, String> {
        use nessa_sandbox::infrastructure::StoredKey;
        Ok(
            match nessa_sandbox::infrastructure::stored_boat_key(secrets)
                .map_err(|error| error.to_string())?
            {
                StoredKey::Absent => Owed::Absent,
                StoredKey::Recorded => Owed::Recorded,
                StoredKey::Unrecorded(earlier) => Owed::Unrecorded(earlier),
                StoredKey::Unreadable(why) => Owed::Unreadable(why),
            },
        )
    }

    fn written(set: &Self::Set) -> Written {
        Written {
            fingerprint: set.fingerprint.clone(),
            initiator: set.by.initiator.clone(),
            epoch: set.by.epoch,
            replaced: set.replaced.clone(),
        }
    }

    fn described(_: &Self::Set, event: AuditEvent) -> AuditEvent {
        event
    }

    fn recorded(secrets: &dyn SandboxSecrets, fingerprint: &str) -> Result<(), String> {
        nessa_sandbox::infrastructure::boat_key_recorded(secrets, fingerprint)
            .map_err(|error| error.to_string())
    }
}

pub(crate) struct KeySetting<'a> {
    pub(crate) deployment: &'a DeploymentId,
    pub(crate) epoch: nessa_deployment::Epoch,
    pub(crate) key_file: &'a str,
    pub(crate) initiator: Option<Initiator>,
    pub(crate) if_absent: bool,
}

pub(crate) async fn set_boat_key(
    setting: KeySetting<'_>,
    files: &dyn SecretFiles,
    secrets: &dyn SandboxSecrets,
    audit: &dyn AuditSink,
    out: &mut dyn Write,
) -> Result<(), RunError> {
    if let Settled::Kept =
        settle_owed::<BoatKey>(setting.deployment, setting.if_absent, secrets, audit, out).await?
    {
        return Ok(());
    }
    let initiator = setting.initiator.ok_or_else(|| {
        refused(&"this operating system account has no login name to record as the one who set the Boat API key; nothing was changed")
    })?;
    let key = files
        .read(SecretFile::Key, setting.key_file)
        .map_err(|error| {
            refused(&format!(
                "the key file {} was not read: {error}; nothing was changed",
                setting.key_file
            ))
        })?;
    let set = nessa_sandbox::infrastructure::set_boat_key(
        secrets,
        &key,
        &nessa_sandbox::infrastructure::ImportedBy {
            initiator: initiator.as_str().to_owned(),
            epoch: setting.epoch.get(),
        },
    )
    .map_err(|error| refused(&format!("{error}; nothing was changed")))?;
    drop(key);
    record::<BoatKey>(setting.deployment, &set, secrets, audit).await?;
    let _ = writeln!(
        out,
        "the Boat API key {} was set for deployment {}{}",
        set.fingerprint,
        setting.deployment.as_str(),
        match &set.replaced {
            Some(replaced) => format!("; it replaces {replaced}"),
            None => String::new(),
        }
    );
    Ok(())
}

async fn set_key(key_file: &str, if_absent: bool, out: &mut dyn Write) -> Result<(), RunError> {
    under_lease("Boat API key", async |deployment, epoch, secrets, audit| {
        set_boat_key(
            KeySetting {
                deployment,
                epoch,
                key_file,
                initiator: operator(),
                if_absent,
            },
            &DiskSecretFiles,
            secrets,
            audit,
            out,
        )
        .await
    })
    .await
}

struct SharedAudit<'a>(&'a nessa_gateway_host::env::DeploymentDatabase);

#[async_trait::async_trait]
impl AuditSink for SharedAudit<'_> {
    async fn record(&self, event: &AuditEvent) -> std::io::Result<()> {
        super::leader::audit(self.0)
            .await
            .map_err(std::io::Error::other)?
            .record(event)
            .await
    }
}

struct StoredSessions(super::leader::OpenedStore);

#[async_trait::async_trait]
impl super::deployment_restore::RestoredSessions for StoredSessions {
    async fn end_all(&self) -> Result<usize, String> {
        use nessa_auth::application::ports::Clock;
        use nessa_browser_session_store::PersistentSessions;
        use nessa_browser_sessions::domain::value_objects::RemovalReason;
        let now = super::local_auth::SystemClock.unix_seconds();
        let sessions = PersistentSessions::open(self.0.store.clone(), now)
            .map_err(|error| format!("{}: {error:?}", self.0.place.display()))?;
        sessions
            .remove_all(now, RemovalReason::Restored)
            .await
            .map_err(|error| format!("{error:?}"))
    }
}

async fn restore(source_url: String, confirm: &str, out: &mut dyn Write) -> Result<(), RunError> {
    let config = crate::env::Environment::from_system()?;
    let shared = config.shared_deployment().ok_or_else(|| {
        refused(&"this gateway has no shared deployment (NESSA_DEPLOYMENT_DATABASE_URL is not set)")
    })?;
    let database = DeploymentDatabase {
        database_url: shared.database_url.clone(),
        deployment: shared.deployment.clone(),
    };
    let initiator = super::account_name::login().and_then(|login| Initiator::operator(&login));
    let initiator = Some(super::deployment_restore::admitted(
        &shared.deployment,
        confirm,
        initiator,
    )?);
    let administration = super::leader::administration(&database)?;
    let leader = super::leader::lead_now(&config).await?;
    let leading = leader.leading();
    let done = async {
        let secrets = super::stores::secrets::DeploymentSecrets::compose(&config, &leader).await?;
        let sandboxes = super::sandboxes::provider(&config, secrets.as_ref())?;
        let sessions = leader
            .sql(&super::leader::BROWSER_SESSIONS)
            .map(StoredSessions)
            .ok_or_else(|| refused(&"the browser session store is not open"))?;
        super::deployment_restore::run(
            super::deployment_restore::Restore {
                deployment: &shared.deployment,
                confirm,
                grant: leader.grant(),
                source: nessa_deployment::application::RestoreSource {
                    database_url: source_url,
                },
                sandboxes: sandboxes.as_deref(),
                administration: &administration,
                sessions: &sessions,
                audit: &SharedAudit(&database),
                initiator,
                timing: super::deployment_restore::DestroyTiming::default(),
                leading: &leading,
            },
            out,
        )
        .await
    }
    .await;
    let released = leader.release().await;
    match (done, released) {
        (Ok(()), Err(error)) => Err(refused(&format!(
            "the deployment WAS restored, but its lease was not released: {error}. Wait for the lease to run out before you start its replicas"
        ))),
        (done, _) => done,
    }
}

pub(super) async fn execute(command: DeploymentCommand) -> Result<(), RunError> {
    let mut out = std::io::stdout();
    if command == DeploymentCommand::Help {
        let _ = out.write_all(DEPLOYMENT_HELP.as_bytes());
        return Ok(());
    }
    if command == DeploymentCommand::AwsGatewaySetup {
        return out
            .write_all(GATEWAY_SETUP.as_bytes())
            .and_then(|()| out.flush())
            .map_err(|error| refused(&error));
    }
    if let DeploymentCommand::AdoptRestore {
        source_url,
        confirm,
    } = command
    {
        return restore(source_url, &confirm, &mut out).await;
    }
    if let DeploymentCommand::ImportSandboxCa {
        cert,
        key,
        if_absent,
    } = &command
    {
        return import(cert, key, *if_absent, &mut out).await;
    }
    if let DeploymentCommand::SetBoatKey {
        key_file,
        if_absent,
    } = &command
    {
        return set_key(key_file, *if_absent, &mut out).await;
    }
    let shared = DeploymentDatabase::from_system()?.ok_or_else(|| {
        refused(&"this gateway has no shared deployment (NESSA_DEPLOYMENT_DATABASE_URL is not set)")
    })?;
    let shared = &shared;
    let administration = super::leader::administration(shared)?;
    match command {
        DeploymentCommand::Help
        | DeploymentCommand::AwsGatewaySetup
        | DeploymentCommand::AdoptRestore { .. }
        | DeploymentCommand::ImportSandboxCa { .. }
        | DeploymentCommand::SetBoatKey { .. } => Ok(()),
        DeploymentCommand::Check => check(&shared.deployment, &administration, &mut out).await,
        DeploymentCommand::Recreate { confirm } => {
            recreate(
                &confirm,
                &administration,
                &SharedAudit(shared),
                operator(),
                &mut out,
            )
            .await
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/deployment_command.rs"]
mod tests;
