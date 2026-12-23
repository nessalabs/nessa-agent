use super::*;
use nessa_protocol::product::generated::MAX_CONNECTION_ARTIFACT_SUBSCRIPTIONS;

async fn library() -> SubscriptionFixture {
    let fixture = SubscriptionFixture::new().await;
    crate::conversation_test_support::bind_memory_artifacts(&fixture.service);
    let allowed = nessa_types::permissions::work_and(&["conversation.read", "server.read"]);
    grants(&fixture.authority, &allowed);
    fixture
}

impl SubscriptionFixture {
    async fn carried_out(&self, method: &str, params: Value) -> Value {
        let answer = self.call(method, params).await;
        assert_eq!(answer["ok"], true, "{method}: {answer}");
        answer["payload"].clone()
    }

    async fn note(&self, name: &str) -> String {
        let ask = json!({"requestId": name, "name": name, "place": {}});
        let made = self.carried_out("artifact.create", ask).await;
        made["artifactId"].as_str().unwrap().to_owned()
    }

    async fn delete_note(&self, artifact: &str) {
        let ask = json!({"requestId": "delete", "artifactId": artifact});
        self.carried_out("artifact.delete", ask).await;
    }
}

async fn renamed(fixture: &SubscriptionFixture, artifact: &str, from: &str, to: &str) {
    let ask = json!({"requestId": to, "artifactId": artifact, "expectedName": from, "name": to});
    fixture.carried_out("artifact.rename", ask).await;
}

async fn follow(client: &mut Client, request: &str, artifact: &str) -> Value {
    client.send(request, "artifact.subscribe", json!({"artifactId": artifact}));
    client.reply(request).await.0
}

async fn refusal(client: &mut Client, request: &str, artifact: &str) -> String {
    let answer = follow(client, request, artifact).await;
    assert_eq!(answer["ok"], false, "{answer}");
    answer["error"]["code"].as_str().unwrap().to_owned()
}

async fn heard(client: &mut Client) -> Value {
    loop {
        let frame = client.next().await;
        if frame["event"] == "artifact.changed" {
            return frame["payload"].clone();
        }
    }
}

async fn ended(client: &mut Client) -> Value {
    loop {
        let frame = client.next().await;
        assert_ne!(frame["event"], "artifact.changed", "{frame}");
        if frame["event"] == "conversation.subscriptionEnded" {
            return frame["payload"].clone();
        }
    }
}

#[tokio::test]
async fn spec_artstore_028_a_follower_hears_each_change() {
    let fixture = library().await;
    let folder = json!({"requestId": "folder", "name": "Trips", "place": {}});
    let folder = fixture.carried_out("folder.create", folder).await;
    let artifact = fixture.note("plan.md").await;
    let other = fixture.note("other.md").await;
    let mut client = fixture.connect();
    let answer = follow(&mut client, "follow", &artifact).await;
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(answer["payload"]["artifactId"], artifact.as_str());
    let mut at = answer["payload"]["change"].as_u64().unwrap();
    for (method, params, kind) in [
        (
            "artifact.rename",
            json!({"requestId": "rename", "artifactId": artifact, "expectedName": "plan.md", "name": "trip.md"}),
            "renamed",
        ),
        (
            "artifact.move",
            json!({"requestId": "move", "artifactId": artifact, "place": {"folderId": folder["folder"]["folderId"]}}),
            "moved",
        ),
        (
            "artifact.comment",
            json!({"requestId": "comment", "artifactId": artifact, "version": 1, "text": "Shorter."}),
            "comments",
        ),
    ] {
        let elsewhere = json!({"requestId": format!("{kind} other"), "artifactId": other, "version": 1, "text": "Not this one."});
        fixture.carried_out("artifact.comment", elsewhere).await;
        fixture.carried_out(method, params).await;
        let change = heard(&mut client).await;
        assert_eq!(change["kind"], kind, "{change}");
        assert_eq!(change["artifactId"], artifact.as_str());
        assert_eq!(change.get("conversationId"), None);
        assert!(change["change"].as_u64().unwrap() > at, "{change}");
        at = change["change"].as_u64().unwrap();
    }
    let stop = json!({"subscriptionId": answer["payload"]["subscriptionId"]});
    client.send("stop", "artifact.unsubscribe", stop.clone());
    let (stopped, before) = client.reply("stop").await;
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(stopped["payload"], stop);
    assert_eq!(before, Vec::<Value>::new());
    fixture.delete_note(&artifact).await;
    assert_eq!(client.within(QUIET).await, None);
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_028_a_chats_follower_hears_a_rename_and_a_move() {
    let fixture = library().await;
    let folder = json!({"requestId": "folder", "name": "Trips", "place": {}});
    let folder = fixture.carried_out("folder.create", folder).await["folder"]["folderId"].clone();
    let artifact = fixture.note("plan.md").await;
    let link = json!({"requestId": "link", "artifactId": artifact, "conversationId": fixture.id.to_string()});
    fixture.carried_out("artifact.link", link).await;
    let mut client = fixture.connect();
    client.subscribe("chat", &fixture.id).await;
    assert_eq!(client.next().await["event"], "conversation.view");
    renamed(&fixture, &artifact, "plan.md", "trip.md").await;
    let change = heard(&mut client).await;
    assert_eq!(change["kind"], "renamed", "{change}");
    assert_eq!(change["conversationId"], fixture.id.to_string());
    let move_in = json!({"requestId": "move", "artifactId": artifact, "place": {"folderId": folder}});
    fixture.carried_out("artifact.move", move_in).await;
    assert_eq!(heard(&mut client).await["kind"], "moved");
    let emptied = json!({"requestId": "empty", "folderId": folder});
    fixture.carried_out("folder.delete", emptied).await;
    assert_eq!(heard(&mut client).await["kind"], "moved");
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_029_a_deleted_artifact_ends_its_follow() {
    let fixture = library().await;
    let artifact = fixture.note("plan.md").await;
    let mut client = fixture.connect();
    assert_eq!(follow(&mut client, "follow", &artifact).await["ok"], true);
    fixture.delete_note(&artifact).await;
    let end = ended(&mut client).await;
    assert_eq!(end["reason"], "refused");
    assert_eq!(end["code"], "artifact_not_found");
    assert_eq!(
        refusal(&mut client, "again", &artifact).await,
        "artifact_not_found"
    );
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_029_a_stranger_follows_nothing() {
    let fixture = library().await;
    let artifact = fixture.note("plan.md").await;
    let mut client = fixture.connect();
    assert_eq!(follow(&mut client, "follow", &artifact).await["ok"], true);
    grants(&fixture.authority, &["server.read"]);
    let mut stranger = fixture.connect();
    assert_eq!(
        refusal(&mut stranger, "follow", &artifact).await,
        "forbidden"
    );
    let service = fixture.service.clone();
    let id = nessa_sdk::application::agent_execution::sessions::ArtifactId::parse(&artifact).unwrap();
    let gone = caller(&fixture.session, "elsewhere".into());
    service.delete_artifact(gone, id).await.unwrap();
    let end = ended(&mut client).await;
    assert_eq!((&end["reason"], &end["code"]), (&json!("refused"), &json!("forbidden")));
    stranger.close().await;
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_029_followed_once_and_at_most_eight() {
    let fixture = library().await;
    let mut client = fixture.connect();
    let mut last = String::new();
    for index in 0..MAX_CONNECTION_ARTIFACT_SUBSCRIPTIONS {
        last = fixture.note(&format!("{index}.md")).await;
        let answer = follow(&mut client, &format!("follow {index}"), &last).await;
        assert_eq!(answer["ok"], true, "{answer}");
    }
    assert_eq!(
        refusal(&mut client, "twice", &last).await,
        "subscription_duplicate"
    );
    let more = fixture.note("more.md").await;
    assert_eq!(
        refusal(&mut client, "ninth", &more).await,
        "subscription_capacity"
    );
    client.close().await;
}

#[tokio::test]
async fn spec_artstore_029_a_paired_device_and_another_person_follow_nothing() {
    let allowed = nessa_types::permissions::work_and(&["conversation.read", "server.read"]);
    for (principal, paired, refused) in [
        ("someone-else", false, "artifact_not_found"),
        ("principal", true, "forbidden"),
    ] {
        let fixture = library().await;
        let artifact = fixture.note("plan.md").await;
        let fixture = if paired {
            fixture.with_devices(this_device(true))
        } else {
            fixture.signed_in_as(principal, &allowed).await
        };
        let mut client = fixture.connect();
        let code = refusal(&mut client, "follow", &artifact).await;
        assert_eq!(code, refused, "{principal}");
        client.close().await;
    }
}
