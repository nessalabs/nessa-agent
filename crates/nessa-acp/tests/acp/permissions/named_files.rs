use super::*;
use nessa_agent_domain::agent_execution::tools::FilePath;
use serde_json::json;

fn named(tool: &str, arguments: &Value, metadata: Option<&Value>) -> NamedFiles {
    files_named(&FilesAsked {
        tool,
        arguments_json: &arguments.to_string(),
        metadata,
        ..FilesAsked::default()
    })
}

#[test]
fn spec_lasting_002_reported_places_count_too() {
    let reported =
        ["/x/b.md", "/x/a.md"].map(|file| FileLocation::new(FilePath::new(file).unwrap(), None));
    let named = |arguments_json| {
        files_named(&FilesAsked {
            tool: "Edit",
            arguments_json,
            locations: Some(&reported),
            ..FilesAsked::default()
        })
    };
    let edit = named(r#"{"file_path":"/x/a.md"}"#);
    assert_eq!(edit.files, ["/x/a.md", "/x/b.md"]);
    assert!(edit.whole);
    assert!(!named("not json").whole);
}

#[test]
fn spec_lasting_002_what_a_request_says_around_the_call_counts() {
    let edit = json!({ "file_path": "a.md" });
    for (metadata, all) in [
        (json!(null), true),
        (
            json!({ "permission": { "version": 1, "title": "Edit?" } }),
            true,
        ),
        (
            json!({ "params": { "reason": "why", "grantRoot": null } }),
            true,
        ),
        (json!({ "params": { "grantRoot": "/home/kai" } }), false),
        (json!({ "params": "/home/kai" }), false),
        (json!({ "folder": "/home/kai" }), false),
        (json!("/home/kai"), false),
    ] {
        assert_eq!(
            named("Edit", &edit, Some(&metadata)).whole,
            all,
            "{metadata}"
        );
        let repeated = json!({ "metadata": metadata });
        assert_eq!(named("edit", &repeated, None).whole, all, "{metadata}");
    }
    let metadata = json!({ "claudeCode": { "toolName": "Edit" } });
    for (own_metadata, whole) in [(Some("claudeCode"), true), (None, false)] {
        let asked = FilesAsked {
            tool: "Edit",
            arguments_json: &edit.to_string(),
            metadata: Some(&metadata),
            own_metadata,
            ..FilesAsked::default()
        };
        assert_eq!(files_named(&asked).whole, whole, "{own_metadata:?}");
    }
}

#[test]
fn spec_lasting_002_a_repeated_call_is_read_whole() {
    let place = json!([{ "path": "a.md", "line": 3 }]);
    for (call, all) in [
        (
            json!({ "toolCallId": "1", "kind": "edit", "locations": place }),
            true,
        ),
        (json!({ "rawInput": null, "locations": place }), true),
        (
            json!({ "locations": place, "content": [{ "type": "content", "content": {} }] }),
            true,
        ),
        (
            json!({ "locations": place, "rawInput": { "to": "/" } }),
            false,
        ),
        (json!({ "locations": [{ "uri": "file:///b" }] }), false),
        (
            json!({ "locations": place, "content": [{ "type": "diff" }] }),
            false,
        ),
        (json!({ "locations": place, "content": ["/b"] }), false),
        (json!({ "locations": "/b" }), false),
        (json!({ "locations": place, "root": "/" }), false),
    ] {
        let whole = json!({ "toolCall": call });
        assert_eq!(named("edit", &whole, None).whole, all, "{call}");
    }
}

#[cfg(unix)]
#[test]
fn spec_lasting_005_a_search_starts_where_its_pattern_does() {
    for (tool, pattern, files) in [
        ("Glob", "/home/kai/Notes/**/*.md", vec!["/home/kai/Notes"]),
        ("Glob", "/home/kai/Notes/a.md", vec!["/home/kai/Notes/a.md"]),
        ("Glob", "/*", vec!["/"]),
        ("Glob", "../Notes/*", vec!["."]),
        ("Glob", "src/**/*.rs", vec!["./src"]),
        ("Grep", "/home/kai", vec!["."]),
        ("Read", "/home/kai", vec![]),
    ] {
        let arguments = json!({ "pattern": pattern });
        assert_eq!(named(tool, &arguments, None).files, files, "{pattern}");
    }
}
