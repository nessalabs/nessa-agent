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
mod tests {
    use super::{check, recreate};
    use nessa_deployment::application::DeploymentLease;
    use nessa_deployment::application::{Initiator, DEPLOYMENT_RECREATED};
    use nessa_deployment::infrastructure::{MemoryAudit, MemoryDeployment, MemoryLease};
    use nessa_deployment::{DeploymentId, Epoch, Fenced, SlotId};
    use std::{sync::Arc, time::Duration};

    fn operator() -> Option<Initiator> {
        Initiator::operator("dana")
    }

    fn cell() -> (DeploymentId, MemoryDeployment) {
        let id = DeploymentId::new("acme").unwrap();
        let lease = Arc::new(MemoryLease::new(Duration::from_secs(60)));
        (id.clone(), MemoryDeployment::new(id, lease, &["records"]))
    }

    #[tokio::test]
    async fn spec_dadm_002_check_lists_every_part_and_writes_nothing() {
        let (id, cell) = cell();
        assert_eq!(cell.write("records", Epoch::FIRST, "kept"), Fenced::Holds);
        let mut out = Vec::new();
        check(&id, &cell, &mut out).await.unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "deployment acme\nrecords.memory_store: version 1, ok\n"
        );
        assert_eq!(cell.rows("records"), ["kept"]);
    }

    #[tokio::test]
    async fn spec_dadm_003_recreate_needs_this_deployments_id_and_a_free_lease() {
        let (_, cell) = cell();
        cell.write("records", Epoch::FIRST, "kept");
        let mut out = Vec::new();
        let audit = MemoryAudit::default();
        for other in ["globex", "not an id"] {
            let refused = recreate(other, &cell, &audit, operator(), &mut out)
                .await
                .unwrap_err();
            assert!(
                refused.to_string().contains("another deployment"),
                "{refused}"
            );
        }
        let replica = cell.lease().join(&SlotId::new("a").unwrap()).await.unwrap();
        let grant = cell.lease().acquire(&replica).await.unwrap().unwrap();
        let held = recreate("acme", &cell, &audit, operator(), &mut out)
            .await
            .unwrap_err();
        assert!(held.to_string().contains("still holds"), "{held}");
        assert_eq!(cell.rows("records"), ["kept"]);
        assert!(out.is_empty());

        cell.lease().release(&grant).await.unwrap();
        let nameless = recreate("acme", &cell, &audit, None, &mut out)
            .await
            .unwrap_err();
        assert!(nameless.to_string().contains("no login name"), "{nameless}");
        assert_eq!(cell.rows("records"), ["kept"]);
        assert!(Initiator::operator(" \n").is_none());
        recreate("acme", &cell, &audit, operator(), &mut out)
            .await
            .unwrap();
        assert!(cell.rows("records").is_empty());
        assert!(String::from_utf8(out)
            .unwrap()
            .starts_with("deployment acme was recreated"));
        let events = audit.events();
        assert_eq!(
            events.len(),
            1,
            "only the recreate that happened is recorded"
        );
        assert_eq!(events[0].kind, DEPLOYMENT_RECREATED);
        assert_eq!(events[0].initiator.as_str(), "operator:dana");
        let term = cell.lease().term().unwrap();
        assert_eq!(
            events[0].fields,
            [
                ("deployment", "acme".to_owned()),
                ("cause", "nessa deployment recreate".to_owned()),
                ("epoch", term.epoch.get().to_string()),
                ("store", term.store.to_string()),
                ("epoch_before", grant.epoch.get().to_string()),
                ("store_before", grant.store.to_string()),
            ]
        );
    }

    struct Refusing;

    #[async_trait::async_trait]
    impl nessa_deployment::application::AuditSink for Refusing {
        async fn record(
            &self,
            _: &nessa_deployment::application::AuditEvent,
        ) -> std::io::Result<()> {
            Err(std::io::Error::other("the audit store is down"))
        }
    }

    struct Silent;

    #[async_trait::async_trait]
    impl nessa_deployment::application::AuditSink for Silent {
        async fn record(
            &self,
            _: &nessa_deployment::application::AuditEvent,
        ) -> std::io::Result<()> {
            std::future::pending().await
        }
    }

    #[tokio::test(start_paused = true)]
    async fn spec_dadm_005_an_audit_that_fails_or_stalls_fails_the_command_and_says_the_recreate_happened(
    ) {
        for sink in [
            &Refusing as &dyn nessa_deployment::application::AuditSink,
            &Silent,
        ] {
            let (_, cell) = cell();
            cell.write("records", Epoch::FIRST, "kept");
            let mut out = Vec::new();
            let failed = recreate("acme", &cell, sink, operator(), &mut out)
                .await
                .unwrap_err()
                .to_string();
            assert!(failed.contains("WAS recreated"), "{failed}");
            assert!(failed.contains("audit record was not written"), "{failed}");
            assert!(
                cell.rows("records").is_empty(),
                "the recreate still happened"
            );
            assert!(
                out.is_empty(),
                "no success is reported without its audit record"
            );
        }
    }

    fn root() -> (String, String) {
        let made = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
        nessa_sandbox::infrastructure::write_test_root(&made).unwrap();
        let held = nessa_sandbox::application::SandboxSecrets::read(
            &made,
            &nessa_sandbox::application::sandbox_root_ca(),
        )
        .unwrap()
        .unwrap();
        let material: serde_json::Value = serde_json::from_slice(&held).unwrap();
        (
            material["certPem"].as_str().unwrap().to_owned(),
            material["keyPem"].as_str().unwrap().to_owned(),
        )
    }

    const CERT: &str = "/run/root.pem";
    const KEY: &str = "/run/root.key";

    fn importing(deployment: &DeploymentId, initiator: Option<Initiator>) -> super::RootImport<'_> {
        super::RootImport {
            deployment,
            epoch: Epoch::new(7).unwrap(),
            cert: CERT,
            key: KEY,
            now: std::time::SystemTime::now(),
            initiator,
            if_absent: false,
        }
    }

    struct Held(Vec<(super::SecretFile, &'static str, Result<String, String>)>);

    impl Held {
        fn pair(pair: &(String, String)) -> Self {
            Self(vec![
                (super::SecretFile::Certificate, CERT, Ok(pair.0.clone())),
                (super::SecretFile::Key, KEY, Ok(pair.1.clone())),
            ])
        }
    }

    impl super::SecretFiles for Held {
        fn read(
            &self,
            file: super::SecretFile,
            path: &str,
        ) -> Result<zeroize::Zeroizing<String>, String> {
            self.0
                .iter()
                .find(|(kind, at, _)| *kind == file && *at == path)
                .map_or(Err("no such file".to_owned()), |(_, _, held)| held.clone())
                .map(zeroize::Zeroizing::new)
        }
    }

    fn held(secrets: &nessa_sandbox::infrastructure::MemorySandboxSecrets) -> Option<String> {
        nessa_sandbox::application::SandboxSecrets::read(
            secrets,
            &nessa_sandbox::application::sandbox_root_ca(),
        )
        .unwrap()
        .map(|held| String::from_utf8_lossy(&held).into_owned())
    }

    #[tokio::test]
    async fn spec_srca_005_an_import_if_absent_stores_the_first_root_and_keeps_it_afterwards() {
        let deployment = DeploymentId::new("acme").unwrap();
        let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
        let audit = MemoryAudit::default();
        let (first, second) = (root(), root());
        let mut out = Vec::new();
        for pair in [&first, &second] {
            super::import_root(
                super::RootImport {
                    if_absent: true,
                    ..importing(&deployment, operator())
                },
                &Held::pair(pair),
                &secrets,
                &audit,
                &mut out,
            )
            .await
            .unwrap();
        }
        assert_eq!(audit.events().len(), 1, "the second run recorded nothing");
        assert!(held(&secrets)
            .unwrap()
            .contains(first.1.lines().nth(1).unwrap()));
        assert!(!held(&secrets)
            .unwrap()
            .contains(second.1.lines().nth(1).unwrap()));
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("already stored"), "{said}");
        assert!(!held(&secrets).unwrap().contains("unrecorded"));
        let mut out = Vec::new();
        super::import_root(
            super::RootImport {
                if_absent: true,
                ..importing(&deployment, None)
            },
            &Held(Vec::new()),
            &secrets,
            &audit,
            &mut out,
        )
        .await
        .expect("a stored root is kept without an operator or files");
        assert_eq!(audit.events().len(), 1);
    }

    struct Unread;

    impl nessa_sandbox::application::SandboxSecrets for Unread {
        fn read(
            &self,
            _: &nessa_sandbox::domain::SecretRef,
        ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, nessa_sandbox::application::SecretError>
        {
            Err(nessa_sandbox::application::SecretError(
                "the key service did not answer".to_owned(),
            ))
        }

        fn write(
            &self,
            _: &nessa_sandbox::domain::SecretRef,
            _: &[u8],
        ) -> Result<(), nessa_sandbox::application::SecretError> {
            panic!("a root that could not be read is never written over")
        }

        fn delete(
            &self,
            _: &nessa_sandbox::domain::SecretRef,
        ) -> Result<(), nessa_sandbox::application::SecretError> {
            panic!("a root that could not be read is never deleted")
        }
    }

    #[tokio::test]
    async fn spec_srca_005_a_stored_root_that_cannot_be_read_is_not_written_over() {
        let deployment = DeploymentId::new("acme").unwrap();
        let audit = MemoryAudit::default();
        let pair = root();
        let mut out = Vec::new();
        let refused = super::import_root(
            super::RootImport {
                if_absent: true,
                ..importing(&deployment, operator())
            },
            &Held::pair(&pair),
            &Unread,
            &audit,
            &mut out,
        )
        .await
        .expect_err("refused");
        let refused = format!("{refused:?}");
        assert!(refused.contains("nothing was changed"), "{refused}");
        assert!(audit.events().is_empty());
        assert!(out.is_empty());
    }

    #[tokio::test]
    async fn spec_srca_003_an_import_records_who_ran_it_which_root_and_which_it_replaced() {
        let deployment = DeploymentId::new("acme").unwrap();
        let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
        let audit = MemoryAudit::default();
        let (first, second) = (root(), root());
        let mut out = Vec::new();
        for pair in [&first, &second] {
            super::import_root(
                importing(&deployment, operator()),
                &Held::pair(pair),
                &secrets,
                &audit,
                &mut out,
            )
            .await
            .unwrap();
        }
        let events = audit.events();
        assert_eq!(events.len(), 2);
        let field = |event: &nessa_deployment::application::AuditEvent, name: &str| {
            event
                .fields
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.clone())
        };
        for event in &events {
            assert_eq!(
                event.kind,
                nessa_deployment::application::DEPLOYMENT_SANDBOX_CA_IMPORTED
            );
            assert_eq!(event.initiator.as_str(), "operator:dana");
            assert_eq!(field(event, "deployment").as_deref(), Some("acme"));
            assert_eq!(field(event, "epoch").as_deref(), Some("7"));
            assert_eq!(
                field(event, "cause").as_deref(),
                Some("nessa deployment import-sandbox-ca")
            );
            assert!(!event
                .fields
                .iter()
                .any(|(_, value)| value.contains("PRIVATE KEY")));
        }
        assert_eq!(field(&events[0], "replaced"), None);
        assert_eq!(
            field(&events[1], "replaced"),
            field(&events[0], "fingerprint")
        );
        assert!(held(&secrets)
            .unwrap()
            .contains(second.1.lines().nth(1).unwrap()));
        let said = String::from_utf8(out).unwrap();
        assert!(!said.contains("PRIVATE KEY"), "{said}");
        assert!(
            said.contains(&field(&events[1], "fingerprint").unwrap()),
            "{said}"
        );
    }

    #[tokio::test]
    async fn spec_srca_003_an_import_with_no_one_to_name_an_unread_file_or_a_bad_root_writes_nothing(
    ) {
        let deployment = DeploymentId::new("acme").unwrap();
        let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
        let audit = MemoryAudit::default();
        let pair = root();
        let mismatched = (pair.0.clone(), root().1);
        let mut out = Vec::new();
        let unreadable = Held(vec![
            (super::SecretFile::Certificate, CERT, Ok(pair.0.clone())),
            (
                super::SecretFile::Key,
                KEY,
                Err("permission denied".to_owned()),
            ),
        ]);
        let absent = Held(vec![(super::SecretFile::Key, KEY, Ok(pair.1.clone()))]);
        for (initiator, files, said) in [
            (None, Held::pair(&pair), "no login name"),
            (
                operator(),
                Held::pair(&mismatched),
                "not the certificate's key",
            ),
            (
                operator(),
                unreadable,
                "the key file /run/root.key was not read: permission denied",
            ),
            (
                operator(),
                absent,
                "the certificate file /run/root.pem was not read: no such file",
            ),
        ] {
            let refused = super::import_root(
                importing(&deployment, initiator),
                &files,
                &secrets,
                &audit,
                &mut out,
            )
            .await
            .unwrap_err()
            .to_string();
            assert!(refused.contains("nothing was changed"), "{refused}");
            assert!(refused.contains(said), "{refused}");
        }
        assert_eq!(held(&secrets), None);
        assert!(audit.events().is_empty());
        assert!(out.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn spec_srca_006_an_import_whose_record_failed_is_recorded_by_the_next_run_before_it_succeeds(
    ) {
        let deployment = DeploymentId::new("acme").unwrap();
        let (first, second) = (root(), root());
        for (again_if_absent, kept) in [(true, &first), (false, &second)] {
            let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
            let mut out = Vec::new();
            super::import_root(
                importing(&deployment, operator()),
                &Held::pair(&first),
                &secrets,
                &Refusing,
                &mut out,
            )
            .await
            .expect_err("the record was refused");
            let still = super::import_root(
                super::RootImport {
                    if_absent: again_if_absent,
                    epoch: Epoch::new(9).unwrap(),
                    ..importing(&deployment, Initiator::operator("erin"))
                },
                &Held::pair(&second),
                &secrets,
                &Silent,
                &mut out,
            )
            .await
            .expect_err("a run that cannot write the record does not succeed")
            .to_string();
            assert!(still.contains("audit record was not written"), "{still}");
            assert!(out.is_empty());
            let owed = held(&secrets).unwrap();
            assert!(owed.contains("unrecorded"));
            assert!(owed.contains(first.1.lines().nth(1).unwrap()));
            let audit = MemoryAudit::default();
            super::import_root(
                super::RootImport {
                    if_absent: again_if_absent,
                    epoch: Epoch::new(9).unwrap(),
                    ..importing(&deployment, Initiator::operator("erin"))
                },
                &Held::pair(&second),
                &secrets,
                &audit,
                &mut out,
            )
            .await
            .unwrap();
            let events = audit.events();
            let field = |event: &nessa_deployment::application::AuditEvent, name: &str| {
                event
                    .fields
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.clone())
            };
            assert_eq!(events[0].initiator.as_str(), "operator:dana");
            assert_eq!(field(&events[0], "epoch").as_deref(), Some("7"));
            assert_eq!(field(&events[0], "replaced"), None);
            assert_eq!(events.len(), if again_if_absent { 1 } else { 2 });
            if let Some(next) = events.get(1) {
                assert_eq!(next.initiator.as_str(), "operator:erin");
                assert_eq!(field(next, "epoch").as_deref(), Some("9"));
                assert_eq!(field(next, "replaced"), field(&events[0], "fingerprint"));
            }
            let stored = held(&secrets).unwrap();
            assert!(!stored.contains("unrecorded"), "{stored}");
            assert!(stored.contains(kept.1.lines().nth(1).unwrap()));
            let before = audit.events().len();
            super::import_root(
                super::RootImport {
                    if_absent: true,
                    ..importing(&deployment, None)
                },
                &Held(Vec::new()),
                &secrets,
                &audit,
                &mut out,
            )
            .await
            .unwrap();
            assert_eq!(
                audit.events().len(),
                before,
                "a recorded root is left alone"
            );
        }
    }

    struct WritesOnce {
        inner: nessa_sandbox::infrastructure::MemorySandboxSecrets,
        left: std::sync::atomic::AtomicUsize,
    }

    impl nessa_sandbox::application::SandboxSecrets for WritesOnce {
        fn read(
            &self,
            at: &nessa_sandbox::domain::SecretRef,
        ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, nessa_sandbox::application::SecretError>
        {
            self.inner.read(at)
        }

        fn write(
            &self,
            at: &nessa_sandbox::domain::SecretRef,
            value: &[u8],
        ) -> Result<(), nessa_sandbox::application::SecretError> {
            let left = self.left.load(std::sync::atomic::Ordering::SeqCst);
            if left == 0 {
                return Err(nessa_sandbox::application::SecretError(
                    "the key service did not answer".to_owned(),
                ));
            }
            self.left
                .store(left - 1, std::sync::atomic::Ordering::SeqCst);
            self.inner.write(at, value)
        }

        fn delete(
            &self,
            at: &nessa_sandbox::domain::SecretRef,
        ) -> Result<(), nessa_sandbox::application::SecretError> {
            self.inner.delete(at)
        }
    }

    #[tokio::test]
    async fn spec_srca_006_a_record_whose_mark_stayed_is_written_once_more() {
        let deployment = DeploymentId::new("acme").unwrap();
        let secrets = WritesOnce {
            inner: nessa_sandbox::infrastructure::MemorySandboxSecrets::new(),
            left: std::sync::atomic::AtomicUsize::new(1),
        };
        let audit = MemoryAudit::default();
        let mut out = Vec::new();
        let failed = super::import_root(
            importing(&deployment, operator()),
            &Held::pair(&root()),
            &secrets,
            &audit,
            &mut out,
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(failed.contains("not marked as recorded"), "{failed}");
        assert!(out.is_empty());
        assert_eq!(audit.events().len(), 1);
        secrets.left.store(1, std::sync::atomic::Ordering::SeqCst);
        super::import_root(
            super::RootImport {
                if_absent: true,
                ..importing(&deployment, None)
            },
            &Held(Vec::new()),
            &secrets,
            &audit,
            &mut out,
        )
        .await
        .unwrap();
        let events = audit.events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0], events[1]);
        assert!(!held(&secrets.inner).unwrap().contains("unrecorded"));
    }

    #[tokio::test(start_paused = true)]
    async fn spec_srca_003_an_audit_that_fails_or_stalls_fails_the_command_and_says_the_import_happened(
    ) {
        let deployment = DeploymentId::new("acme").unwrap();
        let pair = root();
        for sink in [
            &Refusing as &dyn nessa_deployment::application::AuditSink,
            &Silent,
        ] {
            let secrets = nessa_sandbox::infrastructure::MemorySandboxSecrets::new();
            let mut out = Vec::new();
            let failed = super::import_root(
                importing(&deployment, operator()),
                &Held::pair(&pair),
                &secrets,
                sink,
                &mut out,
            )
            .await
            .unwrap_err()
            .to_string();
            assert!(failed.contains("WAS imported"), "{failed}");
            assert!(failed.contains("audit record was not written"), "{failed}");
            assert!(held(&secrets).is_some(), "the import still happened");
            assert!(out.is_empty());
        }
    }

    const BOAT_KEY_FILE: &str = "/run/boat.key";
    const FIRST_KEY: &str = "boat_live_first_key_never_shown";
    const SECOND_KEY: &str = "boat_live_second_key_never_shown";

    fn boat_file(key: &str) -> Held {
        Held(vec![(
            super::SecretFile::Key,
            BOAT_KEY_FILE,
            Ok(format!("{key}\n")),
        )])
    }

    fn setting(deployment: &DeploymentId, if_absent: bool) -> super::KeySetting<'_> {
        super::KeySetting {
            deployment,
            epoch: Epoch::new(7).unwrap(),
            key_file: BOAT_KEY_FILE,
            initiator: operator(),
            if_absent,
        }
    }

    async fn usable(
        secrets: &Arc<nessa_sandbox::infrastructure::MemorySandboxSecrets>,
    ) -> Result<Option<String>, nessa_sandbox::application::SandboxError> {
        use nessa_sandbox::infrastructure::BoatKeys;
        nessa_sandbox::infrastructure::StoredBoatKey(secrets.clone())
            .key()
            .await
            .map(|key| key.map(|key| key.expose().to_owned()))
    }

    fn fields(event: &nessa_deployment::application::AuditEvent) -> String {
        format!("{:?}", event.fields)
    }

    #[tokio::test]
    async fn spec_bsbx_012_setting_the_boat_key_seals_it_and_records_who_and_which() {
        let deployment = DeploymentId::new("acme").unwrap();
        let secrets = Arc::new(nessa_sandbox::infrastructure::MemorySandboxSecrets::new());
        let audit = MemoryAudit::default();
        let mut out = Vec::new();
        assert_eq!(usable(&secrets).await, Ok(None));
        for key in [FIRST_KEY, SECOND_KEY] {
            super::set_boat_key(
                setting(&deployment, false),
                &boat_file(key),
                secrets.as_ref(),
                &audit,
                &mut out,
            )
            .await
            .unwrap();
            assert_eq!(usable(&secrets).await, Ok(Some(key.to_owned())));
        }
        let events = audit.events();
        assert_eq!(events.len(), 2);
        let first = nessa_sandbox::infrastructure::key_fingerprint(FIRST_KEY);
        let second = nessa_sandbox::infrastructure::key_fingerprint(SECOND_KEY);
        for (event, fingerprint) in events.iter().zip([&first, &second]) {
            assert_eq!(
                event.kind,
                nessa_deployment::application::DEPLOYMENT_BOAT_KEY_SET
            );
            assert_eq!(event.initiator.as_str(), "operator:dana");
            assert!(fields(event).contains(fingerprint.as_str()));
            assert!(fields(event).contains("\"epoch\", \"7\""));
            assert!(!fields(event).contains("boat_live"), "{}", fields(event));
        }
        assert!(fields(&events[1]).contains(&format!("(\"replaced\", \"{first}\")")));
        let said = String::from_utf8(out).unwrap();
        assert!(!said.contains("boat_live"), "{said}");
        assert!(said.contains(&format!("it replaces {first}")), "{said}");
        let mut out = Vec::new();
        super::set_boat_key(
            setting(&deployment, true),
            &Held(Vec::new()),
            secrets.as_ref(),
            &audit,
            &mut out,
        )
        .await
        .expect("a stored key is kept without reading a file");
        assert_eq!(audit.events().len(), 2);
        assert_eq!(usable(&secrets).await, Ok(Some(SECOND_KEY.to_owned())));
    }

    #[tokio::test]
    async fn spec_bsbx_012_a_key_whose_record_failed_is_not_used_until_the_next_run_records_it() {
        let deployment = DeploymentId::new("acme").unwrap();
        let secrets = Arc::new(nessa_sandbox::infrastructure::MemorySandboxSecrets::new());
        let mut out = Vec::new();
        let failed = super::set_boat_key(
            setting(&deployment, false),
            &boat_file(FIRST_KEY),
            secrets.as_ref(),
            &Refusing,
            &mut out,
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(failed.contains("WAS set"), "{failed}");
        assert!(!failed.contains("boat_live"), "{failed}");
        assert!(matches!(
            usable(&secrets).await,
            Err(nessa_sandbox::application::SandboxError::Unavailable(_))
        ));
        let refused = super::set_boat_key(
            setting(&deployment, false),
            &boat_file(SECOND_KEY),
            secrets.as_ref(),
            &Refusing,
            &mut out,
        )
        .await
        .unwrap_err()
        .to_string();
        assert!(
            refused.contains("audit record was not written"),
            "{refused}"
        );
        let audit = MemoryAudit::default();
        super::set_boat_key(
            setting(&deployment, true),
            &Held(Vec::new()),
            secrets.as_ref(),
            &audit,
            &mut out,
        )
        .await
        .unwrap();
        let events = audit.events();
        assert_eq!(events.len(), 1, "the owed record is written once");
        assert!(
            fields(&events[0]).contains(&nessa_sandbox::infrastructure::key_fingerprint(FIRST_KEY))
        );
        assert_eq!(usable(&secrets).await, Ok(Some(FIRST_KEY.to_owned())));
    }

    #[tokio::test]
    async fn spec_bsbx_012_no_one_to_name_an_unread_file_or_a_bad_key_writes_nothing() {
        let deployment = DeploymentId::new("acme").unwrap();
        let secrets = Arc::new(nessa_sandbox::infrastructure::MemorySandboxSecrets::new());
        let audit = MemoryAudit::default();
        for (initiator, files, said) in [
            (None, boat_file(FIRST_KEY), "no login name"),
            (operator(), Held(Vec::new()), "was not read"),
            (operator(), boat_file(""), "must hold one Boat API key"),
            (
                operator(),
                boat_file("two words"),
                "must hold one Boat API key",
            ),
        ] {
            let mut out = Vec::new();
            let refused = super::set_boat_key(
                super::KeySetting {
                    initiator,
                    ..setting(&deployment, false)
                },
                &files,
                secrets.as_ref(),
                &audit,
                &mut out,
            )
            .await
            .unwrap_err()
            .to_string();
            assert!(refused.contains(said), "{refused}");
            assert!(refused.contains("nothing was changed"), "{refused}");
            assert!(out.is_empty());
        }
        assert_eq!(usable(&secrets).await, Ok(None));
        assert!(audit.events().is_empty());
    }
}
