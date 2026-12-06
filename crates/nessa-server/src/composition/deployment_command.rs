use crate::{core::RunError, env::Environment};
use nessa_deployment::application::{
    AdminError, AuditEvent, AuditSink, DeploymentAdministration, Initiator, SchemaVersion,
    DEPLOYMENT_RECREATED,
};
use nessa_deployment::DeploymentId;
use nessa_gateway::cli::entrypoint::{DeploymentCommand, DEPLOYMENT_HELP};
use std::io::Write;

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
    let term = administration
        .recreate(&confirm)
        .await
        .map_err(|error| refused(&error))?;
    let _ = writeln!(
        out,
        "deployment {} was recreated: its records are gone and its next start begins a new store at a higher epoch",
        confirm.as_str()
    );
    let event = AuditEvent::new(DEPLOYMENT_RECREATED, initiator)
        .with("deployment", confirm.as_str())
        .with("epoch", term.epoch.get().to_string())
        .with("store", term.store.to_string());
    audit.record(&event).await.map_err(|error| {
        refused(&format!(
            "the deployment was recreated, but the audit record was not written: {error}"
        ))
    })
}

struct SharedAudit<'a>(&'a nessa_gateway::env::SharedDeployment);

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

pub(super) async fn execute(command: DeploymentCommand) -> Result<(), RunError> {
    let mut out = std::io::stdout();
    if command == DeploymentCommand::Help {
        let _ = out.write_all(DEPLOYMENT_HELP.as_bytes());
        return Ok(());
    }
    let config = Environment::from_system()?;
    let shared = config.shared_deployment().ok_or_else(|| {
        refused(&"this gateway has no shared deployment (NESSA_DEPLOYMENT_DATABASE_URL is not set)")
    })?;
    let administration = super::leader::administration(shared)?;
    match command {
        DeploymentCommand::Help => Ok(()),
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
                ("epoch", term.epoch.get().to_string()),
                ("store", term.store.to_string()),
            ]
        );
    }
}
