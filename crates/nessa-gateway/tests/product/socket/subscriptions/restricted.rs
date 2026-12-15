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
    let (id, initial) = subscribe(&mut client, None).await;
    for scenario in ["local", "missing", "secret", "revoke"] {
        std::fs::write(root.path().join("scenario"), scenario).unwrap();
        client.send("check", "providers.probe", json!({}));
        let (reply, events) = client.reply("check").await;
        assert!(events.is_empty());
        assert_eq!(reply["error"]["code"], "temporarily_unavailable");
        assert!(!reply.to_string().contains("synthetic"));
        client.send("page", "issue.page", json!({"subscriptionId":id}));
        let (page, events) = client.reply("page").await;
        assert!(events.is_empty());
        assert_eq!(page["payload"]["issues"], json!([]));
        client.send("list", "issue.list", json!({"projectId":"default"}));
        let (list, events) = client.reply("list").await;
        assert!(events.is_empty());
        assert_eq!(list["payload"]["head"], initial["head"]);
        assert_eq!(list["payload"]["issues"], json!([]));
    }
    assert!(root.path().join("started").exists());
    board.open("Public control").await;
    let event = client.next().await;
    assert_eq!(event["event"], "issue.changed");
    assert_eq!(event["payload"]["subscriptionId"], id);
    let items = event["payload"]["issues"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["title"], "Public control");
    client.close().await;
}
