use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_contract_work::methods::ArtifactRead;
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{Caller, LaneSizes, Lanes, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::artifacts::{AskedRange, FilesArea, HeldBy, HeldFiles, NoRange};
use nessa_product_values::Method;
use serde_json::{json, Value};

const FILE: &str = "0123456789abcdef0123456789abcdef";
const CHAT: &str = "00000000-0000-4000-8000-000000000001";

#[derive(Default)]
struct Files {
    refuses: Option<&'static str>,
    asked: Mutex<Vec<AskedRange>>,
}

#[async_trait]
impl HeldFiles for Files {
    async fn range(&self, _: &Caller, asked: AskedRange) -> Result<Vec<u8>, NoRange> {
        self.asked.lock().unwrap().push(asked);
        match self.refuses {
            Some(code) => Err(NoRange::told(code)),
            None => Ok(vec![1, 2, 3, 4]),
        }
    }
}

fn params(more: Value) -> Value {
    let mut params = json!({
        "digest": format!("sha256:{}", "ab".repeat(32)), "mimeType": "text/plain",
        "size": 40, "offset": 8, "maxBytes": 4
    });
    for (field, value) in more.as_object().unwrap() {
        params[field] = value.clone();
    }
    params
}

async fn asked(files: Arc<Files>, params: Value) -> Told {
    let areas = WayIn::new(FilesArea { files }.routes(), StandInWire::default());
    let connected = connected(person("ann", "org"));
    let ends = Arc::new(KeptEnds::default());
    let request = areas
        .request(ArtifactRead::NAME, "frame".into(), params, connected, ends)
        .expect("the area has the method");
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let admitted = areas.admit(&lanes, request).expect("a lane is free");
    areas.answer(admitted, &StandInGate::default()).await
}

#[tokio::test]
async fn spec_workarea_044_a_range_is_read_from_the_chat_or_the_artifact_that_holds_it() {
    for (holder, held_by) in [
        (json!({"conversationId": CHAT}), "chat"),
        (json!({"artifactId": FILE}), "artifact"),
    ] {
        let files = Arc::new(Files::default());
        let Told::Answer(answer) = asked(files.clone(), params(holder)).await else {
            panic!("the range is read");
        };
        assert_eq!(answer, json!({"offset": 8, "data": "AQIDBA=="}));
        let asked = files.asked.lock().unwrap();
        let [one] = asked.as_slice() else {
            panic!("one range is asked for");
        };
        match &one.held_by {
            HeldBy::Chat(chat) => assert_eq!((held_by, chat.to_string()), ("chat", CHAT.into())),
            HeldBy::Artifact(id) => {
                assert_eq!((held_by, id.to_string()), ("artifact", FILE.into()));
            }
        }
        assert_eq!((one.file.size(), one.offset, one.max_bytes), (40, 8, 4));
        assert_eq!(one.file.media_type().as_str(), "text/plain");
    }
}

#[tokio::test]
async fn spec_workarea_044_a_range_nobody_could_hold_is_not_looked_for() {
    let files = Arc::new(Files::default());
    for wrong in [
        json!({}),
        json!({"conversationId": CHAT, "artifactId": FILE}),
        json!({"conversationId": ""}),
        json!({"artifactId": "short"}),
        json!({"artifactId": FILE, "digest": "sha256:short"}),
        json!({"artifactId": FILE, "mimeType": "not a type"}),
        json!({"artifactId": FILE, "size": 0}),
    ] {
        let Told::Refusal(refusal) = asked(files.clone(), params(wrong.clone())).await else {
            panic!("{wrong} was answered");
        };
        assert_eq!(refusal.code, "invalid_request", "{wrong}");
    }
    assert!(files.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_workarea_044_each_refusal_keeps_its_own_code() {
    for (code, told) in [
        ("conversation_not_found", "conversation_not_found"),
        ("conversation_deleted", "conversation_deleted"),
        ("capabilities_refused", "capabilities_refused"),
        ("attachment_not_found", "attachment_not_found"),
        ("attachment_unavailable", "attachment_unavailable"),
        ("artifact_not_found", "artifact_not_found"),
        ("conversations_not_configured", "unknown_method"),
        ("invalid_request", "invalid_request"),
        ("forbidden", "forbidden"),
        ("unauthorized", "unauthorized"),
        ("something_new", "temporarily_unavailable"),
    ] {
        let files = Arc::new(Files {
            refuses: Some(code),
            ..Files::default()
        });
        let holder = json!({"conversationId": CHAT});
        let Told::Refusal(refusal) = asked(files, params(holder)).await else {
            panic!("{code} was answered");
        };
        assert_eq!((refusal.code, refusal.happened), (told, Happened::No));
    }
}
