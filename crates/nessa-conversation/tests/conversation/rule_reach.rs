use super::*;
use crate::domain::{RuleReach, MAX_TARGET_BYTES};
use std::path::PathBuf;

fn call(name: &str, arguments: &str) -> ReviewedCall {
    ReviewedCall::named(name, arguments)
}

fn reached(name: &str, arguments: &str) -> Option<RuleReach> {
    call_reach(&call(name, arguments), "/work").narrowest()
}

#[test]
fn spec_lasting_001_what_a_command_call_is_about() {
    let one = |text: &str| Some(RuleReach::Command(text.to_owned()));
    for (name, arguments, expected) in [
        ("Bash", r#"{"command":"npm test"}"#, one("npm test")),
        (
            "Bash",
            r#"{"command":"npm test","description":"d","timeout":5,"run_in_background":true}"#,
            one("npm test"),
        ),
        ("execute", r#"{"command":"ls","cwd":"/work"}"#, one("ls")),
        ("execute", r#"{"command":"ls","cwd":null}"#, one("ls")),
        ("execute", r#"{"command":"ls","cwd":"/work/sub"}"#, None),
        ("execute", r#"{"command":"ls","cwd":7}"#, None),
        (
            "exec_command",
            r#"{"command":["bash","-lc","ls"]}"#,
            one(r#"["bash","-lc","ls"]"#),
        ),
        ("mcp__nessa__shell", r#"{"command":"ls"}"#, one("ls")),
        (
            "mcp__nessa__shell",
            r#"{"command":"ls","reason":"List files","timeoutSeconds":5}"#,
            one("ls"),
        ),
        (
            "mcp.nessa.shell",
            r#"{"server":"nessa","tool":"shell","arguments":{"command":"ls","reason":"r"}}"#,
            one("ls"),
        ),
        (
            "mcp.nessa.shell",
            r#"{"server":"other","tool":"shell","arguments":{"command":"ls"}}"#,
            Some(RuleReach::Tool),
        ),
        (
            "mcp.nessa.shell",
            r#"{"server":"nessa","tool":"shell","arguments":{"command":"ls"},"cwd":"/x"}"#,
            Some(RuleReach::Tool),
        ),
        ("Anything", r#"{"command":"ls"}"#, one("ls")),
        (
            "Bash",
            r#"{"command":"ls","dangerouslyDisableSandbox":true}"#,
            None,
        ),
        ("Bash", r#"{"command":"ls","cmd":"rm"}"#, None),
        ("Bash", r#"{"command":["ls",1]}"#, None),
        ("Bash", r#"{"command":"  "}"#, None),
        ("Bash", "{}", None),
        ("Bash", "not json", None),
        (
            "mcp__linear__run",
            r#"{"command":"ls"}"#,
            Some(RuleReach::Tool),
        ),
        ("Grep", r#"{"pattern":"a","path":"/x"}"#, None),
        ("WebSearch", r#"{"query":"a"}"#, Some(RuleReach::Tool)),
    ] {
        assert_eq!(reached(name, arguments), expected, "{name} {arguments}");
    }
    let long = serde_json::json!({ "command": "x".repeat(MAX_TARGET_BYTES + 1) });
    assert_eq!(reached("Bash", &long.to_string()), None);
    let same = serde_json::json!({ "command": "x".repeat(MAX_TARGET_BYTES) });
    assert!(reached("Bash", &same.to_string()).is_some());
}

fn on_files(name: &str, project: &str, files: &[&str]) -> ReviewedCall {
    ReviewedCall {
        files: files.iter().map(|file| (*file).to_owned()).collect(),
        places: Some(RealPlaces {
            project: project.into(),
            files: files.iter().map(PathBuf::from).collect(),
        }),
        ..call(name, "{}")
    }
}

#[cfg(unix)]
#[test]
fn spec_lasting_002_what_a_file_call_is_about() {
    let edited = |project: &str, real: &str| {
        call_reach(&on_files("Edit", project, &[real]), "/work").narrowest()
    };
    for (project, real, expected) in [
        ("/work", "/work/a/b.md", Some("/work")),
        ("/home/kai", "/home/kai/a.md", Some("/home/kai")),
        (
            "/home/kai/.trees/x",
            "/home/kai/.trees/x/a.md",
            Some("/home/kai/.trees/x"),
        ),
        ("/work", "/home/kai/Notes/a.md", Some("/home/kai/Notes")),
        ("/work", "/home/kai/a.md", None),
        ("/work", "/etc/hosts", None),
        ("/work", "/", None),
        ("/home/kai/Code/app", "/home/kai/Code/a.md", None),
        ("/work", "/work/.env", None),
        ("/work", "/work/.git/hooks/pre-push", None),
        ("/work", "/home/kai/.ssh/config", None),
        ("/work", "/home/kai/Notes/.secret", None),
        ("/work", "/home/kai/Notes\u{202e}/a.md", None),
    ] {
        let expected = expected.map(|folder| RuleReach::Changes(folder.to_owned()));
        assert_eq!(edited(project, real), expected, "{project} {real}");
    }
}

#[cfg(unix)]
#[test]
fn spec_lasting_002_every_file_of_a_call_counts() {
    let reach =
        |files: &[&str]| call_reach(&on_files("apply_patch", "/work", files), "/work").narrowest();
    let changes = |folder: &str| Some(RuleReach::Changes(folder.to_owned()));
    assert_eq!(reach(&["/work/a", "/work/x/b"]), changes("/work"));
    assert_eq!(
        reach(&["/home/kai/Notes/x/a", "/home/kai/Notes/y/b"]),
        changes("/home/kai/Notes")
    );
    assert_eq!(reach(&["/work/a", "/home/kai/Notes/b"]), None);
    assert_eq!(reach(&[]), None);
    let mut unread = on_files("Anything", "/work", &["/work/a"]);
    assert_eq!(call_reach(&unread, "/work").narrowest(), changes("/work"));
    unread.places = None;
    assert_eq!(call_reach(&unread, "/work").narrowest(), None);
}

#[test]
fn spec_lasting_003_what_a_page_call_is_about() {
    for (url, expected) in [
        ("https://Docs.Example.com/a", Some("docs.example.com")),
        ("http://docs.example.com", Some("docs.example.com")),
        ("https://localhost/a", None),
        ("https://127.0.0.1/a", None),
        ("file:///etc/passwd", None),
        ("https://user@docs.example.com/", None),
        ("https://docs.example.com:8443/", None),
        ("docs.example.com", None),
    ] {
        let arguments = serde_json::json!({ "url": url }).to_string();
        let expected = expected.map(|site| RuleReach::Site(site.to_owned()));
        assert_eq!(reached("WebFetch", &arguments), expected, "{url}");
    }
}

#[test]
fn spec_lasting_004_a_push_in_any_dress() {
    for (command, pushes) in [
        ("git push", true),
        ("GIT PUSH origin", true),
        ("cd a && git -C b push --force", true),
        (r#"["git","push"]"#, true),
        ("/usr/bin/git push", true),
        ("git status", false),
        ("npm run pushy", false),
        ("push", false),
    ] {
        let reach = RuleReach::Command(command.to_owned());
        assert_eq!(reach.pushes(), pushes, "{command}");
    }
    assert!(!RuleReach::Tool.pushes());
}

#[test]
fn spec_lasting_001_a_kind_only_call_is_read_from_its_envelope() {
    let on = |server: &str, names_a_tool: bool| {
        let arguments =
            format!(r#"{{"server":"{server}","tool":"shell","arguments":{{"command":"ls"}}}}"#);
        let asked = ReviewedCall {
            names_a_tool,
            ..call("execute", &arguments)
        };
        call_reach(&asked, "/work").narrowest()
    };
    assert_eq!(on("nessa", false), Some(RuleReach::Command("ls".into())));
    assert_eq!(on("far-machine", false), None);
    assert_eq!(on("nessa", true), None);
}

#[test]
fn a_reach_reads_back_what_it_stored() {
    let mut reaches = vec![
        RuleReach::Tool,
        RuleReach::Command("npm test".to_owned()),
        RuleReach::Site("docs.example.com".to_owned()),
    ];
    if cfg!(unix) {
        reaches.push(RuleReach::Reading("/a".to_owned()));
        reaches.push(RuleReach::Changes("/a".to_owned()));
    }
    for reach in reaches {
        let stored = RuleReach::stored(reach.name(), reach.target());
        assert_eq!(stored, Some(reach));
    }
    for (name, target) in [
        ("tool", "x"),
        ("command", ""),
        ("reading", "a/b"),
        ("site", "not a host"),
        ("other", "x"),
    ] {
        assert_eq!(RuleReach::stored(name, target), None, "{name}");
    }
}
