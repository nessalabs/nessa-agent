use std::sync::Arc;

use nessa_attachments::application::BeginError;
use nessa_attachments::entrypoint::socket::{PieceError, MAX_PIECE_BYTES};
use nessa_attachments::test_support::digest_of;
use nessa_contract_sessions::methods::{AttachmentBegin, AttachmentWrite};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_sessions::stand_ins::{StandInUploadDoor, StandInUploads, EXPIRES_AT_MS};
use nessa_gateway_sessions::{AttachmentsArea, Shut};
use nessa_product_values::{Applied, ErrorCode, Method};
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const BYTES: &[u8] = b"abcd";

type Told = Result<Value, (&'static str, Applied)>;

struct Setup {
    area: AttachmentsArea,
    door: Arc<StandInUploadDoor>,
    kept: Arc<StandInUploads>,
}

fn setup(door: StandInUploadDoor) -> Setup {
    let (door, kept) = (Arc::new(door), Arc::new(StandInUploads::default()));
    Setup {
        area: AttachmentsArea {
            door: door.clone(),
            uploads: Some(kept.clone()),
        },
        door,
        kept,
    }
}

async fn by<M: Method>(setup: &Setup, params: Value) -> Told
where
    AttachmentsArea: Handle<M>,
{
    let params = serde_json::from_value(params).expect("params");
    let caller = owner(person("person", "org"));
    match Handle::<M>::handle(&setup.area, &caller, params).await {
        Ok(answer) => Ok(serde_json::to_value(answer).expect("JSON")),
        Err(Refused::Because(own)) => Err((own.code(), Applied::No)),
        Err(Refused::Unknown(own)) => Err((own.code(), Applied::Unknown)),
        Err(Refused::Shared(shared)) => Err((shared.code(), Applied::No)),
        Err(Refused::UnknownShared(shared)) => Err((shared.code(), Applied::Unknown)),
    }
}

async fn begin_in(setup: &Setup, chat: &str) -> Told {
    let params = json!({ "conversationId": chat, "requestId": "begin",
        "digest": digest_of(BYTES).to_string(), "mimeType": "text/plain", "size": 4 });
    by::<AttachmentBegin>(setup, params).await
}

async fn write(setup: &Setup, ticket: &str, offset: u64, data: &str, last: bool) -> Told {
    let params = json!({ "ticket": ticket, "offset": offset, "data": data, "last": last });
    by::<AttachmentWrite>(setup, params).await
}

#[tokio::test]
async fn spec_sessarea_069_a_file_is_begun_and_arrives() {
    let setup = setup(StandInUploadDoor::default());
    let begun = begin_in(&setup, CHAT).await.unwrap();
    assert_eq!(begun["state"], "upload_required");
    assert_eq!(begun["expiresAtMs"], EXPIRES_AT_MS);
    let ticket = begun["ticket"].as_str().unwrap();
    let first = write(&setup, ticket, 0, "YWI=", false).await.unwrap();
    assert_eq!(first["received"], 2);
    let last = write(&setup, ticket, 2, "Y2Q=", true).await.unwrap();
    assert_eq!(last["received"], 4);
    assert_eq!(last["digest"], digest_of(BYTES).to_string());
    assert_eq!(setup.kept.held().len(), 1);
    let again = begin_in(&setup, CHAT).await.unwrap();
    assert_eq!(
        (&again["state"], &again["size"]),
        (&json!("stored"), &json!(4))
    );
    let by = &setup.kept.begun_by()[0];
    let caller = owner(person("person", "org"));
    assert_eq!(&by.principal_id, caller.principal());
    assert_eq!(by.surface_id, caller.credential().as_str());
}

#[tokio::test]
async fn spec_sessarea_068_the_door_is_asked_about_the_chat() {
    let shut = setup(StandInUploadDoor::shut(Shut::NotAllowed));
    let told = begin_in(&shut, CHAT).await;
    assert_eq!(told, Err(("forbidden", Applied::No)));
    assert!(shut.kept.begun_by().is_empty());
    let asked = shut.door.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        (asked[0].0.as_str(), asked[0].1.to_string()),
        ("person", CHAT.to_owned())
    );
    let shut = setup(StandInUploadDoor::shut(Shut::told(
        "conversation_not_found",
    )));
    let told = begin_in(&shut, CHAT).await;
    assert_eq!(told, Err(("conversation_not_found", Applied::No)));
}

#[tokio::test]
async fn spec_sessarea_068_an_upload_that_is_not_begun_says_why() {
    let setup = setup(StandInUploadDoor::default());
    let invalid = Err(("invalid_request", Applied::No));
    assert_eq!(begin_in(&setup, "not a chat").await, invalid);
    setup.kept.refuse_to_begin(BeginError::Capacity);
    let full = begin_in(&setup, CHAT).await;
    assert_eq!(full, Err(("attachment_capacity", Applied::No)));
    setup.kept.refuse_to_begin(BeginError::Audit);
    let lost = begin_in(&setup, CHAT).await;
    assert_eq!(lost, Err(("audit_unavailable", Applied::Unknown)));
}

#[tokio::test]
async fn spec_sessarea_069_a_piece_that_is_no_piece_is_refused() {
    let setup = setup(StandInUploadDoor::default());
    let ticket = "ab".repeat(32);
    let too_much = "AAAA".repeat(MAX_PIECE_BYTES / 3 + 1);
    let invalid = Err(("invalid_request", Applied::No));
    for data in ["*", "", too_much.as_str()] {
        assert_eq!(write(&setup, &ticket, 0, data, false).await, invalid);
    }
    let gap = write(&setup, &ticket, 3, "YWI=", false).await;
    assert_eq!(gap, Err(("upload_failed", Applied::Unknown)));
    setup.kept.refuse_the_piece(PieceError::Busy);
    let busy = write(&setup, &ticket, 0, "YWI=", false).await;
    assert_eq!(busy, Err(("temporarily_unavailable", Applied::Unknown)));
}

#[tokio::test]
async fn spec_sessarea_012_no_uploads_are_kept_here() {
    let mut setup = setup(StandInUploadDoor::default());
    setup.area.uploads = None;
    let none = Err(("conversations_not_configured", Applied::No));
    assert_eq!(begin_in(&setup, CHAT).await, none);
    assert_eq!(write(&setup, "any", 0, "YWI=", true).await, none);
}

#[test]
fn the_area_answers_its_two_methods() {
    let routes = setup(StandInUploadDoor::default()).area.routes();
    assert!(routes.answers("attachment.begin"));
    assert!(routes.answers("attachment.write"));
}
