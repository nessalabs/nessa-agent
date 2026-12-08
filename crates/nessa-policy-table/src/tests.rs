use super::*;

const TOY: &str = r#"
// a comment; with "quotes" and @id("not.a.policy")
@id("alice.reads")
permit (principal, action, resource)
when { principal == "alice" }
unless { principal == "mallory;" };

@id("bob.refused")
forbid (principal, action, resource)
when { principal == "bob" };
"#;

struct Toy(Vec<(Effect, Vec<(ConditionKind, String)>)>);

fn build(src: &str) -> Result<Toy, String> {
    let found = policies(src);
    if !found.iter().any(|policy| policy.effect == Effect::Forbid) {
        return Err("the toy schema wants a forbid".to_owned());
    }
    Ok(Toy(found
        .iter()
        .map(|policy| {
            let conditions = policy
                .conditions
                .iter()
                .map(|condition| {
                    let body = &src[condition.body.clone()];
                    let name = body.split('"').nth(1).unwrap_or_default().to_owned();
                    (condition.kind, name)
                })
                .collect();
            (policy.effect, conditions)
        })
        .collect()))
}

fn decide(toy: &Toy, row: &Row<&str>) -> Decision {
    let applies = |conditions: &Vec<(ConditionKind, String)>| {
        conditions.iter().all(|(kind, name)| match kind {
            ConditionKind::When => name == row.request,
            ConditionKind::Unless => name != row.request,
        })
    };
    let matching: Vec<Effect> = toy
        .0
        .iter()
        .filter(|(_, conditions)| applies(conditions))
        .map(|(effect, _)| *effect)
        .collect();
    if matching.contains(&Effect::Permit) && !matching.contains(&Effect::Forbid) {
        Decision::Allow
    } else {
        Decision::Deny
    }
}

fn rows() -> Vec<Row<&'static str>> {
    vec![
        Row::new("alice", "alice", Decision::Allow),
        Row::new("bob", "bob", Decision::Deny),
        Row::new("carol", "carol", Decision::Deny),
    ]
}

#[test]
fn statements_split_at_top_level_semicolons_outside_strings_and_comments() {
    let found = policies(TOY);
    let ids: Vec<Option<&str>> = found.iter().map(|policy| policy.id.as_deref()).collect();
    assert_eq!(ids, [Some("alice.reads"), Some("bob.refused")]);
    assert_eq!(found[0].effect, Effect::Permit);
    assert_eq!(found[0].conditions.len(), 2);
    assert_eq!(found[0].conditions[1].kind, ConditionKind::Unless);
    assert!(TOY[found[0].span.clone()].ends_with(r#""mallory;" };"#));
    assert_eq!(&TOY[found[1].effect_span.clone()], "forbid");
}

#[test]
fn every_named_policy_gets_drop_flip_and_condition_mutants() {
    let changes: Vec<String> = mutants(TOY).iter().map(ToString::to_string).collect();
    assert_eq!(
        changes,
        [
            "alice.reads dropped",
            "alice.reads flipped",
            "alice.reads without condition 0",
            "alice.reads without condition 1",
            "bob.refused dropped",
            "bob.refused flipped",
            "bob.refused without condition 0",
        ]
    );
    let flipped = &mutants(TOY)[1].source;
    assert_eq!(policies(flipped)[0].effect, Effect::Forbid);
}

#[test]
fn a_survivor_is_reported() {
    let report = check(TOY, build, &rows(), decide);
    assert!(
        report.original_failures.is_empty(),
        "{:?}",
        report.original_failures
    );
    let survivors: Vec<String> = report.survivors().iter().map(ToString::to_string).collect();
    assert_eq!(survivors, ["alice.reads without condition 1"]);
    let result = std::panic::catch_unwind(|| report.assert_every_policy_caught(&INVALID));
    assert!(result.is_err());
}

#[test]
fn a_declared_equivalent_passes_only_while_it_survives() {
    let report = check(TOY, build, &rows(), decide);
    let unless = (
        "alice.reads",
        Change::ConditionDropped(1),
        "no principal is named mallory;",
    );
    report.assert_caught_but_equivalent(&INVALID, std::slice::from_ref(&unless));
    let refused = |extra: (&str, Change, &str)| {
        std::panic::catch_unwind(|| {
            report.assert_caught_but_equivalent(&INVALID, &[unless.clone(), extra])
        })
        .is_err()
    };
    assert!(refused(("alice.reads", Change::Dropped, "caught")));
    assert!(refused(("carol.reads", Change::Dropped, "no such policy")));
    assert!(refused(("bob.refused", Change::Dropped, "did not build")));
    assert!(refused(unless.clone()));
    let unreasoned = ("alice.reads", Change::ConditionDropped(1), " ");
    assert!(std::panic::catch_unwind(|| {
        report.assert_caught_but_equivalent(&INVALID, std::slice::from_ref(&unreasoned))
    })
    .is_err());
    assert!(
        std::panic::catch_unwind(|| report.assert_caught_but_equivalent(&INVALID, &[])).is_err()
    );
}

#[test]
fn a_repeated_id_is_reported() {
    let src = format!("{TOY}\n@id(\"alice.reads\")\nforbid (principal, action, resource) when {{ principal == \"eve\" }};");
    let report = check(&src, build, &rows(), decide);
    assert_eq!(report.repeated, ["alice.reads"]);
    assert!(std::panic::catch_unwind(|| report.assert_every_policy_caught(&INVALID)).is_err());
}

const INVALID: [(&str, Change); 2] = [
    ("bob.refused", Change::Dropped),
    ("bob.refused", Change::Flipped),
];

#[test]
fn an_invalid_mutant_is_not_counted_as_caught() {
    let report = check(TOY, build, &rows(), decide);
    let invalid: Vec<String> = report.invalid().iter().map(ToString::to_string).collect();
    assert_eq!(invalid, ["bob.refused dropped", "bob.refused flipped"]);
    assert!(report.caught().iter().all(
        |mutant| mutant.policy != "bob.refused" || mutant.change == Change::ConditionDropped(0)
    ));
}

#[test]
fn a_missing_id_is_reported() {
    let src =
        format!("{TOY}\nforbid (principal, action, resource) when {{ principal == \"eve\" }};");
    let report = check(&src, build, &rows(), decide);
    assert_eq!(
        report.unnamed,
        ["forbid (principal, action, resource) when { principal == \"eve\" };"]
    );
    assert!(mutants(&src).iter().all(|mutant| !mutant.policy.is_empty()));
    let result = std::panic::catch_unwind(|| report.assert_every_policy_caught(&INVALID));
    assert!(result.is_err());
}

#[test]
fn a_row_the_original_fails_stops_the_run() {
    let mut table = rows();
    table.push(Row::new("mallory", "mallory;", Decision::Allow));
    let report = check(TOY, build, &table, decide);
    assert_eq!(report.original_failures.len(), 1);
    assert!(report.outcomes.is_empty());
}

#[test]
fn a_caught_table_passes() {
    let src = TOY.replace("\nunless { principal == \"mallory;\" }", "");
    let report = check(&src, build, &rows(), decide);
    assert!(report.survivors().is_empty());
    report.assert_every_policy_caught(&INVALID);
}

fn panic_text(result: std::thread::Result<()>) -> String {
    let payload = result.expect_err("the assertion fails");
    payload
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default()
}

#[test]
fn an_invalid_mutant_the_table_does_not_expect_fails_the_assertion() {
    let src = TOY.replace("\nunless { principal == \"mallory;\" }", "");
    let report = check(&src, build, &rows(), decide);
    let text = panic_text(std::panic::catch_unwind(|| {
        report.assert_every_policy_caught(&INVALID[..1]);
    }));
    assert_eq!(
        text,
        "did not build: bob.refused flipped: \"the toy schema wants a forbid\""
    );
    let text = panic_text(std::panic::catch_unwind(|| {
        report.assert_every_policy_caught(&[])
    }));
    assert_eq!(text.lines().count(), 2);
}

#[test]
fn an_expected_invalid_mutant_that_builds_fails_the_assertion() {
    let src = TOY.replace("\nunless { principal == \"mallory;\" }", "");
    let report = check(&src, build, &rows(), decide);
    let mut expected = INVALID.to_vec();
    expected.push(("alice.reads", Change::Dropped));
    let text = panic_text(std::panic::catch_unwind(|| {
        report.assert_every_policy_caught(&expected);
    }));
    assert_eq!(
        text,
        "expected not to build, but did or is no mutant: alice.reads Dropped"
    );
}

#[test]
fn an_id_with_escapes_reads_as_cedar_decodes_it() {
    let found = crate::policies("@id(\"a\\u{41}\\nb\\\"c\")\npermit(principal, action, resource);");
    assert_eq!(found[0].id.as_deref(), Some("aA\nb\"c"));
}

#[test]
fn a_scenario_with_rows_checks_each_row() {
    let rows = [
        Row::new("open", true, Decision::Allow),
        Row::new("shut", false, Decision::Deny),
    ];
    let decide = |_: &(), row: &Row<bool>| {
        if row.request {
            Decision::Allow
        } else {
            Decision::Deny
        }
    };
    assert_scenario(&(), &rows, "open", decide);
    assert_scenario(&(), &rows, "shut", decide);
}

#[test]
#[should_panic(expected = "no row for missing")]
fn a_scenario_with_no_rows_fails() {
    let rows = [Row::new("open", true, Decision::Allow)];
    assert_scenario(&(), &rows, "missing", |_: &(), _: &Row<bool>| {
        Decision::Allow
    });
}

#[test]
#[should_panic(expected = "open")]
fn a_row_deciding_otherwise_fails() {
    let rows = [Row::new("open", true, Decision::Allow)];
    assert_scenario(&(), &rows, "open", |_: &(), _: &Row<bool>| Decision::Deny);
}

const SETS: &str = r#"
@id("either")
permit (principal, action, resource)
when { principal.a || (principal.b && principal.c) || ["x", "y\"z", 3].contains(principal.d) };

@id("both")
permit (principal, action, resource)
when { principal.a &&
       principal.b }
unless { ["only"].contains(principal.e) };
"#;

#[test]
fn each_top_level_operand_and_each_string_member_is_a_mutant() {
    let found: Vec<(String, String)> = mutants(SETS)
        .into_iter()
        .filter(|mutant| {
            matches!(
                mutant.change,
                Change::OperandDropped(..) | Change::MemberDropped(..)
            )
        })
        .map(|mutant| {
            let changed = policies(&mutant.source)
                .into_iter()
                .find(|policy| policy.id.as_deref() == Some(mutant.policy.as_str()))
                .expect("the mutant keeps its policy");
            let body = changed
                .conditions
                .iter()
                .map(|condition| mutant.source[condition.body.clone()].trim().to_owned())
                .collect::<Vec<_>>()
                .join(" | ");
            (mutant.to_string(), body)
        })
        .collect();
    let expected = [
        (
            "either without `principal.a` in condition 0",
            r#"(principal.b && principal.c) || ["x", "y\"z", 3].contains(principal.d)"#,
        ),
        (
            "either without `(principal.b && principal.c)` in condition 0",
            r#"principal.a || ["x", "y\"z", 3].contains(principal.d)"#,
        ),
        (
            r#"either without `["x", "y\"z", 3].contains(principal.d)` in condition 0"#,
            "principal.a || (principal.b && principal.c)",
        ),
        (
            "either without \"x\" in condition 0",
            r#"principal.a || (principal.b && principal.c) || ["y\"z", 3].contains(principal.d)"#,
        ),
        (
            "either without \"y\\\"z\" in condition 0",
            r#"principal.a || (principal.b && principal.c) || ["x", 3].contains(principal.d)"#,
        ),
        (
            "both without `principal.a` in condition 0",
            "principal.b | [\"only\"].contains(principal.e)",
        ),
        (
            "both without `principal.b` in condition 0",
            "principal.a | [\"only\"].contains(principal.e)",
        ),
        (
            "both without \"only\" in condition 1",
            "principal.a &&\n       principal.b | [].contains(principal.e)",
        ),
    ];
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(name, body)| ((*name).to_owned(), (*body).to_owned()))
        .collect();
    assert_eq!(found, expected);
}
