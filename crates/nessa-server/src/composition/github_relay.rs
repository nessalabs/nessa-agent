//! Optional provider inbox. The host supplies its baked stage through the existing
//! managed launch contract; absent stage configuration leaves this feature off.
use crate::timer::clock;
use crate::{
    core::RunError,
    env::Environment,
    github_relay::{
        application::{catch_up, LiveEvents, RelayStore},
        domain::Failure,
        infrastructure::{
            relay_configuration, ConnectedRelayStore, HttpRelaySource, SqliteRelayStore,
        },
    },
};
use std::{
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};
use tokio::task::JoinHandle;

pub(super) fn http() -> Result<reqwest::Client, Failure> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .user_agent("Nessa-GitHub-relay")
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| Failure::Offline)
}
pub(super) fn store(
    environment: &Environment,
    vault: Arc<nessa_vault::application::Vault>,
) -> Result<Arc<SqliteRelayStore>, Failure> {
    let root = environment
        .auth_directory
        .as_ref()
        .and_then(|p| p.parent())
        .ok_or(Failure::Storage)?;
    Ok(Arc::new(SqliteRelayStore::new(
        root.join("github-relay/inbox.sqlite"),
        Arc::new(|| {
            clock::wall_now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        }),
        Arc::new(crate::github_relay::infrastructure::VaultInboxKey::new(
            root.join("github-relay/inbox.sqlite"),
            Arc::new(nessa_vault::application::VaultSecret::new(
                vault.clone(),
                nessa_vault::domain::EntryName::new("github-inbox-key")
                    .expect("static vault entry"),
            )),
        )),
        Arc::new(crate::github_relay::infrastructure::VaultSelectionAdmission(vault)),
    )))
}
fn source(environment: &Environment) -> Result<Arc<HttpRelaySource>, Failure> {
    Ok(Arc::new(HttpRelaySource::new(
        http()?,
        relay_configuration(environment.stage.as_str())?,
        environment.stage.as_str(),
    )?))
}
pub(super) struct RelayRuntime(JoinHandle<()>);
impl Drop for RelayRuntime {
    fn drop(&mut self) {
        self.0.abort();
    }
}
pub(super) fn start(
    environment: &Environment,
    live: Arc<LiveEvents>,
    sources: Option<Arc<nessa_issues::application::IssueSources>>,
    linked: Option<Arc<nessa_issues::application::LinkedWorkReads>>,
) -> Option<RelayRuntime> {
    let source = match source(environment) {
        Ok(source) => source,
        Err(Failure::UnconfiguredStage) => return None,
        Err(error) => {
            tracing::warn!(%error,"GitHub relay disabled");
            return None;
        }
    };
    let store: Arc<dyn RelayStore> = Arc::new(ConnectedRelayStore::new(
        live.store.clone(),
        live.credentials.clone(),
    ));
    let store = if sources.is_some() || linked.is_some() {
        Arc::new(IssueWake {
            inner: store,
            sources,
            linked,
        })
    } else {
        store
    };
    let credentials = live.credentials.clone();
    Some(RelayRuntime(tokio::spawn(
        crate::github_relay::application::serve(
            source,
            store,
            credentials,
            Arc::new(crate::github_relay::infrastructure::TokioRelayWait),
            Arc::new(crate::github_relay::infrastructure::TracingRelayReporter),
        ),
    )))
}
pub(super) async fn connect(
    repository: String,
    accept_gap: bool,
    passphrase_stdin: bool,
) -> Result<(), RunError> {
    let environment = Environment::from_system()?;
    let (vault, _session) = cli_vault(&environment, passphrase_stdin).await?;
    let result=async {
        let store=store(&environment,vault.vault.clone())?;
        let source=source(&environment)?;
        let credentials=credentials(&environment,vault.vault.clone()).await?;
        let binding=credentials.identify(&repository).await?;
        store.bind(&binding,accept_gap).await?;
        catch_up(source.as_ref(),store.as_ref(),&binding,credentials.as_ref()).await?;
        Ok::<_,Failure>(serde_json::json!({"result":"connected","repository":binding.repository_name(),"repositoryId":binding.repository_id(),"userId":binding.user_id(),"stage":environment.stage.as_str()}))
    }.await.map_err(|error|RunError::Runtime(error.to_string()))?;
    output(result)
}
pub(super) async fn events(repository: String, passphrase_stdin: bool) -> Result<(), RunError> {
    let environment = Environment::from_system()?;
    let (vault, _session) = cli_vault(&environment, passphrase_stdin).await?;
    let result=async {
        let store=store(&environment,vault.vault.clone())?;let mut events=Vec::new();
        for binding in store.bindings().await? {
            if binding.repository_name()!=repository { continue; }
            for event in store.events(&binding).await? { events.push(serde_json::json!({"userId":binding.user_id(),"repositoryId":event.repository_id,"sequence":event.sequence,"deliveryId":event.delivery_id,"event":event.event,"payload":serde_json::from_str::<serde_json::Value>(&event.payload).map_err(|_|Failure::InvalidResponse)?,"receivedAt":event.received_at})); }
        }
        Ok::<_,Failure>(serde_json::json!({"events":events,"stage":environment.stage.as_str()}))
    }.await.map_err(|error|RunError::Runtime(error.to_string()))?;
    output(result)
}
pub(super) async fn disconnect(repository: String, passphrase_stdin: bool) -> Result<(), RunError> {
    let environment = Environment::from_system()?;
    let (vault, _session) = cli_vault(&environment, passphrase_stdin).await?;
    let result=async {
        let store=store(&environment,vault.vault.clone())?;let mut removed=0;
        for binding in store.bindings().await? {
            if binding.repository_name()==repository { store.unbind(&binding).await?;removed+=1; }
        }
        Ok::<_,Failure>(serde_json::json!({"result":"disconnected","bindingsRemoved":removed,"stage":environment.stage.as_str()}))
    }.await.map_err(|error|RunError::Runtime(error.to_string()))?;
    output(result)
}
fn output(result: serde_json::Value) -> Result<(), RunError> {
    use std::io::Write;
    let mut bytes =
        serde_json::to_vec(&result).map_err(|error| RunError::Runtime(error.to_string()))?;
    bytes.push(b'\n');
    std::io::stdout().write_all(&bytes)?;
    Ok(())
}

#[cfg(unix)]
async fn credentials(
    environment: &Environment,
    vault: Arc<nessa_vault::application::Vault>,
) -> Result<Arc<dyn crate::github_relay::application::ConnectedGithub>, Failure> {
    let namespace = environment
        .auth_directory
        .as_ref()
        .and_then(|p| p.parent())
        .ok_or(Failure::Storage)?;
    let github = super::github::compose(namespace, environment, vault)
        .await
        .ok_or(Failure::CredentialsUnavailable)?;
    Ok(github
        .live
        .as_ref()
        .ok_or(Failure::UnconfiguredStage)?
        .credentials
        .clone())
}

// Agent-backed GitHub sign-in is composed only on Unix in mainline. Other
// targets retain local inbox reads and refuse connecting without that owner.
#[cfg(not(unix))]
async fn credentials(
    _environment: &Environment,
    _vault: Arc<nessa_vault::application::Vault>,
) -> Result<Arc<dyn crate::github_relay::application::ConnectedGithub>, Failure> {
    Err(Failure::CredentialsUnavailable)
}

async fn cli_vault(
    environment: &Environment,
    passphrase_stdin: bool,
) -> Result<
    (
        nessa_gateway_machines::local_vault::KeptVault,
        nessa_vault::application::Session,
    ),
    RunError,
> {
    if !passphrase_stdin {
        return Err(RunError::Runtime("vault locked; create it in Nessa, then use --passphrase-stdin for local GitHub commands".into()));
    }
    let root = environment
        .auth_directory
        .as_ref()
        .and_then(|p| p.parent())
        .ok_or_else(|| RunError::Runtime("vault namespace unavailable".into()))?;
    let routes = super::vault::compose(root);
    let opened = routes.clone();
    nessa_telemetry::blocking(move || {
        use std::io::{BufRead, Read};
        let mut input = zeroize::Zeroizing::new(Vec::new());
        std::io::stdin()
            .lock()
            .take((nessa_vault::contract::MAXIMUM_PASSPHRASE_BYTES + 2) as u64)
            .read_until(b'\n', &mut input)
            .map_err(|_| "vault input unavailable")?;
        if input.last() == Some(&b'\n') {
            input.pop();
            if input.last() == Some(&b'\r') {
                input.pop();
            }
        }
        let phrase = nessa_vault::domain::Passphrase::new(
            String::from_utf8(std::mem::take(&mut *input)).map_err(|_| "invalid vault input")?,
        )
        .map_err(|_| "invalid vault passphrase")?;
        let session = opened.vault.session(
            uuid::Uuid::new_v4().to_string(),
            nessa_vault::application::Caller {
                principal: format!("local-account:{}", local_account_id()),
                credential: "local-filesystem-and-passphrase".into(),
            },
        );
        opened
            .vault
            .unlock(&session.lease(), phrase)
            .map_err(|_| "vault could not be unlocked")?;
        let snapshot = opened
            .migration
            .capture()
            .map_err(|_| "existing data migration unavailable")?;
        nessa_gateway_machines::local_vault::verify_and_retire(&opened.vault, snapshot.as_ref())
            .map_err(|_| "existing data migration unavailable")?;
        Ok::<_, &'static str>((routes, session))
    })
    .await
    .map_err(|_| RunError::Runtime("vault worker unavailable".into()))?
    .map_err(|message| RunError::Runtime(message.into()))
}

/// The relay's store, which also wakes the issue sync of every project that
/// takes its issues from a repository once an `issues` event of it is kept
/// (nessa-agent#1540). The sync reads GitHub itself: the event only says
/// when.
struct IssueWake {
    inner: Arc<dyn RelayStore>,
    sources: Option<Arc<nessa_issues::application::IssueSources>>,
    linked: Option<Arc<nessa_issues::application::LinkedWorkReads>>,
}

fn event_repository(payload: &str) -> Option<(String, String)> {
    let payload: serde_json::Value = serde_json::from_str(payload).ok()?;
    let name = payload.pointer("/repository/full_name")?.as_str()?;
    let (owner, repository) = name.split_once('/')?;
    Some((owner.to_owned(), repository.to_owned()))
}

#[async_trait::async_trait]
impl RelayStore for IssueWake {
    async fn bindings(&self) -> Result<Vec<crate::github_relay::domain::Binding>, Failure> {
        self.inner.bindings().await
    }
    async fn bind(
        &self,
        binding: &crate::github_relay::domain::Binding,
        accept_gap: bool,
    ) -> Result<(), Failure> {
        self.inner.bind(binding, accept_gap).await
    }
    async fn unbind(&self, binding: &crate::github_relay::domain::Binding) -> Result<(), Failure> {
        self.inner.unbind(binding).await
    }
    async fn cursor(&self, binding: &crate::github_relay::domain::Binding) -> Result<i64, Failure> {
        self.inner.cursor(binding).await
    }
    async fn commit(
        &self,
        binding: &crate::github_relay::domain::Binding,
        after: i64,
        page: &crate::github_relay::domain::Page,
    ) -> Result<(), Failure> {
        self.inner.commit(binding, after, page).await?;
        if let Some(sources) = &self.sources {
            let mut woken = std::collections::BTreeSet::new();
            for event in page.events.iter().filter(|event| event.event == "issues") {
                if let Ok(repo_id) = event.repository_id.parse::<u64>() {
                    if woken.insert(repo_id) {
                        let _ = sources.wake_repository(repo_id).await;
                    }
                }
            }
        }
        if let Some(linked) = &self.linked {
            let mut marked = std::collections::BTreeSet::new();
            for event in page.events.iter().filter(|event| {
                nessa_issues::application::LINKED_WORK_EVENTS.contains(&event.event.as_str())
            }) {
                if let Some((owner, repository)) = event_repository(&event.payload) {
                    if marked.insert((owner.to_ascii_lowercase(), repository.to_ascii_lowercase()))
                    {
                        linked.github_event(&owner, &repository);
                    }
                }
            }
        }
        Ok(())
    }
    async fn gap(
        &self,
        binding: &crate::github_relay::domain::Binding,
        through: i64,
    ) -> Result<(), Failure> {
        self.inner.gap(binding, through).await
    }
    async fn events(
        &self,
        binding: &crate::github_relay::domain::Binding,
    ) -> Result<Vec<crate::github_relay::domain::Event>, Failure> {
        self.inner.events(binding).await
    }
}

#[cfg(unix)]
fn local_account_id() -> String {
    format!("unix:{}", unsafe { libc::geteuid() })
}

#[cfg(not(unix))]
fn local_account_id() -> String {
    "unsupported-process-account".to_owned()
}

#[cfg(test)]
mod tests {
    use super::event_repository;

    #[test]
    fn an_event_names_its_repository_by_full_name() {
        assert_eq!(
            event_repository(
                r#"{"action":"completed","repository":{"full_name":"nessalabs/nessa-agent"}}"#
            ),
            Some(("nessalabs".into(), "nessa-agent".into()))
        );
        assert_eq!(
            event_repository(r#"{"repository":{"full_name":"no-slash"}}"#),
            None
        );
        assert_eq!(event_repository("not json"), None);
    }
}
