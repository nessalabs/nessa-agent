use super::*;
use crate::product::WhoseLibrary;
use nessa_gateway_frame::Caller;
use nessa_gateway_work::folders::{FoldersArea, LibraryDoor, ServiceLibrary};
use nessa_product_values::SharedRefusal;

struct Door(WhoseLibrary);

#[async_trait::async_trait]
impl LibraryDoor for Door {
    async fn open(&self, caller: &Caller) -> Result<(), SharedRefusal> {
        self.0.open(caller.session()).await
    }
}

pub(super) async fn library() -> SubscriptionFixture {
    let fixture = SubscriptionFixture::new().await;
    crate::conversation_test_support::bind_memory_artifacts(&fixture.service);
    let allowed = nessa_types::permissions::work_and(&["conversation.read", "server.read"]);
    grants(&fixture.authority, &allowed);
    fixture.with_folders()
}

impl SubscriptionFixture {
    fn with_folders(mut self) -> Self {
        let area = FoldersArea {
            door: Arc::new(Door(WhoseLibrary::new(self.state.clone()))),
            library: Arc::new(ServiceLibrary(self.service.clone())),
        };
        self.state = self.state.clone().with_areas(area.routes());
        self
    }

    pub(super) async fn carried_out(&self, method: &str, params: Value) -> Value {
        let answer = self.call(method, params).await;
        assert_eq!(answer["ok"], true, "{method}: {answer}");
        answer["payload"].clone()
    }

    pub(super) async fn note(&self, name: &str) -> String {
        let ask = json!({"requestId": name, "name": name, "place": {}});
        let made = self.carried_out("artifact.create", ask).await;
        made["artifactId"].as_str().unwrap().to_owned()
    }

    pub(super) async fn delete_note(&self, artifact: &str) {
        let ask = json!({"requestId": "delete", "artifactId": artifact});
        self.carried_out("artifact.delete", ask).await;
    }
}

async fn renamed(fixture: &SubscriptionFixture, artifact: &str, from: &str, to: &str) {
    let ask = json!({"requestId": to, "artifactId": artifact, "expectedName": from, "name": to});
    fixture.carried_out("artifact.rename", ask).await;
}

async fn heard(client: &mut Client) -> Value {
    loop {
        let frame = client.next().await;
        if frame["event"] == "artifact.changed" {
            return frame["payload"].clone();
        }
    }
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

fn folder_asks(folder: &Value) -> [(&'static str, Value); 5] {
    [
        ("folder.list", json!({})),
        (
            "folder.create",
            json!({"requestId": "make", "name": "Mine", "place": {}}),
        ),
        (
            "folder.rename",
            json!({"requestId": "name", "folderId": folder, "expectedName": "Trips", "name": "Mine"}),
        ),
        (
            "folder.move",
            json!({"requestId": "move", "folderId": folder, "place": {}}),
        ),
        (
            "folder.delete",
            json!({"requestId": "drop", "folderId": folder}),
        ),
    ]
}

#[tokio::test]
async fn spec_workarea_007_a_paired_device_reaches_no_folder_through_the_real_gate() {
    let mut fixture = library().await;
    let made = json!({"requestId": "folder", "name": "Trips", "place": {}});
    let folder = fixture.carried_out("folder.create", made).await["folder"]["folderId"].clone();
    let before = fixture.carried_out("folder.list", json!({})).await;
    let owners = fixture.state.clone();
    for (active, code) in [(true, "forbidden"), (false, "unauthorized")] {
        fixture = fixture.with_devices(this_device(active)).with_folders();
        for (method, params) in folder_asks(&folder) {
            let answer = fixture.call(method, params).await;
            assert_eq!(answer["error"]["code"], code, "{method}: {answer}");
            assert_eq!(answer["error"]["applied"], "no", "{method}: {answer}");
        }
    }
    fixture.state = owners;
    let after = fixture.carried_out("folder.list", json!({})).await;
    assert_eq!(after, before);
    assert_eq!(after["folders"].as_array().unwrap().len(), 1);
}
