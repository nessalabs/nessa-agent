//! Supervisor ordering observed at the actual response wake, before task exit.
use super::*;
use nessa_auth::application::credential_admin::CredentialIssuePurpose;
use nessa_auth::application::dto::{
    CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
    OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_adapters::local::{BootstrapRequest, SignInStore};
use nessa_webhooks::application::{MacKey, RegistrationIntents};
use nessa_webhooks::domain::Destination;
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;
use tokio::sync::Notify;

fn grant(action: &str) -> CredentialGrantDto {
    CredentialGrantDto {
        action: action.into(),
        resource: ResourceDto {
            organization_id: "org".into(),
            id: "gateway".into(),
        },
    }
}
fn bootstrap() -> BootstrapRequest {
    BootstrapRequest {
        gateway_id: "gateway".into(),
        organization: OrganizationInputDto { id: "org".into() },
        principal: PrincipalInputDto {
            id: "owner".into(),
            kind: PrincipalKindDto::Human,
            display_name: Some("Ada".to_owned()),
        },
        membership: MembershipInputDto {
            id: "owner-member".into(),
            principal_id: "owner".into(),
            organization_id: "org".into(),
            role: MembershipRoleDto::Admin,
            state: MembershipStateDto::Active,
        },
        credential_id: "owner-key".into(),
        issued_at: 1,
        expires_at: None,
        grants: vec![grant("organization.manage")],
    }
}
fn member_issue() -> IssueCredentialRequest {
    IssueCredentialRequest {
        purpose: CredentialIssuePurpose::Product,
        request_id: "issue-person".into(),
        issuer_principal_id: "owner".into(),
        credential_id: "person-key".into(),
        principal: PrincipalInputDto {
            id: "person".into(),
            kind: PrincipalKindDto::Human,
            display_name: Some("Ada".to_owned()),
        },
        membership: MembershipInputDto {
            id: "person-member".into(),
            principal_id: "person".into(),
            organization_id: "org".into(),
            role: MembershipRoleDto::Member,
            state: MembershipStateDto::Active,
        },
        audience_id: "gateway".into(),
        issued_at: 1,
        expires_at: None,
        grants: vec![grant("sessions.history")],
    }
}
struct Time;
impl Clock for Time {
    fn unix_milliseconds(&self) -> u64 {
        2_000
    }
}
fn runtime() -> (tempfile::TempDir, WebhookRuntime) {
    let (root, runtime, _, _) = runtime_with_outbox();
    (root, runtime)
}
fn runtime_with_outbox() -> (
    tempfile::TempDir,
    WebhookRuntime,
    Arc<SqlOutbox>,
    Arc<SignInStore>,
) {
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let credentials = Arc::new(SignInStore::new(std::sync::Arc::new(
        nessa_auth_adapters::local::RegistryFile::open(
            &private,
            "auth.json",
            Arc::new(CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap(),
    )));
    let clock = Arc::new(Time);
    let store = Arc::new(
        SqlOutbox::open(
            &private.join("outbox.db"),
            private.join("audit"),
            clock.clone(),
        )
        .unwrap(),
    );
    let runtime = WebhookRuntime::new(
        Vec::new(),
        credentials.clone(),
        credentials.clone(),
        store.clone(),
        clock,
    )
    .unwrap();
    (root, runtime, store, credentials)
}
struct PanicObserver {
    runtime: WebhookRuntime,
    sealed_when_woken: Mutex<Option<bool>>,
    woken: Notify,
}
impl Wake for PanicObserver {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        let commands = self.runtime.owner.commands.lock().unwrap();
        *self.sealed_when_woken.lock().unwrap() = Some(commands.failed && !commands.accepting);
        self.woken.notify_one();
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn first_worker_panic_seals_before_the_response_observer_is_woken() {
    let (_root, runtime) = runtime();
    let observer = Arc::new(PanicObserver {
        runtime: runtime.clone(),
        sealed_when_woken: Mutex::new(None),
        woken: Notify::new(),
    });
    let waker = Waker::from(observer.clone());
    let (release, wait) = oneshot::channel::<()>();
    let mut command = Box::pin(runtime.owned::<()>(false, async move {
        wait.await.unwrap();
        panic!("synthetic owned worker panic")
    }));
    assert!(matches!(
        command.as_mut().poll(&mut Context::from_waker(&waker)),
        Poll::Pending
    ));
    release.send(()).unwrap();
    let woken = tokio::time::timeout(Duration::from_secs(10), observer.woken.notified()).await;
    let result = tokio::time::timeout(Duration::from_secs(10), command).await;
    let drained = tokio::time::timeout(Duration::from_secs(10), runtime.shutdown()).await;
    assert!(woken.is_ok());
    assert_eq!(result.unwrap(), Err(CredentialAdminError::Unavailable));
    assert_eq!(drained.unwrap(), Err(CredentialAdminError::Unavailable));
    assert_eq!(
        *observer.sealed_when_woken.lock().unwrap(),
        Some(true),
        "sealing after task exit permits a racing observer to admit more work"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ordinary_capacity_precedes_spawn_and_control_capacity_remains_available() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (_root, runtime) = runtime();
    let effects = Arc::new(AtomicUsize::new(0));
    let mut observers = Vec::new();
    let mut releases = Vec::new();
    for _ in 0..MAX_OUTBOX_WORKERS {
        let (release, wait) = oneshot::channel();
        let effects = effects.clone();
        let mut admitted = Box::pin(runtime.owned(false, async move {
            wait.await.unwrap();
            effects.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }));
        assert!(matches!(
            admitted
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        observers.push(admitted);
        releases.push(release);
    }
    let extra = effects.clone();
    let refused = runtime
        .owned(false, async move {
            extra.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .await;
    let before = effects.load(Ordering::SeqCst);
    let control = runtime.owned(true, async { Ok(()) }).await;
    drop(observers);
    for release in releases {
        release.send(()).unwrap();
    }
    tokio::time::timeout(Duration::from_secs(10), runtime.shutdown())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(refused, Err(CredentialAdminError::Capacity));
    assert_eq!(before, 0, "a refused command never reaches its effect");
    assert_eq!(
        control,
        Ok(()),
        "ordinary saturation cannot consume the control lane"
    );
    assert_eq!(
        effects.load(Ordering::SeqCst),
        MAX_OUTBOX_WORKERS,
        "physical admitted work survives all observers"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ordinary_issue_waits_for_a_delivery_in_flight_instead_of_failing() {
    let (_root, runtime, store, credentials) = runtime_with_outbox();
    credentials.bootstrap(bootstrap()).unwrap();
    let held = store.hold_attempt();
    let mut issue = Box::pin(CredentialAdmin::issue(&runtime, member_issue()));
    assert!(matches!(
        issue.as_mut().poll(&mut Context::from_waker(Waker::noop())),
        Poll::Pending
    ));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        matches!(
            issue.as_mut().poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ),
        "an ordinary issue answered while a delivery was in flight"
    );
    store.release_held_attempt(held);
    let issued = tokio::time::timeout(Duration::from_secs(10), issue)
        .await
        .unwrap();
    assert!(matches!(issued, Ok(IssueCredentialOutcome::Issued { .. })));
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_authz_009_an_unfinished_webhook_with_an_unknown_word_does_not_stop_the_start() {
    let (_root, runtime, store, credentials) = runtime_with_outbox();
    credentials.bootstrap(bootstrap()).unwrap();
    let mut issue = member_issue();
    issue.purpose = CredentialIssuePurpose::Webhook;
    issue.principal.kind = PrincipalKindDto::Integration;
    issue.grants = vec![grant("nobody.used")];
    store
        .reserve(RegistrationIntent {
            id: Uuid::new_v4(),
            issue,
            config: RegistrationConfig {
                destination: Destination::parse("https://recipient.test/synthetic").unwrap(),
                key: Arc::new(MacKey::new([7; 32])),
            },
            observed_at_ms: 1_000,
        })
        .await
        .unwrap();
    assert_eq!(store.intents().await.unwrap().len(), 1);

    runtime.recover().await.unwrap();

    assert!(store.intents().await.unwrap().is_empty());
    runtime.shutdown().await.unwrap();
}

#[test]
fn an_issued_credential_whose_webhook_is_not_set_up_may_have_happened() {
    for error in [OutboxError::Conflict, OutboxError::Capacity] {
        assert_eq!(
            registration_error(RegistrationFailure::Store(error)),
            store_error(error)
        );
        assert_eq!(
            registration_error(RegistrationFailure::NotInstalled(error)),
            CredentialAdminError::Unavailable
        );
    }
}
