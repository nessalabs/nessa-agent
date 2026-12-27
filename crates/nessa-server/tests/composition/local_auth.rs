use super::*;
use crate::agents::application::{AgentCredentialFailure, AgentCredentialSource};
use crate::agents::infrastructure::LaunchedAgentCredentials;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::desktop_runtime::application::ConversationData;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::desktop_runtime::domain::RetirementRefusal;
use nessa_auth::{
    application::dto::{
        CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
        OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
    },
    application::ports::AccessAdmission,
    domain::{CredentialId, GroupId, Owner, OwnerRef, PrincipalId},
};
use nessa_auth_adapters::local::BootstrapRequest;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use nessa_conversation_local::desktop_runtime::ConversationDirectory;
use nessa_enterprise::application::EnterpriseIdSource;
use nessa_enterprise::link::infrastructure::RandomIds;
use nessa_gateway_host::env::MockEnv;
use std::{
    future::Future,
    sync::Mutex,
    task::{Context, Poll, Waker},
    time::Duration,
};

/// A configuration naming both agents, with no file on disk for either.
///
/// Nothing here needs to exist: these are the paths the probe would stat, and
/// this is the code that decides which agents it gets to stat at all.
fn both_agents() -> AgentsConfig {
    let runtimes: serde_json::Map<String, serde_json::Value> = [AgentId::CLAUDE, AgentId::OPENCODE]
        .into_iter()
        .map(|agent| {
            (
                agent.name().to_owned(),
                serde_json::json!({
                    "command": format!("/{}", agent.name()),
                    "args": [],
                    "model": "configured-model",
                    "toolsEnabled": true,
                }),
            )
        })
        .collect();
    serde_json::from_value(serde_json::json!({
        "workspace": "/workspace",
        "selected": "claude",
        "runtimes": runtimes,
    }))
    .unwrap()
}

/// An agent the gateway could not start, with the agent already installed, is
/// not one the probe is asked about.
///
/// `providers` leaves an agent out for either of two reasons and only one of
/// them is a fact about this installation. A command nobody has installed yet
/// is a command somebody can install, and the probe re-stats it on every ask so
/// that setup keeps offering the button. A provider that could not be built
/// with everything already on disk failed on something no install re-asks, and
/// letting the probe stat that command would have it answer `ready` for an
/// agent no conversation can be opened on.
#[test]
fn an_agent_this_run_cannot_start_is_not_one_readiness_answers_for() {
    let config = both_agents();

    let all = launch_files(Some(&config), &HashSet::new(), &uncaptured());
    assert_eq!(all.len(), 2);
    assert_eq!(
        all[&AgentId::OPENCODE].command,
        Path::new("/opencode"),
        "an agent nobody has installed is still the probe's to answer for"
    );

    let narrowed = launch_files(
        Some(&config),
        &HashSet::from([AgentId::OPENCODE]),
        &uncaptured(),
    );
    assert!(!narrowed.contains_key(&AgentId::OPENCODE));
    assert!(
        narrowed.contains_key(&AgentId::CLAUDE),
        "and the agents that did build are untouched"
    );
}

/// No agents configured is no agents to answer for, which is not the same
/// answer as an agent that is configured and unstartable — it is setup having
/// nothing to list.
#[test]
fn a_gateway_configured_with_no_agents_answers_for_none() {
    assert!(launch_files(None, &HashSet::new(), &uncaptured()).is_empty());
}

fn listed(
    config: &AgentsConfig,
    configured: &HashSet<AgentId>,
    selected: AgentId,
    snapshot: &nessa_catalog::application::CatalogSnapshot,
) -> AgentsListResult {
    let listing = ComposedAgentsListing::new(
        Default::default(),
        config,
        configured,
        selected,
        &[],
        Default::default(),
    )
    .and_then(|listing| listing.compiled_defaults(snapshot))
    .unwrap();
    nessa_gateway_machines::agent_programs::AgentsListing::list(&listing, snapshot).unwrap()
}

#[test]
fn spec_catalog_004_a_model_the_override_adds_is_never_offered_auto_at_launch() {
    use nessa_catalog::application::{CatalogInputs, CatalogReader};
    use nessa_sdk::providers::ApprovalMode;
    let inputs = nessa_catalog::infrastructure::CompiledBaseline::load().unwrap();
    let document = serde_json::json!({
        "models": [{
            "provider": "gemini",
            "modelId": "gemini-test-1",
            "displayName": "Gemini Test",
            "input": { "text": true, "image": false, "audio": false },
            "output": { "text": true, "image": false, "audio": false },
            "toolUse": true,
            "reasoning": null,
            "fastMode": false,
            "maxContextWindowTokens": 200000,
            "maxOutputTokens": 32000,
            "knowledgeCutoff": "2026-06",
            "documentationUrl": "https://example.com/gemini-test"
        }]
    });
    let catalog = nessa_catalog::application::Catalog::start(
        inputs.revision(),
        inputs.source(),
        inputs
            .members(Some(&serde_json::to_vec(&document).unwrap()))
            .unwrap(),
        nessa_catalog::domain::OverrideState::None,
    )
    .current();
    let ids = |model: &str| {
        super::super::agent::offered_modes(AgentId::ANTIGRAVITY, &catalog, model)
            .into_iter()
            .map(|choice| choice.id)
            .collect::<Vec<_>>()
    };
    assert!(
        nessa_sdk::acp::vendors::approval_modes(AgentId::ANTIGRAVITY, "gemini-test-1")
            .iter()
            .any(|choice| choice.id == ApprovalMode::Auto)
    );
    assert_eq!(ids("gemini-test-1"), vec![ApprovalMode::Ask]);
    let baseline = catalog
        .models()
        .models()
        .iter()
        .find(|model| model.provider == "gemini" && model.model_id != "gemini-test-1")
        .unwrap()
        .model_id
        .clone();
    assert!(ids(&baseline).contains(&ApprovalMode::Auto));
}

#[test]
fn spec_catalog_004_a_model_the_override_adds_is_listed_ask_only_and_never_a_default() {
    use nessa_catalog::application::{CatalogInputs, CatalogReader};
    let inputs = nessa_catalog::infrastructure::CompiledBaseline::load().unwrap();
    let document = serde_json::json!({
        "models": [{
            "provider": "anthropic",
            "modelId": "claude-test-1",
            "displayName": "Claude Test",
            "input": { "text": true, "image": false, "audio": false },
            "output": { "text": true, "image": false, "audio": false },
            "toolUse": true,
            "reasoning": null,
            "fastMode": false,
            "maxContextWindowTokens": 200000,
            "maxOutputTokens": 32000,
            "knowledgeCutoff": "2026-06",
            "documentationUrl": "https://example.com/claude-test"
        }],
        "prices": [{
            "provider": "anthropic",
            "model": "claude-test-1",
            "input": 1000000,
            "cacheRead": 100000,
            "cacheWrite": { "5m": 1250000 },
            "output": 5000000,
            "serverToolUse": 0,
            "maxOutputTokens": 32000,
            "maxServerToolUses": 0,
            "maxInputTokens": 200000
        }]
    });
    let members = inputs
        .members(Some(&serde_json::to_vec(&document).unwrap()))
        .unwrap();
    let catalog = nessa_catalog::application::Catalog::start(
        inputs.revision(),
        inputs.source(),
        members,
        nessa_catalog::domain::OverrideState::None,
    );
    let config: AgentsConfig = serde_json::from_value(serde_json::json!({
        "workspace": "/workspace",
        "selected": "claude",
        "runtimes": {
            "claude": {"command": "/claude", "model": "claude-sonnet-5", "toolsEnabled": true}
        }
    }))
    .unwrap();
    let offered = listed(
        &config,
        &HashSet::from([AgentId::CLAUDE]),
        AgentId::CLAUDE,
        &catalog.current(),
    );
    let modes = |id: &str| {
        offered.items[0]
            .models
            .iter()
            .find(|model| model.model_id == id)
            .unwrap()
            .approval_modes
            .iter()
            .map(|mode| mode.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(modes("claude-test-1"), vec![WireApprovalMode::Ask]);
    assert_eq!(modes("claude-sonnet-5").len(), 3);
    let defaulted: AgentsConfig = serde_json::from_value(serde_json::json!({
        "workspace": "/workspace",
        "selected": "claude",
        "runtimes": {
            "claude": {"command": "/claude", "model": "claude-test-1", "toolsEnabled": true}
        }
    }))
    .unwrap();
    let refused = ComposedAgentsListing::new(
        Default::default(),
        &defaulted,
        &HashSet::from([AgentId::CLAUDE]),
        AgentId::CLAUDE,
        &[],
        Default::default(),
    )
    .and_then(|listing| listing.compiled_defaults(&catalog.current()))
    .err()
    .unwrap();
    assert!(refused.to_string().contains("override.json"), "{refused}");
}

#[test]
fn agent_catalog_uses_binding_choices_for_each_catalog_model() {
    let config: AgentsConfig = serde_json::from_value(serde_json::json!({
        "workspace": "/workspace",
        "selected": "claude",
        "runtimes": {
            "claude": {"command": "/claude", "model": "claude-sonnet-5", "toolsEnabled": true},
            "codex": {"command": "/codex", "model": "gpt-6-astra", "toolsEnabled": true}
        }
    }))
    .unwrap();
    let offered = listed(
        &config,
        &HashSet::from([AgentId::CLAUDE, AgentId::CODEX]),
        AgentId::CODEX,
        &nessa_catalog::application::CatalogReader::current(
            &nessa_catalog::infrastructure::baseline().unwrap(),
        ),
    );
    assert_eq!(offered.items.len(), 2);
    assert_eq!(offered.default_agent, "codex");
    for agent in &offered.items {
        let selected = agent
            .models
            .iter()
            .find(|model| model.model_id == agent.default_model)
            .unwrap();
        assert_eq!(selected.approval_modes.len(), 3);
        assert_eq!(selected.approval_modes[0].id, WireApprovalMode::Ask);
        assert_eq!(selected.approval_modes[1].id, WireApprovalMode::Auto);
        assert_eq!(selected.approval_modes[2].id, WireApprovalMode::Full);
    }
    assert_eq!(offered.items[0].agent, "claude");
    assert_eq!(offered.items[1].agent, "codex");
    for agent in &offered.items {
        for model in &agent.models {
            let ids: Vec<_> = model
                .approval_modes
                .iter()
                .map(|choice| choice.id)
                .collect();
            let expected = match model.model_id.as_str() {
                "claude-sonnet-5" | "gpt-6-astra" => vec![
                    WireApprovalMode::Ask,
                    WireApprovalMode::Auto,
                    WireApprovalMode::Full,
                ],
                _ if !cfg!(target_os = "macos") => vec![WireApprovalMode::Ask],
                "claude-haiku-4-5-20251001" => vec![WireApprovalMode::Ask, WireApprovalMode::Full],
                _ => vec![
                    WireApprovalMode::Ask,
                    WireApprovalMode::Auto,
                    WireApprovalMode::Full,
                ],
            };
            assert_eq!(ids, expected, "{} {}", agent.agent, model.model_id);
        }
    }
}

fn opened(result: Result<Arc<LocalReceiverAuthority>, RunError>) {
    if let Err(error) = result {
        panic!("journal did not open: {error}");
    }
}

fn namespace_with_registry() -> (
    tempfile::TempDir,
    std::path::PathBuf,
    std::sync::Arc<nessa_auth_adapters::local::RegistryFile>,
) {
    let directory = tempfile::tempdir().unwrap();
    let namespace = directory.path().join("namespace");
    nessa_local_storage::create_directory(&namespace.join("auth")).unwrap();
    let file = std::sync::Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            namespace.join("auth"),
            "credentials.json",
            std::sync::Arc::new(nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    );
    let store = SignInStore::new(std::sync::Arc::clone(&file));
    store
        .bootstrap(BootstrapRequest {
            gateway_id: "gateway".into(),
            organization: OrganizationInputDto { id: "org".into() },
            principal: PrincipalInputDto {
                id: "owner".into(),
                kind: PrincipalKindDto::Human,
                display_name: Some("Ada".to_owned()),
            },
            membership: MembershipInputDto {
                id: "member".into(),
                principal_id: "owner".into(),
                organization_id: "org".into(),
                role: MembershipRoleDto::Admin,
                state: MembershipStateDto::Active,
            },
            credential_id: "credential".into(),
            issued_at: SystemClock.unix_seconds() - 1,
            expires_at: None,
            grants: ["organization.manage".into()]
                .into_iter()
                .map(|action| CredentialGrantDto {
                    action,
                    resource: ResourceDto {
                        organization_id: "org".into(),
                        id: "gateway".into(),
                    },
                })
                .collect(),
        })
        .unwrap();
    (directory, namespace, file)
}

struct StartupClock;

#[tokio::test]
async fn product_revoke_waits_for_effect_hold_and_survives_observer_loss() {
    let (_directory, _namespace, file) = namespace_with_registry();
    let store = Arc::new(SignInStore::new(file));
    let id = CredentialId::new("credential").unwrap();
    let hold = store.hold(&id).await.unwrap();
    let admin = Arc::new(LocalAdmin {
        store: store.clone(),
        inventory: None,
    });
    let task = tokio::spawn(async move {
        admin
            .revoke(RevokeCredentialRequest {
                request_id: "held-revoke".into(),
                issuer_principal_id: "owner".into(),
                credential_id: "credential".into(),
                revoked_at: SystemClock.unix_seconds(),
            })
            .await
    });
    // Tokio's fair lock queues a later reader behind the physical revoke
    // writer. Observe that ordering before cancelling the socket observer;
    // merely yielding would allow a late worker to pass the old try-write path.
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let mut probe = std::pin::pin!(store.hold(&id));
            match probe.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Pending => break,
                Poll::Ready(Ok(read)) => drop(read),
                Poll::Ready(Err(_)) => panic!("the credential authority became unavailable"),
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(!task.is_finished());
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    drop(hold);
    assert!(
        tokio::time::timeout(Duration::from_secs(2), store.hold(&id))
            .await
            .unwrap()
            .unwrap()
            .snapshot
            .credential
            .revoked_at()
            .is_some()
    );
}

impl ServerClock for StartupClock {
    fn elapsed_ms(&self) -> u64 {
        0
    }
}

fn startup_environment(namespace: &Path) -> Environment {
    let mut config =
        Environment::load(&crate::env::MockEnv::new().set("NESSA_STAGE", "ci")).unwrap();
    config.auth_directory = Some(namespace.join("auth"));
    config
}

/// Offline owner recovery and panel rotation commit revocations while the
/// gateway is stopped. Startup reconciles both into the inventory before
/// returning routes, while the replacement credentials remain active.
#[tokio::test]
async fn startup_records_offline_credential_rotations_once() {
    use nessa_backup::application::DeletionLogStore;
    use nessa_backup::infrastructure::{read_credentials, FileDeletionLog};

    let directory = tempfile::tempdir().unwrap();
    let namespace = directory.path().join("namespace");
    nessa_local_storage::create_directory(&namespace.join("auth")).unwrap();
    let file = std::sync::Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            namespace.join("auth"),
            "credentials.v1.json",
            Arc::new(CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    );
    let store = SignInStore::new(std::sync::Arc::clone(&file));
    let owner_person = EnterpriseIdSource::person_id(&RandomIds);
    let now = SystemClock.unix_seconds();
    store
        .bootstrap(BootstrapRequest {
            gateway_id: "gateway".into(),
            organization: OrganizationInputDto { id: "org".into() },
            principal: PrincipalInputDto {
                id: owner_person.as_str().to_owned(),
                kind: PrincipalKindDto::Human,
                display_name: Some("Ada".to_owned()),
            },
            membership: MembershipInputDto {
                id: "member".into(),
                principal_id: owner_person.as_str().to_owned(),
                organization_id: "org".into(),
                role: MembershipRoleDto::Admin,
                state: MembershipStateDto::Active,
            },
            credential_id: "credential".into(),
            issued_at: now - 1,
            expires_at: None,
            grants: vec![CredentialGrantDto {
                action: "organization.manage".into(),
                resource: ResourceDto {
                    organization_id: "org".into(),
                    id: "gateway".into(),
                },
            }],
        })
        .unwrap();
    for (request, credential) in [("panel-first", "panel-old"), ("panel-next", "panel-new")] {
        store
            .provision_surface(
                "panel",
                request.into(),
                credential.into(),
                vec!["machines.read".into(), "agents.read".into()],
                now,
                None,
            )
            .unwrap();
    }
    store
        .recover_owner("owner-new".into(), &["organization.manage"], now, None)
        .unwrap();
    nessa_local_storage::create_directory(&namespace.join("receiver-access")).unwrap();
    let log = FileDeletionLog::open(namespace.join("backup")).unwrap();
    assert!(log.load().await.unwrap().entries().is_empty());

    let config = startup_environment(&namespace);
    let signer = super::super::native_pairing::restore_statement_signer(
        &namespace,
        Arc::new(nessa_auth_adapters::local::DeviceStore::new(file)),
        Arc::new(store),
        Arc::new(SystemClock),
    )
    .await
    .unwrap();
    let leader = super::super::leader::lead(&config).await.unwrap();
    super::super::enterprise_link::bind_local_owner_in_of_one(
        &leader,
        Arc::new(SystemClock),
        &OrganizationId::new("org").unwrap(),
        "gateway",
        owner_person,
        "Ada",
        signer.public_key(),
    )
    .await
    .unwrap();
    drop(
        product_state(&config, Arc::new(StartupClock), None, &leader)
            .await
            .unwrap(),
    );
    leader.release().await.unwrap();
    tokio::task::yield_now().await;
    let captured = log.load().await.unwrap();
    let keys: Vec<_> = captured
        .entries()
        .iter()
        .map(|entry| entry.fence().key())
        .collect();
    assert_eq!(keys.len(), 2, "{keys:?}");
    assert!(keys.contains(&"credential:device:credential"));
    assert!(keys.contains(&"credential:device:panel-old"));
    let credentials =
        read_credentials(&std::fs::read(namespace.join("auth/credentials.v1.json")).unwrap())
            .unwrap();
    for id in ["owner-new", "panel-new"] {
        assert!(
            !credentials
                .credentials
                .iter()
                .find(|row| row.id == id)
                .unwrap()
                .revoked
        );
    }

    let leader = super::super::leader::lead(&config).await.unwrap();
    drop(
        product_state(&config, Arc::new(StartupClock), None, &leader)
            .await
            .unwrap(),
    );
    leader.release().await.unwrap();
    assert_eq!(log.load().await.unwrap(), captured);
}

/// Startup cannot report reconciled deletion evidence while a committed
/// source is unreadable. The authenticated prior inventory remains intact.
#[tokio::test]
async fn startup_refuses_an_unreadable_committed_fence_source() {
    use nessa_backup::application::DeletionLogStore;
    use nessa_backup::infrastructure::FileDeletionLog;

    let (_directory, namespace, store) = namespace_with_registry();
    drop(store);
    std::fs::rename(
        namespace.join("auth/credentials.json"),
        namespace.join("auth/credentials.v1.json"),
    )
    .unwrap();
    nessa_local_storage::create_directory(&namespace.join("receiver-access")).unwrap();
    nessa_local_storage::create_directory(&namespace.join("conversations")).unwrap();
    std::fs::write(
        namespace.join("conversations/metadata.sqlite3"),
        b"broken synthetic database",
    )
    .unwrap();
    let log = FileDeletionLog::open(namespace.join("backup")).unwrap();
    let empty = log.load().await.unwrap();
    let (before, _) = empty.append(
        nessa_backup::domain::DeletionFence::conversation("previously-deleted", 7, false).unwrap(),
    );
    log.store(&empty, &before).await.unwrap();
    let config = startup_environment(&namespace);
    let leader = super::super::leader::lead(&config).await.unwrap();
    let result = product_state(&config, Arc::new(StartupClock), None, &leader).await;
    assert!(matches!(result, Err(RunError::Authentication(_))));
    assert_eq!(log.load().await.unwrap(), before);
}

/// Native pairing opens the receiver journal. That must not create
/// `conversations/`, which retirement reads as conversation data still there.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_native_only_journal_is_not_conversation_data() {
    let (_directory, namespace, file) = namespace_with_registry();
    let store = nessa_auth_adapters::local::DeviceStore::new(file);
    assert!(!receiver_cleanup_owed(&store).unwrap());
    opened(receiver_access(&namespace, &store, "policy"));
    let journal = receiver_journal(&namespace);
    assert!(journal.is_file(), "{}", journal.display());
    assert!(!conversation_root(&namespace).exists());
    let data = ConversationDirectory::new(conversation_root(&namespace));
    assert!(data.missing());
    assert_eq!(
        RetirementRefusal::of(true, data.missing()),
        RetirementRefusal::DataMissing
    );
}

/// An absent journal is created when nothing owes a fence, and left absent
/// when an enrollment still does. Creating one would make that fence a
/// missing receiver.
#[test]
fn a_missing_journal_is_not_recreated_while_cleanup_is_owed() {
    let (_directory, namespace, file) = namespace_with_registry();
    let store = nessa_auth_adapters::local::DeviceStore::new(file);
    opened(receiver_access(&namespace, &store, "policy"));
    let journal = receiver_journal(&namespace);
    std::fs::remove_file(&journal).unwrap();
    opened(receiver_access(&namespace, &store, "policy"));
    assert!(journal.is_file());

    std::fs::remove_file(&journal).unwrap();
    let Err(error) = open_receiver_journal(&namespace, "policy", true, &OsJournalFiles) else {
        panic!("a journal was opened while cleanup is owed");
    };
    let RunError::ReceiverJournal(missing) = &error else {
        panic!("expected a missing journal, got {error}");
    };
    assert_eq!(missing.path(), journal.as_path());
    assert!(error
        .to_string()
        .contains("receiver access journal missing"));
    assert!(!journal.exists());
    assert!(!conversation_root(&namespace).exists());
    assert!(
        matches!(
            open_receiver_journal(&namespace, "policy", true, &OsJournalFiles),
            Err(RunError::ReceiverJournal(_))
        ),
        "a second start created a journal"
    );
    assert!(!journal.exists());

    opened(open_receiver_journal(
        &namespace,
        "policy",
        false,
        &OsJournalFiles,
    ));
    opened(open_receiver_journal(
        &namespace,
        "policy",
        true,
        &OsJournalFiles,
    ));
    assert!(journal.is_file());
}

/// The owed-cleanup decision is read before any journal is created. A store
/// that cannot answer that read fails authentication and leaves the namespace
/// without a journal file.
#[test]
fn a_failed_pending_pairings_read_is_authentication_and_creates_no_journal() {
    let directory = tempfile::tempdir().unwrap();
    let namespace = directory.path().join("namespace");
    nessa_local_storage::create_directory(&namespace.join("auth")).unwrap();
    let file = std::sync::Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            namespace.join("auth"),
            "credentials.json",
            std::sync::Arc::new(nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    );
    let store = SignInStore::new(std::sync::Arc::clone(&file));
    let devices = nessa_auth_adapters::local::DeviceStore::new(file);
    assert!(!store.is_initialized());
    let Err(error) = receiver_access(&namespace, &devices, "policy") else {
        panic!("a journal was opened without a pairing read");
    };
    assert!(matches!(error, RunError::Authentication(_)), "{error}");
    assert!(
        error
            .to_string()
            .contains("could not read whether receiver cleanup is owed"),
        "{error}"
    );
    assert!(!receiver_journal(&namespace).exists());
    assert!(!conversation_root(&namespace).exists());
}

/// A journal already stored under `conversations/` is moved once. The old
/// path is not what later opens. An empty conversation directory goes with
/// it; one that still holds another file stays.
#[test]
fn a_journal_left_under_conversations_is_moved() {
    let (_directory, namespace, _store) = namespace_with_registry();
    let legacy_dir = conversation_root(&namespace);
    nessa_local_storage::create_directory(&legacy_dir).unwrap();
    let legacy = legacy_dir.join("receiver-access.sqlite3");
    match LocalReceiverAuthority::open(&legacy, "policy", Arc::new(SystemClock)) {
        Ok(authority) => drop(authority),
        Err(error) => panic!("legacy journal did not open: {error}"),
    }
    // A killed write leaves the rollback journal, and a file left in
    // write-ahead mode leaves its log, beside the database.
    for suffix in ["-journal", "-wal", "-shm"] {
        std::fs::write(
            legacy_dir.join(format!("receiver-access.sqlite3{suffix}")),
            b"x",
        )
        .unwrap();
    }
    // Cleanup owed would refuse a missing journal. The move has to happen
    // first, or this start would refuse and leave the file where it was.
    opened(open_receiver_journal(
        &namespace,
        "policy",
        true,
        &OsJournalFiles,
    ));
    let journal = receiver_journal(&namespace);
    assert!(journal.is_file());
    assert!(!legacy.exists());
    for suffix in ["-journal", "-wal", "-shm"] {
        assert!(
            !legacy_dir
                .join(format!("receiver-access.sqlite3{suffix}"))
                .exists(),
            "{suffix} stayed under conversations/"
        );
    }
    assert!(!legacy_dir.exists());

    // An earlier start moved the database and was killed before the rollback
    // file. The next start still takes that file, and the directory goes.
    let (_partial, partial, _store) = namespace_with_registry();
    let partial_dir = conversation_root(&partial);
    nessa_local_storage::create_directory(&partial_dir).unwrap();
    let partial_legacy = partial_dir.join("receiver-access.sqlite3");
    match LocalReceiverAuthority::open(&partial_legacy, "policy", Arc::new(SystemClock)) {
        Ok(authority) => drop(authority),
        Err(error) => panic!("legacy journal did not open: {error}"),
    }
    let partial_journal = receiver_journal(&partial);
    nessa_local_storage::create_directory(partial_journal.parent().unwrap()).unwrap();
    std::fs::rename(&partial_legacy, &partial_journal).unwrap();
    std::fs::write(partial_dir.join("receiver-access.sqlite3-journal"), b"x").unwrap();
    opened(open_receiver_journal(
        &partial,
        "policy",
        true,
        &OsJournalFiles,
    ));
    assert!(!partial_dir.join("receiver-access.sqlite3-journal").exists());
    assert!(!partial_dir.exists());

    let (_kept, kept, _store) = namespace_with_registry();
    let kept_dir = conversation_root(&kept);
    nessa_local_storage::create_directory(&kept_dir).unwrap();
    let kept_journal = kept_dir.join("receiver-access.sqlite3");
    match LocalReceiverAuthority::open(&kept_journal, "policy", Arc::new(SystemClock)) {
        Ok(authority) => drop(authority),
        Err(error) => panic!("legacy journal did not open: {error}"),
    }
    std::fs::write(kept_dir.join("metadata.sqlite3"), b"keep").unwrap();
    opened(open_receiver_journal(
        &kept,
        "policy",
        true,
        &OsJournalFiles,
    ));
    assert!(receiver_journal(&kept).is_file());
    assert!(!kept_journal.exists());
    assert!(kept_dir.join("metadata.sqlite3").is_file());
}

/// Both journals on disk: the current file stays, and the old rollback is not
/// renamed onto it.
#[test]
fn both_journals_present_leaves_the_current_file() {
    let (_directory, namespace, _store) = namespace_with_registry();
    let current = receiver_journal(&namespace);
    nessa_local_storage::create_directory(current.parent().unwrap()).unwrap();
    std::fs::write(&current, b"current").unwrap();
    let legacy_dir = conversation_root(&namespace);
    nessa_local_storage::create_directory(&legacy_dir).unwrap();
    let legacy = legacy_dir.join("receiver-access.sqlite3");
    std::fs::write(&legacy, b"legacy").unwrap();
    std::fs::write(
        legacy_dir.join("receiver-access.sqlite3-journal"),
        b"old-journal",
    )
    .unwrap();
    adopt_legacy_journal(&namespace, &current, &OsJournalFiles).unwrap();
    assert_eq!(std::fs::read(&current).unwrap(), b"current");
    assert_eq!(std::fs::read(&legacy).unwrap(), b"legacy");
    assert_eq!(
        std::fs::read(legacy_dir.join("receiver-access.sqlite3-journal")).unwrap(),
        b"old-journal"
    );
}

/// A parent that is a file is not an absent journal.
#[test]
fn a_non_notfound_stat_is_agent_not_a_missing_journal() {
    let (_directory, namespace, _store) = namespace_with_registry();
    std::fs::write(namespace.join("receiver-access"), b"not-a-directory").unwrap();
    let error = match open_receiver_journal(&namespace, "policy", true, &OsJournalFiles) {
        Err(error) => error,
        Ok(_) => panic!("a file where the journal directory should be was opened"),
    };
    assert!(
        matches!(error, RunError::Agent(_)),
        "expected Agent, got {error}"
    );

    let (_directory, blocked, _store) = namespace_with_registry();
    std::fs::write(conversation_root(&blocked), b"not-a-directory").unwrap();
    let error = match open_receiver_journal(&blocked, "policy", true, &OsJournalFiles) {
        Err(error) => error,
        Ok(_) => panic!("a file where conversations/ should be was opened"),
    };
    assert!(
        matches!(error, RunError::Agent(_)),
        "expected Agent for the legacy path, got {error}"
    );
}

/// A symlink sidecar is not a regular file, so it stays and the directory stays.
#[test]
fn a_symlink_sidecar_is_left_and_keeps_conversations() {
    let (_directory, namespace, _store) = namespace_with_registry();
    let current = receiver_journal(&namespace);
    nessa_local_storage::create_directory(current.parent().unwrap()).unwrap();
    std::fs::write(&current, b"current").unwrap();
    let legacy_dir = conversation_root(&namespace);
    nessa_local_storage::create_directory(&legacy_dir).unwrap();
    let target = namespace.join("sidecar-target");
    std::fs::write(&target, b"linked").unwrap();
    let sidecar = legacy_dir.join("receiver-access.sqlite3-journal");
    std::os::unix::fs::symlink(&target, &sidecar).unwrap();
    std::fs::write(legacy_dir.join("receiver-access.sqlite3-wal"), b"wal").unwrap();
    adopt_legacy_journal(&namespace, &current, &OsJournalFiles).unwrap();
    assert!(sidecar.symlink_metadata().unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read(&target).unwrap(), b"linked");
    assert!(legacy_dir.is_dir());
    assert!(!legacy_dir.join("receiver-access.sqlite3-wal").exists());
    assert_eq!(
        std::fs::read(
            current
                .parent()
                .unwrap()
                .join("receiver-access.sqlite3-wal")
        )
        .unwrap(),
        b"wal"
    );
    assert_eq!(std::fs::read(&current).unwrap(), b"current");
}

/// Names the substitute keeps. `Dir` is a directory; `File` is a regular file;
/// `Other` is anything a move must leave alone, a symlink included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MemoryKind {
    Dir,
    File,
}

/// A journal filesystem with no disk. Moves, stats, and directory syncs are
/// the records this holds, so a test can fail the sync after the rename.
struct MemoryJournalFiles {
    entries: std::sync::Mutex<std::collections::BTreeMap<std::path::PathBuf, MemoryKind>>,
    synced: std::sync::Mutex<Vec<std::path::PathBuf>>,
    fail_sync: bool,
}

impl MemoryJournalFiles {
    fn new(fail_sync: bool) -> Self {
        Self {
            entries: std::sync::Mutex::new(std::collections::BTreeMap::new()),
            synced: std::sync::Mutex::new(Vec::new()),
            fail_sync,
        }
    }

    fn insert(&self, path: std::path::PathBuf, kind: MemoryKind) {
        self.entries.lock().unwrap().insert(path, kind);
    }

    fn kind(&self, path: &std::path::Path) -> Option<MemoryKind> {
        self.entries.lock().unwrap().get(path).copied()
    }

    fn synced(&self) -> Vec<std::path::PathBuf> {
        self.synced.lock().unwrap().clone()
    }
}

impl JournalFiles for MemoryJournalFiles {
    fn metadata(&self, path: &std::path::Path) -> std::io::Result<JournalEntry> {
        let entries = self.entries.lock().unwrap();
        let mut ancestor = path.parent();
        while let Some(directory) = ancestor {
            if entries.get(directory) == Some(&MemoryKind::File) {
                return Err(std::io::Error::from(std::io::ErrorKind::NotADirectory));
            }
            ancestor = directory.parent();
        }
        match entries.get(path) {
            Some(MemoryKind::File) => Ok(JournalEntry::RegularFile),
            Some(_) => Ok(JournalEntry::Other),
            None => Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
        }
    }

    fn rename(&self, from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
        let mut entries = self.entries.lock().unwrap();
        let kind = entries
            .remove(from)
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
        entries.insert(to.to_path_buf(), kind);
        Ok(())
    }

    fn remove_dir(&self, path: &std::path::Path) -> std::io::Result<()> {
        let mut entries = self.entries.lock().unwrap();
        if entries.get(path) != Some(&MemoryKind::Dir) {
            return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        }
        if entries
            .keys()
            .any(|entry| entry.parent() == Some(path) && entry.as_path() != path)
        {
            return Err(std::io::Error::from(std::io::ErrorKind::DirectoryNotEmpty));
        }
        entries.remove(path);
        Ok(())
    }

    fn sync_directory(&self, path: &std::path::Path) -> std::io::Result<()> {
        if self.fail_sync {
            return Err(std::io::Error::other("directory sync failed"));
        }
        if self.entries.lock().unwrap().get(path) != Some(&MemoryKind::Dir) {
            return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        }
        self.synced.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }

    fn create_directory(&self, path: &std::path::Path) -> std::io::Result<()> {
        let mut entries = self.entries.lock().unwrap();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && entries.get(parent) != Some(&MemoryKind::Dir) {
                return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
            }
        }
        entries.insert(path.to_path_buf(), MemoryKind::Dir);
        Ok(())
    }
}

fn legacy_names(namespace: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let legacy_dir = conversation_root(namespace);
    let legacy = legacy_dir.join("receiver-access.sqlite3");
    (legacy_dir, legacy)
}

/// The move is not finished when the rename returns. The new directory, the
/// namespace, and the old directory are synced before the empty old directory
/// is removed, and the namespace is synced again once it is gone. Nothing
/// here is a real directory.
#[test]
fn a_legacy_move_syncs_its_directories_before_it_finishes() {
    let namespace = std::path::PathBuf::from("/namespace");
    let files = MemoryJournalFiles::new(false);
    files.insert(namespace.clone(), MemoryKind::Dir);
    let (legacy_dir, legacy) = legacy_names(&namespace);
    files.insert(legacy_dir.clone(), MemoryKind::Dir);
    files.insert(legacy.clone(), MemoryKind::File);
    files.insert(
        legacy_dir.join("receiver-access.sqlite3-journal"),
        MemoryKind::File,
    );
    let journal = receiver_journal(&namespace);
    adopt_legacy_journal(&namespace, &journal, &files).unwrap();
    assert_eq!(files.kind(&journal), Some(MemoryKind::File));
    assert_eq!(files.kind(&legacy), None);
    let sidecar = journal
        .parent()
        .unwrap()
        .join("receiver-access.sqlite3-journal");
    assert_eq!(files.kind(&sidecar), Some(MemoryKind::File));
    assert_eq!(files.kind(&legacy_dir), None);
    assert_eq!(
        files.synced(),
        vec![
            journal.parent().unwrap().to_path_buf(),
            namespace.clone(),
            legacy_dir,
            namespace,
        ]
    );
}

/// A file that is not a journal stays, so the old directory stays. The
/// namespace is still synced after the new directory and before the old one.
#[test]
fn a_legacy_move_syncs_the_namespace_when_the_old_directory_stays() {
    let namespace = std::path::PathBuf::from("/namespace");
    let files = MemoryJournalFiles::new(false);
    files.insert(namespace.clone(), MemoryKind::Dir);
    let (legacy_dir, legacy) = legacy_names(&namespace);
    files.insert(legacy_dir.clone(), MemoryKind::Dir);
    files.insert(legacy, MemoryKind::File);
    files.insert(legacy_dir.join("notes.txt"), MemoryKind::File);
    let journal = receiver_journal(&namespace);
    adopt_legacy_journal(&namespace, &journal, &files).unwrap();
    assert_eq!(files.kind(&journal), Some(MemoryKind::File));
    assert_eq!(files.kind(&legacy_dir), Some(MemoryKind::Dir));
    assert_eq!(
        files.synced(),
        vec![
            journal.parent().unwrap().to_path_buf(),
            namespace,
            legacy_dir,
        ]
    );
}

/// A directory sync that fails is the move not finishing. The names may
/// already have changed; startup does not report success or remove the old
/// directory.
#[test]
fn a_directory_sync_failure_leaves_the_move_unfinished() {
    let namespace = std::path::PathBuf::from("/namespace");
    let files = MemoryJournalFiles::new(true);
    files.insert(namespace.clone(), MemoryKind::Dir);
    let (legacy_dir, legacy) = legacy_names(&namespace);
    files.insert(legacy_dir.clone(), MemoryKind::Dir);
    files.insert(legacy, MemoryKind::File);
    let journal = receiver_journal(&namespace);
    let error = adopt_legacy_journal(&namespace, &journal, &files).unwrap_err();
    assert!(matches!(error, RunError::Agent(_)), "{error}");
    assert!(
        error.to_string().contains("directory sync failed"),
        "{error}"
    );
    assert_eq!(files.kind(&journal), Some(MemoryKind::File));
    assert_eq!(files.kind(&legacy_dir), Some(MemoryKind::Dir));
    assert!(files.synced().is_empty());
}

#[test]
fn spec_catalog_010_each_listed_model_says_its_own_image_input() {
    let catalog = nessa_catalog::application::CatalogReader::current(
        &nessa_catalog::infrastructure::baseline().unwrap(),
    );
    for default_model in ["gpt-6-astra", "gpt-5.6-terra"] {
        let config: AgentsConfig = serde_json::from_value(serde_json::json!({
            "workspace": "/workspace",
            "selected": "codex",
            "runtimes": {
                "codex": {"command": "/codex", "model": default_model, "toolsEnabled": true}
            }
        }))
        .unwrap();
        let offered = listed(
            &config,
            &HashSet::from([AgentId::CODEX]),
            AgentId::CODEX,
            &catalog,
        );
        let image_input = |id: &str| {
            offered.items[0]
                .models
                .iter()
                .find(|model| model.model_id == id)
                .unwrap()
                .image_input
        };
        assert!(image_input("gpt-5.6-terra"), "{default_model}");
        assert!(image_input("gpt-6-astra"), "{default_model}");
    }
}

struct StoredCredential(std::sync::Mutex<Option<crate::agents::application::AgentCredentialKind>>);

impl crate::agents::application::AgentCredentialSource for StoredCredential {
    fn read(
        &self,
        _: nessa_types::agents::AgentId,
    ) -> Result<
        Option<crate::agents::application::AgentCredential>,
        crate::agents::application::AgentCredentialFailure,
    > {
        Ok(self.0.lock().unwrap().map(|kind| {
            crate::agents::application::AgentCredential::new(kind, b"secret".to_vec()).unwrap()
        }))
    }
}

/// A running Claude is asked about by what it started with: a stored
/// credential switched to a subscription mid-run changes nothing until the
/// chat's next start, which records the subscription.
#[test]
fn a_running_claude_is_billed_by_what_it_started_with() {
    use crate::agents::application::{AgentCredentialKind, AgentCredentialSource};
    use crate::conversation::application::{AgentBilling, AgentBillings};
    use nessa_auth::domain::{OrganizationId, Owner, OwnerRef, PrincipalId};
    use nessa_session_view::domain::ConversationId;
    use nessa_types::agents::AgentId;
    let stored = std::sync::Arc::new(StoredCredential(std::sync::Mutex::new(Some(
        AgentCredentialKind::ApiKey,
    ))));
    let launched = std::sync::Arc::new(
        crate::agents::infrastructure::LaunchedAgentCredentials::new(stored.clone()),
    );
    let billings = LaunchBillings {
        credentials: launched.clone(),
        team_egress: false,
    };
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let owner = Owner::new(
        OrganizationId::new("org").unwrap(),
        OwnerRef::Person(PrincipalId::new("alice").unwrap()),
    );
    let billing = |agent| billings.billing(Some(&chat), &owner, agent).unwrap();
    // Before any start: what the next start would read.
    assert_eq!(billing(AgentId::CLAUDE), AgentBilling::ApiKey);
    let first = launched.launched(
        &chat.to_string(),
        AgentId::CLAUDE,
        Some(AgentCredentialKind::ApiKey),
    );
    *stored.0.lock().unwrap() = Some(AgentCredentialKind::OAuthToken);
    // Running on the key it started with.
    assert_eq!(billing(AgentId::CLAUDE), AgentBilling::ApiKey);
    // Parked, then started again: the start reads the subscription and
    // records it.
    drop(first);
    assert_eq!(billing(AgentId::CLAUDE), AgentBilling::Subscription);
    let second = launched.launched(
        &chat.to_string(),
        AgentId::CLAUDE,
        Some(AgentCredentialKind::OAuthToken),
    );
    assert_eq!(billing(AgentId::CLAUDE), AgentBilling::Subscription);
    // Switched back to a key while that process runs: still the subscription.
    *stored.0.lock().unwrap() = Some(AgentCredentialKind::ApiKey);
    assert_eq!(billing(AgentId::CLAUDE), AgentBilling::Subscription);
    // Once it is parked, what the next start would read: the key.
    drop(second);
    assert_eq!(billing(AgentId::CLAUDE), AgentBilling::ApiKey);
    // Codex never has a credential of Nessa's.
    *stored.0.lock().unwrap() = None;
    assert_eq!(billing(AgentId::CODEX), AgentBilling::Subscription);
}

/// A Kiro chat started on its owner's own login is billed as the
/// subscription while it runs, even once a key is saved; parked, it is asked
/// about what its next start would read.
#[test]
fn spec_kirosi_007_billed() {
    use crate::agents::application::{AgentCredentialKind, AgentCredentialSource};
    use crate::conversation::application::{AgentBilling, AgentBillings};
    use nessa_auth::domain::{OrganizationId, Owner, OwnerRef, PrincipalId};
    use nessa_session_view::domain::ConversationId;
    use nessa_types::agents::AgentId;
    let stored = std::sync::Arc::new(StoredCredential(std::sync::Mutex::new(None)));
    let launched = std::sync::Arc::new(
        crate::agents::infrastructure::LaunchedAgentCredentials::new(stored.clone()),
    );
    let billings = LaunchBillings {
        credentials: launched.clone(),
        team_egress: false,
    };
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000002").unwrap();
    let owner = Owner::new(
        OrganizationId::new("org").unwrap(),
        OwnerRef::Person(PrincipalId::new("alice").unwrap()),
    );
    let billing = || {
        billings
            .billing(Some(&chat), &owner, AgentId::KIRO)
            .unwrap()
    };
    let running = launched.launched(&chat.to_string(), AgentId::KIRO, None);
    *stored.0.lock().unwrap() = Some(AgentCredentialKind::ApiKey);
    assert_eq!(billing(), AgentBilling::Subscription);
    assert_eq!(
        billings
            .billing(Some(&chat), &owner, AgentId::OPENCODE)
            .unwrap(),
        AgentBilling::ApiKey
    );
    drop(running);
    assert_eq!(billing(), AgentBilling::ApiKey);
}

struct UnavailableCredential;

impl AgentCredentialSource for UnavailableCredential {
    fn read(
        &self,
        _: AgentId,
    ) -> Result<Option<crate::agents::application::AgentCredential>, AgentCredentialFailure> {
        Err(AgentCredentialFailure::Unavailable)
    }
}

#[test]
fn team_owned_chats_on_egress_gateway_are_billed_as_api_key_while_personal_chats_follow_credentials(
) {
    let stored = Arc::new(StoredCredential(Mutex::new(None)));
    let launched = Arc::new(LaunchedAgentCredentials::new(stored));
    let chat = ConversationId::new("00000000-0000-4000-8000-000000000003").unwrap();
    let org = OrganizationId::new("org").unwrap();
    let team_owner = Owner::new(
        org.clone(),
        OwnerRef::Group(GroupId::new("team_a").unwrap()),
    );
    let person_owner = Owner::new(org, OwnerRef::Person(PrincipalId::new("alice").unwrap()));

    let with_egress = LaunchBillings {
        credentials: launched.clone(),
        team_egress: true,
    };

    let live_claude_oauth = launched.launched(
        &chat.to_string(),
        AgentId::CLAUDE,
        Some(AgentCredentialKind::OAuthToken),
    );
    assert_eq!(
        with_egress
            .billing(Some(&chat), &team_owner, AgentId::CLAUDE)
            .unwrap(),
        AgentBilling::Subscription
    );
    drop(live_claude_oauth);
    assert_eq!(
        with_egress
            .billing(Some(&chat), &team_owner, AgentId::CLAUDE)
            .unwrap(),
        AgentBilling::ApiKey
    );

    let live_codex_native = launched.launched(&chat.to_string(), AgentId::CODEX, None);
    assert_eq!(
        with_egress
            .billing(Some(&chat), &team_owner, AgentId::CODEX)
            .unwrap(),
        AgentBilling::Subscription
    );
    drop(live_codex_native);
    assert_eq!(
        with_egress
            .billing(Some(&chat), &team_owner, AgentId::CODEX)
            .unwrap(),
        AgentBilling::ApiKey
    );

    assert_eq!(
        with_egress
            .billing(None, &team_owner, AgentId::CODEX)
            .unwrap(),
        AgentBilling::ApiKey
    );
    assert_eq!(
        with_egress
            .billing(None, &person_owner, AgentId::CODEX)
            .unwrap(),
        AgentBilling::Subscription
    );
    assert_eq!(
        with_egress
            .billing(Some(&chat), &person_owner, AgentId::CODEX)
            .unwrap(),
        AgentBilling::Subscription
    );
    assert_eq!(
        with_egress
            .billing(Some(&chat), &team_owner, AgentId::KIRO)
            .unwrap(),
        AgentBilling::Subscription
    );

    let without_egress = LaunchBillings {
        credentials: launched,
        team_egress: false,
    };
    assert_eq!(
        without_egress
            .billing(Some(&chat), &team_owner, AgentId::CODEX)
            .unwrap(),
        AgentBilling::Subscription
    );

    let unavailable_launched = Arc::new(LaunchedAgentCredentials::new(Arc::new(
        UnavailableCredential,
    )));
    let unavailable_egress = LaunchBillings {
        credentials: unavailable_launched.clone(),
        team_egress: true,
    };
    assert_eq!(
        unavailable_egress.billing(Some(&chat), &person_owner, AgentId::CLAUDE),
        Err(AccessError::Unavailable)
    );
    assert_eq!(
        unavailable_egress.billing(Some(&chat), &team_owner, AgentId::KIRO),
        Err(AccessError::Unavailable)
    );
    assert_eq!(
        unavailable_egress.billing(Some(&chat), &team_owner, AgentId::CODEX),
        Ok(AgentBilling::ApiKey)
    );
    let unavailable_no_egress = LaunchBillings {
        credentials: unavailable_launched,
        team_egress: false,
    };
    assert_eq!(
        unavailable_no_egress.billing(Some(&chat), &team_owner, AgentId::CODEX),
        Err(AccessError::Unavailable)
    );
}

fn uncaptured() -> nessa_gateway_machines::agents::application::Capture {
    use nessa_gateway_machines::agents::application::HostEnvironment;
    nessa_gateway_machines::agents::application::UncapturedEnvironment::default().current()
}

#[test]
fn spec_agent_031_agents_list_offers_only_what_the_snapshot_lists() {
    let default_of = |agent: AgentId| {
        nessa_types::agents::vendors::compiled(agent)
            .unwrap()
            .launch
            .bundled
            .as_ref()
            .unwrap()
            .default_model
    };
    let config: AgentsConfig = serde_json::from_value(serde_json::json!({
        "workspace": "/workspace",
        "selected": "claude",
        "runtimes": {
            "claude": {"command": "/claude", "model": default_of(AgentId::CLAUDE), "toolsEnabled": true},
            "codex": {"command": "/codex", "model": default_of(AgentId::CODEX), "toolsEnabled": true}
        }
    }))
    .unwrap();
    let configured = HashSet::from([AgentId::CLAUDE, AgentId::CODEX]);
    let catalog = |agents: &[AgentId]| {
        nessa_catalog::application::CatalogReader::current(
            &nessa_catalog::infrastructure::baseline_listing(
                nessa_types::agents::AgentRegistry::of_compiled(agents).unwrap(),
            )
            .unwrap(),
        )
    };
    let both = listed(
        &config,
        &configured,
        AgentId::CLAUDE,
        &catalog(&[AgentId::CLAUDE, AgentId::CODEX]),
    );
    let names: Vec<&str> = both
        .items
        .iter()
        .map(|option| option.agent.as_str())
        .collect();
    assert_eq!(names, ["claude", "codex"]);
    assert_eq!(both.default_agent, "claude");
    let terra = both.items[1]
        .models
        .iter()
        .find(|model| model.model_id == "gpt-5.6-terra")
        .unwrap();
    assert_eq!(terra.effort_levels[..2], ["none", "low"]);
    assert_eq!(terra.start_levels, terra.effort_levels[1..]);
    let retired = listed(
        &config,
        &configured,
        AgentId::CLAUDE,
        &catalog(&[AgentId::CODEX]),
    );
    let names: Vec<&str> = retired
        .items
        .iter()
        .map(|option| option.agent.as_str())
        .collect();
    assert_eq!(names, ["codex"]);
    assert_eq!(retired.default_agent, "codex");
}

#[test]
fn startup_logs_the_reason_when_terminals_are_unavailable() {
    use std::io::Write;
    use std::sync::Mutex;

    #[derive(Clone, Default)]
    struct BufferWriter(Arc<Mutex<Vec<u8>>>);

    struct Guard(Arc<Mutex<Vec<u8>>>);

    impl Write for Guard {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for BufferWriter {
        type Writer = Guard;

        fn make_writer(&'a self) -> Self::Writer {
            Guard(Arc::clone(&self.0))
        }
    }

    let captured = BufferWriter::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(captured.clone())
        .with_max_level(tracing::Level::WARN)
        .with_ansi(false)
        .finish();
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nessa-terminal-helper");
    let runtime = tracing::subscriber::with_default(subscriber, || {
        prepare_terminal_runtime(
            dir.path(),
            Some(missing.clone()),
            &Arc::new(crate::terminal::SystemTerminalHost),
        )
    });
    assert!(runtime.is_none());
    let output = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert!(
        output.contains("terminals unavailable at startup"),
        "missing startup warning in: {output}"
    );
    #[cfg(all(unix, feature = "terminals"))]
    {
        assert!(
            output.contains("reason=\"terminal helper is missing\""),
            "missing helper reason in: {output}"
        );
        assert!(
            output.contains(&missing.display().to_string()),
            "missing helper path detail in: {output}"
        );
    }
    #[cfg(all(unix, not(feature = "terminals")))]
    assert!(
        output.contains("reason=\"not built with terminals\""),
        "missing build reason in: {output}"
    );
    #[cfg(not(unix))]
    assert!(
        output.contains("reason=\"terminals are not supported on this platform\""),
        "missing platform reason in: {output}"
    );
}

async fn waiting_in_a_composed_server(settings: Option<&str>) -> Vec<&'static str> {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let env = MockEnv::new()
        .set("NESSA_DATA_DIR", data.to_str().unwrap())
        .set("NESSA_STAGE", "ci")
        .set("NESSA_IDENTITY_PROVIDER", "oidc")
        .set("NESSA_IDENTITY_ISSUER", "https://id.example")
        .set("NESSA_IDENTITY_CLIENT_ID", "client")
        .set("NESSA_IDENTITY_MEMBERS", "roster")
        .set("NESSA_IDENTITY_FIRST_ADMIN", "ada@example.com");
    let config = Environment::load(&env).unwrap();
    let leader = super::super::leader::lead_now(&config).await.unwrap();
    if let Some(settings) = settings {
        let namespace = config.auth_directory.as_ref().unwrap().parent().unwrap();
        let path = namespace.join("config.json");
        let mut file =
            nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew).unwrap();
        std::io::Write::write_all(&mut file, settings.as_bytes()).unwrap();
    }
    let product = product_state(&config, Arc::new(StartupClock), None, &leader)
        .await
        .unwrap();
    let bound = std::net::SocketAddr::from(([127, 0, 0, 1], 8080));
    let team = super::super::team_connectors::compose;
    let served = team(product.routes, &leader, &config, bound, None, None);
    let waiting = served.await.unwrap().methods_not_set_up();
    leader.release().await.unwrap();
    waiting
}

#[tokio::test]
async fn spec_gwcall_013_a_lent_key_and_moving_chats_wait_in_a_composed_server_that_pairs() {
    let pairs = r#"{"native":{"listenAddress":"127.0.0.1:0"}}"#;
    let waiting = waiting_in_a_composed_server(Some(pairs)).await;
    assert_eq!(
        waiting,
        [
            "awayKeys.lend",
            "folderCalls.answer",
            "folderCalls.take",
            "handovers.accept",
            "handovers.decline",
            "handovers.end",
            "handovers.list",
            "handovers.listAsks",
            "handovers.start",
            "sessionCopies.add",
            "sessionCopies.close",
            "sessionCopies.delete",
            "sessionCopies.get",
            "sessionCopies.open",
            "sessionCopies.pack",
            "sessionPlaces.list",
            "sessionPlaces.move",
        ]
    );
}

#[tokio::test]
async fn spec_gwcall_013_a_lent_key_and_the_organization_statements_wait_without_pairing() {
    assert_eq!(
        waiting_in_a_composed_server(None).await,
        [
            "awayKeys.lend",
            "folderCalls.answer",
            "folderCalls.take",
            "handovers.accept",
            "handovers.decline",
            "handovers.end",
            "handovers.list",
            "handovers.listAsks",
            "handovers.start",
            "organization.attestGateway",
            "organization.attestGuest",
            "organization.listKeys",
            "sessionCopies.add",
            "sessionCopies.close",
            "sessionCopies.delete",
            "sessionCopies.get",
            "sessionCopies.open",
            "sessionCopies.pack",
            "sessionPlaces.list",
            "sessionPlaces.move",
            "shareOffers.create",
            "shareOffers.list",
            "shareOffers.revoke",
        ]
    );
}

#[tokio::test]
async fn hosted_first_boot_initializes_registry_without_local_tokens_and_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let env = MockEnv::new()
        .set("NESSA_DATA_DIR", data.to_str().unwrap())
        .set("NESSA_STAGE", "ci")
        .set("NESSA_IDENTITY_PROVIDER", "oidc")
        .set("NESSA_IDENTITY_ISSUER", "https://id.example")
        .set("NESSA_IDENTITY_CLIENT_ID", "client")
        .set("NESSA_IDENTITY_MEMBERS", "roster")
        .set("NESSA_IDENTITY_FIRST_ADMIN", "ada@example.com");
    let config = Environment::load(&env).unwrap();

    let leader = super::super::leader::lead_now(&config).await.unwrap();
    let first = product_state(&config, Arc::new(StartupClock), None, &leader)
        .await
        .unwrap();
    let first_gateway = first.routes.gateway.clone();
    drop(first);
    leader.release().await.unwrap();
    tokio::task::yield_now().await;

    let auth = config.auth_directory.as_ref().unwrap();
    for forbidden in [
        auth.join("surfaces/nessa-cli.token"),
        auth.join("surfaces/nessa-panel.token"),
        auth.join("surfaces/nessa-mcp.token"),
        data.join("owner.token"),
    ] {
        assert!(
            !forbidden.exists(),
            "hosted first boot must not write local token {}",
            forbidden.display()
        );
    }
    let store = SignInStore::new(std::sync::Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            auth,
            "credentials.v1.json",
            Arc::new(CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    ));
    let persisted = store.identity().unwrap();
    assert_eq!(persisted.gateway_id, first_gateway.id().as_str());
    assert_eq!(
        persisted.organization_ids,
        vec![first_gateway.organization_id().as_str().to_owned()]
    );
    assert!(matches!(
        store.personal_owner(),
        Err(LocalStoreError::NotInitialized)
    ));
    assert!(matches!(
        store.catalogue_owner(),
        Err(LocalStoreError::NotInitialized)
    ));
    drop(store);

    let leader = super::super::leader::lead_now(&config).await.unwrap();
    let second = product_state(&config, Arc::new(StartupClock), None, &leader)
        .await
        .unwrap();
    assert_eq!(second.routes.gateway, first_gateway);
    drop(second);
    leader.release().await.unwrap();
}

#[test]
fn bind_restored_catalogue_owner_handles_ownerless_hosted_and_local_registries() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("live");
    std::fs::create_dir_all(&live).unwrap();
    std::fs::write(live.join("journal.txt"), "nessa-restore-journal/1\n").unwrap();

    let hosted_namespace = dir.path().join("hosted-ns");
    super::super::serving_restore::install_serving_stores(&hosted_namespace, &live).unwrap();
    let hosted_auth = dir.path().join("hosted-auth");
    nessa_local_storage::create_directory(&hosted_auth).unwrap();
    let hosted_store = SignInStore::new(std::sync::Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            hosted_auth,
            "credentials.v1.json",
            Arc::new(CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    ));
    hosted_store
        .bootstrap_hosted(HostedBootstrapRequest {
            gateway_id: "gw_hosted_restore".into(),
            organization: OrganizationInputDto {
                id: "org_hosted_restore".into(),
            },
        })
        .unwrap();

    bind_restored_catalogue_owner(&hosted_store, &hosted_namespace, &live, true, None)
        .expect("ownerless hosted registry completes startup without local owner rebinding");
    assert!(
        !hosted_namespace
            .join("conversations/restore-owner.txt")
            .exists(),
        "ownerless hosted registry must not write local owner rebinding marker"
    );

    let non_hosted_err =
        bind_restored_catalogue_owner(&hosted_store, &hosted_namespace, &live, false, None)
            .expect_err("non-hosted gateway must fail closed when local owner is absent");
    assert!(matches!(non_hosted_err, RunError::Authentication(_)));

    let local_namespace = dir.path().join("local-ns");
    super::super::serving_restore::install_serving_stores(&local_namespace, &live).unwrap();
    let local_auth = dir.path().join("local-auth");
    nessa_local_storage::create_directory(&local_auth).unwrap();
    let local_store = SignInStore::new(std::sync::Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            local_auth,
            "credentials.v1.json",
            Arc::new(CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    ));
    local_store
        .bootstrap(BootstrapRequest {
            gateway_id: "gw_local_restore".into(),
            organization: OrganizationInputDto {
                id: "org_local_restore".into(),
            },
            principal: PrincipalInputDto {
                id: "prn_local_owner".into(),
                kind: PrincipalKindDto::Human,
                display_name: Some("Local Owner".to_owned()),
            },
            membership: MembershipInputDto {
                id: "mem_local_owner".into(),
                organization_id: "org_local_restore".into(),
                principal_id: "prn_local_owner".into(),
                role: MembershipRoleDto::Admin,
                state: MembershipStateDto::Active,
            },
            credential_id: "cred_local_owner".into(),
            issued_at: SystemClock.unix_seconds() - 1,
            expires_at: None,
            grants: vec![CredentialGrantDto {
                action: "machines.read".into(),
                resource: ResourceDto {
                    organization_id: "org_local_restore".into(),
                    id: "gw_local_restore".into(),
                },
            }],
        })
        .unwrap();

    bind_restored_catalogue_owner(&local_store, &local_namespace, &live, false, None)
        .expect("local-owner registry binds restored conversations to its local owner");
    assert!(
        local_namespace
            .join("conversations/restore-owner.txt")
            .is_file(),
        "local-owner registry writes restore-owner marker"
    );
}

#[test]
fn spec_catalog_010_discovered_model_listing_agrees_with_launch_and_upload() {
    use super::super::agent::{image_limits_for, model};
    use nessa_catalog::application::{Catalog, CatalogInputs, CatalogReader, CatalogSources};
    use nessa_catalog::domain::OverrideState;
    use nessa_catalog::infrastructure::CompiledBaseline;
    use nessa_sdk::acp::vendors::discovery::read_model_choices;
    use serde_json::json;

    let inputs = CompiledBaseline::load().unwrap();
    let agent = AgentId::CODEX;
    let session = json!({"configOptions":[{"id":"model","type":"select","options":[
        {"value":"new-choice","name":"New choice"}
    ]}]});
    let native = json!({"data":[{"model":"new-choice","inputModalities":["text","image"]}]});
    let choices = read_model_choices(agent, &session, true, Some(&native)).unwrap();
    let sources = CatalogSources {
        discovery: [(agent, choices)].into(),
        ..Default::default()
    };
    let snapshot = Catalog::start(
        inputs.revision(),
        inputs.source(),
        inputs.members_with(None, &sources).unwrap(),
        OverrideState::None,
    )
    .current();
    let config: AgentsConfig = serde_json::from_value(json!({
        "workspace":"/workspace","selected":"codex",
        "runtimes":{"codex":{"command":"/codex","model":"gpt-6-astra","toolsEnabled":true}}
    }))
    .unwrap();
    let offered = listed(&config, &HashSet::from([agent]), agent, &snapshot);
    let ids: Vec<&str> = offered.items[0]
        .models
        .iter()
        .map(|m| m.model_id.as_str())
        .collect();
    assert_eq!(ids, ["gpt-6-astra", "new-choice"]);
    let choice = offered.items[0]
        .models
        .iter()
        .find(|m| m.model_id == "new-choice")
        .unwrap();
    assert!(choice.image_input);
    assert_eq!(choice.approval_modes.len(), 1);
    let runtime = super::super::agent::AgentRuntime {
        model: choice.model_id.clone(),
        ..config.runtime(agent).unwrap().clone()
    };
    let launched = model(agent, &snapshot, &runtime).unwrap();
    let upload = image_limits_for(&snapshot, agent, &choice.model_id).unwrap();
    assert_eq!(launched.image_input(), Some(&upload));
    assert_eq!(upload.max_encoded_bytes(), 5_000_000);
}

#[test]
fn spec_catalog_034_a_custom_provider_opens_on_its_own_model() {
    use nessa_catalog::application::{Catalog, CatalogInputs, CatalogReader, CatalogSources};
    use nessa_catalog::domain::OverrideState;
    use nessa_catalog::infrastructure::CompiledBaseline;
    use nessa_sdk::acp::vendors::discovery::read_model_choices;
    use serde_json::json;

    let inputs = CompiledBaseline::load().unwrap();
    let agent = AgentId::CODEX;
    let session = json!({"configOptions":[{"id":"model","type":"select",
        "currentValue":"global.openai.gpt-6.2-astra","options":[
        {"value":"global.openai.gpt-6.2-astra","name":"GPT-6.2-Astra"},
        {"value":"global.openai.gpt-6-astra","name":"GPT-6-Astra"}
    ]}]});
    let choices = read_model_choices(agent, &session, true, None).unwrap();
    let sources = CatalogSources {
        discovery: [(agent, choices)].into(),
        ..Default::default()
    };
    let snapshot = Catalog::start(
        inputs.revision(),
        inputs.source(),
        inputs.members_with(None, &sources).unwrap(),
        OverrideState::None,
    )
    .current();
    let config: AgentsConfig = serde_json::from_value(json!({
        "workspace":"/workspace","selected":"codex",
        "runtimes":{"codex":{"command":"/codex","model":"gpt-5.6-terra","toolsEnabled":true}}
    }))
    .unwrap();
    let offered = listed(&config, &HashSet::from([agent]), agent, &snapshot);
    let codex = &offered.items[0];
    assert_eq!(codex.default_model, "global.openai.gpt-6.2-astra");
    let ids: Vec<&str> = codex.models.iter().map(|m| m.model_id.as_str()).collect();
    assert_eq!(ids, ["gpt-6-astra", "global.openai.gpt-6.2-astra"]);
    let runtime = super::super::agent::AgentRuntime {
        model: codex.default_model.clone(),
        ..config.runtime(agent).unwrap().clone()
    };
    let launched = super::super::agent::model(agent, &snapshot, &runtime).unwrap();
    assert_eq!(launched.key().model_id(), "global.openai.gpt-6.2-astra");
}

#[tokio::test]
async fn spec_follow_027_places_carry_the_stores_name() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let env = MockEnv::new()
        .set("NESSA_DATA_DIR", data.to_str().unwrap())
        .set("NESSA_STAGE", "ci")
        .set("NESSA_IDENTITY_PROVIDER", "oidc")
        .set("NESSA_IDENTITY_ISSUER", "https://id.example")
        .set("NESSA_IDENTITY_CLIENT_ID", "client")
        .set("NESSA_IDENTITY_MEMBERS", "roster")
        .set("NESSA_IDENTITY_FIRST_ADMIN", "ada@example.com");
    let config = Environment::load(&env).unwrap();
    let leader = super::super::leader::lead_now(&config).await.unwrap();
    let product = product_state(&config, Arc::new(StartupClock), None, &leader)
        .await
        .unwrap();
    let stores = leader.store_incarnation().to_string().replace('-', "");
    let namespace = config.auth_directory.as_ref().unwrap().parent().unwrap();
    let kept =
        std::fs::read_to_string(nessa_gateway_host::env::incarnation_file(namespace)).unwrap();
    assert_eq!(kept.replace('-', ""), stores);
    let name = format!("{:?}", product.routes.follow_name);
    assert!(name.contains(&format!("\"{stores}\"")), "{name}");
}
