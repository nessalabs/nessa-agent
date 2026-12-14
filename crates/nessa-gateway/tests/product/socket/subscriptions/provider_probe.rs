use super::*;
use crate::providers::Probe;
use std::fs;
use std::os::unix::fs::PermissionsExt;

async fn configured(role: MembershipRole, scenario: &str) -> (TempDir, Client, Arc<Authority>) {
    bound(role, scenario, "organization", "principal").await
}

async fn bound(
    role: MembershipRole,
    scenario: &str,
    organization: &str,
    principal: &str,
) -> (TempDir, Client, Arc<Authority>) {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("provider");
    fs::write(&executable, include_str!("../../../providers/fake.py")).unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(root.path().join("scenario"), scenario).unwrap();
    let probe = Probe::local(
        executable,
        "synthetic-team-42".into(),
        organization.into(),
        principal.into(),
        root.path().join("audit"),
    )
    .unwrap();
    let (state, authority) = fixture(role);
    grants(&authority, &["server.read", "credential.manage"]);
    let session = authenticate(&state).await;
    (
        root,
        connect(state.with_provider_probe(probe), &session),
        authority,
    )
}

async fn call(client: &mut Client) -> Value {
    client.send("check", "providers.probe", json!({}));
    let (reply, events) = client.reply("check").await;
    assert!(events.is_empty());
    assert!(!reply.to_string().contains("synthetic"));
    reply
}

#[tokio::test]
async fn spec_provider_007_admin_probe() {
    let (root, mut client, _) = configured(MembershipRole::Admin, "read").await;
    client.send("bad", "providers.probe", json!({"command":"synthetic"}));
    assert_eq!(
        client.reply("bad").await.0["error"]["code"],
        "invalid_request"
    );
    assert!(!root.path().join("started").exists());
    assert_eq!(call(&mut client).await["payload"], json!({"readable":true}));
    assert!(root.path().join("started").exists());
    client.close().await;
}

#[tokio::test]
async fn spec_provider_007_denied_before_launch() {
    let (root, mut client, _) = configured(MembershipRole::Member, "read").await;
    assert_eq!(call(&mut client).await["error"]["code"], "forbidden");
    assert!(!root.path().join("started").exists());
    client.close().await;
}

#[tokio::test]
async fn spec_provider_007_restricted_reply() {
    let (root, mut client, _) = configured(MembershipRole::Admin, "local").await;
    let scenarios = [
        "local",
        "missing",
        "sequence",
        "map-capability",
        "duplicate-key",
        "duplicate",
        "no-read",
        "stale",
        "secret",
        "revoke",
        "oversize",
        "crash",
        "timeout",
    ];
    for scenario in scenarios {
        fs::write(root.path().join("scenario"), scenario).unwrap();
        let reply = call(&mut client).await;
        assert_eq!(
            reply["error"]["code"], "temporarily_unavailable",
            "{scenario}: {reply}"
        );
        assert!(reply.get("payload").is_none_or(Value::is_null));
    }
    let mut failures = 0;
    for entry in fs::read_dir(root.path().join("audit")).unwrap() {
        let text = fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!text.contains("synthetic"));
        let record: Value = serde_json::from_str(&text).unwrap();
        if record["phase"] == "Unavailable" {
            failures += 1;
        }
    }
    assert_eq!(failures, scenarios.len());
    fs::write(root.path().join("scenario"), "read").unwrap();
    assert_eq!(call(&mut client).await["ok"], true);
    client.close().await;
}

#[tokio::test]
async fn spec_provider_007_revoked_before_delivery() {
    let (root, mut client, authority) = configured(MembershipRole::Admin, "held").await;
    client.send("held", "providers.probe", json!({}));
    timeout(EXPECTED, async {
        while !root.path().join("started").exists() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    grants(&authority, &["server.read"]);
    fs::write(root.path().join("release"), "").unwrap();
    let (reply, _) = client.reply("held").await;
    assert_eq!(reply["error"]["code"], "forbidden", "{reply}");
    client.close().await;
}

#[tokio::test]
async fn an_unconfigured_probe_is_unavailable() {
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(&authority, &["server.read", "credential.manage"]);
    let session = authenticate(&state).await;
    let mut client = connect(state, &session);
    assert_eq!(
        call(&mut client).await["error"]["code"],
        "temporarily_unavailable"
    );
    client.close().await;
}

#[tokio::test]
async fn a_failed_audit_prevents_starting_the_provider() {
    let (root, mut client, _) = configured(MembershipRole::Admin, "read").await;
    fs::write(root.path().join("audit"), "occupied").unwrap();
    assert_eq!(
        call(&mut client).await["error"]["code"],
        "audit_unavailable"
    );
    assert!(!root.path().join("started").exists());
    client.close().await;
}

#[tokio::test]
async fn spec_provider_007_admin_must_match_both_registration_identifiers() {
    for (organization, principal) in [("other", "principal"), ("organization", "other")] {
        let (root, mut client, _) =
            bound(MembershipRole::Admin, "read", organization, principal).await;
        assert_eq!(
            call(&mut client).await["error"]["code"],
            "temporarily_unavailable"
        );
        assert!(!root.path().join("started").exists());
        client.close().await;
    }
}
