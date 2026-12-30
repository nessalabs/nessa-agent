use std::{
    future::Future,
    io,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex, PoisonError, Weak},
    task::{Context, Poll},
    time::{Duration, UNIX_EPOCH},
};

use nessa_agent_domain::agent_execution::leases::{LeaseEndCause, LeaseRefusal};
use nessa_agent_launch::protocol::{
    HelperAnswer, HelperRefusal, HelperRequest, MintRefusal, MintRequest, HELPER_VERSION,
};
use nessa_agent_launch::spec::{
    config_file, launch_spec, process_environment, LaunchAgent, Placeholder,
};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::providers::{HarnessHost, HarnessLaunch, HarnessProcess};
use nessa_conversation::application::{LeaseRelease, LocalTeamRuns, SandboxFuture, SandboxRun};
use nessa_deployment::{LeaseTerm, TermTasks};
use nessa_model_egress::application::{local_workload, TurnRevocations, TurnTokenMint};
use nessa_model_egress::domain::RunRef;
use nessa_model_egress::LOCAL_DEPLOYMENT;
use tokio::{
    io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::UnixListener,
    sync::{watch, Semaphore},
    task::JoinSet,
};

use crate::local_team::{GateEffect, TurnGate};
use crate::sandbox_runner::{turn_claims, RunningTurnFacts, SandboxConversations};
use nessa_agent_ports::local_programs::{LocalPrograms, ProgramStart};

pub const TOKEN_SOCKET_VARIABLE: &str = "NESSA_TOKEN_SOCKET";
const REVOKE_RETRY: Duration = Duration::from_secs(1);
const MAX_HELPER_LINE: u64 = 4 * 1024;
const MAX_HELPER_CONNECTIONS: usize = 32;
const HELPER_READ_TIMEOUT: Duration = Duration::from_secs(5);

pub trait LocalTerm: Send + Sync {
    fn term(&self) -> Option<LeaseTerm>;
}

pub struct LocalTeamParts {
    pub conversations: Arc<dyn SandboxConversations>,
    pub facts: Arc<dyn RunningTurnFacts>,
    pub mint: Arc<dyn TurnTokenMint>,
    pub revocations: Arc<dyn TurnRevocations>,
    pub term: Arc<dyn LocalTerm>,
    pub workspace: PathBuf,
    pub model_base_url: String,
    pub token_helper: PathBuf,
    pub agent_homes: PathBuf,
    pub sockets: PathBuf,
    pub token_ttl: Duration,
    pub programs: Arc<dyn LocalPrograms>,
}

pub struct LocalTeamHosts {
    parts: Arc<LocalTeamParts>,
    tasks: Arc<TermTasks>,
}

impl LocalTeamHosts {
    pub fn new(parts: LocalTeamParts) -> Self {
        Self {
            parts: Arc::new(parts),
            tasks: Arc::new(TermTasks::new()),
        }
    }
}

impl LocalTeamRuns for LocalTeamHosts {
    fn open<'a>(
        &'a self,
        conversation: &'a str,
        agent: &'a str,
    ) -> SandboxFuture<'a, Result<Option<Arc<dyn SandboxRun>>, LeaseRefusal>> {
        Box::pin(async move {
            let found = self
                .parts
                .conversations
                .conversation(conversation)
                .await
                .map_err(|_| LeaseRefusal::AgentUnavailable)?;
            let Some(found) = found else {
                return Ok(None);
            };
            if found.owner.subject().kind() != "group" {
                return Ok(None);
            }
            let Some(launch) = LaunchAgent::named(agent) else {
                return Err(LeaseRefusal::AgentUnavailable);
            };
            let workspace = self.parts.workspace.clone();
            let run = LocalTeamRun::open(
                self.parts.clone(),
                self.tasks.clone(),
                conversation.to_owned(),
                workspace,
                launch,
            )
            .map_err(|error| {
                tracing::warn!(%error, conversation, "a team chat's token socket could not be opened");
                LeaseRefusal::AgentUnavailable
            })?;
            Ok(Some(run as Arc<dyn SandboxRun>))
        })
    }
}

struct LocalTeamRun {
    me: Weak<Self>,
    parts: Arc<LocalTeamParts>,
    tasks: Arc<TermTasks>,
    helpers: Mutex<JoinSet<()>>,
    conversation: String,
    socket: PathBuf,
    host: Arc<LocalTeamHost>,
    gate: Mutex<TurnGate>,
    open: watch::Sender<bool>,
    stop: watch::Sender<bool>,
}

impl LocalTeamRun {
    fn open(
        parts: Arc<LocalTeamParts>,
        tasks: Arc<TermTasks>,
        conversation: String,
        workspace: PathBuf,
        launch: LaunchAgent,
    ) -> io::Result<Arc<Self>> {
        nessa_local_storage::create_directory(&parts.sockets)?;
        let mut name = [0u8; 16];
        getrandom::fill(&mut name).map_err(io::Error::other)?;
        let socket = parts.sockets.join(format!("{}.sock", hex::encode(name)));
        let listener = UnixListener::bind(&socket)?;
        let expected_uid = {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
            std::fs::symlink_metadata(&socket)?.uid()
        };
        let (open, opened) = watch::channel(true);
        let (stop, stopped) = watch::channel(false);
        let run = Arc::new_cyclic(|me: &Weak<Self>| Self {
            me: me.clone(),
            host: Arc::new(LocalTeamHost {
                parts: parts.clone(),
                workspace,
                launch,
                socket: socket.clone(),
                opened,
            }),
            parts,
            tasks,
            helpers: Mutex::new(JoinSet::new()),
            conversation,
            socket,
            gate: Mutex::new(TurnGate::default()),
            open,
            stop,
        });
        run.helpers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .spawn(serve_helpers(
                listener,
                expected_uid,
                Arc::downgrade(&run),
                stopped,
            ));
        Ok(run)
    }

    fn with_gate<T>(&self, change: impl FnOnce(&mut TurnGate, &mut Vec<GateEffect>) -> T) -> T {
        let mut effects = Vec::new();
        let answer = {
            let mut gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
            let answer = change(&mut gate, &mut effects);
            let _ = self.open.send(gate.takes_input());
            answer
        };
        for effect in effects {
            if let GateEffect::Revoke(execution) = effect {
                self.revoke(execution);
            }
        }
        answer
    }

    fn revoke(&self, execution: String) {
        let Some(run) = self.me.upgrade() else {
            return;
        };
        self.tasks.spawn_future(async move {
            let done = match run.parts.term.term() {
                Some(term) => run
                    .parts
                    .revocations
                    .revoke(&RunRef {
                        store: term.store,
                        conversation: run.conversation.clone(),
                        turn: execution.clone(),
                        run_epoch: term.epoch,
                    })
                    .await
                    .map_err(|error| error.to_string()),
                None => Err("no local term".to_owned()),
            };
            match done {
                Ok(()) => run.with_gate(|gate, effects| gate.revoked(&execution, effects)),
                Err(error) => {
                    tracing::warn!(%error, conversation = %run.conversation, "a finished team turn was not revoked at the egress; asking again");
                    run.with_gate(|gate, _| gate.revoke_failed(&execution));
                    nessa_timer::clock::sleep(REVOKE_RETRY).await;
                    run.with_gate(|gate, effects| gate.retry(effects));
                }
            }
        });
    }

    async fn answer(&self, request: &HelperRequest) -> HelperAnswer {
        let refused = |refused| HelperAnswer::Refused {
            v: HELPER_VERSION,
            refused,
        };
        let Some(execution) = self.with_gate(|gate, _| {
            gate.takes_input()
                .then(|| gate.bound().map(str::to_owned))
                .flatten()
        }) else {
            return refused(HelperRefusal::NoLiveTurn);
        };
        let Some(term) = self.parts.term.term() else {
            return refused(HelperRefusal::LeaderUnreachable);
        };
        let Some(facts) = self.parts.facts.facts(&self.conversation, &execution).await else {
            return refused(HelperRefusal::NoLiveTurn);
        };
        let now = nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let exp = u64::try_from((now + self.parts.token_ttl).as_millis()).unwrap_or(u64::MAX);
        let mint = MintRequest {
            request: execution.clone(),
            conversation_id: self.conversation.clone(),
            execution_id: execution,
            run_epoch: term.epoch.get(),
            epoch: term.epoch.get(),
            store_incarnation: term.store.to_string(),
            provider: request.provider,
        };
        let claims = match turn_claims(
            facts,
            &mint,
            LOCAL_DEPLOYMENT,
            local_workload(LOCAL_DEPLOYMENT),
            exp,
        ) {
            Ok(claims) => claims,
            Err(MintRefusal::ModelAccountMissing) => return refused(HelperRefusal::NotThisTurn),
            Err(_) => return refused(HelperRefusal::NoLiveTurn),
        };
        match self.parts.mint.mint(&claims) {
            Ok(token) => HelperAnswer::Token {
                v: HELPER_VERSION,
                token,
                expires_at_ms: exp,
            },
            Err(error) => {
                tracing::warn!(%error, conversation = %self.conversation, "a team turn token could not be minted");
                refused(HelperRefusal::LeaderUnreachable)
            }
        }
    }
}

impl Drop for LocalTeamRun {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
    }
}

impl SandboxRun for LocalTeamRun {
    fn host(&self) -> Arc<dyn HarnessHost> {
        self.host.clone()
    }

    fn turn_starting(&self, execution: &str) {
        self.with_gate(|gate, effects| gate.turn_starting(execution, effects));
    }

    fn ends(&self) -> SandboxFuture<'static, LeaseEndCause> {
        Box::pin(std::future::pending())
    }

    fn end(&self, _cause: LeaseEndCause) -> SandboxFuture<'_, LeaseRelease> {
        self.with_gate(|gate, effects| gate.ending(effects));
        let _ = self.stop.send(true);
        Box::pin(async { LeaseRelease::ByAgentClose })
    }

    fn accounted(&self) -> SandboxFuture<'static, ()> {
        Box::pin(std::future::pending())
    }
}

async fn serve_helpers(
    listener: UnixListener,
    expected_uid: u32,
    run: Weak<LocalTeamRun>,
    stopped: watch::Receiver<bool>,
) {
    serve_helpers_with(
        listener,
        expected_uid,
        MAX_HELPER_CONNECTIONS,
        HELPER_READ_TIMEOUT,
        run,
        stopped,
    )
    .await;
}

async fn serve_helpers_with(
    listener: UnixListener,
    expected_uid: u32,
    max_connections: usize,
    read_timeout: Duration,
    run: Weak<LocalTeamRun>,
    mut stopped: watch::Receiver<bool>,
) {
    let slots = Arc::new(Semaphore::new(max_connections));
    let mut connections = JoinSet::new();
    loop {
        let permit = tokio::select! {
            permit = slots.clone().acquire_owned() => match permit {
                Ok(permit) => permit,
                Err(_) => return,
            },
            _ = stopped.wait_for(|stop| *stop) => return,
        };
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            _ = stopped.wait_for(|stop| *stop) => return,
        };
        let Ok((stream, _)) = accepted else {
            continue;
        };
        let Ok(cred) = stream.peer_cred() else {
            continue;
        };
        if cred.uid() != expected_uid {
            continue;
        }
        let Some(run) = run.upgrade() else {
            return;
        };
        while connections.try_join_next().is_some() {}
        connections.spawn(async move {
            let _permit = permit;
            let (read, mut write) = stream.into_split();
            let mut line = String::new();
            let mut reader = BufReader::new(tokio::io::AsyncReadExt::take(read, MAX_HELPER_LINE));
            let Ok(Ok(_)) =
                nessa_timer::clock::timeout(read_timeout, reader.read_line(&mut line)).await
            else {
                return;
            };
            let answer = match serde_json::from_str::<HelperRequest>(line.trim_end()) {
                Ok(request) if request.v == HELPER_VERSION => run.answer(&request).await,
                _ => HelperAnswer::Refused {
                    v: HELPER_VERSION,
                    refused: HelperRefusal::NotThisTurn,
                },
            };
            let Ok(mut text) = serde_json::to_string(&answer) else {
                return;
            };
            text.push('\n');
            let _ = write.write_all(text.as_bytes()).await;
        });
    }
}

struct LocalTeamHost {
    parts: Arc<LocalTeamParts>,
    workspace: PathBuf,
    launch: LaunchAgent,
    socket: PathBuf,
    opened: watch::Receiver<bool>,
}

impl LocalTeamHost {
    fn native_home(&self) -> PathBuf {
        self.parts
            .agent_homes
            .join(crate::local_team::native_home_name(self.launch))
    }
}

impl HarnessHost for LocalTeamHost {
    fn model_credential_helper(&self) -> Option<String> {
        launch_spec(self.launch).session.credential_helper()
    }

    fn paths_here(&self) -> bool {
        true
    }

    fn context_environment(&self) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
        vec![(
            launch_spec(self.launch).native_home.variable.into(),
            self.native_home().into_os_string(),
        )]
    }

    fn workspace(&self) -> &Path {
        &self.workspace
    }

    fn start(&self, launch: HarnessLaunch) -> Result<HarnessProcess, AgentError> {
        let here = launch.here.ok_or_else(|| {
            AgentError::InvalidInput("a team chat's agent has no launch on this machine".into())
        })?;
        let spec = launch_spec(self.launch);
        let native_home = self.native_home();
        let unavailable = |error: io::Error| AgentError::InvalidInput(error.to_string());
        nessa_local_storage::create_directory(&native_home).map_err(unavailable)?;
        let inherited: Vec<(String, String)> = here
            .environment
            .into_iter()
            .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
            .filter(|(name, _)| *name != spec.native_home.variable)
            .collect();
        let home = inherited
            .iter()
            .find(|(name, _)| name == "HOME")
            .map(|(_, value)| value.clone())
            .unwrap_or_default();
        let workspace = here.workspace.to_string_lossy().into_owned();
        let helper = self.parts.token_helper.to_string_lossy().into_owned();
        let at = |slot: Placeholder| match slot {
            Placeholder::ModelBaseUrl => self.parts.model_base_url.clone(),
            Placeholder::TokenHelper => helper.clone(),
            Placeholder::Workspace => workspace.clone(),
            Placeholder::TurnHome => home.clone(),
            Placeholder::EgressProxy => String::new(),
        };
        if let Some((name, text)) = config_file(&spec, &at) {
            std::fs::write(native_home.join(name), text).map_err(unavailable)?;
        }
        let mut environment =
            process_environment(&spec, inherited, &native_home.to_string_lossy(), &at);
        environment.insert(
            TOKEN_SOCKET_VARIABLE.to_owned(),
            self.socket.to_string_lossy().into_owned(),
        );
        let environment: Vec<(String, String)> = environment.into_iter().collect();
        let process = self.parts.programs.start(ProgramStart {
            executable: here.executable.executable(),
            arguments: &here.arguments,
            workspace: &here.workspace,
            environment: &environment,
        })?;
        Ok(HarnessProcess {
            input: Box::new(GatedInput {
                inner: process.input,
                opened: self.opened.clone(),
                waiting: None,
            }),
            output: process.output,
            control: process.control,
        })
    }
}

struct GatedInput {
    inner: Box<dyn AsyncWrite + Send + Unpin>,
    opened: watch::Receiver<bool>,
    waiting: Option<Pin<Box<dyn Future<Output = ()> + Send>>>,
}

impl GatedInput {
    fn poll_open(&mut self, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        loop {
            if let Some(waiting) = self.waiting.as_mut() {
                match waiting.as_mut().poll(context) {
                    Poll::Ready(()) => self.waiting = None,
                    Poll::Pending => return Poll::Pending,
                }
            }
            match self.opened.has_changed() {
                Err(_) => return Poll::Ready(Err(io::ErrorKind::BrokenPipe.into())),
                Ok(_) if *self.opened.borrow_and_update() => return Poll::Ready(Ok(())),
                Ok(_) => {
                    let mut opened = self.opened.clone();
                    self.waiting = Some(Box::pin(async move {
                        let _ = opened.wait_for(|open| *open).await;
                    }));
                }
            }
        }
    }
}

impl AsyncWrite for GatedInput {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.poll_open(context) {
            Poll::Ready(Ok(())) => Pin::new(&mut self.inner).poll_write(context, buffer),
            Poll::Ready(Err(error)) => Poll::Ready(Err(error)),
            Poll::Pending => Poll::Pending,
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex as StdMutex;

    use async_trait::async_trait;
    use nessa_agent_launch::protocol::{
        OriginKind, Payer, PayerKind, TurnAccounts, TurnFactsRecord, TurnTokenClaims,
        TURN_FACTS_VERSION,
    };
    use nessa_agent_launch::spec::EgressProvider;
    use nessa_agent_ports::agent_execution::providers::{
        ExecutableUse, ExecutableUseAdmissionFailure, ExecutableUseGuard, ExecutableUseSnapshot,
        HereLaunch,
    };
    use nessa_auth_ports::domain::{AppNamespace, GroupId, OrganizationId, Owner, OwnerRef};
    use nessa_deployment::{Epoch, StoreIncarnation};
    use nessa_model_egress::application::{BudgetRefusal, EgressStoreError, MintError};
    use nessa_sandbox::application::EgressError;
    use tokio::io::AsyncReadExt;
    use tokio::net::UnixStream;

    use super::*;
    use crate::sandbox_runner::SandboxConversation;

    const CHAT: &str = "chat-1";

    struct TeamChat;

    #[async_trait]
    impl SandboxConversations for TeamChat {
        async fn conversation(
            &self,
            conversation: &str,
        ) -> Result<Option<SandboxConversation>, EgressError> {
            Ok((conversation == CHAT).then(|| SandboxConversation {
                owner: Owner::new(
                    OrganizationId::new("acme").unwrap(),
                    OwnerRef::Group(GroupId::new("g_red").unwrap()),
                ),
                app_namespace: AppNamespace::DEFAULT,
                deleted: false,
            }))
        }
    }

    struct Running;

    #[async_trait]
    impl RunningTurnFacts for Running {
        async fn facts(&self, conversation: &str, execution: &str) -> Option<TurnFactsRecord> {
            (conversation == CHAT && execution.starts_with("execution-")).then(|| TurnFactsRecord {
                v: TURN_FACTS_VERSION,
                owning_team: "g_red".into(),
                payer: Payer {
                    kind: PayerKind::Team,
                    group: "g_red".into(),
                    fallback: false,
                },
                accounts: TurnAccounts {
                    organization: "org_1".into(),
                    team: Some("g_red".into()),
                    person: "p_ana".into(),
                },
                initiator: "p_ana".into(),
                origin_kind: OriginKind::Person,
                profile: "pf_abcdefg234".into(),
                profile_revision: 4,
                agent: "claude".into(),
                model: "the-model".into(),
                prices: nessa_agent_launch::protocol::TurnPrices {
                    digest: "ab".repeat(32),
                },
            })
        }
    }

    struct ClaimsAsToken;

    impl TurnTokenMint for ClaimsAsToken {
        fn mint(&self, claims: &TurnTokenClaims) -> Result<String, MintError> {
            Ok(serde_json::to_string(claims).unwrap())
        }
    }

    #[derive(Default)]
    struct Revoked(StdMutex<Vec<String>>);

    #[async_trait]
    impl TurnRevocations for Revoked {
        async fn revoke(&self, run: &RunRef) -> Result<(), EgressStoreError> {
            self.0.lock().unwrap().push(run.turn.clone());
            Ok(())
        }

        async fn refusal(
            &self,
            _store: &StoreIncarnation,
            _conversation: &str,
            _turn: &str,
        ) -> Result<Option<BudgetRefusal>, EgressStoreError> {
            Ok(None)
        }
    }

    struct Term;

    impl LocalTerm for Term {
        fn term(&self) -> Option<LeaseTerm> {
            Some(LeaseTerm {
                store: StoreIncarnation::from_bytes([1; 16]),
                epoch: Epoch::new(3).unwrap(),
            })
        }
    }

    async fn ask(sockets: &Path) -> HelperAnswer {
        let socket = std::fs::read_dir(sockets)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let mut stream = UnixStream::connect(socket).await.unwrap();
        let request = HelperRequest {
            v: HELPER_VERSION,
            provider: EgressProvider::Anthropic,
        };
        let mut line = serde_json::to_string(&request).unwrap();
        line.push('\n');
        stream.write_all(line.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        serde_json::from_str(answer.trim_end()).unwrap()
    }

    fn refused(answer: &HelperAnswer) -> Option<HelperRefusal> {
        match answer {
            HelperAnswer::Refused { refused, .. } => Some(*refused),
            HelperAnswer::Token { .. } => None,
        }
    }

    async fn settled(revoked: &Revoked, count: usize) -> Vec<String> {
        for _ in 0..200 {
            let seen = revoked.0.lock().unwrap().clone();
            if seen.len() >= count {
                return seen;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        revoked.0.lock().unwrap().clone()
    }

    #[tokio::test]
    async fn spec_ttoken_009_a_local_team_turn_gets_a_token_for_its_own_turn_only() {
        let directory = tempfile::tempdir().unwrap();
        let short = tempfile::tempdir_in("/tmp").unwrap();
        let sockets = short.path().join("sockets");
        let revoked = Arc::new(Revoked::default());
        let hosts = LocalTeamHosts::new(LocalTeamParts {
            conversations: Arc::new(TeamChat),
            facts: Arc::new(Running),
            mint: Arc::new(ClaimsAsToken),
            revocations: revoked.clone(),
            term: Arc::new(Term),
            workspace: directory.path().to_path_buf(),
            model_base_url: "http://127.0.0.1:9".to_owned(),
            token_helper: directory.path().join("helper"),
            agent_homes: directory.path().join("homes"),
            sockets: sockets.clone(),
            token_ttl: Duration::from_secs(60),
            programs: crate::local_team::supervised_test::supervised(),
        });
        assert!(hosts
            .open("chat-elsewhere", "claude")
            .await
            .unwrap()
            .is_none());
        let run = hosts.open(CHAT, "claude").await.unwrap().unwrap();
        assert_eq!(
            refused(&ask(&sockets).await),
            Some(HelperRefusal::NoLiveTurn)
        );

        run.turn_starting("execution-1");
        let HelperAnswer::Token { token, .. } = ask(&sockets).await else {
            panic!("a bound turn gets a token");
        };
        let claims: TurnTokenClaims = serde_json::from_str(&token).unwrap();
        assert_eq!(claims.turn, "execution-1");
        assert_eq!(claims.conversation, CHAT);
        assert_eq!(claims.deployment, LOCAL_DEPLOYMENT);
        assert_eq!(claims.workload, local_workload(LOCAL_DEPLOYMENT));
        assert_eq!(claims.run_epoch, 3);

        run.turn_starting("execution-2");
        assert_eq!(settled(&revoked, 1).await, vec!["execution-1".to_owned()]);
        let HelperAnswer::Token { token, .. } = ask(&sockets).await else {
            panic!("the next turn gets a token of its own");
        };
        let claims: TurnTokenClaims = serde_json::from_str(&token).unwrap();
        assert_eq!(claims.turn, "execution-2");

        let _ = run.end(LeaseEndCause::Closed).await;
        assert_eq!(
            settled(&revoked, 2).await,
            vec!["execution-1".to_owned(), "execution-2".to_owned()]
        );
    }

    #[tokio::test]
    async fn starting_local_team_harness_does_not_readmit_executable() {
        struct CountingUse {
            executable: PathBuf,
            admits: Arc<AtomicUsize>,
        }

        impl ExecutableUse for CountingUse {
            fn executable(&self) -> &Path {
                &self.executable
            }

            fn admit(&self) -> Result<Box<dyn ExecutableUseGuard>, ExecutableUseAdmissionFailure> {
                self.admits.fetch_add(1, Ordering::SeqCst);
                panic!("LocalTeamHost::start must not call admit() a second time")
            }
        }

        let directory = tempfile::tempdir().unwrap();
        let short = tempfile::tempdir_in("/tmp").unwrap();
        let hosts = LocalTeamHosts::new(LocalTeamParts {
            conversations: Arc::new(TeamChat),
            facts: Arc::new(Running),
            mint: Arc::new(ClaimsAsToken),
            revocations: Arc::new(Revoked::default()),
            term: Arc::new(Term),
            workspace: directory.path().to_path_buf(),
            model_base_url: "http://127.0.0.1:9".to_owned(),
            token_helper: directory.path().join("helper"),
            agent_homes: directory.path().join("homes"),
            sockets: short.path().join("sockets"),
            token_ttl: Duration::from_secs(60),
            programs: crate::local_team::supervised_test::supervised(),
        });
        let run = hosts.open(CHAT, "claude").await.unwrap().unwrap();
        let admits = Arc::new(AtomicUsize::new(0));

        let mut process = run
            .host()
            .start(HarnessLaunch {
                environment: BTreeMap::new(),
                here: Some(HereLaunch {
                    executable: ExecutableUseSnapshot::new(
                        PathBuf::from("/bin/sh"),
                        Arc::new(CountingUse {
                            executable: PathBuf::from("/bin/sh"),
                            admits: admits.clone(),
                        }),
                    )
                    .unwrap(),
                    arguments: vec!["-c".into(), "true".into()],
                    workspace: directory.path().to_path_buf(),
                    environment: BTreeMap::new(),
                }),
            })
            .expect("valid executable starts");
        assert_eq!(admits.load(Ordering::SeqCst), 0);
        process
            .control
            .cleanup(Duration::from_millis(50), Duration::from_millis(50))
            .await
            .expect("spawned process cleans up cleanly");

        let missing = directory.path().join("does-not-exist-binary");
        assert!(run
            .host()
            .start(HarnessLaunch {
                environment: BTreeMap::new(),
                here: Some(HereLaunch {
                    executable: ExecutableUseSnapshot::new(
                        missing.clone(),
                        Arc::new(CountingUse {
                            executable: missing,
                            admits: admits.clone(),
                        }),
                    )
                    .unwrap(),
                    arguments: Vec::new(),
                    workspace: directory.path().to_path_buf(),
                    environment: BTreeMap::new(),
                }),
            })
            .is_err());
        assert_eq!(admits.load(Ordering::SeqCst), 0);

        let _ = run.end(LeaseEndCause::Closed).await;
    }

    #[tokio::test]
    async fn answer_refuses_while_previous_turn_revocation_is_pending() {
        struct GatedRevocations {
            release: tokio::sync::Notify,
            called: tokio::sync::Notify,
        }

        #[async_trait]
        impl TurnRevocations for GatedRevocations {
            async fn revoke(&self, _run: &RunRef) -> Result<(), EgressStoreError> {
                self.called.notify_one();
                self.release.notified().await;
                Ok(())
            }

            async fn refusal(
                &self,
                _store: &StoreIncarnation,
                _conversation: &str,
                _turn: &str,
            ) -> Result<Option<BudgetRefusal>, EgressStoreError> {
                Ok(None)
            }
        }

        let directory = tempfile::tempdir().unwrap();
        let short = tempfile::tempdir_in("/tmp").unwrap();
        let sockets = short.path().join("sockets");
        let revocations = Arc::new(GatedRevocations {
            release: tokio::sync::Notify::new(),
            called: tokio::sync::Notify::new(),
        });
        let hosts = LocalTeamHosts::new(LocalTeamParts {
            conversations: Arc::new(TeamChat),
            facts: Arc::new(Running),
            mint: Arc::new(ClaimsAsToken),
            revocations: revocations.clone(),
            term: Arc::new(Term),
            workspace: directory.path().to_path_buf(),
            model_base_url: "http://127.0.0.1:9".to_owned(),
            token_helper: directory.path().join("helper"),
            agent_homes: directory.path().join("homes"),
            sockets: sockets.clone(),
            token_ttl: Duration::from_secs(60),
            programs: crate::local_team::supervised_test::supervised(),
        });
        let run = hosts.open(CHAT, "claude").await.unwrap().unwrap();
        run.turn_starting("execution-1");
        assert!(matches!(
            ask(&sockets).await,
            HelperAnswer::Token { .. }
        ));

        run.turn_starting("execution-2");
        revocations.called.notified().await;
        assert_eq!(
            refused(&ask(&sockets).await),
            Some(HelperRefusal::NoLiveTurn)
        );

        revocations.release.notify_one();
        let mut got_turn_2 = false;
        for _ in 0..100 {
            if let HelperAnswer::Token { token, .. } = ask(&sockets).await {
                let claims: TurnTokenClaims = serde_json::from_str(&token).unwrap();
                assert_eq!(claims.turn, "execution-2");
                got_turn_2 = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(got_turn_2);
        let _ = run.end(LeaseEndCause::Closed).await;
    }

    #[tokio::test]
    async fn serve_helpers_rejects_mismatched_uid_and_times_out_stalled_reader() {
        use std::os::unix::fs::MetadataExt;

        let directory = tempfile::tempdir().unwrap();
        let short = tempfile::tempdir_in("/tmp").unwrap();
        let parts = Arc::new(LocalTeamParts {
            conversations: Arc::new(TeamChat),
            facts: Arc::new(Running),
            mint: Arc::new(ClaimsAsToken),
            revocations: Arc::new(Revoked::default()),
            term: Arc::new(Term),
            workspace: directory.path().to_path_buf(),
            model_base_url: "http://127.0.0.1:9".to_owned(),
            token_helper: directory.path().join("helper"),
            agent_homes: directory.path().join("homes"),
            sockets: short.path().join("sockets"),
            token_ttl: Duration::from_secs(60),
            programs: crate::local_team::supervised_test::supervised(),
        });
        let run = LocalTeamRun::open(
            parts,
            Arc::new(TermTasks::new()),
            CHAT.to_owned(),
            directory.path().to_path_buf(),
            LaunchAgent::named("claude").unwrap(),
        )
        .unwrap();
        run.turn_starting("execution-1");

        let wrong_uid_path = short.path().join("wrong-uid.sock");
        let wrong_listener = UnixListener::bind(&wrong_uid_path).unwrap();
        let own_uid = std::fs::symlink_metadata(&wrong_uid_path).unwrap().uid();
        let (stop_tx, stop_rx) = watch::channel(false);
        let wrong_task = tokio::spawn(serve_helpers_with(
            wrong_listener,
            own_uid.wrapping_add(1),
            4,
            Duration::from_millis(200),
            Arc::downgrade(&run),
            stop_rx,
        ));
        let mut client = UnixStream::connect(&wrong_uid_path).await.unwrap();
        let _ = client.write_all(b"{\"v\":1,\"provider\":\"anthropic\"}\n").await;
        let mut reply = String::new();
        let _ = client.read_to_string(&mut reply).await;
        assert!(reply.is_empty());
        let _ = stop_tx.send(true);
        let _ = wrong_task.await;

        let timeout_path = short.path().join("timeout.sock");
        let timeout_listener = UnixListener::bind(&timeout_path).unwrap();
        let (stop_tx, stop_rx) = watch::channel(false);
        let timeout_task = tokio::spawn(serve_helpers_with(
            timeout_listener,
            own_uid,
            1,
            Duration::from_millis(50),
            Arc::downgrade(&run),
            stop_rx,
        ));
        let mut stalled = UnixStream::connect(&timeout_path).await.unwrap();
        let mut reply = String::new();
        let read = tokio::time::timeout(Duration::from_secs(2), stalled.read_to_string(&mut reply))
            .await
            .expect("stalled reader is closed by server timeout")
            .unwrap();
        assert_eq!(read, 0);
        let _ = stop_tx.send(true);
        let _ = timeout_task.await;

        let _ = run.end(LeaseEndCause::Closed).await;
    }
}
