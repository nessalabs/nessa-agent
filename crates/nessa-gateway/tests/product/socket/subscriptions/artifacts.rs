use super::*;
use crate::product::library_door::tests::with_library_areas;

pub(super) async fn library() -> SubscriptionFixture {
    without_folders().await.with_folders()
}

pub(super) async fn without_folders() -> SubscriptionFixture {
    let (_store, chat_parts, built_artifacts) =
        crate::conversation_test_support::memory_chat_artifacts_wiring();
    let mut fixture = SubscriptionFixture::new_with_wiring(|_, _| {
        crate::conversation::application::ConversationWiring {
            chat_parts: Some(chat_parts),
            ..Default::default()
        }
    })
    .await;
    let artifacts = built_artifacts.get();
    fixture.state = with_follows(fixture.state.with_artifacts(artifacts), None);
    let allowed = nessa_types::permissions::person_and(&[]);
    grants(&fixture.authority, &allowed);
    fixture
}

impl SubscriptionFixture {
    pub(super) fn with_folders(mut self) -> Self {
        self.state = with_library_areas(self.state.clone());
        self
    }

    pub(super) async fn carried_out(&self, method: &str, params: Value) -> Value {
        let answer = self.call(method, params).await;
        assert_eq!(answer["ok"], true, "{method}: {answer}");
        answer["payload"].clone()
    }

    pub(super) async fn note(&self, name: &str) -> String {
        let ask = json!({"requestId": name, "name": name, "place": {}});
        let made = self.carried_out("artifacts.createBlank", ask).await;
        made["artifactId"].as_str().unwrap().to_owned()
    }

    pub(super) async fn delete_note(&self, artifact: &str) {
        let ask = json!({"requestId": "delete", "artifactId": artifact});
        self.carried_out("artifacts.delete", ask).await;
    }
}

fn folder_asks(folder: &Value) -> [(&'static str, Value); 5] {
    [
        ("folders.list", json!({})),
        (
            "folders.create",
            json!({"requestId": "make", "name": "Mine", "place": {}}),
        ),
        (
            "folders.rename",
            json!({"requestId": "name", "folderId": folder, "ifName": "Trips", "name": "Mine"}),
        ),
        (
            "folders.move",
            json!({"requestId": "move", "folderId": folder, "place": {}}),
        ),
        (
            "folders.delete",
            json!({"requestId": "drop", "folderId": folder}),
        ),
    ]
}

#[tokio::test]
async fn spec_workarea_007_a_paired_device_reaches_no_folder_through_the_real_gate() {
    let mut fixture = without_folders().await;
    let unset = fixture.state.clone();
    fixture = fixture.with_folders();
    let made = json!({"requestId": "folder", "name": "Trips", "place": {}});
    let folder = fixture.carried_out("folders.create", made).await["folder"]["folderId"].clone();
    let before = fixture.carried_out("folders.list", json!({})).await;
    let owners = fixture.state.clone();
    for (active, code) in [(true, "not_allowed"), (false, "not_signed_in")] {
        fixture.state = unset.clone();
        fixture = fixture.with_devices(this_device(active)).with_folders();
        for (method, params) in folder_asks(&folder) {
            let answer = fixture.call(method, params).await;
            assert_eq!(answer["error"]["code"], code, "{method}: {answer}");
            assert_eq!(answer["error"]["applied"], "no", "{method}: {answer}");
        }
    }
    fixture.state = owners;
    let after = fixture.carried_out("folders.list", json!({})).await;
    assert_eq!(after, before);
    assert_eq!(after["items"].as_array().unwrap().len(), 1);
}
