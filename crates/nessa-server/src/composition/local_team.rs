use std::{
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

use async_trait::async_trait;
use nessa_agent_launch::protocol::TurnFactsRecord;
use nessa_sandbox::application::EgressError;

use nessa_agent_launch::protocol::{
    BudgetExhaustedOutcome, BudgetPeriodKind, BudgetScopeKind, TurnOutcomeRecord,
};
use nessa_conversation::application::{ConversationService, Environments};
use nessa_conversation_stores::infrastructure::LocalTeamEnvironments;
use nessa_deployment::application::{Scheduler, DEFAULT_LEASE_TTL};
use nessa_deployment::LeaseTerm;
use nessa_gateway_host::env::{read_local_term, Environment};
use nessa_model_egress::application::{
    BudgetRefusal, BudgetRefusalWatch, TokenMint, TurnRevocations,
};
use nessa_model_egress::domain::{BudgetScope, LimitPeriod};
use nessa_sandbox_host::{
    local_team::{LocalTeamHosts, LocalTeamParts, LocalTerm, TOKEN_HELPER_SUBCOMMAND},
    sandbox_runner::{RunningTurnFacts, SandboxConversation, SandboxConversations},
};
use nessa_sdk::sessions::HostTurnOutcome;
use sha2::{Digest, Sha256};

use super::stores::secrets::DeploymentSecrets;
use crate::core::RunError;

const HELPER_FILE: &str = "nessa-token-helper";

pub(crate) struct LocalTeamTurns {
    hosts: Arc<LocalTeamHosts>,
    conversations: Arc<TeamChats>,
    team_homes: PathBuf,
}

#[derive(Default)]
struct TeamChats(OnceLock<ConversationService>);

#[async_trait]
impl SandboxConversations for TeamChats {
    async fn conversation(
        &self,
        conversation: &str,
    ) -> Result<Option<SandboxConversation>, EgressError> {
        let service = self
            .0
            .get()
            .ok_or_else(|| EgressError("conversations are not composed yet".to_owned()))?;
        let record = service
            .sandbox_record(conversation)
            .await
            .map_err(|error| EgressError(error.to_string()))?;
        Ok(record.map(|record| SandboxConversation {
            owner: record.owner().clone(),
            app_namespace: record.app_namespace().clone(),
            deleted: record.deletion().is_some(),
        }))
    }
}

#[async_trait]
impl RunningTurnFacts for TeamChats {
    async fn facts(&self, conversation: &str, execution: &str) -> Option<TurnFactsRecord> {
        self.0
            .get()?
            .running_turn_facts(conversation, execution)
            .await
    }
}

#[async_trait]
impl BudgetRefusalWatch for TeamChats {
    async fn refused(&self, conversation: &str, turn: &str, refusal: &BudgetRefusal) {
        let Some(service) = self.0.get() else {
            return;
        };
        let Some(outcome) = budget_outcome(refusal) else {
            return;
        };
        let written = service
            .record_turn_outcome(conversation, turn, outcome)
            .await;
        if written != nessa_conversation::application::TurnOutcomeWrite::Recorded {
            tracing::warn!(
                conversation,
                turn,
                ?written,
                "a budget refusal was not saved on its turn"
            );
        }
    }
}

fn budget_outcome(refusal: &BudgetRefusal) -> Option<HostTurnOutcome> {
    let scope = match refusal.scope {
        BudgetScope::Organization => BudgetScopeKind::Organization,
        BudgetScope::Team(_) => BudgetScopeKind::Team,
        BudgetScope::Person(_) => BudgetScopeKind::Person,
    };
    let period = match refusal.period {
        LimitPeriod::Day => BudgetPeriodKind::Day,
        LimitPeriod::Month => BudgetPeriodKind::Month,
    };
    let record = TurnOutcomeRecord::budget_exhausted(BudgetExhaustedOutcome {
        scope,
        period,
        period_end_ms: refusal.period_end_ms,
    });
    HostTurnOutcome::new(record.encode()?)
}

struct NamespaceTerm(PathBuf);

impl LocalTerm for NamespaceTerm {
    fn term(&self) -> Option<LeaseTerm> {
        match read_local_term(&self.0) {
            Ok(term) => term,
            Err(error) => {
                tracing::warn!(%error, "the local lease term could not be read");
                None
            }
        }
    }
}

fn failed(what: &str) -> impl Fn(std::io::Error) -> RunError + '_ {
    move |error| RunError::Agent(format!("local team turns: {what}: {error}"))
}

impl LocalTeamTurns {
    pub(crate) fn compose(
        config: &Environment,
        namespace: &Path,
        workspace: &Path,
        deployment_secrets: Option<&DeploymentSecrets>,
        revocations: Option<Arc<dyn TurnRevocations>>,
        scheduler: &dyn Scheduler,
    ) -> Result<Option<Arc<Self>>, RunError> {
        if config.sandbox_provider().is_some() {
            return Ok(None);
        }
        let (Some(secrets), Some(revocations)) = (deployment_secrets, revocations) else {
            return Ok(None);
        };
        let conversations = Arc::new(TeamChats::default());
        let Some(egress) = super::egress::serve_local(config, scheduler, conversations.clone())?
        else {
            return Ok(None);
        };
        let agents = namespace.join("agents");
        nessa_local_storage::create_directory(&agents).map_err(failed("agent homes"))?;
        let token_helper = write_helper(
            &agents,
            &std::env::current_exe().map_err(failed("executable"))?,
        )
        .map_err(failed("token helper"))?;
        let team_homes = agents.join("team");
        let hosts = Arc::new(LocalTeamHosts::new(LocalTeamParts {
            conversations: conversations.clone(),
            facts: conversations.clone(),
            mint: Arc::new(TokenMint::new(secrets.turn_tokens())),
            revocations,
            term: Arc::new(NamespaceTerm(namespace.to_path_buf())),
            workspace: workspace.to_path_buf(),
            model_base_url: egress.base_url,
            token_helper,
            agent_homes: team_homes.clone(),
            sockets: sockets(namespace),
            token_ttl: DEFAULT_LEASE_TTL,
            programs: Arc::new(crate::infrastructure::SupervisedPrograms),
        }));
        Ok(Some(Arc::new(Self {
            hosts,
            conversations,
            team_homes,
        })))
    }

    pub(crate) fn team_homes(&self) -> PathBuf {
        self.team_homes.clone()
    }

    pub(crate) fn environments(&self, environments: Environments) -> Environments {
        environments.with_team_here(Arc::new(LocalTeamEnvironments::new(self.hosts.clone())))
    }

    pub(crate) fn attach(&self, service: &ConversationService) {
        assert!(
            self.conversations.0.set(service.clone()).is_ok(),
            "conversations wired once"
        );
    }
}

fn sockets(namespace: &Path) -> PathBuf {
    let digest = Sha256::digest(namespace.as_os_str().as_encoded_bytes());
    let name: String = digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    // SAFETY: geteuid has no preconditions and cannot fail.
    let uid = unsafe { libc::geteuid() };
    PathBuf::from(format!("/tmp/nessa-turns-{uid}")).join(name)
}

fn write_helper(directory: &Path, executable: &Path) -> std::io::Result<PathBuf> {
    let quoted = executable.to_string_lossy().replace('\'', r"'\''");
    let text = format!("#!/bin/sh\nexec '{quoted}' {TOKEN_HELPER_SUBCOMMAND} \"$@\"\n");
    let path = directory.join(HELPER_FILE);
    let staged = directory.join(format!(".{HELPER_FILE}.new"));
    let _ = std::fs::remove_file(&staged);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(&staged)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&staged, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_ttoken_010_the_token_helper_runs_this_executable_with_its_provider() {
        let directory = tempfile::tempdir().unwrap();
        let helper = write_helper(directory.path(), Path::new("/opt/it's here/nessa")).unwrap();
        let text = std::fs::read_to_string(&helper).unwrap();
        assert_eq!(
            text,
            "#!/bin/sh\nexec '/opt/it'\\''s here/nessa' token-helper \"$@\"\n"
        );
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(format!(
                "sed 's/^exec /printf \"%s|\" /' '{}' > '{}/probe' && sh '{}/probe' openai",
                helper.display(),
                directory.path().display(),
                directory.path().display()
            ))
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "/opt/it's here/nessa|token-helper|openai|"
        );
    }
}
