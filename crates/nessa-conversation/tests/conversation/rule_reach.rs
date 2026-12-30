use super::*;
use crate::domain::{RuleReach, MAX_TARGET_BYTES, MAX_TOOL_BYTES};
use nessa_agent_domain::agent_execution::permissions::PermissionEffect;
use nessa_agent_domain::agent_execution::tools::McpTool;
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
        (
            "mcp__nessa-machines__run_on_machine",
            r#"{"command":"ls"}"#,
            None,
        ),
        ("Grep", r#"{"pattern":"a","path":"/x"}"#, None),
        ("WebSearch", r#"{"query":"a"}"#, Some(RuleReach::Tool)),
        (
            "WebSearch",
            r#"{"query":"a","allowed_domains":["b.test"],"blocked_domains":[]}"#,
            Some(RuleReach::Tool),
        ),
        ("WebSearch", r#"{"query":"a","output_path":"/x"}"#, None),
        ("WebSearch", r#"{"query":{"to":"/x"}}"#, None),
        (
            "WebSearch",
            r#"{"query":"a","allowed_domains":[{"to":"/x"}]}"#,
            None,
        ),
        ("WebSearch", "not json", None),
    ] {
        assert_eq!(reached(name, arguments), expected, "{name} {arguments}");
    }
    let long = serde_json::json!({ "command": "x".repeat(MAX_TARGET_BYTES + 1) });
    assert_eq!(reached("Bash", &long.to_string()), None);
    let same = serde_json::json!({ "command": "x".repeat(MAX_TARGET_BYTES) });
    assert!(reached("Bash", &same.to_string()).is_some());
}

fn on_files(name: &str, project: &str, files: &[&str]) -> ReviewedCall {
    let files = files.iter().map(PathBuf::from).collect();
    ReviewedCall {
        places: Some(CallPlaces::new(project, files, true)),
        ..call(name, "{}")
    }
}

#[cfg(unix)]
#[test]
fn spec_lasting_001_a_list_of_words_and_a_typed_line_never_share_a_rule() {
    for list in [
        serde_json::json!(["echo", "$(id >&2)"]),
        serde_json::json!(["bash", "-lc", "ls"]),
        serde_json::json!(["ls"]),
        serde_json::json!(["\u{e9}", "a\"b", "c\\d", "\n"]),
    ] {
        let given = |command: serde_json::Value| {
            let arguments = serde_json::json!({ "command": command }).to_string();
            call_reach(&call("exec_command", &arguments), "/work")
        };
        let words = given(list.clone());
        let target = words.command().unwrap().to_owned();
        assert_eq!(words.narrowest(), Some(RuleReach::Command(target.clone())));
        for typed in [target.clone(), format!(" {target}\n"), list.to_string()] {
            let line = given(typed.clone().into());
            assert_eq!(line.command(), None, "{typed}");
            assert_eq!(line.narrowest(), None, "{typed}");
        }
    }
    for line in ["[ -f a ] && ls", "[[ -f a ]]", "[\"ls\"] x", "[1]", "ls"] {
        let arguments = serde_json::json!({ "command": line }).to_string();
        let expected = Some(RuleReach::Command(line.to_owned()));
        assert_eq!(reached("exec_command", &arguments), expected, "{line}");
    }
}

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
    let mut unread = on_files("Edit", "/work", &["/work/a"]);
    assert_eq!(call_reach(&unread, "/work").narrowest(), changes("/work"));
    unread.places = None;
    assert_eq!(call_reach(&unread, "/work").narrowest(), None);
}

#[test]
fn spec_lasting_003_what_a_page_call_is_about() {
    let here = Some("docs.example.com");
    for (url, site, host) in [
        ("https://Docs.Example.com/a", here, here),
        ("http://docs.example.com", here, here),
        ("https://localhost/a", None, None),
        ("https://127.0.0.1/a", None, None),
        ("file:///etc/passwd", None, None),
        ("https://user@docs.example.com/", None, here),
        ("https://docs.example.com:8443/", None, here),
        ("https://docs.example.com./", None, here),
        ("docs.example.com", None, None),
    ] {
        let arguments = serde_json::json!({ "url": url }).to_string();
        let reach = call_reach(&call("WebFetch", &arguments), "/work");
        assert_eq!((reach.site(), reach.host()), (site, host), "{url}");
        let saved = site.map(|site| RuleReach::Site(site.to_owned()));
        assert_eq!(reach.narrowest(), saved, "{url}");
    }
    let url = "https://docs.example.com/a";
    for (arguments, understood) in [
        (serde_json::json!({ "url": url, "prompt": "why" }), true),
        (
            serde_json::json!({ "url": url, "output_path": "/x" }),
            false,
        ),
        (serde_json::json!({ "url": url, "path": "~/x" }), false),
        (
            serde_json::json!({ "url": url, "prompt": { "to": "/x" } }),
            false,
        ),
    ] {
        for tool in ["WebFetch", "Unheard"] {
            let reach = call_reach(&call(tool, &arguments.to_string()), "/work");
            assert_eq!(reach.site().is_some(), understood, "{tool} {arguments}");
            assert_eq!(reach.host(), here, "{tool} {arguments}");
        }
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

#[cfg(unix)]
#[test]
fn spec_lasting_002_an_unknown_tool_does_what_the_agent_said() {
    let folder = || "/work".to_owned();
    for (kind, reach, called) in [
        (
            Some(ToolKind::Read),
            Some(RuleReach::Reading(folder())),
            CallKind::Read,
        ),
        (
            Some(ToolKind::Move),
            Some(RuleReach::Changes(folder())),
            CallKind::Change,
        ),
        (Some(ToolKind::Search), None, CallKind::Search),
        (Some(ToolKind::Other), None, CallKind::Files),
        (None, None, CallKind::Files),
    ] {
        let mut call = on_files("LSP", "/work", &["/work/a"]);
        call.kind = kind;
        let read = call_reach(&call, "/work");
        assert_eq!((read.narrowest(), read.kind()), (reach, called), "{kind:?}");
    }
}

#[test]
fn spec_lasting_001_a_name_two_tools_could_share_is_not_offered() {
    let long = "x".repeat(125);
    let fits = "x".repeat(MAX_TOOL_BYTES - 125 - "mcp____".len());
    for (server, tool, offered) in [
        ("a", "b__c", true),
        ("a__b", "c", false),
        (&long, &fits, true),
        (&long, &long, false),
    ] {
        let reach = call_reach(&marked(server, tool, "{}"), "/work").narrowest();
        assert_eq!(reach.is_some(), offered, "{server} {tool}");
    }
}

fn marked(server: &str, tool: &str, arguments: &str) -> ReviewedCall {
    ReviewedCall {
        names_a_tool: false,
        mcp: Some(McpTool::new(server, tool).unwrap()),
        ..call(
            "execute",
            &format!(r#"{{"server":"{server}","tool":"{tool}","arguments":{arguments}}}"#),
        )
    }
}

#[test]
fn spec_lasting_001_a_call_goes_by_what_the_agent_marked() {
    let ls = r#"{"command":"ls"}"#;
    let on = |call: &ReviewedCall| {
        let reach = call_reach(call, "/work");
        (reach.tool().to_owned(), reach.narrowest())
    };
    assert_eq!(
        on(&marked("nessa", "shell", ls)),
        (
            "mcp__nessa__shell".to_owned(),
            Some(RuleReach::Command("ls".to_owned()))
        )
    );
    assert_eq!(
        on(&marked("linear", "create", ls)),
        ("mcp__linear__create".to_owned(), Some(RuleReach::Tool))
    );
    let secret = marked("nessa-secrets", "run_with_secrets", ls);
    assert_eq!(on(&secret).1, None);
    let unmarked = ReviewedCall {
        mcp: None,
        ..marked("nessa", "shell", ls)
    };
    assert_eq!(on(&unmarked), ("execute".to_owned(), None));
}

#[test]
fn spec_lasting_001_a_tool_has_one_name() {
    for (said, one) in [
        ("mcp.linear.create", "mcp__linear__create"),
        ("linear/create", "mcp__linear__create"),
        ("mcp__linear__create", "mcp__linear__create"),
        ("WebSearch", "WebSearch"),
    ] {
        assert_eq!(call_reach(&call(said, "{}"), "/work").tool(), one, "{said}");
    }
}

#[cfg(unix)]
#[test]
fn spec_lasting_005_a_never_reaches_every_place_of_a_call() {
    let under = |call: &ReviewedCall| call_reach(call, "/work").under().to_vec();
    let patch = on_files("apply_patch", "/work", &["/work/a/b", "/home/kai/Notes/c"]);
    for folder in ["/work", "/work/a", "/home/kai/Notes", "/home/kai"] {
        assert!(under(&patch).contains(&folder.to_owned()), "{folder}");
    }
    let places = patch.places.clone().unwrap();
    let part = ReviewedCall {
        places: Some(CallPlaces::new("/work", places.any().to_vec(), false)),
        ..patch
    };
    assert!(under(&part).contains(&"/work".to_owned()));
    assert_eq!(call_reach(&part, "/work").narrowest(), None);
    assert!(call_reach(&part, "/work").folders().is_empty());
    let search = on_files("Grep", "/work", &["/work/a"]);
    assert_eq!(under(&search), ["/", "/work", "/work/a"]);
    assert!(call_reach(&search, "/work").folders().is_empty());
}

#[cfg(unix)]
#[test]
fn spec_lasting_007_the_words_name_what_is_covered() {
    let words = |call: &ReviewedCall| call_reach(call, "/work").words(PermissionEffect::Allow);
    for (call, expected) in [
        (
            call("Bash", r#"{"command":"ls"}"#),
            "Always allow this command",
        ),
        (
            call("WebSearch", r#"{"query":"a"}"#),
            "Always allow searching the web",
        ),
        (
            call("mcp__linear__create", "{}"),
            "Always allow create in linear",
        ),
        (
            call("WebFetch", r#"{"url":"https://a.example.com"}"#),
            "Always allow fetching this site",
        ),
        (
            on_files("Read", "/work", &["/work/a"]),
            "Always allow reading in this project",
        ),
        (
            on_files("Edit", "/work", &["/home/kai/this project/a"]),
            "Always allow changes in kai/this project",
        ),
    ] {
        assert_eq!(words(&call).as_deref(), Some(expected));
    }
    assert_eq!(words(&call("mcp__nessa-agents__send_message", "{}")), None);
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
