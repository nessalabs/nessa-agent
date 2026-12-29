use super::*;
use nessa_changes::domain::GuideRefusal;

fn asked(more: Value) -> Value {
    let mut asked = json!({"owner": "Nessalabs", "repository": "nessa-agent", "number": 8});
    for (key, value) in more.as_object().unwrap() {
        asked[key] = value.clone();
    }
    asked
}

#[test]
fn spec_ghpage_007_reading_takes_a_pull_request_and_a_place_in_its_files() {
    let read = ReadChanges::parse(asked(json!({}))).unwrap();
    assert_eq!((read.after, read.patches), (0, false));
    assert_eq!(
        read.pull().path().unwrap(),
        "repos/Nessalabs/nessa-agent/pulls/8"
    );
    let read = ReadChanges::parse(asked(json!({"after": 30, "patches": true}))).unwrap();
    assert_eq!((read.after, read.patches), (30, true));
    for wrong in [
        json!({"number": 0}),
        json!({"owner": "a/b"}),
        json!({"after": 0}),
        json!({"after": 3001}),
        json!({"path": "a.rs"}),
    ] {
        assert!(ReadChanges::parse(asked(wrong.clone())).is_err(), "{wrong}");
    }
}

#[test]
fn spec_ghpage_008_a_guide_outside_its_shape_never_reaches_github() {
    for wrong in [
        json!({"version": "a"}),
        json!({"version": "a", "guide": {}}),
        json!({"version": "a", "guide": "words"}),
    ] {
        assert!(SetGuide::parse(asked(wrong.clone())).is_err(), "{wrong}");
    }
}

#[test]
fn spec_ghpage_008_a_guide_for_older_commits_is_told_the_version_to_write_for() {
    let current = PullName::new("a/b", 1).version("head", "main");
    let refusal = refused(Unset::from(ChangesError::Guide(GuideRefusal::Stale {
        current: current.clone(),
    })));
    assert_eq!(refusal["isError"], true);
    assert_eq!(refusal["structuredContent"]["error"], "revision_moved");
    assert_eq!(
        refusal["structuredContent"]["currentVersion"],
        current.as_str()
    );
}

#[test]
fn spec_ghpage_008_a_pull_request_listed_only_in_part_takes_no_guide() {
    let refusal = refused(Unset::TooLarge);
    assert_eq!(refusal["isError"], true);
    assert!(refusal.to_string().contains("github_pull_too_large"));
}
