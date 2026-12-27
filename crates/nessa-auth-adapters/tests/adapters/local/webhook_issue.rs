use super::tests::{bootstrap, grant, open_store};
use super::*;
use std::fs;

fn request() -> IssueCredentialRequest {
    IssueCredentialRequest {
        purpose: CredentialIssuePurpose::Webhook,
        request_id: "webhook-issue".into(),
        issuer_principal_id: "owner".into(),
        credential_id: "webhook-credential".into(),
        principal: PrincipalInputDto {
            id: "webhook".into(),
            kind: PrincipalKindDto::Integration,
            display_name: None,
        },
        membership: MembershipInputDto {
            id: "webhook-membership".into(),
            principal_id: "webhook".into(),
            organization_id: "org-1".into(),
            role: MembershipRoleDto::Member,
            state: MembershipStateDto::Active,
        },
        audience_id: "gateway-1".into(),
        issued_at: 120,
        expires_at: Some(190),
        grants: vec![grant("org-1", "sessions.history")],
    }
}

#[test]
fn webhook_issue_asks_cedar_before_registry_effects() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("auth/credentials.v1.json");
    let store = open_store(&path).unwrap();
    store.bootstrap(bootstrap()).unwrap();
    let before = fs::read(&path).unwrap();
    let mut refused = Vec::new();
    for kind in [
        PrincipalKindDto::Human,
        PrincipalKindDto::Agent,
        PrincipalKindDto::Gateway,
    ] {
        let mut command = request();
        command.principal.kind = kind;
        refused.push(command);
    }
    for action in nessa_types::permissions::work_and(&[
        "organization.manage",
        "machines.read",
        "agents.read",
        "environment.serve",
    ]) {
        let mut command = request();
        command.grants.push(grant("org-1", action));
        refused.push(command);
    }
    let mut admin = request();
    admin.membership.role = MembershipRoleDto::Admin;
    refused.push(admin);
    let mut foreign = request();
    foreign.grants[0].resource.id = "other-gateway".into();
    refused.push(foreign);
    for command in refused {
        assert!(matches!(
            store.issue_sync(command),
            Err(LocalStoreError::Conflict)
        ));
        assert_eq!(fs::read(&path).unwrap(), before);
    }
    assert!(matches!(
        store.issue_sync(request()),
        Ok(IssueCredentialOutcome::Issued { .. })
    ));
}

#[test]
fn issuing_purpose_is_bound_to_the_existing_receipt_across_restart() {
    for first_purpose in [
        CredentialIssuePurpose::Product,
        CredentialIssuePurpose::Webhook,
    ] {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let mut first = request();
        first.purpose = first_purpose;
        let IssueCredentialOutcome::Issued {
            metadata,
            transitions,
            ..
        } = store.issue_sync(first.clone()).unwrap()
        else {
            panic!("fresh issue")
        };
        assert_eq!(metadata.id, first.credential_id);
        drop(store);
        let store = open_store(&path).unwrap();
        let before = fs::read(&path).unwrap();
        let mut different = first.clone();
        different.purpose = match first_purpose {
            CredentialIssuePurpose::Product => CredentialIssuePurpose::Webhook,
            CredentialIssuePurpose::Webhook => CredentialIssuePurpose::Product,
        };
        assert!(matches!(
            store.issue_sync(different),
            Err(LocalStoreError::Conflict)
        ));
        first.credential_id = "unused-retry-proposal".into();
        first.issued_at += 1;
        let IssueCredentialOutcome::ExistingSecretUnavailable {
            metadata: replayed,
            transitions: original,
        } = store.issue_sync(first).unwrap()
        else {
            panic!("no secret replay")
        };
        assert_eq!(replayed, metadata);
        assert_eq!(original, transitions);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[derive(Clone, Default)]
struct Warnings(Arc<Mutex<Vec<String>>>);

impl tracing::Subscriber for Warnings {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        *metadata.level() == tracing::Level::WARN
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut said = String::new();
        event.record(
            &mut |field: &tracing::field::Field, value: &dyn std::fmt::Debug| {
                said.push_str(&format!("{field}={value:?} "));
            },
        );
        self.0.lock().unwrap().push(said);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

fn warnings<T>(run: impl FnOnce() -> T) -> (T, Vec<String>) {
    let warnings = Warnings::default();
    let value = tracing::subscriber::with_default(warnings.clone(), run);
    let said = warnings.0.lock().unwrap().clone();
    (value, said)
}

#[test]
fn spec_authz_009_a_webhook_with_an_unknown_word_loads_and_can_be_removed() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("auth/credentials.v1.json");
    let store = open_store(&path).unwrap();
    store.bootstrap(bootstrap()).unwrap();
    store.issue_sync(request()).unwrap();
    drop(store);
    let stored: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let with_word = |word: &str| {
        let mut changed = stored.clone();
        let webhook = changed["credentials"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry["metadata"]["id"] == "webhook-credential")
            .unwrap();
        webhook["metadata"]["grants"][0]["action"] = word.into();
        fs::write(&path, changed.to_string()).unwrap();
    };
    with_word("sessions.read");
    assert!(open_store(&path).is_err());
    with_word("nobody.used");
    let (store, said) = warnings(|| open_store(&path).unwrap());
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("webhook-credential") && said[0].contains("nobody.used"));
    let request = ListCredentialsRequest {
        organization_id: "org-1".into(),
    };
    assert_eq!(
        store
            .listing_sync(&request)
            .unwrap()
            .outdated
            .into_iter()
            .collect::<Vec<_>>(),
        ["webhook-credential"]
    );
    store
        .revoke_sync(RevokeCredentialRequest {
            request_id: "revoke-webhook".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "webhook-credential".into(),
            revoked_at: 130,
        })
        .unwrap();
    drop(store);
    assert!(warnings(|| open_store(&path).unwrap()).1.is_empty());
}
