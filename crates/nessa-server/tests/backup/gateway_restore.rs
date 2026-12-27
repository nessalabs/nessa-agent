//! The restore command and the gateway that serves an accepted backup.
//!
//! A staged tree is not the live path. Acceptance is what makes it the
//! authority. Opening one oversized conversation fetches that version, and a
//! source that is gone is a refusal that leaves every other session file as
//! it was. Historical outbox names are not executed.

use crate::conversation::domain::Creation;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

use async_trait::async_trait;

use crate::composition::backup::capture_namespace;
use crate::composition::{
    bind_installed_owner, bind_restored_owner, exclude_deleted_streams, install_serving_stores,
    lead_locally, merge_published_session, run_backup_restore, startup_authority,
    GatewayDeferredOpen, Merged, ARTIFACTS,
};
use crate::conversation::application::{
    ConversationCaller, ConversationCatalogue, ConversationCreationDisposition, ConversationError,
    ConversationLimits, ConversationListing, ConversationRepository, OpenPreparation, ReadOpening,
    Reader, RequestedConversation,
};
use crate::conversation::domain::Conversation;
use crate::core::RunError;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_backup::application::{
    deliver_historical_commands, AcceptedBinding, AdmissionFailure, AdmissionLease,
    DeferredConversationOpen, DeferredOpenFailure, ExportClock, MutationAdmission,
};
use nessa_backup::domain::{credentials_imported_on_restore, IDENTITY_BODY, REPLAY_BODY};
use nessa_backup::infrastructure::snapshot::SESSION_EXPORT_LIMIT;
use nessa_backup::infrastructure::{CedarInventoryPolicy, DirectoryPublisher, FileDeletionLog};
use nessa_conversation_stores::infrastructure::LocalConversationStore;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_telemetry::testing::Told;
use nessa_types::agents::AgentId;

struct Clock(u64);

impl ExportClock for Clock {
    fn unix_ms(&self) -> u64 {
        self.0
    }
}

struct OpenAdmission;

#[async_trait]
impl MutationAdmission for OpenAdmission {
    async fn hold(&self) -> Result<Box<dyn AdmissionLease + Send + Sync>, AdmissionFailure> {
        Ok(Box::new(OpenHold))
    }
}

struct OpenHold;

impl AdmissionLease for OpenHold {
    fn retirement_signaled(&self) -> bool {
        false
    }
}

fn arg(text: impl AsRef<std::ffi::OsStr>) -> OsString {
    OsString::from(text.as_ref())
}

fn run(arguments: &[OsString]) -> (u8, String) {
    let mut output = Vec::new();
    let code = run_backup_restore(arguments, &mut output);
    let text = String::from_utf8(output).unwrap();
    (code, text)
}

fn lines(text: &str) -> Vec<serde_json::Value> {
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[tokio::test]
async fn a_quarantined_backup_is_accepted_before_an_oversized_conversation_is_opened() {
    let namespace = tempfile::tempdir().unwrap();
    let root = namespace.path();
    let sessions = root.join("conversations/sessions");
    fs::create_dir_all(&sessions).unwrap();
    fs::create_dir_all(root.join("environment")).unwrap();
    fs::create_dir_all(root.join("device/outbox")).unwrap();
    fs::write(
        root.join("environment/leases.jsonl"),
        b"{\"kind\":\"granted\",\"lease\":\"lease-drill\"}\n",
    )
    .unwrap();
    fs::write(
        root.join("device/outbox/command.txt"),
        b"echo should-not-run\n",
    )
    .unwrap();
    let database_path = sessions.join("records.sqlite3");
    let bulk_len = usize::try_from(SESSION_EXPORT_LIMIT).unwrap() + 4096;
    write_session(&database_path, bulk_len);

    let inventory = FileDeletionLog::open(root.join("backup")).unwrap();
    let published = tempfile::tempdir().unwrap();
    capture_namespace(
        root,
        &OpenAdmission,
        &inventory,
        &DirectoryPublisher::new(published.path().join("cut")),
        &Clock(8),
        &inventory.key(),
    )
    .await
    .unwrap();
    let bundle = published.path().join("cut");
    let key_file = published.path().join("mac.key");
    {
        use std::io::Write;
        nessa_local_storage::open(&key_file, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(&inventory.key().0)
            .unwrap();
    }

    let destination_root = tempfile::tempdir().unwrap();
    let gateway_root = tempfile::tempdir().unwrap();
    let destination = destination_root.path().join("tree");
    let gateway = gateway_root.path().join("gateway");
    nessa_local_storage::create_directory(&gateway).unwrap();
    let (code, text) = run(&[
        arg("stage"),
        arg("--bundle"),
        bundle.as_os_str().to_os_string(),
        arg("--mac-key-file"),
        key_file.as_os_str().to_os_string(),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--source"),
        database_path.as_os_str().to_os_string(),
    ]);
    assert_eq!(code, 0, "{text}");
    let staged = lines(&text);
    assert_eq!(staged[0]["status"], "quarantined");
    // The ledger an older gateway left is not cut, so no lease is named.
    assert!(staged[0].get("leases").is_none());
    assert!(!destination.join("live").exists());
    let quarantined = startup_authority(&destination.join("quarantine")).unwrap_err();
    assert!(
        matches!(quarantined, RunError::Restore(ref message) if message.contains("not been accepted")),
        "{quarantined}"
    );
    assert_eq!(
        startup_authority(&gateway).unwrap(),
        None,
        "a gateway with no accepted pointer still starts as itself"
    );

    let pointer = gateway.join("backup/accepted-restore.txt");
    nessa_local_storage::create_directory(pointer.parent().unwrap()).unwrap();
    fs::write(
        &pointer,
        format!(
            "nessa-accepted-restore/1\nlive {}\naudit {}\nsource -\n",
            destination.join("quarantine").display(),
            destination.join("audit").display(),
        ),
    )
    .unwrap();
    let refused = startup_authority(&gateway).unwrap_err();
    assert!(
        matches!(refused, RunError::Restore(ref message) if message.contains("not been accepted")),
        "{refused}"
    );

    let before = "0f1e2d3c-4b5a-4978-8796-a5b4c3d2e1f0";
    fs::write(gateway.join("deployment.incarnation"), before).unwrap();
    let ledger = gateway.join("egress/ledger.sqlite");
    nessa_local_storage::create_directory(ledger.parent().unwrap()).unwrap();
    fs::write(&ledger, b"rows of the old incarnation").unwrap();
    let (code, text) = run(&[
        arg("accept"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--namespace"),
        gateway.as_os_str().to_os_string(),
    ]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(lines(&text)[0]["status"], "accepted");
    let after = fs::read_to_string(gateway.join("deployment.incarnation")).unwrap();
    nessa_deployment::StoreIncarnation::parse(&after).unwrap();
    assert_ne!(
        after, before,
        "accepting a restore makes a new store incarnation"
    );
    assert_eq!(fs::read(&ledger).unwrap(), b"rows of the old incarnation");
    assert!(!destination.join("live/egress").exists());
    let (code, text) = run(&[
        arg("accept"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--namespace"),
        gateway.as_os_str().to_os_string(),
    ]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(lines(&text)[0]["status"], "accepted");
    assert_eq!(
        fs::read_to_string(gateway.join("deployment.incarnation")).unwrap(),
        after,
        "accepting the same restore again keeps its incarnation"
    );
    let held = nessa_gateway_host::env::NamespaceLock::acquire(
        &gateway,
        nessa_gateway_host::env::MissingNamespace::Refuse,
    )
    .unwrap();
    fs::remove_file(gateway.join("backup/accepted-restore.txt")).unwrap();
    let (code, text) = run(&[
        arg("accept"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--namespace"),
        gateway.as_os_str().to_os_string(),
    ]);
    assert_ne!(code, 0, "a serving gateway's namespace is refused: {text}");
    assert_eq!(
        fs::read_to_string(gateway.join("deployment.incarnation")).unwrap(),
        after
    );
    drop(held);
    let (code, text) = run(&[
        arg("accept"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--namespace"),
        gateway.as_os_str().to_os_string(),
    ]);
    assert_eq!(code, 0, "{text}");
    let live = destination.join("live");
    assert_eq!(
        fs::read(live.join("identity.txt")).unwrap(),
        IDENTITY_BODY.as_bytes()
    );
    assert_eq!(
        fs::read(live.join("replay.blocked")).unwrap(),
        REPLAY_BODY.as_bytes()
    );
    let imported =
        credentials_imported_on_restore(IDENTITY_BODY.as_bytes(), &[b"secret".to_vec()]).unwrap();
    assert!(imported.is_empty());
    let commands = outbox_names(&live);
    assert!(
        commands.iter().any(|name| name.contains("command.txt")),
        "{commands:?}"
    );
    let mut ran = Vec::new();
    deliver_historical_commands(
        &fs::read(live.join("replay.blocked")).unwrap(),
        &commands,
        &mut |command| {
            ran.push(command.to_owned());
        },
    )
    .unwrap();
    assert!(ran.is_empty());
    let deferred_path = live.join("deferred.txt");
    let sealed = fs::read(&deferred_path).unwrap();
    fs::write(&deferred_path, b"tampered\n").unwrap();
    assert!(startup_authority(&gateway).is_err());
    assert!(!gateway.join("conversations/metadata.sqlite3").exists());
    fs::write(&deferred_path, sealed).unwrap();
    let accepted = fs::read_to_string(gateway.join("deployment.incarnation")).unwrap();
    let leader = lead_locally(Some(&gateway), None, Duration::from_secs(3600))
        .await
        .unwrap();
    let led = leader.store_incarnation().to_string();
    leader.release().await.unwrap();
    assert_ne!(led, accepted, "the first start replaced the stores");
    let binding = startup_authority(&gateway).unwrap().unwrap();
    assert_eq!(binding.live, live);
    assert_eq!(
        fs::read_to_string(gateway.join("deployment.incarnation")).unwrap(),
        led,
        "a later start keeps the stores' name"
    );
    let metadata = nessa_data::local::rusqlite::Connection::open(
        gateway.join("conversations/metadata.sqlite3"),
    )
    .unwrap();
    let listed_in_service: i64 = metadata
        .query_row(
            "SELECT COUNT(*) FROM conversations WHERE id IN ('conv-bulk', 'conv-kept')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        listed_in_service, 0,
        "a deferred stream is not a conversation unless its id is one"
    );
    let commands_as_conversations: i64 = metadata
        .query_row(
            "SELECT COUNT(*) FROM conversations WHERE id = 'nessa:commands:abc'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(commands_as_conversations, 0);

    let (code, text) = run(&[
        arg("list"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
    ]);
    assert_eq!(code, 0, "{text}");
    let listed = lines(&text);
    let conversations = listed[0]["conversations"].as_array().unwrap();
    assert!(conversations.iter().any(|id| id == "conv-bulk"));
    assert!(conversations.iter().any(|id| id == "conv-kept"));

    let (code, text) = run(&[
        arg("open"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--conversation"),
        arg("conv-bulk"),
    ]);
    assert_eq!(code, 0, "{text}");
    let opened = lines(&text);
    let final_line = opened.last().unwrap();
    assert_eq!(final_line["status"], "opened");
    assert_eq!(final_line["size"], bulk_len as u64);
    assert!(opened.iter().any(|line| line["status"] == "progress"));
    let session = live.join("sessions/conv-bulk.sqlite3");
    assert!(session.is_file());
    let told = Told::new();
    let request = told.begin();
    request.within(|| open_served(&gateway, &binding, "conv-bulk").unwrap());
    request.within(|| open_served(&gateway, &binding, "conv-bulk").unwrap());
    assert_eq!(
        told.in_run(&request),
        ["backup.conversation_restored conversation=conv-bulk"]
    );
    let serving = nessa_data::local::rusqlite::Connection::open(
        gateway.join("conversations/sessions/records.sqlite3"),
    )
    .unwrap();
    let served: i64 = serving
        .query_row(
            "SELECT COUNT(*) FROM event_streams WHERE public_id = 'conv-bulk'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(served, 1);

    fs::remove_file(&database_path).unwrap();
    let (code, text) = run(&[
        arg("open"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--conversation"),
        arg("conv-kept"),
    ]);
    assert_eq!(code, 1, "{text}");
    assert_eq!(lines(&text).last().unwrap()["reason"], "source-missing");
    let request = told.begin();
    assert_eq!(
        request.within(|| open_served(&gateway, &binding, "conv-kept").unwrap_err()),
        DeferredOpenFailure::SourceMissing
    );
    assert_eq!(
        told.in_run(&request),
        ["backup.conversation_not_restored conversation=conv-kept failure=source-missing"]
    );
    let deletions = gateway.join("conversations/metadata.sqlite3");
    let readable = fs::read(&deletions).unwrap();
    fs::write(
        &deletions,
        b"not a database, so nobody knows what was deleted",
    )
    .unwrap();
    let request = told.begin();
    assert_eq!(
        request.within(|| open_served(&gateway, &binding, "conv-kept").unwrap_err()),
        DeferredOpenFailure::Unavailable
    );
    assert_eq!(
        told.in_run(&request),
        ["backup.conversation_not_restored conversation=conv-kept failure=deletions_unreadable"]
    );
    fs::write(&deletions, readable).unwrap();
    open_served(&gateway, &binding, "conv-bulk").unwrap();
    assert!(!live.join("sessions/conv-kept.sqlite3").exists());
    assert!(
        !gateway
            .join("conversations/sessions/records.sqlite3")
            .exists()
            || serving_lacks(&gateway, "conv-kept")
    );
    assert!(session.is_file());

    let (code, text) = run(&[
        arg("accept"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--namespace"),
        gateway.as_os_str().to_os_string(),
    ]);
    assert_eq!(code, 0, "{text}");

    let occupied_root = tempfile::tempdir().unwrap();
    let occupied = occupied_root.path().join("gateway");
    let occupied_meta = occupied.join("conversations");
    fs::create_dir_all(&occupied_meta).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&occupied, fs::Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(&occupied_meta, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let existing = occupied_meta.join("metadata.sqlite3");
    fs::write(&existing, b"not-this-restore").unwrap();
    let (code, text) = run(&[
        arg("accept"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--namespace"),
        occupied.as_os_str().to_os_string(),
    ]);
    assert_eq!(code, 1, "{text}");
    assert_eq!(lines(&text)[0]["reason"], "namespace-occupied");
    assert!(!occupied.join("backup/accepted-restore.txt").exists());
    assert!(!occupied.join("deployment.incarnation").exists());
    assert_eq!(fs::read(&existing).unwrap(), b"not-this-restore");
}

#[test]
fn a_read_of_a_conversation_that_was_not_deferred_does_not_walk_the_restore() {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("live");
    fs::create_dir_all(&live).unwrap();
    fs::write(
        live.join("deferred.txt"),
        "nessa-deferred/1\ncanonical-records 00000000-0000-4000-8000-0000000000bb 1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
    )
    .unwrap();
    let opener = GatewayDeferredOpen::new(
        root.path().join("gateway"),
        AcceptedBinding {
            live,
            audit: root.path().join("missing-audit"),
            source: None,
        },
        CedarInventoryPolicy::new().unwrap(),
    );
    opener.open("00000000-0000-4000-8000-0000000000aa").unwrap();
}

#[test]
fn spec_follow_027_every_restore_renames_the_stores_before_it_replaces_one() {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("live");
    let metadata = live.join("records/conversation-metadata");
    fs::create_dir_all(&metadata).unwrap();
    fs::write(
        metadata.join("conversation-conv-real"),
        br#"{"id":"conv-real","organizationId":"acme","owner":{"kind":"person","id":"ada"},"agent":"claude","model":"opus","approvalMode":"ask","creationRevision":3,"changeRevision":4}"#,
    )
    .unwrap();
    fs::write(live.join("journal.txt"), "nessa-restore-journal/1\n").unwrap();
    let namespace = root.path().join("gateway");
    fs::create_dir(&namespace).unwrap();
    let named = || fs::read_to_string(namespace.join("deployment.incarnation")).unwrap();
    let first = nessa_gateway_host::env::write_fresh_incarnation(&namespace)
        .unwrap()
        .to_string();

    let next = namespace.join("deployment.incarnation.next");
    fs::create_dir(&next).unwrap();
    assert!(install_serving_stores(&namespace, &live).is_err());
    let begun = namespace.join("conversations/restore-installing.txt");
    assert!(!begun.exists(), "nothing is replaced under the old name");
    fs::remove_dir(&next).unwrap();

    fs::write(live.join("deferred.txt"), b"not a deferred list\n").unwrap();
    assert!(install_serving_stores(&namespace, &live).is_err());
    let halfway = named();
    assert_ne!(halfway, first, "a restore that stopped halfway");
    fs::remove_file(live.join("deferred.txt")).unwrap();
    install_serving_stores(&namespace, &live).unwrap();
    let installed = named();
    assert_ne!(installed, halfway, "the restore that went on");
    install_serving_stores(&namespace, &live).unwrap();
    assert_eq!(named(), installed, "a restart after the restore");
    fs::remove_dir_all(namespace.join("conversations")).unwrap();
    install_serving_stores(&namespace, &live).unwrap();
    assert_ne!(named(), installed, "the same copy once more");
}

#[test]
fn a_failed_metadata_install_publishes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("live");
    let metadata = live.join("records/conversation-metadata");
    fs::create_dir_all(&metadata).unwrap();
    fs::write(
        metadata.join("conversation-conv-real"),
        br#"{"id":"conv-real","organizationId":"acme","owner":{"kind":"person","id":"ada"},"agent":"claude","model":"opus","approvalMode":"ask","creationRevision":3,"changeRevision":4}"#,
    )
    .unwrap();
    fs::write(live.join("deferred.txt"), b"not a deferred list\n").unwrap();
    let namespace = root.path().join("gateway");
    fs::create_dir(&namespace).unwrap();
    assert!(install_serving_stores(&namespace, &live).is_err());
    assert!(!namespace.join("conversations/metadata.sqlite3").exists());
    assert!(!namespace
        .join("conversations/metadata.sqlite3.partial")
        .exists());
    fs::remove_file(live.join("deferred.txt")).unwrap();
    install_serving_stores(&namespace, &live).unwrap();
    assert!(namespace.join("conversations/metadata.sqlite3").is_file());
}

#[tokio::test]
async fn a_restored_catalogue_lists_for_the_new_local_owner() {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("live");
    let metadata_dir = live.join("records/conversation-metadata");
    fs::create_dir_all(&metadata_dir).unwrap();
    fs::write(
        metadata_dir.join("conversation-00000000-0000-4000-8000-000000000001"),
        br#"{"id":"00000000-0000-4000-8000-000000000001","organizationId":"acme","owner":{"kind":"person","id":"ada"},"agent":"claude","model":"opus","approvalMode":"ask","creationRevision":3,"changeRevision":4}"#,
    )
    .unwrap();
    fs::write(
        metadata_dir.join("summary-00000000-0000-4000-8000-000000000001"),
        br#"{"conversationId":"00000000-0000-4000-8000-000000000001","title":"Quarterly","preview":"notes","updatedAtMs":42,"archived":false}"#,
    )
    .unwrap();
    let namespace = root.path().join("gateway");
    nessa_local_storage::create_directory(&namespace.join("auth")).unwrap();
    install_serving_stores(&namespace, &live).unwrap();
    let credentials = nessa_auth_adapters::local::SignInStore::new(std::sync::Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            namespace.join("auth"),
            "credentials.v1.json",
            std::sync::Arc::new(nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    ));
    credentials
        .bootstrap(nessa_auth_adapters::local::BootstrapRequest {
            gateway_id: "gateway".into(),
            organization: nessa_auth::application::dto::OrganizationInputDto {
                id: "org-new".into(),
            },
            principal: nessa_auth::application::dto::PrincipalInputDto {
                id: "person-new".into(),
                kind: nessa_auth::application::dto::PrincipalKindDto::Human,
                display_name: Some("New owner".to_owned()),
            },
            membership: nessa_auth::application::dto::MembershipInputDto {
                id: "member".into(),
                principal_id: "person-new".into(),
                organization_id: "org-new".into(),
                role: nessa_auth::application::dto::MembershipRoleDto::Admin,
                state: nessa_auth::application::dto::MembershipStateDto::Active,
            },
            credential_id: "credential".into(),
            issued_at: 1,
            expires_at: None,
            grants: vec![nessa_auth::application::dto::CredentialGrantDto {
                action: "organization.manage".into(),
                resource: nessa_auth::application::dto::ResourceDto {
                    organization_id: "org-new".into(),
                    id: "gateway".into(),
                },
            }],
        })
        .unwrap();
    let (organization, owner) = credentials.personal_owner().unwrap();
    let catalogue = namespace.join("conversations/metadata.sqlite3");
    bind_restored_owner(&catalogue, &organization, &owner).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            namespace.join("conversations"),
            fs::Permissions::from_mode(0o700),
        )
        .unwrap();
    }
    let store = LocalConversationStore::open(&catalogue).unwrap();
    let organization = OrganizationId::new(&organization).unwrap();
    let owner = PrincipalId::new(&owner).unwrap();
    let listed = store
        .list(
            &nessa_auth::domain::Owner::person(organization.clone(), owner.clone()),
            false,
            10,
            &Reader::Owner,
        )
        .await
        .unwrap();
    let ids: Vec<_> = listed
        .conversations
        .iter()
        .map(|conversation| conversation.conversation.id().to_string())
        .collect();
    assert_eq!(
        ids,
        vec!["00000000-0000-4000-8000-000000000001".to_string()]
    );
    let previous = store
        .list(
            &nessa_auth::domain::Owner::person(
                OrganizationId::new("acme").unwrap().clone(),
                PrincipalId::new("ada").unwrap().clone(),
            ),
            false,
            10,
            &Reader::Owner,
        )
        .await
        .unwrap();
    assert!(previous.conversations.is_empty());
}

#[test]
fn the_first_session_database_is_absent_until_its_copy_finishes() {
    let root = tempfile::tempdir().unwrap();
    let namespace = root.path().join("gateway");
    let live = root.path().join("live");
    fs::create_dir_all(live.join("sessions")).unwrap();
    let published = live.join("sessions/conv-new.sqlite3");
    write_one_stream(&published, "conv-new", b"fetched-body");
    let sessions = namespace.join("conversations/sessions");
    nessa_local_storage::create_directory(&sessions).unwrap();
    fs::write(sessions.join("records.sqlite3.partial"), b"truncated").unwrap();
    merge_published_session(&namespace, &live, "conv-new").unwrap();
    let serving = sessions.join("records.sqlite3");
    assert!(serving.is_file());
    assert!(!sessions.join("records.sqlite3.partial").exists());
    let connection = nessa_data::local::rusqlite::Connection::open(&serving).unwrap();
    let payload: Vec<u8> = connection
        .query_row("SELECT payload FROM event_records", [], |row| row.get(0))
        .unwrap();
    assert_eq!(payload, b"fetched-body");
}

#[tokio::test]
async fn a_missing_restored_source_does_not_open_a_fresh_session() {
    let (service, provider, _, _) =
        crate::conversation_test_support::fixture(ConversationLimits::default());
    service.set_open_preparation(std::sync::Arc::new(MissingRestoredSource));
    let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    let error = service
        .create(
            id,
            ConversationCaller {
                organization_id: OrganizationId::new("org").unwrap(),
                principal_id: PrincipalId::new("person").unwrap(),
                surface_id: "panel".into(),
                action_id: "create".into(),
                person: None,
            },
            RequestedConversation::default(),
        )
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        ConversationError::DeferredSourceUnavailable
    ));
    assert_eq!(
        provider
            .open_calls
            .load(std::sync::atomic::Ordering::SeqCst),
        0
    );
}

struct MissingRestoredSource;

impl OpenPreparation for MissingRestoredSource {
    fn prepare(&self, _: &str) -> Result<(), ConversationError> {
        Err(ConversationError::DeferredSourceUnavailable)
    }
}

struct CountedPreparation(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl OpenPreparation for CountedPreparation {
    fn prepare(&self, _: &str) -> Result<(), ConversationError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test]
async fn a_read_only_view_fetches_deferred_history_and_a_deleted_one_does_not() {
    let (service, _, _, _) =
        crate::conversation_test_support::fixture(ConversationLimits::default());
    service.disable_artifacts();
    let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    let caller = ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "panel".into(),
        action_id: "create".into(),
        person: None,
    };
    service
        .create(id.clone(), caller.clone(), RequestedConversation::default())
        .await
        .unwrap();
    service.close(id.clone(), caller.clone()).await.unwrap();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    service.set_open_preparation(std::sync::Arc::new(CountedPreparation(calls.clone())));
    service
        .read_at(id.clone(), caller.clone(), ReadOpening::LiveOnly)
        .await
        .unwrap();
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    let _ = service
        .open_events(
            id.clone(),
            caller.clone(),
            nessa_sdk::sessions::EventStart::Beginning,
        )
        .await;
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
    service.delete(id.clone(), caller.clone()).await.unwrap();
    let _ = service
        .read_at(id.clone(), caller.clone(), ReadOpening::LiveOnly)
        .await;
    let _ = service
        .open_events(id, caller, nessa_sdk::sessions::EventStart::Beginning)
        .await;
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[tokio::test]
async fn an_unauthorized_open_does_not_fetch_deferred_history() {
    let (service, _, _, _) =
        crate::conversation_test_support::fixture(ConversationLimits::default());
    let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    let owner = ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "panel".into(),
        action_id: "create".into(),
        person: None,
    };
    service
        .create(id.clone(), owner.clone(), RequestedConversation::default())
        .await
        .unwrap();
    service.close(id.clone(), owner).await.unwrap();
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    service.set_open_preparation(std::sync::Arc::new(CountedPreparation(calls.clone())));
    let stranger = ConversationCaller {
        organization_id: OrganizationId::new("other").unwrap(),
        principal_id: PrincipalId::new("stranger").unwrap(),
        surface_id: "panel".into(),
        action_id: "read".into(),
        person: None,
    };
    let error = service
        .read_at(id, stranger, ReadOpening::Open)
        .await
        .unwrap_err();
    assert!(matches!(error, ConversationError::NotFound), "{error:?}");
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[test]
fn a_deleted_deferred_conversation_is_not_fetched() {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("live");
    let metadata = live.join("records/conversation-metadata");
    fs::create_dir_all(&metadata).unwrap();
    let id = "00000000-0000-4000-8000-0000000000d1";
    fs::write(
        metadata.join(format!("tombstone-{id}")),
        format!(r#"{{"conversationId":"{id}","erased":true}}"#),
    )
    .unwrap();
    fs::write(
        live.join("deferred.txt"),
        format!(
            "nessa-deferred/1\ncanonical-records {id} 1 {}\n",
            "ab".repeat(32)
        ),
    )
    .unwrap();
    let namespace = root.path().join("gateway");
    fs::create_dir_all(&namespace).unwrap();
    install_serving_stores(&namespace, &live).unwrap();
    let binding = AcceptedBinding {
        live,
        audit: root.path().join("missing-audit"),
        source: None,
    };
    open_served(&namespace, &binding, id).unwrap();
    assert!(serving_lacks(&namespace, id));
}

#[test]
fn a_fenced_conversation_is_not_committed_into_the_serving_database() {
    let root = tempfile::tempdir().unwrap();
    let namespace = root.path().join("gateway");
    let live = root.path().join("live");
    let deleted = "00000000-0000-4000-8000-0000000000d1";
    install_fenced(&namespace, &live, deleted);
    let published = live.join(format!("sessions/{deleted}.sqlite3"));
    fs::create_dir_all(published.parent().unwrap()).unwrap();
    write_one_stream(&published, deleted, b"deleted-history");
    assert_eq!(
        merge_published_session(&namespace, &live, deleted),
        Ok(Merged::Deleted)
    );
    assert!(
        serving_lacks(&namespace, deleted),
        "a conversation already deleted is not published"
    );
    let kept = live.join("sessions/conv-kept.sqlite3");
    write_one_stream(&kept, "conv-kept", b"kept-history");
    assert_eq!(
        merge_published_session(&namespace, &live, "conv-kept"),
        Ok(Merged::Kept)
    );
    assert!(serving_lacks(&namespace, deleted));
    let connection = nessa_data::local::rusqlite::Connection::open(
        namespace.join("conversations/sessions/records.sqlite3"),
    )
    .unwrap();
    let payload: Vec<u8> = connection
        .query_row(
            "SELECT payload FROM event_records
             WHERE stream_key = (
                SELECT stream_key FROM event_streams WHERE public_id = 'conv-kept'
             )",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(payload, b"kept-history");
}

#[test]
fn a_stream_committed_after_erasure_is_removed_before_it_is_served() {
    let root = tempfile::tempdir().unwrap();
    let namespace = root.path().join("gateway");
    let live = root.path().join("live");
    let deleted = "00000000-0000-4000-8000-0000000000d1";
    install_fenced(&namespace, &live, deleted);
    let serving = namespace.join("conversations/sessions/records.sqlite3");
    nessa_local_storage::create_directory(serving.parent().unwrap()).unwrap();
    write_one_stream(&serving, deleted, b"deleted-history");
    let connection = nessa_data::local::rusqlite::Connection::open(&serving).unwrap();
    let incarnation = [0x44u8; 16];
    let tail = [0u8, 0, 0, 0, 0, 0, 0, 1];
    let offset = [0u8, 0, 0, 0, 0, 0, 0, 2];
    connection
        .execute(
            "INSERT INTO event_streams(stream_key, public_id, incarnation, floor, tail)
             VALUES (8, 'conv-kept', ?1, ?2, ?2)",
            nessa_data::local::rusqlite::params![incarnation.as_slice(), tail.as_slice()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO event_stream_names(public_id, latest_incarnation, active_stream_key)
             VALUES ('conv-kept', ?1, 8)",
            [incarnation.as_slice()],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO event_records(stream_key, offset, event_id, schema_id, schema_version, payload)
             VALUES (8, ?1, 'kept-event', 'nessa.record', 1, ?2)",
            nessa_data::local::rusqlite::params![offset.as_slice(), b"kept-history".as_slice()],
        )
        .unwrap();
    drop(connection);
    exclude_deleted_streams(&namespace).unwrap();
    assert!(serving_lacks(&namespace, deleted));
    let connection = nessa_data::local::rusqlite::Connection::open(&serving).unwrap();
    let kept: Vec<u8> = connection
        .query_row(
            "SELECT payload FROM event_records WHERE stream_key = 8",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, b"kept-history");
    drop(connection);

    // The same leftover, seen by an open: the stream is not "already fetched".
    fs::remove_file(&serving).unwrap();
    write_one_stream(&serving, deleted, b"deleted-history");
    fs::write(
        live.join("deferred.txt"),
        format!(
            "nessa-deferred/1\ncanonical-records {deleted} 1 {}\n",
            "ab".repeat(32)
        ),
    )
    .unwrap();
    let binding = AcceptedBinding {
        live: live.clone(),
        audit: root.path().join("missing-audit"),
        source: None,
    };
    open_served(&namespace, &binding, deleted).unwrap();
    assert!(serving_lacks(&namespace, deleted));
    open_served(&namespace, &binding, deleted).unwrap();
    assert!(serving_lacks(&namespace, deleted));
}

fn install_fenced(namespace: &std::path::Path, live: &std::path::Path, deleted: &str) {
    let metadata = live.join("records/conversation-metadata");
    fs::create_dir_all(&metadata).unwrap();
    fs::write(
        metadata.join(format!("conversation-{deleted}")),
        format!(
            r#"{{"id":"{deleted}","organizationId":"acme","owner":{{"kind":"person","id":"ada"}},"agent":"claude","model":"opus","approvalMode":"ask","creationRevision":1,"changeRevision":1}}"#
        ),
    )
    .unwrap();
    fs::write(
        metadata.join(format!("tombstone-{deleted}")),
        format!(r#"{{"conversationId":"{deleted}","erased":true}}"#),
    )
    .unwrap();
    fs::create_dir_all(namespace).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(namespace, fs::Permissions::from_mode(0o700)).unwrap();
    }
    install_serving_stores(namespace, live).unwrap();
}

fn open_served(
    namespace: &std::path::Path,
    binding: &AcceptedBinding,
    conversation_id: &str,
) -> Result<(), DeferredOpenFailure> {
    let policy = CedarInventoryPolicy::new().map_err(|_| DeferredOpenFailure::Unavailable)?;
    GatewayDeferredOpen::new(namespace.to_path_buf(), binding.clone(), policy).open(conversation_id)
}

fn serving_lacks(namespace: &std::path::Path, conversation_id: &str) -> bool {
    let Ok(connection) = nessa_data::local::rusqlite::Connection::open(
        namespace.join("conversations/sessions/records.sqlite3"),
    ) else {
        return true;
    };
    connection
        .query_row(
            "SELECT COUNT(*) FROM event_streams WHERE public_id = ?1",
            [conversation_id],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        == 0
}

fn outbox_names(live: &std::path::Path) -> Vec<String> {
    let mut names = Vec::new();
    for store in ["device-outbox", "environment-outbox"] {
        let Ok(entries) = fs::read_dir(live.join("records").join(store)) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.path().is_file() {
                names.push(format!(
                    "records/{store}/{}",
                    entry.file_name().to_string_lossy()
                ));
            }
        }
    }
    names
}

fn write_session(database_path: &PathBuf, bulk_len: usize) {
    let kept = b"SMALL-CONVERSATION-STAYS-NAMED";
    let kept_incarnation = [0x11u8; 16];
    let bulk_incarnation = [0x22u8; 16];
    let tail = [0u8, 0, 0, 0, 0, 0, 0, 1];
    let offset = [0u8, 0, 0, 0, 0, 0, 0, 1];
    let database = nessa_data::local::rusqlite::Connection::open(database_path).unwrap();
    database
        .execute_batch(
            "CREATE TABLE event_streams(
                stream_key INTEGER PRIMARY KEY,
                public_id TEXT NOT NULL,
                incarnation BLOB NOT NULL,
                floor BLOB NOT NULL,
                tail BLOB NOT NULL,
                retired INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE event_stream_names(
                public_id TEXT PRIMARY KEY,
                latest_incarnation BLOB NOT NULL,
                active_stream_key INTEGER
            );
            CREATE TABLE event_records(
                stream_key INTEGER NOT NULL,
                offset BLOB NOT NULL,
                event_id TEXT NOT NULL,
                schema_id TEXT NOT NULL,
                schema_version INTEGER NOT NULL,
                payload BLOB NOT NULL
            );",
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO event_streams(stream_key, public_id, incarnation, floor, tail)
             VALUES (1, 'conv-kept', ?1, ?2, ?2)",
            [kept_incarnation.as_slice(), tail.as_slice()],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO event_streams(stream_key, public_id, incarnation, floor, tail)
             VALUES (2, 'conv-bulk', ?1, ?2, ?2)",
            [bulk_incarnation.as_slice(), tail.as_slice()],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO event_streams(stream_key, public_id, incarnation, floor, tail)
             VALUES (3, 'nessa:commands:abc', ?1, ?2, ?2)",
            [kept_incarnation.as_slice(), tail.as_slice()],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO event_stream_names(public_id, latest_incarnation, active_stream_key)
             VALUES ('conv-kept', ?1, 1), ('conv-bulk', ?2, 2), ('nessa:commands:abc', ?1, 3)",
            [kept_incarnation.as_slice(), bulk_incarnation.as_slice()],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO event_records(stream_key, offset, event_id, schema_id, schema_version, payload)
             VALUES (1, ?1, 'kept-event', 'nessa.record', 1, ?2)",
            [offset.as_slice(), kept.as_slice()],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO event_records(stream_key, offset, event_id, schema_id, schema_version, payload)
             VALUES (2, ?1, 'bulk-event', 'nessa.record', 1, zeroblob(?2))",
            nessa_data::local::rusqlite::params![offset.as_slice(), bulk_len as i64],
        )
        .unwrap();
}

#[test]
fn a_summary_keeps_its_title_and_the_conversation_keeps_its_owner() {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("live");
    let metadata = live.join("records/conversation-metadata");
    fs::create_dir_all(&metadata).unwrap();
    // The summary is written first. Directory order must not decide which
    // record supplies the owner and which supplies the title.
    fs::write(
        metadata.join("summary-conv-real"),
        br#"{"conversationId":"conv-real","title":"Quarterly","preview":"notes","updatedAtMs":42,"archived":false}"#,
    )
    .unwrap();
    fs::write(
        metadata.join("conversation-conv-real"),
        br#"{"id":"conv-real","organizationId":"acme","owner":{"kind":"person","id":"ada"},"agent":"claude","model":"opus","approvalMode":"ask","creationRevision":3,"changeRevision":4}"#,
    )
    .unwrap();
    fs::write(
        metadata.join("summary-conv-title-only"),
        br#"{"conversationId":"conv-title-only","title":"Orphan","updatedAtMs":1,"archived":false}"#,
    )
    .unwrap();
    fs::write(
        metadata.join("tombstone-conv-gone"),
        br#"{"conversationId":"conv-gone","erased":true}"#,
    )
    .unwrap();
    let namespace = root.path().join("gateway");
    fs::create_dir(&namespace).unwrap();
    install_serving_stores(&namespace, &live).unwrap();
    let connection = nessa_data::local::rusqlite::Connection::open(
        namespace.join("conversations/metadata.sqlite3"),
    )
    .unwrap();
    let owner: (String, String, String, i64, i64) = connection
        .query_row(
            "SELECT organization_id, owner_id, agent, creation_revision, change_revision
             FROM conversations WHERE id = 'conv-real'",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(owner, ("acme".into(), "ada".into(), "claude".into(), 3, 4));
    let summary: (Option<String>, Option<String>, i64, i64) = connection
        .query_row(
            "SELECT title, preview, updated_at_ms, archived FROM summaries WHERE conversation_id = 'conv-real'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        summary,
        (Some("Quarterly".into()), Some("notes".into()), 42, 0)
    );
    let others: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM conversations WHERE id IN ('conv-title-only', 'conv-gone')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(others, 0);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for directory in [root.path(), &namespace, &namespace.join("conversations")] {
            fs::set_permissions(directory, fs::Permissions::from_mode(0o700)).unwrap();
        }
    }
    let revision = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let store =
                LocalConversationStore::open(&namespace.join("conversations/metadata.sqlite3"))
                    .unwrap();
            store
                .head(
                    &nessa_auth::domain::Owner::person(
                        OrganizationId::new("acme").unwrap().clone(),
                        PrincipalId::new("ada").unwrap().clone(),
                    ),
                    &Reader::Owner,
                )
                .await
                .unwrap()
                .revision
        });
    assert_eq!(revision, 4);
}

#[tokio::test]
async fn a_deleted_conversation_stays_deleted_and_a_later_owner_is_not_rebound() {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("live");
    let metadata = live.join("records/conversation-metadata");
    fs::create_dir_all(&metadata).unwrap();
    let deleted = "00000000-0000-4000-8000-0000000000dd";
    fs::write(
        metadata.join(format!("tombstone-{deleted}")),
        format!(r#"{{"conversationId":"{deleted}","erased":true}}"#),
    )
    .unwrap();
    let namespace = root.path().join("gateway");
    fs::create_dir_all(&namespace).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for directory in [root.path(), &namespace] {
            fs::set_permissions(directory, fs::Permissions::from_mode(0o700)).unwrap();
        }
    }
    install_serving_stores(&namespace, &live).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            namespace.join("conversations"),
            fs::Permissions::from_mode(0o700),
        )
        .unwrap();
    }
    let catalogue = namespace.join("conversations/metadata.sqlite3");
    let store = LocalConversationStore::open(&catalogue).unwrap();
    let deleted_id = ConversationId::new(deleted).unwrap();
    let loaded = store.load(&deleted_id).await.unwrap().unwrap();
    assert!(loaded.deletion().is_some_and(|deletion| deletion.erased()));
    let again = store
        .create(Conversation::new(
            deleted_id.clone(),
            Creation::new(
                nessa_auth::domain::Owner::person(
                    OrganizationId::new("restored").unwrap(),
                    PrincipalId::new("restored").unwrap(),
                ),
                PrincipalId::new("restored").unwrap(),
                "panel".into(),
                "sessions.create".into(),
                1,
            )
            .unwrap(),
            AgentId::parse("claude").unwrap(),
            ConversationModelId::new("opus").unwrap(),
            ConversationApprovalMode::Ask,
        ))
        .await
        .unwrap();
    assert_eq!(again.disposition, ConversationCreationDisposition::Existing);
    assert!(again.conversation.deletion().is_some());

    bind_installed_owner(&namespace, "org-new", "person-new", None).unwrap();
    let store = LocalConversationStore::open(&catalogue).unwrap();
    let bound = store.load(&deleted_id).await.unwrap().unwrap();
    assert_eq!(bound.owner().subject().id(), "person-new");
    assert!(bound.deletion().is_some_and(|deletion| deletion.erased()));
    let created = store
        .create(Conversation::new(
            ConversationId::new("00000000-0000-4000-8000-0000000000ee").unwrap(),
            Creation::new(
                nessa_auth::domain::Owner::person(
                    OrganizationId::new("org-other").unwrap(),
                    PrincipalId::new("person-other").unwrap(),
                ),
                PrincipalId::new("person-other").unwrap(),
                "panel".into(),
                "sessions.create".into(),
                1,
            )
            .unwrap(),
            AgentId::parse("claude").unwrap(),
            ConversationModelId::new("opus").unwrap(),
            ConversationApprovalMode::Ask,
        ))
        .await
        .unwrap();
    assert_eq!(
        created.disposition,
        ConversationCreationDisposition::Created
    );
    bind_installed_owner(&namespace, "org-new", "person-new", None).unwrap();
    let kept = store
        .load(&ConversationId::new("00000000-0000-4000-8000-0000000000ee").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(kept.owner().subject().id(), "person-other");
    let head = store
        .head(
            &nessa_auth::domain::Owner::person(
                OrganizationId::new("org-other").unwrap().clone(),
                PrincipalId::new("person-other").unwrap().clone(),
            ),
            &Reader::Owner,
        )
        .await
        .unwrap();
    assert!(head.revision > 0);
}

#[test]
fn a_fetched_stream_is_absent_until_its_records_are_written_with_it() {
    let root = tempfile::tempdir().unwrap();
    let namespace = root.path().join("gateway");
    let live = root.path().join("live");
    let serving = namespace.join("conversations/sessions/records.sqlite3");
    nessa_local_storage::create_directory(serving.parent().unwrap()).unwrap();
    fs::create_dir_all(live.join("sessions")).unwrap();
    write_session(&serving, 64);
    let incomplete = live.join("sessions/conv-new.sqlite3");
    write_stream_without_records(&incomplete, "conv-new");
    let error = merge_published_session(&namespace, &live, "conv-new").unwrap_err();
    assert!(!error.is_empty());
    let connection = nessa_data::local::rusqlite::Connection::open(&serving).unwrap();
    let stranded: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM event_streams WHERE public_id = 'conv-new'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stranded, 0);
    let kept: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM event_records WHERE stream_key = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 1);
    drop(connection);
    fs::remove_file(&incomplete).unwrap();
    write_one_stream(&incomplete, "conv-new", b"fetched-body");
    merge_published_session(&namespace, &live, "conv-new").unwrap();
    merge_published_session(&namespace, &live, "conv-new").unwrap();
    let connection = nessa_data::local::rusqlite::Connection::open(&serving).unwrap();
    let streams: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM event_streams WHERE public_id = 'conv-new'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(streams, 1);
    let payload: Vec<u8> = connection
        .query_row(
            "SELECT payload FROM event_records
             WHERE stream_key = (
                SELECT stream_key FROM event_streams WHERE public_id = 'conv-new'
             )",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(payload, b"fetched-body");
}

#[test]
fn two_first_fetches_both_land_in_one_serving_database() {
    let root = tempfile::tempdir().unwrap();
    let namespace = Arc::new(root.path().join("gateway"));
    let live = Arc::new(root.path().join("live"));
    fs::create_dir_all(live.join("sessions")).unwrap();
    let one = live.join("sessions/one.sqlite3");
    let two = live.join("sessions/two.sqlite3");
    write_one_stream(&one, "one", b"one-body");
    write_one_stream(&two, "two", b"two-body");
    let start = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for id in ["one", "two"] {
        let start = Arc::clone(&start);
        let namespace = Arc::clone(&namespace);
        let live = Arc::clone(&live);
        handles.push(thread::spawn(move || {
            start.wait();
            merge_published_session(&namespace, &live, id).unwrap();
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let connection = nessa_data::local::rusqlite::Connection::open(
        namespace.join("conversations/sessions/records.sqlite3"),
    )
    .unwrap();
    for (id, body) in [("one", &b"one-body"[..]), ("two", &b"two-body"[..])] {
        let payload: Vec<u8> = connection
            .query_row(
                "SELECT payload FROM event_records
                 WHERE stream_key = (
                    SELECT stream_key FROM event_streams WHERE public_id = ?1
                 )",
                [id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(payload, body, "{id}");
    }
}

fn write_stream_without_records(path: &PathBuf, conversation_id: &str) {
    let database = nessa_data::local::rusqlite::Connection::open(path).unwrap();
    database
        .execute_batch(
            "CREATE TABLE event_streams(
                stream_key INTEGER PRIMARY KEY,
                public_id TEXT NOT NULL,
                incarnation BLOB NOT NULL,
                floor BLOB NOT NULL,
                tail BLOB NOT NULL,
                retired INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE event_stream_names(
                public_id TEXT PRIMARY KEY,
                latest_incarnation BLOB NOT NULL,
                active_stream_key INTEGER
            );",
        )
        .unwrap();
    let incarnation = [0x33u8; 16];
    let tail = [0u8, 0, 0, 0, 0, 0, 0, 1];
    database
        .execute(
            "INSERT INTO event_streams(stream_key, public_id, incarnation, floor, tail)
             VALUES (7, ?1, ?2, ?3, ?3)",
            nessa_data::local::rusqlite::params![
                conversation_id,
                incarnation.as_slice(),
                tail.as_slice()
            ],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO event_stream_names(public_id, latest_incarnation, active_stream_key)
             VALUES (?1, ?2, 7)",
            nessa_data::local::rusqlite::params![conversation_id, incarnation.as_slice()],
        )
        .unwrap();
}

fn write_one_stream(path: &PathBuf, conversation_id: &str, payload: &[u8]) {
    let database = nessa_data::local::rusqlite::Connection::open(path).unwrap();
    database
        .execute_batch(
            "CREATE TABLE event_streams(
                stream_key INTEGER PRIMARY KEY,
                public_id TEXT NOT NULL,
                incarnation BLOB NOT NULL,
                floor BLOB NOT NULL,
                tail BLOB NOT NULL,
                retired INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE event_stream_names(
                public_id TEXT PRIMARY KEY,
                latest_incarnation BLOB NOT NULL,
                active_stream_key INTEGER
            );
            CREATE TABLE event_records(
                stream_key INTEGER NOT NULL,
                offset BLOB NOT NULL,
                event_id TEXT NOT NULL,
                schema_id TEXT NOT NULL,
                schema_version INTEGER NOT NULL,
                payload BLOB NOT NULL
            );",
        )
        .unwrap();
    let incarnation = [0x33u8; 16];
    let tail = [0u8, 0, 0, 0, 0, 0, 0, 1];
    let offset = [0u8, 0, 0, 0, 0, 0, 0, 1];
    database
        .execute(
            "INSERT INTO event_streams(stream_key, public_id, incarnation, floor, tail)
             VALUES (7, ?1, ?2, ?3, ?3)",
            nessa_data::local::rusqlite::params![
                conversation_id,
                incarnation.as_slice(),
                tail.as_slice()
            ],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO event_stream_names(public_id, latest_incarnation, active_stream_key)
             VALUES (?1, ?2, 7)",
            nessa_data::local::rusqlite::params![conversation_id, incarnation.as_slice()],
        )
        .unwrap();
    database
        .execute(
            "INSERT INTO event_records(stream_key, offset, event_id, schema_id, schema_version, payload)
             VALUES (7, ?1, 'fetched-event', 'nessa.record', 1, ?2)",
            nessa_data::local::rusqlite::params![offset.as_slice(), payload],
        )
        .unwrap();
}

#[tokio::test]
async fn the_restore_command_does_not_touch_a_profile_when_the_arguments_are_refused() {
    let canary = tempfile::tempdir().unwrap();
    let marker = canary.path().join("do-not-touch");
    fs::write(&marker, b"canary").unwrap();
    let mut output = Vec::new();
    let code = run_backup_restore(&[OsString::from("stage")], &mut output);
    assert_eq!(code, 2);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output).unwrap()["status"],
        "usage"
    );
    let mut help = Vec::new();
    let code = run_backup_restore(&[OsString::from("--help")], &mut help);
    assert_eq!(code, 0);
    assert!(String::from_utf8(help)
        .unwrap()
        .contains("nessa-backup-restore"));
    assert_eq!(fs::read(&marker).unwrap(), b"canary");
}

#[test]
fn an_installed_restore_without_its_pointer_does_not_start() {
    let root = tempfile::tempdir().unwrap();
    let namespace = root.path().join("gateway");
    let conversations = namespace.join("conversations");
    fs::create_dir_all(&conversations).unwrap();
    assert_eq!(startup_authority(&namespace).unwrap(), None);
    fs::write(
        conversations.join("restore-install.txt"),
        "nessa-restore-install/1\nabc\n",
    )
    .unwrap();
    let error = startup_authority(&namespace).unwrap_err();
    assert!(
        matches!(error, RunError::Restore(ref message) if message.contains("lost the pointer")),
        "{error}"
    );
}

#[test]
fn a_stress_restore_names_one_loaded_conversation_and_one_whose_source_can_move() {
    let root = tempfile::tempdir().unwrap();
    let destination = root.path().join("restore");
    let namespace = root.path().join("gateway");
    nessa_local_storage::create_directory(&namespace).unwrap();
    let mut output = Vec::new();
    let code = run_backup_restore(
        &[
            OsString::from("prepare"),
            OsString::from("--destination"),
            destination.as_os_str().to_os_string(),
            OsString::from("--namespace"),
            namespace.as_os_str().to_os_string(),
            OsString::from("--count"),
            OsString::from("1"),
        ],
        &mut output,
    );
    let text = String::from_utf8(output).unwrap();
    assert_eq!(code, 0, "{text}");
    let report: serde_json::Value = text
        .lines()
        .rfind(|line| line.contains("\"prepared\""))
        .and_then(|line| serde_json::from_str(line).ok())
        .unwrap();
    assert_eq!(report["loaded"].as_array().unwrap().len(), 1);
    assert_eq!(report["missing"].as_array().unwrap().len(), 1);
    let source = PathBuf::from(report["source"].as_str().unwrap());
    assert!(source.is_file());
    let deferred = fs::read_to_string(destination.join("live/deferred.txt")).unwrap();
    let loaded = report["loaded"][0]["id"].as_str().unwrap();
    let missing = report["missing"][0]["id"].as_str().unwrap();
    assert!(deferred.contains(loaded), "{deferred}");
    assert!(deferred.contains(missing), "{deferred}");
    assert!(startup_authority(&namespace).unwrap().is_some());
    let metadata = nessa_data::local::rusqlite::Connection::open(
        namespace.join("conversations/metadata.sqlite3"),
    )
    .unwrap();
    let count: i64 = metadata
        .query_row("SELECT COUNT(*) FROM conversations", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        count, 2,
        "the serving catalogue keeps both restored conversations"
    );
    let archived = |id: &str| -> i64 {
        metadata
            .query_row(
                "SELECT archived FROM summaries WHERE conversation_id = ?1",
                [id],
                |row| row.get(0),
            )
            .unwrap()
    };
    assert_eq!(
        archived(loaded),
        1,
        "the loaded conversation stays off the live list until the window opens it"
    );
    assert_eq!(
        archived(missing),
        1,
        "the conversation whose source moves stays off the live list until the step lists it"
    );
    assert!(
        !destination.join("captured-namespace").exists(),
        "the scratch catalogue is not a second metadata file"
    );
    let mut catalogues = Vec::new();
    catalogue_files(root.path(), &mut catalogues);
    assert_eq!(
        catalogues,
        vec![namespace.join("conversations/metadata.sqlite3")],
        "the stress helper metadataFile counts every conversations/metadata.sqlite3"
    );
}

fn catalogue_files(directory: &std::path::Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            catalogue_files(&path, found);
            continue;
        }
        let conversations = path
            .parent()
            .and_then(|parent| parent.file_name())
            .is_some_and(|name| name == "conversations");
        if conversations
            && path
                .file_name()
                .is_some_and(|name| name == "metadata.sqlite3")
        {
            found.push(path);
        }
    }
}

async fn restored(root: &std::path::Path) -> tempfile::TempDir {
    let gateway_root = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&gateway_root.path().join("gateway")).unwrap();
    let (code, text) = restore_into(root, gateway_root.path()).await;
    assert_eq!(code, 0, "{text}");
    gateway_root
}

async fn restore_into(root: &std::path::Path, gateway_root: &std::path::Path) -> (u8, String) {
    let inventory = FileDeletionLog::open(root.join("backup")).unwrap();
    let published = tempfile::tempdir().unwrap();
    capture_namespace(
        root,
        &OpenAdmission,
        &inventory,
        &DirectoryPublisher::new(published.path().join("cut")),
        &Clock(8),
        &inventory.key(),
    )
    .await
    .unwrap();
    let key_file = published.path().join("mac.key");
    {
        use std::io::Write;
        nessa_local_storage::open(&key_file, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(&inventory.key().0)
            .unwrap();
    }
    let destination = gateway_root.join("tree");
    let gateway = gateway_root.join("gateway");
    let (code, text) = run(&[
        arg("stage"),
        arg("--bundle"),
        published.path().join("cut").into_os_string(),
        arg("--mac-key-file"),
        key_file.into_os_string(),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
    ]);
    assert_eq!(code, 0, "{text}");
    run(&[
        arg("accept"),
        arg("--destination"),
        destination.as_os_str().to_os_string(),
        arg("--namespace"),
        gateway.as_os_str().to_os_string(),
    ])
}

#[tokio::test]
async fn spec_artstore_014_a_restored_gateway_keeps_its_issues_channels_and_artifacts() {
    let namespace = tempfile::tempdir().unwrap();
    let root = namespace.path();
    let conversations = root.join("conversations");
    nessa_local_storage::create_directory(&conversations).unwrap();
    nessa_local_storage::create_directory(&root.join("auth")).unwrap();
    let stores = [
        ("conversations", "issues.sqlite3", "issue-kept"),
        ("conversations", "channels.sqlite3", "channel-kept"),
        ("auth", "artifacts.sqlite3", "artifact-kept"),
    ];
    for (directory, name, row) in stores {
        let path = root.join(directory).join(name);
        if name == "issues.sqlite3" {
            drop(nessa_issues::infrastructure::LocalIssueStore::open(&path).unwrap());
        } else {
            drop(
                nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew).unwrap(),
            );
        }
        let connection = nessa_data::local::rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch(&format!(
                "CREATE TABLE kept (id TEXT NOT NULL); INSERT INTO kept VALUES ('{row}');"
            ))
            .unwrap();
    }
    let incarnation = |path: &std::path::Path| -> String {
        nessa_data::local::rusqlite::Connection::open(path)
            .unwrap()
            .query_row(
                "SELECT value FROM store_meta WHERE key = 'incarnation'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    let backed_up = incarnation(&conversations.join("issues.sqlite3"));

    let gateway_root = restored(root).await;
    let gateway = gateway_root.path().join("gateway");
    startup_authority(&gateway).unwrap().unwrap();

    for (directory, name, row) in stores {
        let served =
            nessa_data::local::rusqlite::Connection::open(gateway.join(directory).join(name))
                .unwrap();
        let kept: String = served
            .query_row("SELECT id FROM kept", [], |row| row.get(0))
            .unwrap_or_else(|error| panic!("{name} was not restored: {error}"));
        assert_eq!(kept, row);
    }
    let served = incarnation(&gateway.join("conversations").join("issues.sqlite3"));
    assert_ne!(
        served, backed_up,
        "a restored issue store kept the old incarnation"
    );
}

#[tokio::test]
async fn spec_artstore_014_a_restore_goes_into_a_prepared_gateway_and_never_over_its_artifacts() {
    let source = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&source.path().join("auth")).unwrap();
    nessa_data::local::rusqlite::Connection::open(source.path().join("auth/artifacts.sqlite3"))
        .unwrap()
        .execute_batch("CREATE TABLE kept (id TEXT NOT NULL);")
        .unwrap();
    for used in [false, true] {
        let gateway_root = tempfile::tempdir().unwrap();
        let gateway = gateway_root.path().join("gateway");
        nessa_local_storage::create_directory(&gateway).unwrap();
        let auth = gateway.join("auth");
        let hour = std::time::Duration::from_secs(3600);
        drop(
            lead_locally(Some(&gateway), Some(&auth), hour)
                .await
                .unwrap(),
        );
        let database = || {
            nessa_data::local::rusqlite::Connection::open(auth.join("artifacts.sqlite3")).unwrap()
        };
        if used {
            database()
                .execute(
                    "INSERT INTO audit VALUES (1, 'a', 1, 'created', NULL, 0, 'p', 's', 'r', 1, NULL, NULL)",
                    [],
                )
                .unwrap();
        }
        let (code, text) = restore_into(source.path(), gateway_root.path()).await;
        assert_eq!(code == 0, !used, "{text}");
        if used {
            continue;
        }
        startup_authority(&gateway).unwrap().unwrap();
        database().prepare("SELECT id FROM kept").unwrap();

        std::fs::remove_file(gateway.join("conversations/restore-install.txt")).unwrap();
        startup_authority(&gateway).unwrap().unwrap();
        for marker in [
            "auth/restore-installing.txt",
            "conversations/restore-install.txt",
        ] {
            std::fs::remove_file(gateway.join(marker)).unwrap();
        }
        let refused = startup_authority(&gateway).unwrap_err().to_string();
        assert!(
            refused.contains("already has its own auth/artifacts.sqlite3"),
            "{refused}"
        );
    }
}

#[tokio::test]
async fn spec_artstore_014_a_restored_gateway_starts_with_the_backups_artifacts() {
    use crate::conversation::domain::ConversationDeletion;
    use nessa_artifacts::{
        application::{
            ArtifactOwner, ArtifactStore, ArtifactWrite, VersionAsk, VersionDraft, WriteTarget,
        },
        infrastructure::{ArtifactFiles, SqlArtifactRecords, SCHEMA},
    };
    use nessa_auth::domain::{AppNamespace, Owner};
    use nessa_sdk::{
        permissions::ActionContext,
        sessions::{ArtifactId, ArtifactName, ArtifactSource},
        values::MediaType,
    };
    let namespace = tempfile::tempdir().unwrap();
    let root = namespace.path();
    let conversations = root.join("conversations");
    nessa_local_storage::create_directory(&conversations).unwrap();
    nessa_local_storage::create_directory(&root.join("auth")).unwrap();
    let records = |root: &std::path::Path| {
        SqlArtifactRecords::new(
            nessa_data::SqlStore::sqlite(
                &root.join("auth").join("artifacts.sqlite3"),
                SCHEMA,
                nessa_data::Epoch::new(1).unwrap(),
            )
            .unwrap(),
        )
    };
    let opened = |root: &std::path::Path| {
        ArtifactStore::new(
            Arc::new(records(root)),
            Arc::new(ArtifactFiles::open(root.join("artifacts")).unwrap()),
        )
    };
    let owner = Owner::person(
        OrganizationId::new("org-old").unwrap(),
        PrincipalId::new("person-old").unwrap(),
    );
    let grants = nessa_conversation_stores::infrastructure::access_grants_path(root);
    nessa_local_storage::create_directory(grants.parent().unwrap()).unwrap();
    let chats =
        LocalConversationStore::open_with_grants(&conversations.join("metadata.sqlite3"), &grants)
            .unwrap();
    let artifacts = opened(root);
    let chat =
        |n: u8| ConversationId::new(&format!("00000000-0000-4000-8000-0000000000{n:02x}")).unwrap();
    for n in 1..=5 {
        chats
            .create(Conversation::new(
                chat(n),
                Creation::new(
                    owner.clone(),
                    PrincipalId::new("person-old").unwrap(),
                    "panel".into(),
                    "sessions.create".into(),
                    1,
                )
                .unwrap(),
                AgentId::parse("claude").unwrap(),
                ConversationModelId::new("opus").unwrap(),
                ConversationApprovalMode::Ask,
            ))
            .await
            .unwrap();
        artifacts
            .write(
                vec![n],
                ArtifactWrite {
                    target: WriteTarget::Named {
                        conversation: chat(n),
                        owner: ArtifactOwner {
                            owner: owner.clone(),
                            app: AppNamespace::Nessa,
                        },
                        name: ArtifactName::new("notes.txt").unwrap(),
                        fresh: ArtifactId::from_bytes([n; 16]),
                        project: None,
                    },
                    ask: VersionAsk::Publish,
                    request: None,
                    version: VersionDraft {
                        media_type: MediaType::parse("text/plain").unwrap(),
                        source: ArtifactSource::Person,
                        author: ActionContext::new("person-old", "panel", "publish").unwrap(),
                        contributors: Vec::new(),
                        recorded_at_ms: 1,
                    },
                },
            )
            .await
            .unwrap();
    }
    artifacts
        .link(
            ArtifactId::from_bytes([4; 16]),
            chat(5),
            ActionContext::new("person-old", "panel", "link").unwrap(),
            2,
        )
        .await
        .unwrap();
    for (n, with_artifacts, at_ms) in [(4, true, 5), (2, true, 2), (5, false, 3), (3, false, 4)] {
        chats
            .record_deletion(
                &chat(n),
                ConversationDeletion::new(
                    OrganizationId::new("org-old").unwrap(),
                    PrincipalId::new("person-old").unwrap(),
                    "panel".into(),
                    "delete".into(),
                    at_ms,
                )
                .unwrap()
                .with_artifacts(with_artifacts),
            )
            .await
            .unwrap();
    }
    drop((chats, artifacts));

    let gateway_root = restored(root).await;
    let gateway = gateway_root.path().join("gateway");
    let leader = lead_locally(
        Some(&gateway),
        Some(&gateway.join("auth")),
        std::time::Duration::from_secs(3600),
    )
    .await
    .unwrap();
    assert!(leader.accepted_restore().is_some());
    let served = SqlArtifactRecords::new(leader.sql(&ARTIFACTS).unwrap().store);
    let artifacts = ArtifactStore::new(
        Arc::new(served.clone()),
        Arc::new(ArtifactFiles::open(gateway.join("artifacts")).unwrap()),
    );
    let owner_of = |n: u8| {
        let artifacts = artifacts.clone();
        async move {
            artifacts
                .artifact(ArtifactId::from_bytes([n; 16]))
                .await
                .unwrap()
                .map(|artifact| artifact.owner.owner.subject().id().to_owned())
        }
    };
    assert_eq!(owner_of(2).await.as_deref(), Some("person-old"));
    bind_installed_owner(&gateway, "org-new", "person-new", Some(&served)).unwrap();
    for (n, now) in [
        (1, Some("person-new")),
        (2, None),
        (3, Some("person-new")),
        (4, None),
        (5, Some("person-new")),
    ] {
        assert_eq!(owner_of(n).await.as_deref(), now, "{n}");
    }
    assert_eq!(artifacts.in_chat(chat(1)).await.unwrap().len(), 1);
    assert!(artifacts.in_chat(chat(3)).await.unwrap().is_empty());
    let bound = LocalConversationStore::open(&gateway.join("conversations/metadata.sqlite3"))
        .unwrap()
        .load(&chat(2))
        .await
        .unwrap()
        .unwrap();
    assert!(bound.deletion().unwrap().takes_artifacts());

    let team = Owner::new(
        OrganizationId::new("org-new").unwrap(),
        nessa_auth::domain::OwnerRef::Group(nessa_auth::domain::GroupId::new("team").unwrap()),
    );
    artifacts
        .move_owner(
            chat(1),
            team,
            ActionContext::new("person-new", "panel", "transfer").unwrap(),
            3,
        )
        .await
        .unwrap();
    drop(bound);
    std::fs::remove_dir_all(gateway.join("conversations")).unwrap();
    startup_authority(&gateway).unwrap().unwrap();
    bind_installed_owner(&gateway, "org-new", "person-new", Some(&served)).unwrap();
    assert_eq!(owner_of(1).await.as_deref(), Some("team"));
    assert_eq!(owner_of(3).await.as_deref(), Some("person-new"));
}
