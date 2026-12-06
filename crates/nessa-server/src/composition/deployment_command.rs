use crate::{core::RunError, env::DeploymentDatabase};
use nessa_deployment::application::{
    AdminError, AuditEvent, AuditSink, DeploymentAdministration, Initiator, SchemaVersion,
    DEPLOYMENT_RECREATED,
};
use nessa_deployment::DeploymentId;
use nessa_gateway::cli::entrypoint::{DeploymentCommand, DEPLOYMENT_HELP};
use std::io::Write;

const AUDIT_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

fn refused(error: &dyn std::fmt::Display) -> RunError {
    RunError::Agent(format!("nessa deployment: {error}"))
}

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
    match tokio::time::timeout(AUDIT_WAIT, audit.record(&event)).await {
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

struct SharedAudit<'a>(&'a nessa_gateway::env::DeploymentDatabase);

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
        use nessa_gateway::browser_session::adapters::PersistentSessions;
        use nessa_gateway::browser_session::domain::value_objects::RemovalReason;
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
    if let DeploymentCommand::AdoptRestore {
        source_url,
        confirm,
    } = command
    {
        return restore(source_url, &confirm, &mut out).await;
    }
    let shared = DeploymentDatabase::from_system()?.ok_or_else(|| {
        refused(&"this gateway has no shared deployment (NESSA_DEPLOYMENT_DATABASE_URL is not set)")
    })?;
    let shared = &shared;
    let administration = super::leader::administration(shared)?;
    match command {
        DeploymentCommand::Help | DeploymentCommand::AdoptRestore { .. } => Ok(()),
        DeploymentCommand::Check => check(&shared.deployment, &administration, &mut out).await,
        DeploymentCommand::Recreate { confirm } => {
            recreate(
                &confirm,
                &administration,
                &SharedAudit(shared),
                super::account_name::login().and_then(|login| Initiator::operator(&login)),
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
}
