use super::*;
use serde_json::json;
use std::sync::Mutex;

struct Api {
    answers: Mutex<Vec<(String, u16, Value)>>,
    asked: Mutex<Vec<String>>,
}

impl Api {
    fn new(answers: Vec<(&str, u16, Value)>) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(
                answers
                    .into_iter()
                    .map(|(prefix, status, body)| (prefix.to_owned(), status, body))
                    .collect(),
            ),
            asked: Mutex::new(Vec::new()),
        })
    }
}

impl WorkosApi for Api {
    fn get<'a>(&'a self, path: &'a str) -> PortFuture<'a, ApiAnswer> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(path.to_owned());
            let mut answers = self.answers.lock().unwrap();
            let index = answers
                .iter()
                .position(|(prefix, _, _)| path.starts_with(prefix.as_str()))
                .ok_or(AccessError::Unavailable)?;
            let (_, status, body) = answers.remove(index);
            Ok(ApiAnswer {
                status,
                body: body.to_string().into_bytes(),
            })
        })
    }
}

fn settings() -> WorkosSettings {
    WorkosSettings {
        issuer: "https://auth.example.authkit.app".into(),
        client_id: "client_1".into(),
        token_audience: "client_environment".into(),
        audience: "acme".into(),
        organization: "org_acme".into(),
        admin_role: "admin".into(),
        scopes: vec!["profile".into(), "email".into(), "offline_access".into()],
    }
}

fn membership(user: &str, status: &str, role: &str) -> Value {
    json!({"object": "organization_membership", "id": format!("om_{user}"), "user_id": user,
           "organization_id": "org_acme", "role": {"slug": role}, "status": status})
}

fn user(id: &str, first: Option<&str>, last: Option<&str>, verified: bool) -> Value {
    json!({"object": "user", "id": id, "email": format!("{id}@example.com"),
           "email_verified": verified, "first_name": first, "last_name": last})
}

fn event(id: &str, kind: &str, data: Value) -> Value {
    json!({"object": "event", "id": id, "event": kind, "data": data, "created_at": "2026-12-04T00:00:00Z"})
}

#[tokio::test]
async fn spec_idp_011_membership_events_become_facts_keyed_by_the_user_id_with_the_users_name() {
    let api = Api::new(vec![
        (
            "/events?",
            200,
            json!({"object": "list", "data": [
            event("evt_1", "organization_membership.created", membership("user_1", "active", "admin")),
            event("evt_2", "organization_membership.updated", membership("user_1", "active", "member")),
            event("evt_3", "organization_membership.updated", membership("user_2", "inactive", "member")),
            event("evt_4", "organization_membership.created", membership("user_3", "pending", "member")),
            event("evt_5", "organization_membership.deleted", membership("user_1", "active", "admin")),
            event("evt_6", "organization.updated", json!({"id": "org_acme"})),
        ], "list_metadata": {"after": "evt_6"}}),
        ),
        (
            "/user_management/users/user_1",
            200,
            user("user_1", Some("Ada"), Some("Lovelace"), true),
        ),
    ]);
    let feed = WorkosDirectory::new(settings(), api.clone());
    let cursor = FeedCursor::new("evt_0").unwrap();
    let DirectoryRead::Facts(facts) = feed.read(Some(&cursor)).await.unwrap() else {
        panic!("facts");
    };
    let changes: Vec<_> = facts
        .iter()
        .map(|fact| (fact.subject.as_str(), fact.change, fact.cursor.as_str()))
        .collect();
    assert_eq!(
        changes,
        vec![
            (
                "user_1",
                MembershipChange::Active(ExternalRole::Admin),
                "evt_1"
            ),
            (
                "user_1",
                MembershipChange::Active(ExternalRole::Member),
                "evt_2"
            ),
            ("user_2", MembershipChange::Removed, "evt_3"),
            ("user_3", MembershipChange::Removed, "evt_4"),
            ("user_1", MembershipChange::Removed, "evt_5"),
        ]
    );
    assert!(facts.iter().all(|fact| fact.issuer == settings().issuer));
    let names: Vec<_> = facts
        .iter()
        .map(|fact| fact.profile.display_name.as_deref())
        .collect();
    assert_eq!(
        names,
        [Some("Ada Lovelace"), Some("Ada Lovelace"), None, None, None],
        "a person made active is read once; a removal reads nobody"
    );
    assert_eq!(
        facts[0].profile.email.as_deref(),
        Some("user_1@example.com")
    );
    let asked = api.asked.lock().unwrap()[0].clone();
    assert!(asked.contains("after=evt_0"), "{asked}");
    assert!(asked.contains("organization_id=org_acme"), "{asked}");
}

#[tokio::test]
async fn no_cursor_or_a_refused_one_asks_for_a_resync() {
    let api = Api::new(vec![("/events?", 400, json!({"code": "invalid"}))]);
    let feed = WorkosDirectory::new(settings(), api);
    assert_eq!(feed.read(None).await.unwrap(), DirectoryRead::CursorExpired);
    let listing = FeedCursor::listing("0123").unwrap();
    assert_eq!(
        feed.read(Some(&listing)).await.unwrap(),
        DirectoryRead::CursorExpired,
        "another source's cursor counts as expired"
    );
    let old = FeedCursor::new("evt_old").unwrap();
    assert_eq!(
        feed.read(Some(&old)).await.unwrap(),
        DirectoryRead::CursorExpired
    );
    let api = Api::new(vec![("/events?", 503, json!({}))]);
    let feed = WorkosDirectory::new(settings(), api);
    assert_eq!(feed.read(Some(&old)).await, Err(AccessError::Unavailable));
}

#[tokio::test]
async fn spec_idp_011_a_snapshot_pages_through_active_members_and_their_names() {
    let api = Api::new(vec![
        (
            "/user_management/organization_memberships?organization_id=org_acme&statuses=active&limit=100&order=asc&after=om_user_1",
            200,
            json!({"data": [membership("user_2", "active", "member")], "list_metadata": {"after": null}}),
        ),
        (
            "/user_management/organization_memberships?",
            200,
            json!({"data": [membership("user_1", "active", "admin")], "list_metadata": {"after": "om_user_1"}}),
        ),
        (
            "/user_management/users?organization_id=org_acme&limit=100&order=asc&after=user_1",
            200,
            json!({"data": [user("user_2", Some(" "), None, false)], "list_metadata": {"after": null}}),
        ),
        (
            "/user_management/users?organization_id=org_acme&limit=100&order=asc",
            200,
            json!({"data": [user("user_1", Some("Ada"), None, true)], "list_metadata": {"after": "user_1"}}),
        ),
        ("/events?", 200, json!({"data": [], "list_metadata": {}})),
    ]);
    let feed = WorkosDirectory::new(settings(), api.clone());
    let snapshot = feed.snapshot("org_acme", 1_764_806_400).await.unwrap();
    assert_eq!(
        snapshot
            .members
            .iter()
            .map(|member| member.profile.clone())
            .collect::<Vec<_>>(),
        vec![
            ExternalProfile {
                display_name: Some("Ada".into()),
                email: Some("user_1@example.com".into())
            },
            ExternalProfile::default()
        ],
        "a blank name is no name and an unverified address is no address"
    );
    assert_eq!(
        snapshot
            .members
            .iter()
            .map(|member| (member.subject.as_str(), member.role))
            .collect::<Vec<_>>(),
        vec![
            ("user_1", ExternalRole::Admin),
            ("user_2", ExternalRole::Member)
        ]
    );
    assert_eq!(snapshot.kind, SnapshotKind::Resync);
    assert_eq!(snapshot.taken_at, 1_764_806_400);
    let cursor = snapshot.cursor.unwrap();
    assert_eq!(cursor.as_str(), "since:2025-12-04T00:00:00Z");
    assert_eq!(
        feed.read(Some(&cursor)).await.unwrap(),
        DirectoryRead::Facts(vec![])
    );
    let asked = api.asked.lock().unwrap().last().unwrap().clone();
    assert!(
        asked.ends_with("range_start=2025-12-04T00%3A00%3A00Z"),
        "{asked}"
    );
}

#[tokio::test]
async fn spec_idp_011_a_user_workos_no_longer_has_is_a_member_without_a_name() {
    let created = || {
        json!({"data": [event("evt_1", "organization_membership.created",
            membership("user_1", "active", "member"))], "list_metadata": {}})
    };
    let cursor = FeedCursor::new("evt_0").unwrap();
    let api = Api::new(vec![
        ("/events?", 200, created()),
        ("/user_management/users/user_1", 404, json!({})),
    ]);
    let feed = WorkosDirectory::new(settings(), api);
    let DirectoryRead::Facts(facts) = feed.read(Some(&cursor)).await.unwrap() else {
        panic!("facts");
    };
    assert_eq!(
        facts[0].change,
        MembershipChange::Active(ExternalRole::Member)
    );
    assert_eq!(facts[0].profile, ExternalProfile::default());

    let api = Api::new(vec![
        ("/events?", 200, created()),
        ("/user_management/users/user_1", 503, json!({})),
    ]);
    let feed = WorkosDirectory::new(settings(), api);
    assert_eq!(
        feed.read(Some(&cursor)).await,
        Err(AccessError::Unavailable),
        "a read that failed hands on no fact without its name"
    );

    let api = Api::new(vec![
        (
            "/user_management/organization_memberships?",
            200,
            json!({"data": [membership("user_1", "active", "admin")], "list_metadata": {"after": null}}),
        ),
        ("/user_management/users?", 503, json!({})),
    ]);
    let feed = WorkosDirectory::new(settings(), api);
    assert_eq!(
        feed.snapshot("org_acme", 1).await.err(),
        Some(AccessError::Unavailable)
    );
}

#[test]
fn authkit_settings_name_the_organization_claim_and_ask_for_the_organization() {
    let oidc = settings().oidc();
    assert_eq!(
        oidc.tenancy,
        Tenancy::Claim {
            name: "org_id".into(),
            value: "org_acme".into()
        }
    );
    assert_eq!(oidc.email_trust, EmailTrust::Claim);
    assert_eq!(oidc.role_claim.as_deref(), Some("role"));
    assert_eq!(
        oidc.authorize_parameters,
        vec![("organization_id".to_owned(), "org_acme".to_owned())]
    );
}
