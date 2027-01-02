use super::*;
use serde_json::{json, Value};
use std::path::Path;

const WHOLE: &str = include_str!("../fixtures/investigation.json");

fn given(value: Value) -> Given {
    serde_json::from_value(value).unwrap()
}

fn started() -> Investigation {
    Investigation::asked("Why?".into())
}

fn claim(id: &str, because_of: &[&str]) -> Value {
    json!({
        "id": id,
        "say": "It fails.",
        "becauseOf": because_of,
        "evidence": [{"kind": "said", "text": "counted"}],
    })
}

fn refusal(before: Investigation, update: Value) -> Option<(&'static str, String)> {
    before
        .with(given(update), None)
        .err()
        .map(|broken| (broken.code, broken.at))
}

#[test]
fn spec_investigate_001_every_rule_is_refused_by_name() {
    let evidence = |evidence: Value| json!({"claims": [{"id": "a", "say": "It fails.", "evidence": [evidence]}]});
    let long = |most: usize| "x".repeat(most + 1);
    let many: Vec<Value> = (0..=MAX_CLAIMS)
        .map(|at| claim(&format!("c{at}"), &[]))
        .collect();
    let cells = vec![json!({"went": "ok", "label": "a"}); MAX_CELLS + 1];
    let cases = [
        (json!({"question": " "}), "empty_text", "question"),
        (json!({"question": "a\nb"}), "one_line_only", "question"),
        (json!({"now": long(MAX_LINE)}), "text_too_long", "now"),
        (
            json!({"summary": long(MAX_TEXT)}),
            "text_too_long",
            "summary",
        ),
        (json!({"since": long(MAX_LABEL)}), "text_too_long", "since"),
        (json!({"claims": many}), "too_many", "claims"),
        (
            json!({"claims": [claim("a", &[]), claim("a", &[])]}),
            "claim_twice",
            "claims.a",
        ),
        (
            json!({"claims": [claim("a", &["b"])]}),
            "unknown_claim",
            "claims.a.becauseOf.b",
        ),
        (
            json!({"claims": [claim("a", &["b", "b"]), claim("b", &[])]}),
            "claim_twice",
            "claims.a.becauseOf.b",
        ),
        (
            json!({"claims": [claim("a", &["a"])]}),
            "claim_causes_itself",
            "claims.a.becauseOf",
        ),
        (
            json!({"claims": [claim("a", &["b"]), claim("b", &["a"])]}),
            "claim_causes_itself",
            "claims.a.becauseOf",
        ),
        (
            json!({"claims": [{"id": "a", "say": "It fails.", "evidence": []}]}),
            "evidence_needed",
            "claims.a.evidence",
        ),
        (
            json!({"dropClaims": ["a"]}),
            "unknown_claim",
            "dropClaims.a",
        ),
        (
            evidence(json!({"kind": "absent", "text": "a"})),
            "path_needed",
            "claims.a.evidence.0.path",
        ),
        (
            evidence(json!({"kind": "quote", "text": "a\nb"})),
            "one_line_only",
            "claims.a.evidence.0.text",
        ),
        (
            evidence(json!({"kind": "said", "text": "a", "path": "b"})),
            "path_only_for_quotes",
            "claims.a.evidence.0.path",
        ),
        (
            evidence(json!({"kind": "quote", "text": long(MAX_QUOTE)})),
            "text_too_long",
            "claims.a.evidence.0.text",
        ),
        (
            evidence(json!({"kind": "said", "text": "a", "url": "javascript:alert(1)"})),
            "web_links_only",
            "claims.a.evidence.0.url",
        ),
        (
            evidence(json!({"kind": "said", "text": "a", "url": "https://a b"})),
            "web_links_only",
            "claims.a.evidence.0.url",
        ),
        (
            json!({"history": {"title": "a", "rows": []}}),
            "empty_list",
            "history.rows",
        ),
        (
            json!({"history": {"title": "a", "rows": [{"name": "a", "cells": cells}]}}),
            "too_many",
            "history.rows.0.cells",
        ),
        (
            json!({"ideas": [{"say": "a", "evidence": [{"kind": "said", "text": ""}]}]}),
            "empty_text",
            "ideas.0.evidence.0.text",
        ),
        (
            json!({"ruledOut": [{"say": "a", "why": ""}]}),
            "empty_text",
            "ruledOut.0.why",
        ),
        (
            json!({"secondLook": {"corrections": [{"before": "a", "why": "b", "claim": "z"}]}}),
            "unknown_claim",
            "secondLook.corrections.0.claim",
        ),
        (json!({"state": "found"}), "answer_needed", "answer"),
        (json!({"answer": "It."}), "answer_too_soon", "answer"),
        (
            json!({"state": "not_found", "answer": "It."}),
            "answer_too_soon",
            "answer",
        ),
        (
            json!({"state": "likely", "answer": "It."}),
            "claim_needed",
            "claims",
        ),
        (
            json!({"state": "likely", "now": "a"}),
            "now_only_while_looking",
            "now",
        ),
        (
            json!({
                "state": "found",
                "answer": "It.",
                "claims": [claim("a", &[])],
                "tried": {"say": "It still fails.", "held": false},
            }),
            "tried_and_did_not_hold",
            "state",
        ),
    ];
    let wrong: Vec<String> = cases
        .into_iter()
        .filter_map(|(update, code, at)| {
            let told = refusal(started(), update.clone());
            (told != Some((code, at.to_owned()))).then(|| format!("{update}: {told:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn what_is_kept_is_read_back_as_it_was() {
    let read = Investigation::read(WHOLE.as_bytes()).unwrap();
    let whole: Value = serde_json::from_str(WHOLE).unwrap();
    assert_eq!(serde_json::to_value(&read).unwrap(), whole);
    assert_eq!(read.clone().with(Given::default(), None), Ok(read));
    let other = WHOLE.replace("investigation/1", "investigation/2");
    assert_eq!(Investigation::read(other.as_bytes()), None);
}

#[test]
fn spec_investigate_002_an_agent_cannot_mark_its_own_evidence() {
    let told = serde_json::from_value::<Given>(json!({"claims": [{
        "id": "a",
        "say": "It fails.",
        "evidence": [{"kind": "quote", "text": "a", "path": "b", "lookedUp": {"lines": 1}}],
    }]}));
    assert!(told.is_err());
    assert!(serde_json::from_value::<Given>(json!({"format": INVESTIGATION_FORMAT})).is_err());
}

#[test]
fn spec_investigate_003_an_update_keeps_the_rest() {
    let before = Investigation::read(WHOLE.as_bytes()).unwrap();
    let after = before
        .clone()
        .with(given(json!({"looseEnds": []})), None)
        .unwrap();
    assert_eq!(
        after,
        Investigation {
            loose_ends: Vec::new(),
            ..before.clone()
        }
    );
    let changed = before
        .clone()
        .with(
            given(json!({"claims": [
                claim("c2", &[]),
                {"id": "c1", "tie": "tested", "tieNote": before.claims[0].tie_note},
            ]})),
            None,
        )
        .unwrap();
    assert_eq!(changed.claims[0], before.claims[0]);
    assert_eq!(changed.claims[1].say, "It fails.");
}

#[test]
fn evidence_given_again_is_looked_up_again() {
    let before = Investigation::read(WHOLE.as_bytes()).unwrap();
    let again = |path: &str, text: &str| {
        let update = json!({"claims": [{
            "id": "c1",
            "say": "All of them fail.",
            "tie": "tested",
            "evidence": [{"kind": "quote", "text": text, "path": path}],
        }]});
        let folder = Path::new("/work");
        let after = before.clone().with(given(update), Some(folder)).unwrap();
        let mut one = after.claims[0].evidence[0].clone();
        assert!(one.is_waiting(), "{path}");
        one.keep_what_was_found().then_some(one.looked_up).flatten()
    };
    for path in ["logs/run.log", "./logs/run.log", "/work/logs/run.log"] {
        let kept = again(path, "missing ownBranches");
        assert_eq!(kept, before.claims[0].evidence[0].looked_up);
    }
    assert_eq!(again("logs/other.log", "missing ownBranches"), None);
    assert_eq!(again("logs/run.log", "missing"), None);
}

#[test]
fn spec_investigate_003_what_was_tried_goes_with_what_was_said() {
    let before = Investigation::read(WHOLE.as_bytes()).unwrap();
    let looked = |after: &Investigation| (after.tried.is_some(), after.second_look.is_some());
    assert_eq!(looked(&before), (true, true));
    let after = |update: Value| before.clone().with(given(update), None).unwrap();
    let tied = json!({"id": "c1", "tie": "tested"});
    let changed = after(json!({"claims": [claim("c2", &[]), tied]}));
    assert_eq!(looked(&changed), (false, false));
    let given_again = after(json!({
        "claims": [claim("c2", &[]), tied],
        "tried": {"say": "It passes now.", "held": true},
    }));
    assert_eq!(looked(&given_again), (true, false));
    let mut same: Value = serde_json::to_value(&before.claims[0]).unwrap();
    same["evidence"] = json!([{"kind": "said", "text": "I think so"}]);
    assert_eq!(looked(&after(json!({"claims": [same]}))), (false, false));
    let trying = started()
        .with(
            given(json!({"tried": {"say": "It still fails.", "held": false}})),
            None,
        )
        .and_then(|trying| trying.with(given(json!({"now": "the code"})), None))
        .unwrap();
    assert_eq!(looked(&trying), (true, false));
    let improved = after(json!({"improve": [], "ideas": []}));
    assert_eq!(looked(&improved), (true, true));
}

#[test]
fn what_the_window_reads_as_blank_is_refused() {
    assert_eq!(
        refusal(started(), json!({"question": "\u{feff} "})),
        Some(("empty_text", "question".into()))
    );
    let link = json!({"history": {"title": "a", "rows": [{"name": "a", "cells": [
        {"went": "ok", "label": "a", "url": "https://a\u{feff}b"},
    ]}]}});
    assert_eq!(
        refusal(started(), link),
        Some(("web_links_only", "history.rows.0.cells.0.url".into()))
    );
}

#[test]
fn a_new_answer_has_not_been_tried_or_looked_at_again() {
    let before = Investigation::read(WHOLE.as_bytes()).unwrap();
    let same = before.answer.clone().unwrap();
    let kept = before
        .clone()
        .with(given(json!({"answer": same})), None)
        .unwrap();
    assert_eq!(kept, before);
    let other = before
        .clone()
        .with(given(json!({"answer": "Something else"})), None)
        .unwrap();
    assert_eq!((other.tried, other.second_look), (None, None));
    assert_eq!((other.summary, other.next), (None, None));
    let looking = before
        .with(given(json!({"state": "looking", "now": "the code"})), None)
        .unwrap();
    assert_eq!((looking.answer, looking.tried), (None, None));
    assert_eq!((looking.summary, looking.next), (None, None));
}

#[test]
fn spec_investigate_010_a_correction_changes_only_what_it_names() {
    let before = Investigation::read(WHOLE.as_bytes()).unwrap();
    let at = before
        .claims
        .iter()
        .position(|claim| claim.tie_note.is_some() && !claim.evidence.is_empty())
        .unwrap();
    let id = before.claims[at].id.clone();
    let after = |mut update: Value| {
        update["id"] = json!(id);
        let update = given(json!({"claims": [update]}));
        before.clone().with(update, None).unwrap()
    };
    let tie = serde_json::to_value(before.claims[at].tie).unwrap();
    let reworded = after(json!({"say": "It was 05:10.", "tie": tie}));
    let mut expected = before.clone();
    expected.claims[at].say = "It was 05:10.".into();
    expected.claims[at].tie_note = None;
    (expected.tried, expected.second_look) = (None, None);
    assert_eq!(reworded, expected);
    assert!(reworded.evidence().all(|(_, one)| !one.is_waiting()));
    assert_eq!(after(json!({})), before);

    let apart = &after(json!({"becauseOf": []})).claims[at];
    assert_eq!((apart.tie, &apart.tie_note), (None, &None));
    assert_eq!(apart.evidence, before.claims[at].evidence);
    let noted = &after(json!({"tieNote": "the same minute"})).claims[at];
    assert_eq!(noted.tie, before.claims[at].tie);
    let bare = &after(json!({"tie": tie})).claims[at];
    assert_eq!((bare.tie, &bare.tie_note), (before.claims[at].tie, &None));
    let proved = after(json!({"evidence": [{"kind": "said", "text": "counted"}]}));
    assert_eq!(proved.claims[at].evidence.len(), 1);
}

#[test]
fn spec_investigate_010_a_changed_link_says_again_how_it_is_known() {
    let mut first = claim("a", &["b", "c"]);
    first["tie"] = json!("guess");
    let claims = json!({"claims": [first, claim("b", &[]), claim("c", &[]), claim("d", &[])],
        "tried": {"say": "It still fails.", "held": false}});
    let before = started().with(given(claims), None).unwrap();
    let a = |update: Value| {
        let mut update = update;
        update["id"] = json!("a");
        json!({"claims": [update]})
    };
    for update in [
        json!({"becauseOf": ["d"]}),
        json!({"becauseOf": ["b", "c", "d"]}),
        json!({"say": "It is slow."}),
        json!({"becauseOf": ["d"], "tieNote": "the same minute"}),
    ] {
        let told = refusal(before.clone(), a(update));
        assert_eq!(told, Some(("tie_needed", "claims.a.tie".into())));
    }
    let cause = json!({"id": "b", "say": "The disk is full."});
    let new_b =
        json!({"id": "b", "say": "The disk is full.", "evidence": claim("b", &[])["evidence"]});
    for update in [
        json!({"claims": [cause]}),
        json!({"dropClaims": ["b"], "claims": [new_b]}),
    ] {
        let told = refusal(before.clone(), update);
        assert_eq!(told, Some(("tie_needed", "claims.a.tie".into())));
    }
    assert_eq!(
        refusal(before.clone(), json!({"dropClaims": ["b"]})),
        Some(("unknown_claim", "claims.a.becauseOf.b".into()))
    );
    let both = given(json!({"claims": [cause, {"id": "a", "tie": "tested"}]}));
    let both = before.clone().with(both, None).unwrap();
    assert_eq!(both.claims[0].tie, Some(Tie::Tested));
    let after = |update: Value| before.clone().with(given(a(update)), None).unwrap();
    let turned = after(json!({"becauseOf": ["c", "b"]}));
    assert_eq!(turned.claims[0].tie, Some(Tie::Guess));
    assert!(turned.tried.is_some());
    let b = json!({"claims": [{"id": "b", "becauseOf": ["d"], "tieNote": "the same minute"}]});
    let noted = before.clone().with(given(b), None).unwrap();
    assert_eq!(noted.claims[1].tie_note.as_deref(), Some("the same minute"));
    let reworded = json!({"claims": [{"id": "d", "say": "The disk is full."}]});
    assert_eq!(
        refusal(noted, reworded),
        Some(("tie_needed", "claims.b.tie".into()))
    );
    let read = after(json!({"becauseOf": ["d"], "tie": "read"}));
    assert_eq!(read.claims[0].tie, Some(Tie::Read));
}

#[test]
fn spec_investigate_010_a_new_claim_says_something_and_has_evidence() {
    assert_eq!(
        refusal(started(), json!({"claims": [{"id": "a"}]})),
        Some(("say_needed", "claims.a.say".into()))
    );
    assert_eq!(
        refusal(
            started(),
            json!({"claims": [{"id": "a", "say": "It fails."}]})
        ),
        Some(("evidence_needed", "claims.a.evidence".into()))
    );
}

#[test]
fn spec_investigate_010_what_was_wrong_can_be_taken_back() {
    let before = Investigation::read(WHOLE.as_bytes()).unwrap();
    let after = before
        .clone()
        .with(given(json!({"clear": Part::ALL})), None)
        .unwrap();
    assert_eq!(
        after,
        Investigation {
            now: None,
            summary: None,
            since: None,
            history: None,
            next: None,
            tried: None,
            second_look: None,
            ..before.clone()
        }
    );
    let looking = started()
        .with(given(json!({"now": "the logs"})), None)
        .and_then(|looking| looking.with(given(json!({"clear": ["now"]})), None));
    assert_eq!(looking.unwrap().now, None);
    let replaced = before
        .with(given(json!({"clear": ["since"], "since": "05:10"})), None)
        .unwrap();
    assert_eq!(replaced.since.as_deref(), Some("05:10"));
}
