use super::*;
use nessa_conversation::application::ExactVersion;

fn started(skills: &[&str]) -> SavedStart {
    let skills = skills.iter().map(|name| ExactVersion {
        name: (*name).into(),
        version: 1,
    });
    SavedStart {
        organization: "org".into(),
        person: "person".into(),
        agent: None,
        skills: skills.collect(),
    }
}

#[test]
fn spec_defs_014_a_name_that_is_not_the_chats_is_answered_with_those_that_are() {
    let start = started(&["review", "write"]);
    let told = answer(Err(not_among(Some(&start))));
    assert_eq!(told["isError"], true);
    let text: Value = serde_json::from_str(told["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text["skills"], json!(["review", "write"]));
    assert_eq!(not_among(None)["skills"], json!([]));
}

#[test]
fn spec_defs_014_the_answer_is_the_text_itself() {
    let told = answer(Ok(vec!["# Review\n".into(), "more".into()]));
    assert_eq!(told["isError"], false);
    assert_eq!(told["content"][0]["text"], "# Review\n");
    assert_eq!(told["content"][1]["text"], "more");
}
