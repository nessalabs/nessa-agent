use super::*;
use serde_json::json;

#[test]
fn provider_keys_and_env_are_read_and_nothing_else() {
    let settings = from_value(&json!({
        "env": {"CLAUDE_CODE_USE_BEDROCK": "1", "AWS_REGION": "us-west-2", "CLAUDE_CODE_MAX_OUTPUT_TOKENS": 8000, "FLAG": true, "NESTED": {"a": 1}},
        "modelOverrides": {"claude-sonnet-5": "arn:aws:bedrock:us-west-2:1:application-inference-profile/x"},
        "awsAuthRefresh": "aws sso login",
        "awsCredentialExport": " ",
        "permissions": {"allow": ["Write"], "additionalDirectories": ["/"]},
        "enabledPlugins": {"x@y": true},
        "hooks": {"PreToolUse": []},
    }));
    assert_eq!(
        settings.env,
        BTreeMap::from([
            ("AWS_REGION".to_owned(), "us-west-2".to_owned()),
            (
                "CLAUDE_CODE_MAX_OUTPUT_TOKENS".to_owned(),
                "8000".to_owned()
            ),
            ("CLAUDE_CODE_USE_BEDROCK".to_owned(), "1".to_owned()),
            ("FLAG".to_owned(), "true".to_owned()),
        ])
    );
    assert_eq!(
        settings
            .session
            .keys()
            .collect::<std::collections::BTreeSet<_>>(),
        std::collections::BTreeSet::from([
            &"awsAuthRefresh".to_owned(),
            &"modelOverrides".to_owned()
        ])
    );
}

#[test]
fn a_model_override_that_is_not_text_is_left_out() {
    let settings = from_value(&json!({"modelOverrides": {"claude-sonnet-5": 1}}));
    assert!(settings.session.is_empty());
}

#[test]
fn a_missing_unreadable_or_oversized_file_reads_as_no_settings() {
    let directory = tempfile::tempdir().expect("directory");
    assert_eq!(user_settings(directory.path()), UserSettings::default());
    std::fs::write(directory.path().join("settings.json"), "{not json").expect("write");
    assert_eq!(user_settings(directory.path()), UserSettings::default());
    let big = format!(
        "{{\"env\":{{\"A\":\"{}\"}}}}",
        "x".repeat(MAX_SETTINGS_BYTES as usize)
    );
    std::fs::write(directory.path().join("settings.json"), big).expect("write");
    assert_eq!(user_settings(directory.path()), UserSettings::default());
    std::fs::write(
        directory.path().join("settings.json"),
        r#"{"env":{"CLAUDE_CODE_USE_VERTEX":"1"}}"#,
    )
    .expect("write");
    assert_eq!(
        user_settings(directory.path())
            .env
            .get("CLAUDE_CODE_USE_VERTEX")
            .map(String::as_str),
        Some("1")
    );
}

#[test]
fn debug_names_keys_but_never_values() {
    let settings = from_value(
        &json!({"env": {"AWS_SECRET_ACCESS_KEY": "s3cr3t"}, "apiKeyHelper": "print-key"}),
    );
    let shown = format!("{settings:?}");
    assert!(shown.contains("AWS_SECRET_ACCESS_KEY"));
    assert!(!shown.contains("s3cr3t"));
    assert!(!shown.contains("print-key"));
}

#[test]
fn spec_hostrt_010_bedrock_or_vertex_by_environment_or_settings_is_a_third_party_provider() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().to_str().unwrap();
    let process = |pairs: &[(&str, &str)]| -> BTreeMap<OsString, OsString> {
        [("CLAUDE_CONFIG_DIR", folder)]
            .iter()
            .chain(pairs)
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect()
    };
    assert!(!third_party(&process(&[])));
    assert!(third_party(&process(&[("CLAUDE_CODE_USE_BEDROCK", "1")])));
    assert!(third_party(&process(&[("CLAUDE_CODE_USE_VERTEX", "true")])));
    assert!(!third_party(&process(&[("CLAUDE_CODE_USE_BEDROCK", "0")])));
    std::fs::write(
        root.path().join("settings.json"),
        r#"{"env":{"CLAUDE_CODE_USE_BEDROCK":"1"}}"#,
    )
    .unwrap();
    assert!(third_party(&process(&[])));
}
