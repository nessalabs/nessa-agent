use crate::core::RunError;
use nessa_agent_credentials::CredentialNamespace;
use std::{path::Path, sync::Arc};
use uuid::Uuid;

pub(super) fn agent_accounts(
    directory: &Path,
    credentials: CredentialNamespace,
    catalog: Arc<dyn nessa_catalog::application::CatalogReader>,
    #[cfg(unix)] host: super::super::host_adapter::HostLaunch,
) -> Result<Arc<nessa_gateway_machines::agents::application::AgentAccounts>, RunError> {
    use nessa_gateway_machines::agents::application::{
        gateway_run, AdmissionParts, AgentAccounts, ProcessGroups,
    };
    use nessa_gateway_machines::agents::infrastructure::accounts::{
        agent_accounts_path, CedarAgentAccountPolicy, DiskAccountFolders, KeychainAccountKeys,
        RandomAccountIds, SqliteAgentAccounts, SystemProcessGroups,
    };
    let unavailable = |_| RunError::Agent("the agent accounts store could not be opened".into());
    let store = SqliteAgentAccounts::open(&agent_accounts_path(directory)).map_err(unavailable)?;
    let policy = CedarAgentAccountPolicy::new()
        .map_err(|_| RunError::Agent("the agent account policy did not validate".into()))?;
    let accounts = AgentAccounts::new(
        Box::new(store.clone()),
        Box::new(policy),
        Box::new(DiskAccountFolders::new(directory)),
        Box::new(RandomAccountIds),
        catalog,
        AdmissionParts {
            records: Box::new(store),
            groups: Box::new(SystemProcessGroups),
            gateway_run: gateway_run(SystemProcessGroups.boot(), &Uuid::new_v4().to_string()),
            now_ms: || {
                nessa_timer::clock::wall_now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| {
                        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
                    })
            },
        },
    )
    .with_keys(Arc::new(KeychainAccountKeys::new(credentials)))
    .with_removal(
        Arc::new(nessa_gateway_machines::agents::application::NoIdleHarnesses),
        Arc::new(crate::infrastructure::ProcessAccountSignOut),
    );
    #[cfg(unix)]
    let accounts = accounts.with_programs(Arc::new(host));
    accounts
        .start()
        .map_err(|_| RunError::Agent("the agent accounts start could not run".into()))?;
    let accounts = Arc::new(accounts);
    let owed = accounts
        .removals_left()
        .map_err(|_| RunError::Agent("the agent accounts store could not be read".into()))?;
    for (agent, id) in owed {
        let accounts = accounts.clone();
        std::thread::Builder::new()
            .name("account-removal".into())
            .spawn(move || {
                if let Err(error) = accounts.finish_removal(agent, &id) {
                    tracing::warn!(
                        agent = agent.name(),
                        ?error,
                        "an account's removal stopped; the next start carries it on"
                    );
                }
            })
            .map_err(|_| RunError::Agent("an account removal could not start".into()))?;
    }
    Ok(accounts)
}
