use super::super::provider_probe::registration;
use super::*;

#[tokio::test]
async fn spec_provider_010_board_isolation() {
    let board = IssueFixture::new().await;
    let (root, probe) = registration("local", "organization", "principal");
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(
        &authority,
        &[
            "server.read",
            "credential.manage",
            "conversation.read",
            "conversation.write",
        ],
    );
    let state = state
        .with_issues(board.service.clone())
        .with_provider_probe(probe);
    let session = authenticate(&state).await;
    let mut client = connect(state, &session);
    let follow = json!({"followId":"tasks","projectId":"default"});
    client.send("follow", "issue.follow", follow);
    assert_eq!(client.reply("follow").await.0["ok"], true);
    client.next().await;
    for scenario in ["local", "missing", "secret", "revoke"] {
        std::fs::write(root.path().join("scenario"), scenario).unwrap();
        client.send("check", "providers.probe", json!({}));
        let (reply, events) = client.reply("check").await;
        assert!(events.is_empty());
        assert_eq!(reply["error"]["code"], "temporarily_unavailable");
        assert!(!reply.to_string().contains("synthetic"));
        client.send("list", "issue.list", json!({"projectId":"default"}));
        let (list, events) = client.reply("list").await;
        assert!(events.is_empty());
        assert_eq!(list["payload"]["head"]["changeSeq"], 0);
        assert_eq!(list["payload"]["issues"], json!([]));
    }
    assert!(root.path().join("started").exists());
    board.open("Public control").await;
    let event = client.next().await;
    assert_eq!(event["event"], "follows.changed");
    assert_eq!(event["payload"]["change"]["issue"]["title"], "Public control");
    client.close().await;
}
