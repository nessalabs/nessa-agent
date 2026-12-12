//! Ambiguous configuration identities fail before any selected value is trusted.
use super::verify_config;
use crate::application::agent_execution::agents::AgentError;
use serde_json::{json, Value};

#[test]
fn duplicate_policy_selectors_fail_in_every_order_before_value_checks() {
    for require_mode in [false, true] {
        for id in ["model", "mode"] {
            for duplicate in [
                json!("default"),
                json!("exact"),
                json!("bypassPermissions"),
                json!("other-model"),
                Value::Null,
            ] {
                for reversed in [false, true] {
                    let mut options = vec![
                        json!({"id":"model", "currentValue":"exact"}),
                        json!({"id":"mode", "currentValue":"default"}),
                        json!({"id":id, "currentValue":duplicate}),
                    ];
                    if reversed {
                        options.reverse();
                    }
                    assert_eq!(
                        verify_config(
                            &json!({"configOptions":options}),
                            "exact",
                            None,
                            require_mode.then_some("default")
                        ),
                        Err(AgentError::Protocol(
                            "duplicate model or mode config option".into()
                        )),
                        "{id}, require_mode={require_mode}, reversed={reversed}"
                    );
                }
            }
        }
    }
}

#[test]
fn unique_configuration_keeps_initial_and_configured_mode_requirements() {
    let model = json!({"id":"model", "currentValue":"exact"});
    assert_eq!(
        verify_config(
            &json!({"configOptions":[model.clone()]}),
            "exact",
            None,
            None
        ),
        Ok(())
    );
    assert!(verify_config(
        &json!({"configOptions":[model.clone()]}),
        "exact",
        None,
        Some("default")
    )
    .is_err());
    assert_eq!(
        verify_config(
            &json!({"configOptions":[model, {"id":"mode", "currentValue":"default"}]}),
            "exact",
            None,
            Some("default")
        ),
        Ok(())
    );
    assert!(verify_config(
        &json!({"configOptions":[
            {"id":"model", "currentValue":"exact"},
            {"id":"mode", "currentValue":"acceptEdits"}
        ]}),
        "exact",
        None,
        Some("auto")
    )
    .is_err());
}

#[test]
fn spec_hostrt_026_the_measured_accept_table_is_the_requested_id() {
    let table: Value = serde_json::from_str(include_str!("fixtures/model-accept-table.json"))
        .expect("the measured table parses");
    for row in table["rows"].as_array().expect("rows") {
        let requested = row["requested"].as_str().expect("requested");
        let reported = row["reported"].as_str().expect("reported");
        let wire = row["wire"].as_str().expect("wire");
        let answer = |current: &str| {
            json!({"configOptions":[
                {"id":"model","currentValue":current},
                {"id":"mode","currentValue":"default"},
            ]})
        };
        assert!(
            verify_config(&answer(reported), requested, None, Some("default")).is_ok(),
            "{row}"
        );
        if wire != requested {
            assert!(
                verify_config(&answer(wire), requested, None, Some("default")).is_err(),
                "an id the adapter was never measured to report is a fault: {row}"
            );
        }
    }
}

#[test]
fn spec_hostrt_026_a_model_reported_by_its_override_id_is_the_requested_one() {
    let answer = |current: Value| {
        json!({"configOptions":[
            {"id":"model","currentValue":current},
            {"id":"mode","currentValue":"default"},
        ]})
    };
    let profile = "arn:aws:bedrock:us-west-2:123:application-inference-profile/abc";
    assert_eq!(
        verify_config(
            &answer(json!(profile)),
            "claude-sonnet-5",
            Some(profile),
            Some("default")
        ),
        Ok(())
    );
    assert_eq!(
        verify_config(
            &answer(json!("claude-sonnet-5")),
            "claude-sonnet-5",
            Some(profile),
            Some("default")
        ),
        Ok(())
    );
    for (reported, alias) in [
        (json!(profile), None),
        (json!("claude-opus-5"), Some(profile)),
        (json!("default"), Some(profile)),
        (Value::Null, Some(profile)),
        (Value::Null, None),
        (json!(""), None),
    ] {
        assert_eq!(
            verify_config(
                &answer(reported.clone()),
                "claude-sonnet-5",
                alias,
                Some("default")
            ),
            Err(AgentError::Protocol(
                "provider did not select the exact configured model".into()
            )),
            "{reported} with alias {alias:?}"
        );
    }
}
