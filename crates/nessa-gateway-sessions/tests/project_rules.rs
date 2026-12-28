use std::sync::Arc;

use nessa_contract_sessions::methods::{ProjectsChangeRule, ProjectsListRules};
use nessa_gateway_frame::Refused;
use nessa_gateway_sessions::stand_ins::{BookFault, KeptProjectRules};
use nessa_gateway_sessions::{NoConversations, ProjectRulesArea};
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::SharedRefusal;
use serde_json::{json, Value};

#[path = "support/calling.rs"]
mod calling;

use calling::{because, call, caller, invalid, unknown, Told};

struct Setup {
    area: ProjectRulesArea,
    kept: Arc<KeptProjectRules>,
}

fn setup() -> Setup {
    let kept = Arc::new(KeptProjectRules::default());
    Setup {
        area: ProjectRulesArea {
            rules: kept.clone(),
        },
        kept,
    }
}

fn with_default(mut params: Value) -> Value {
    if params.get("projectId").is_none() {
        params["projectId"] = json!("default");
    }
    params
}

async fn change(setup: &Setup, params: Value) -> Told {
    call::<ProjectsChangeRule>(&setup.area, &caller("person"), with_default(params)).await
}

async fn read(setup: &Setup, params: Value) -> Told {
    call::<ProjectsListRules>(&setup.area, &caller("person"), with_default(params)).await
}

async fn a_rule(setup: &Setup) -> String {
    let told = change(setup, json!({ "action": "confirm", "text": "Keep order" })).await;
    let told = told.unwrap();
    assert_eq!(told["projectId"], "default");
    assert_eq!(told["truncated"], false);
    assert_eq!(told["rule"]["state"], "confirmed");
    told["rule"]["ruleId"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn spec_sessarea_028_each_action_is_made() {
    let setup = setup();
    let rule = a_rule(&setup).await;
    let edit = json!({ "action": "edit", "ruleId": rule, "ifRevision": 1, "text": "Keep it" });
    let edited = change(&setup, edit).await.unwrap();
    assert_eq!(edited["rule"]["text"], "Keep it");
    assert_eq!(edited["rule"]["revision"], 2);
    let retire = json!({ "action": "retire", "ruleId": rule, "ifRevision": 2 });
    let retired = change(&setup, retire).await.unwrap();
    assert_eq!(retired["rule"]["state"], "retired");
    let decline = json!({ "action": "decline", "text": "Colours" });
    let declined = change(&setup, decline).await.unwrap();
    assert_eq!(declined["rule"]["state"], "declined");

    for action in ["reject", "confirm"] {
        let source = json!({ "kind": "decision_ask", "label": "A decision", "assumption": 2 });
        let propose = json!({ "action": "propose", "text": "Ask first", "source": source });
        let made = change(&setup, propose).await.unwrap();
        assert_eq!(made["proposal"]["source"], source);
        let answer = json!({ "action": action, "proposalId": made["proposal"]["proposalId"] });
        let told = change(&setup, answer).await.unwrap();
        assert_eq!(
            told["proposal"]["proposalId"],
            made["proposal"]["proposalId"]
        );
        assert_eq!(told["rule"].is_object(), action == "confirm");
    }
    let source = json!({ "kind": "rule_question", "label": "A guess", "askId": "a".repeat(32) });
    let question = json!({ "action": "ask_question", "text": "Keep order", "source": source });
    let not_allowed = because(Code::RuleQuestionNotAllowed);
    assert_eq!(change(&setup, question.clone()).await, not_allowed);
    let by = setup.kept.changed_by().remove(0);
    setup.kept.put_guess(&by, &"a".repeat(32));
    let asked = change(&setup, question).await.unwrap();
    assert_eq!(asked["askId"].as_str().unwrap().len(), 32);
}

#[tokio::test]
async fn spec_sessarea_028_a_read_tells_only_what_was_asked_for() {
    let setup = setup();
    let first = a_rule(&setup).await;
    let second = a_rule(&setup).await;
    let retire = json!({ "action": "retire", "ruleId": first, "ifRevision": 1 });
    change(&setup, retire).await.unwrap();

    let active = read(&setup, json!({})).await.unwrap();
    assert_eq!(active["projectId"], "default");
    assert_eq!(active["truncated"], false);
    let rules = active["items"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["ruleId"], second);
    let whole = read(&setup, json!({ "includeInactive": true })).await;
    assert_eq!(whole.unwrap()["items"].as_array().unwrap().len(), 2);
    let one = json!({ "ruleId": first, "includeInactive": true, "includeHistory": true });
    let one = read(&setup, one).await.unwrap();
    assert_eq!(one["items"].as_array().unwrap().len(), 1);
    assert_eq!(one["items"][0]["history"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn spec_sessarea_026_a_rule_that_cannot_be_is_refused() {
    let setup = setup();
    let rule = a_rule(&setup).await;
    let too_far = json!({ "kind": "manual", "label": "By hand", "assumption": 256 });
    for (params, told) in [
        (
            json!({ "action": "confirm", "text": "Any", "source": too_far }),
            invalid(),
        ),
        (
            json!({ "action": "confirm" }),
            because(Code::InvalidRequest),
        ),
        (
            json!({ "action": "edit", "ruleId": rule, "ifRevision": 4, "text": "Any" }),
            because(Code::RevisionMoved),
        ),
        (
            json!({ "action": "reject", "proposalId": "proposal_none" }),
            because(Code::RuleNotFound),
        ),
        (
            json!({ "projectId": "ch_bbbbbbbbbb", "action": "confirm", "text": "Any" }),
            because(Code::ProjectNotFound),
        ),
    ] {
        assert_eq!(change(&setup, params.clone()).await, told, "{params}");
    }
    assert_eq!(setup.kept.changed_by().len(), 1);
    assert_eq!(
        read(&setup, json!({ "projectId": "ch_bbbbbbbbbb" })).await,
        because(Code::ProjectNotFound)
    );
}

#[tokio::test]
async fn spec_sessarea_026_a_lost_rule_answer_is_unknown() {
    for (fault, happened) in [(BookFault::Breaks, 0), (BookFault::LosesTheAnswer, 1)] {
        let setup = setup();
        setup.kept.next(fault);
        let told = change(&setup, json!({ "action": "confirm", "text": "Any" })).await;
        assert_eq!(told, unknown(Code::Busy));
        assert_eq!(setup.kept.changed_by().len(), happened);
        setup.kept.next(fault);
        assert_eq!(read(&setup, json!({})).await, because(Code::Busy));
    }
}

#[tokio::test]
async fn spec_sessarea_026_a_change_too_large_to_tell_may_have_happened() {
    let setup = setup();
    let text = "a".repeat(nessa_protocol::protocol::MAX_PAYLOAD_BYTES as usize);
    let told = change(&setup, json!({ "action": "confirm", "text": text })).await;
    assert_eq!(told, Err(Refused::UnknownShared(SharedRefusal::TooLarge)));
    assert_eq!(setup.kept.changed_by().len(), 1);
}

#[tokio::test]
async fn spec_sessarea_026_a_rule_change_names_the_person_and_the_request() {
    let setup = setup();
    a_rule(&setup).await;
    let caller = caller("person");
    let by = &setup.kept.changed_by()[0];
    assert_eq!(&by.principal_id, caller.principal());
    assert_eq!(&by.organization_id, caller.organization());
    assert_eq!(by.surface_id, caller.credential().as_str());
    assert_eq!(by.action_id, caller.frame());
    assert!(by.person.is_none());
}

#[tokio::test]
async fn spec_sessarea_012_no_project_rules() {
    let setup = Setup {
        area: ProjectRulesArea {
            rules: Arc::new(NoConversations),
        },
        ..setup()
    };
    let changed = change(&setup, json!({ "action": "confirm", "text": "Any" })).await;
    for told in [changed, read(&setup, json!({})).await] {
        assert_eq!(told, because(Code::NotSupported));
    }
}

#[test]
fn the_area_answers_its_two_methods() {
    let routes = setup().area.routes();
    assert!(routes.answers("projects.listRules"));
    assert!(routes.answers("projects.changeRule"));
}
