use nessa_gateway::providers::Probe;
use std::{path::Path, sync::Arc};

#[cfg(unix)]
const PROVIDER_ENVIRONMENT: [&str; 8] = [
    "HOME",
    "PATH",
    "USER",
    "LANG",
    "TMPDIR",
    "DBUS_SESSION_BUS_ADDRESS",
    "XDG_RUNTIME_DIR",
    "NESSA_GITHUB_APP",
];

#[cfg(unix)]
pub(super) fn github_provider(
    namespace: &Path,
    connections: Option<Arc<nessa_github_access::GithubConnections>>,
) -> Option<super::super::issues::GithubProvider> {
    let executable = std::env::current_exe().ok()?;
    let environment = PROVIDER_ENVIRONMENT
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), std::env::var(name).ok()?)))
        .collect();
    let sign_ins = connections?;
    let processes = nessa_gateway::providers::github_host::ServeGithub::new(
        executable,
        environment,
        Arc::new(crate::infrastructure::SupervisedPrograms),
    )?;
    Some(super::super::issues::GithubProvider {
        processes: Arc::new(processes),
        sign_ins,
        data: namespace.join("providers").join("github"),
    })
}

pub(super) fn issue_provider(
    namespace: &Path,
    mirrors: Option<(
        Arc<dyn nessa_issues::application::MirrorStore>,
        Arc<dyn nessa_issues::application::ProviderWriteJournal>,
    )>,
) -> Option<Probe> {
    let program = std::path::PathBuf::from(std::env::var_os("NESSA_ISSUE_PROVIDER_PROGRAM")?);
    let scope = std::env::var("NESSA_ISSUE_PROVIDER_SCOPE").ok()?;
    let mcp = match std::env::var("NESSA_ISSUE_PROVIDER_PROTOCOL")
        .ok()
        .as_deref()
    {
        None => false,
        Some("mcp") => true,
        Some(_) => return None,
    };
    let mut scopes: Vec<String> = scope.split_whitespace().map(str::to_owned).collect();
    scopes.sort();
    let probe = Probe::local(
        program,
        if mcp { scopes.first()?.clone() } else { scope },
        std::env::var("NESSA_ISSUE_PROVIDER_ORGANIZATION").ok()?,
        std::env::var("NESSA_ISSUE_PROVIDER_PRINCIPAL").ok()?,
        namespace.join("provider-probe-audit"),
        Arc::new(crate::infrastructure::SupervisedPrograms),
    )?;
    let probe = if mcp {
        let (mirrors, journal) = mirrors?;
        probe.over_mcp(
            scopes,
            mirrors,
            journal,
            super::super::issues::provider_connections()?,
        )?
    } else {
        probe
    };
    match (
        std::env::var_os("NESSA_ISSUE_PROVIDER_ID"),
        std::env::var_os("NESSA_ISSUE_PROVIDER_PROJECT"),
    ) {
        (None, None) => Some(probe),
        (Some(id), Some(project)) => {
            let bound = probe.for_project(id.into_string().ok()?, project.to_str()?)?;
            match std::env::var_os("NESSA_ISSUE_PROVIDER_INSTANCE") {
                None => Some(bound),
                Some(value) => bound.persistent(value.to_str()?),
            }
        }
        _ => None,
    }
}

#[cfg(unix)]
pub(super) fn environments(root: &Path) -> crate::conversation::application::Environments {
    crate::conversation::application::Environments::new(
        nessa_conversation_stores::infrastructure::in_process_environment(),
        Arc::new(nessa_conversation_stores::infrastructure::FilePlaces::new(
            root,
        )),
    )
}

pub(super) fn session_costs(
    usage: Option<Arc<dyn nessa_model_egress::application::UsageRead>>,
) -> Option<Arc<dyn nessa_conversation::application::SessionCostReader>> {
    usage.map(|u| Arc::new(nessa_gateway_scorecard::EgressSessionCosts(u)) as _)
}

pub(super) fn cedar_scorecard(
) -> Result<Arc<nessa_conversation_stores::infrastructure::CedarScorecardPolicy>, String> {
    nessa_conversation_stores::infrastructure::CedarScorecardPolicy::new()
        .map(Arc::new)
        .map_err(|e| e.to_string())
}
