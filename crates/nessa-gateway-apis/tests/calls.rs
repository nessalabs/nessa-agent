use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use nessa_apis::answer;
use nessa_apis_talk::{
    Answer, Question, MAX_FILE_CHARS, MAX_METHOD_CHARS, MAX_SHOWN_CHARS, MAX_TEXT_BYTES,
    MOST_REQUESTS,
};
use nessa_contract_apis::methods::{ApiRequestsGet, ApiRequestsList};
use nessa_conversation_core::ConversationId;
use nessa_gateway_apis::{ApisArea, Looking};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::{Caller, Handle};
use nessa_gateway_readers::{FoldersOfChats, NoAnswer, NoFolder, Reader, Stop};
use nessa_product_values::Method;
use serde_json::{json, Value};

const HERS: &str = "00000000-0000-4000-8000-000000000001";
const AWAY: &str = "00000000-0000-4000-8000-000000000002";
const HIS: &str = "00000000-0000-4000-8000-000000000003";

struct HerChats(PathBuf);

#[async_trait]
impl FoldersOfChats for HerChats {
    async fn folder_for_terminals(
        &self,
        caller: &Caller,
        _: &str,
        chat: &ConversationId,
    ) -> Result<PathBuf, NoFolder> {
        match (caller.principal().as_str(), chat.to_string().as_str()) {
            ("ada", HERS) => Ok(self.0.clone()),
            ("ada", AWAY) => Err(NoFolder::ChatIsElsewhere),
            _ => Err(NoFolder::NoSuchChat),
        }
    }
}

#[derive(Default)]
struct InThisProgram(AtomicUsize);

#[async_trait]
impl Reader<Question, Answer> for InThisProgram {
    async fn read(&self, question: &Question, _: Stop) -> Result<Answer, NoAnswer> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let question = question.clone();
        let answered = tokio::task::spawn_blocking(move || answer(&question)).await;
        answered.map_err(|_| NoAnswer::Broken)
    }
}

struct Desk {
    folder: tempfile::TempDir,
    reader: Arc<InThisProgram>,
    area: Arc<ApisArea>,
}

fn area_with(reader: Arc<dyn Reader<Question, Answer>>, folder: &Path) -> Arc<ApisArea> {
    let chats = Arc::new(HerChats(folder.to_owned()));
    ApisArea::new(Some(Looking::new(reader)), chats)
}

fn desk() -> Desk {
    let folder = tempfile::tempdir().expect("folder");
    let text = "@at = localhost:3000\n### New order\nPOST {{at}}/orders\nAccept: */*\n\n{}\n### File\nPUT /x\n\n< ./x.json";
    std::fs::write(folder.path().join("shop.http"), text).expect("written");
    let reader = Arc::new(InThisProgram::default());
    let area = area_with(reader.clone(), folder.path());
    Desk {
        folder,
        reader,
        area,
    }
}

async fn asked<M: Method>(area: &ApisArea, who: &str, params: Value) -> Result<Value, Said>
where
    ApisArea: Handle<M>,
{
    ask::<M>(area, &owner(person(who, "acme")), params).await
}

fn code(said: Result<Value, Said>) -> &'static str {
    let (happened, code, _) = said.expect_err("refused");
    assert_eq!(happened, Happened::Nothing);
    code
}

fn with_id(chat: &str, id: &Value) -> Value {
    json!({ "sessionId": chat, "id": id })
}

#[tokio::test]
async fn spec_apitest_004_person_in_a_project() {
    let desk = desk();
    let list = json!({ "sessionId": HERS });
    let found = asked::<ApiRequestsList>(&desk.area, "ada", list.clone()).await;
    let found = found.expect("found");
    assert_eq!(found["hasMore"], false);
    let items = found["items"].as_array().expect("items");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["name"], "New order");
    assert_eq!(items[0]["file"], "shop.http");
    assert_eq!(items[0]["address"], "localhost:3000/orders");
    let one = asked::<ApiRequestsGet>(&desk.area, "ada", with_id(HERS, &items[0]["id"])).await;
    assert_eq!(
        one.expect("text"),
        json!({
            "method": "POST",
            "address": "localhost:3000/orders",
            "headers": "Accept: */*",
            "body": "{}",
            "mark": items[0]["mark"],
        })
    );
    let one = asked::<ApiRequestsGet>(&desk.area, "ada", with_id(HERS, &items[1]["id"])).await;
    assert_eq!(one.expect("text")["bodyFile"], "./x.json");
    std::fs::remove_file(desk.folder.path().join("shop.http")).expect("removed");
    let gone = asked::<ApiRequestsGet>(&desk.area, "ada", with_id(HERS, &items[0]["id"])).await;
    assert_eq!(code(gone), "api_request_gone");
}

async fn is_refused(who: &str, chat: &str, wanted: &str) {
    let desk = desk();
    let list = json!({ "sessionId": chat });
    let list = asked::<ApiRequestsList>(&desk.area, who, list).await;
    assert_eq!(code(list), wanted);
    let one = with_id(chat, &json!("0123456789abcdef"));
    let one = asked::<ApiRequestsGet>(&desk.area, who, one).await;
    assert_eq!(code(one), wanted);
    assert_eq!(desk.reader.0.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn spec_apitest_004_visitor_refused() {
    is_refused("ben", HERS, "session_not_found").await;
    is_refused("ada", HIS, "session_not_found").await;
    is_refused("ada", "nothing", "invalid_request").await;
}

#[tokio::test]
async fn spec_apitest_004_elsewhere_refused() {
    is_refused("ada", AWAY, "session_works_elsewhere").await;
}

fn contract(file: &str) -> Value {
    let at = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../protocol/product/areas/apis")
        .join(file);
    serde_json::from_slice(&std::fs::read(at).expect("read")).expect("json")
}

#[test]
fn spec_apitest_004_plugin_refused() {
    let names = contract("names.json");
    let methods = names["methods"].as_object().expect("methods");
    assert_eq!(methods.len(), 2);
    for (name, method) in methods {
        assert_eq!(method["right"], Value::Null, "{name}");
        assert_eq!(method["permission"], "terminals.manage", "{name}");
    }
}

#[test]
fn the_contract_holds_what_the_reader_gives() {
    let schema = contract("schema.json");
    for (at, wanted) in [
        (
            "ApiRequestsListResult/properties/items/maxItems",
            MOST_REQUESTS,
        ),
        ("ApiRequest/properties/file/maxLength", MAX_FILE_CHARS),
        ("ApiRequest/properties/method/maxLength", MAX_METHOD_CHARS),
        (
            "ApiRequest/properties/address/maxLength",
            2 * MAX_SHOWN_CHARS,
        ),
        ("ApiRequest/properties/name/maxLength", 2 * MAX_SHOWN_CHARS),
        (
            "ApiRequestsGetResult/properties/method/maxLength",
            MAX_METHOD_CHARS,
        ),
        (
            "ApiRequestsGetResult/properties/address/maxLength",
            MAX_TEXT_BYTES,
        ),
        (
            "ApiRequestsGetResult/properties/headers/maxLength",
            MAX_TEXT_BYTES,
        ),
        (
            "ApiRequestsGetResult/properties/body/maxLength",
            MAX_TEXT_BYTES,
        ),
        (
            "ApiRequestsGetResult/properties/bodyFile/maxLength",
            MAX_FILE_CHARS,
        ),
    ] {
        let found = schema["$defs"].pointer(&format!("/{at}"));
        assert_eq!(found, Some(&json!(wanted)), "{at}");
    }
}

#[cfg(unix)]
mod programs {
    use super::*;
    use nessa_gateway_apis::infrastructure::LIMITS;
    use nessa_gateway_readers::infrastructure::{Limits, ProgramReader};
    use std::time::Duration;

    const NONE: &str = r#"{"answer":"found","requests":[],"hasMore":false}"#;

    fn running(script: &str, limits: Limits, folder: &Path) -> Arc<ApisArea> {
        let arguments = vec!["-c".into(), script.into()];
        let reader = ProgramReader::new("/bin/sh".into(), arguments, limits);
        area_with(Arc::new(reader), folder)
    }

    async fn list(area: &ApisArea) -> Result<Value, Said> {
        asked::<ApiRequestsList>(area, "ada", json!({ "sessionId": HERS })).await
    }

    async fn is_ended(script: &str, limits: Limits) {
        let folder = tempfile::tempdir().expect("folder");
        let flag = folder.path().join("ran").display().to_string();
        let script =
            format!("[ -e {flag} ] && {{ printf '%s' '{NONE}'; exit; }}; touch {flag}; {script}");
        let area = running(&script, limits, folder.path());
        assert_eq!(
            code(list(&area).await),
            "api_requests_not_answered",
            "{script}"
        );
        let next = list(&area).await.expect("the next one works");
        assert_eq!(next, json!({ "items": [], "hasMore": false }));
    }

    #[tokio::test]
    async fn spec_apitest_003_late() {
        let most = Duration::from_millis(500);
        is_ended("sleep 60", Limits { most, ..LIMITS }).await;
    }

    #[tokio::test]
    async fn spec_apitest_003_crash() {
        is_ended("kill -SEGV $$", LIMITS).await;
    }

    #[tokio::test]
    async fn spec_apitest_003_flood() {
        is_ended("head -c 3000000 /dev/zero", LIMITS).await;
    }

    #[tokio::test]
    async fn spec_apitest_003_nonsense() {
        is_ended("echo hello", LIMITS).await;
        let refused = r#"printf '{"answer":"refused","refusal":"not_understood"}'"#;
        is_ended(refused, LIMITS).await;
    }

    #[tokio::test]
    async fn spec_apitest_003_too_many_at_once() {
        let folder = tempfile::tempdir().expect("folder");
        let go = folder.path().join("go");
        let script = format!(
            "while [ ! -e {} ]; do sleep 0.05; done; printf '%s' '{NONE}'",
            go.display()
        );
        let area = running(&script, LIMITS, folder.path());
        let several: Vec<_> = (0..6)
            .map(|_| {
                let area = area.clone();
                tokio::spawn(async move { list(&area).await })
            })
            .collect();
        tokio::time::sleep(Duration::from_millis(300)).await;
        std::fs::write(&go, "").expect("written");
        let mut busy = 0;
        for one in several {
            if let Err((_, code, _)) = one.await.expect("whole") {
                assert_eq!(code, "api_requests_busy");
                busy += 1;
            }
        }
        assert_eq!(busy, 1);
    }
}
