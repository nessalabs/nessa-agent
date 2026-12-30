use std::sync::Arc;

use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::{
    CallPlaces, LastingChoices, PermissionEffect, ReviewedCall, RuleSubject, TurnStanding,
};
use nessa_agent_domain::agent_execution::tools::{McpTool, ToolKind};
use nessa_agent_ports::agent_execution::permissions::{
    ActionContext, PermissionCaller, PermissionRules, RememberError, RememberRequest,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_data::local::rusqlite::Connection;
use nessa_data::local::OpenError;

use super::{lock, PermissionMemory, RulesOpenError};
use crate::application::{PermissionRuleCatalog, RulePrincipal};
use crate::domain::RuleReach;

struct FixedClock;

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        1_700_000_000_000
    }
}

fn clock() -> Arc<dyn Clock> {
    Arc::new(FixedClock)
}

fn actor() -> ActionContext {
    ActionContext::new("owner", "surface", "request").unwrap()
}

fn open() -> (tempfile::TempDir, PermissionMemory) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("rules");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("permission-rules.sqlite3");
    let memory = PermissionMemory::open(&path, clock()).unwrap();
    (directory, memory)
}

fn remember(
    memory: &PermissionMemory,
    tool: &str,
    site: Option<&str>,
    effect: PermissionEffect,
) -> Result<nessa_agent_ports::agent_execution::permissions::SettledRule, RememberError> {
    let call = ReviewedCall::named(tool, "{}");
    let about = site.map_or(RuleSubject::Call(&call), |site| RuleSubject::Site {
        tool,
        site,
    });
    save(memory, about, effect)
}

fn save(
    memory: &PermissionMemory,
    about: RuleSubject<'_>,
    effect: PermissionEffect,
) -> Result<nessa_agent_ports::agent_execution::permissions::SettledRule, RememberError> {
    let execution = ExecutionId::new("turn-1").unwrap();
    memory.arm("conversation", &execution, TurnStanding::OwnerPresent);
    memory.remember(RememberRequest {
        workspace: "/work",
        source: "claude",
        about,
        effect,
        granted_by: &actor(),
        caller: PermissionCaller::Owner,
        execution_id: &execution,
        conversation_id: "conversation",
    })
}

fn path_of(directory: &tempfile::TempDir) -> std::path::PathBuf {
    directory
        .path()
        .join("rules")
        .join("permission-rules.sqlite3")
}

#[test]
fn a_read_remembers_one_site_and_its_audit_keeps_the_grant() {
    let (_dir, memory) = open();
    let stored = remember(
        &memory,
        "browser_read",
        Some("wiki.corp.example"),
        PermissionEffect::Allow,
    )
    .unwrap();
    let listed = memory.list(RulePrincipal::Owner).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].tool, "browser_read");
    assert_eq!(listed[0].reach.target(), "wiki.corp.example");
    assert_eq!(listed[0].effect, "allow");
    assert_eq!(listed[0].id, stored.reference().rule_id());
    let audits = lock(&memory.rules).store.audits().unwrap();
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].cause, "grant");
    assert_eq!(audits[0].before_effect, "absent");
    assert_eq!(audits[0].after_effect, "allow");
    assert_eq!(audits[0].principal_id, "owner");
    assert_eq!(audits[0].request_id, "request");
    assert_eq!(audits[0].rule_id, stored.reference().rule_id());
    assert_eq!(audits[0].revision, "1");
    assert_eq!(audits[0].target, "wiki.corp.example");
    assert_eq!(
        memory
            .settle(
                PermissionCaller::Owner,
                "/work",
                "claude",
                RuleSubject::Site {
                    tool: "browser_read",
                    site: "wiki.corp.example"
                }
            )
            .unwrap()
            .reference()
            .rule_id(),
        stored.reference().rule_id()
    );
    assert!(memory
        .settle(
            PermissionCaller::Owner,
            "/work",
            "claude",
            RuleSubject::Site {
                tool: "browser_read",
                site: "grafana.acme.example"
            }
        )
        .is_none());
    assert!(memory
        .settle(
            PermissionCaller::Owner,
            "/work",
            "claude",
            RuleSubject::Call(&bash("ls"))
        )
        .is_none());
}

#[test]
fn two_sites_stay_two_rules_and_the_same_site_replaces() {
    let (_dir, memory) = open();
    let wiki = remember(
        &memory,
        "browser_read",
        Some("wiki.corp.example"),
        PermissionEffect::Allow,
    )
    .unwrap();
    let grafana = remember(
        &memory,
        "browser_read",
        Some("grafana.acme.example"),
        PermissionEffect::Allow,
    )
    .unwrap();
    assert_ne!(wiki.reference().rule_id(), grafana.reference().rule_id());
    let replaced = remember(
        &memory,
        "browser_read",
        Some("wiki.corp.example"),
        PermissionEffect::Deny,
    )
    .unwrap();
    assert_eq!(replaced.reference().rule_id(), wiki.reference().rule_id());
    assert_eq!(replaced.reference().revision(), "2");
    let listed = memory.list(RulePrincipal::Owner).unwrap();
    assert_eq!(listed.len(), 2);
    assert!(listed
        .iter()
        .any(|rule| { rule.reach.target() == "grafana.acme.example" && rule.effect == "allow" }));
    assert!(listed.iter().any(|rule| {
        rule.id == wiki.reference().rule_id()
            && rule.reach.target() == "wiki.corp.example"
            && rule.effect == "deny"
            && rule.revision == "2"
    }));
    let audits = lock(&memory.rules).store.audits().unwrap();
    let replacement = audits
        .iter()
        .find(|audit| audit.cause == "replace")
        .unwrap();
    assert_eq!(replacement.before_effect, "allow");
    assert_eq!(replacement.after_effect, "deny");
    assert_eq!(replacement.principal_id, "owner");
    assert_eq!(replacement.request_id, "request");
    assert_eq!(replacement.rule_id, wiki.reference().rule_id());
    assert_eq!(replacement.revision, "2");
    assert_eq!(replacement.target, "wiki.corp.example");
    assert!(memory
        .revoke(
            grafana.reference().rule_id(),
            RulePrincipal::Owner,
            &actor()
        )
        .unwrap());
    let left = memory.list(RulePrincipal::Owner).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].reach.target(), "wiki.corp.example");
    let revoked = lock(&memory.rules)
        .store
        .audits()
        .unwrap()
        .into_iter()
        .find(|audit| audit.cause == "revoke")
        .unwrap();
    assert_eq!(revoked.before_effect, "allow");
    assert_eq!(revoked.after_effect, "absent");
    assert_eq!(revoked.principal_id, "owner");
    assert_eq!(revoked.request_id, "request");
    assert_eq!(revoked.target, "grafana.acme.example");
    assert_eq!(revoked.rule_id, grafana.reference().rule_id());
}

#[test]
fn an_unsited_browser_tool_and_a_site_on_bash_are_not_stored() {
    let (_dir, memory) = open();
    for (tool, site) in [
        ("browser_navigate", None),
        ("browser_act", None),
        ("browser_read", None),
        ("browser_screenshot", None),
        ("browser_tabs", None),
        ("browser_screenshot", Some("wiki.corp.example")),
        ("browser_tabs", Some("wiki.corp.example")),
        ("Bash", Some("wiki.corp.example")),
        ("browser_read", Some("localhost")),
        ("browser_read", Some("app.localhost")),
        ("browser_read", Some("127.0.0.1")),
        ("browser_read", Some("[::1]")),
    ] {
        assert_eq!(
            remember(&memory, tool, site, PermissionEffect::Allow).unwrap_err(),
            RememberError::Refused
        );
    }
    assert!(memory.list(RulePrincipal::Owner).unwrap().is_empty());
    assert!(lock(&memory.rules).store.audits().unwrap().is_empty());
}

#[test]
fn spec_bridge_001_opening_and_acting_remember_one_tool_on_one_site() {
    let (_dir, memory) = open();
    let act = remember(
        &memory,
        "browser_act",
        Some("expenses.test"),
        PermissionEffect::Allow,
    )
    .unwrap();
    let navigate = remember(
        &memory,
        "browser_navigate",
        Some("wiki.test"),
        PermissionEffect::Allow,
    )
    .unwrap();
    let settle = |tool: &str, site: &str| {
        memory
            .settle(
                PermissionCaller::Owner,
                "/work",
                "claude",
                RuleSubject::Site { tool, site },
            )
            .map(|settled| settled.reference().rule_id().to_owned())
    };
    assert_eq!(
        settle("browser_act", "expenses.test").as_deref(),
        Some(act.reference().rule_id())
    );
    assert_eq!(
        settle("browser_navigate", "wiki.test").as_deref(),
        Some(navigate.reference().rule_id())
    );
    assert!(settle("browser_act", "wiki.test").is_none());
    assert!(settle("browser_navigate", "expenses.test").is_none());
    assert!(settle("browser_read", "expenses.test").is_none());
    let audits = lock(&memory.rules).store.audits().unwrap();
    let granted = audits
        .iter()
        .find(|audit| audit.rule_id == act.reference().rule_id())
        .unwrap();
    assert_eq!(granted.target, "expenses.test");
    assert_eq!(granted.after_effect, "allow");
    assert_eq!(granted.principal_id, "owner");
}

#[test]
fn a_version_2_file_is_refused() {
    let (directory, memory) = open();
    drop(memory);
    let path = path_of(&directory);
    let db = Connection::open(&path).unwrap();
    db.execute("PRAGMA user_version = 2", []).unwrap();
    drop(db);
    match PermissionMemory::open(&path, clock()) {
        Err(RulesOpenError::Store(OpenError::Version {
            found: 2,
            expected: 4,
        })) => {}
        Err(RulesOpenError::Store(other)) => panic!("opened a version 2 file as {other:?}"),
        Err(RulesOpenError::Policy) => panic!("a version 2 file was refused as policy"),
        Ok(_) => panic!("a version 2 file opened"),
    }
}

#[test]
fn a_site_that_is_not_a_host_refuses_the_file_and_leaves_it() {
    let (directory, memory) = open();
    drop(memory);
    let path = path_of(&directory);
    let db = Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO permission_rule (
            id, revision, workspace, source, tool, reach, target, effect,
            granted_principal, granted_surface, granted_request
         ) VALUES (
            'pr_bad', '1', '/work', 'claude', 'browser_read', 'site', 'not a host', 'allow',
            'owner', 'surface', 'request'
         )",
        [],
    )
    .unwrap();
    drop(db);
    match PermissionMemory::open(&path, clock()) {
        Err(RulesOpenError::Store(OpenError::Damaged(reason))) => {
            assert!(reason.contains("not a rule"));
        }
        Err(RulesOpenError::Store(other)) => panic!("opened an unreadable site as {other:?}"),
        Err(RulesOpenError::Policy) => panic!("an unreadable site was refused as policy"),
        Ok(_) => panic!("an unreadable site opened"),
    }
    let db = Connection::open(&path).unwrap();
    let site: String = db
        .query_row(
            "SELECT target FROM permission_rule WHERE id = 'pr_bad'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(site, "not a host");
}

fn history(arguments: &str) -> ReviewedCall {
    ReviewedCall {
        mcp: Some(McpTool::new("nessa-agents", "read_transcript").unwrap()),
        session_servers_win: true,
        ..ReviewedCall::named("mcp__nessa-agents__read_transcript", arguments.to_owned())
    }
}

fn armed(memory: &PermissionMemory, name: &str, standing: TurnStanding) -> ExecutionId {
    let execution = ExecutionId::new(name).unwrap();
    memory.arm("conversation", &execution, standing);
    execution
}

#[test]
fn spec_review_011_own_history_is_settled_by_nessas_rule() {
    let (_directory, memory) = open();
    for (name, standing) in [
        ("present", TurnStanding::OwnerPresent),
        ("away", TurnStanding::OwnerAway),
        ("other", TurnStanding::Other),
    ] {
        let turn = armed(&memory, name, standing);
        let settle = |arguments| {
            memory.settle_own_call(
                "conversation",
                &turn,
                "/work",
                "claude",
                &history(arguments),
            )
        };
        let settled = settle("{}").unwrap();
        assert_eq!(settled.effect(), PermissionEffect::Allow);
        assert_eq!(settled.reference().rule_id(), "nessa.own-history");
        assert!(settle(r#"{"threadId":"other"}"#).is_none());
    }
    assert!(memory.list(RulePrincipal::Owner).unwrap().is_empty());
}

#[test]
fn spec_review_011_a_persons_deny_comes_first() {
    for denied in [false, true] {
        let (_directory, memory) = open();
        if denied {
            remember(&memory, &history("{}").name, None, PermissionEffect::Deny).unwrap();
        }
        let turn = armed(&memory, "turn", TurnStanding::OwnerPresent);
        let read = |workspace| {
            memory.settle_own_call("conversation", &turn, workspace, "claude", &history("{}"))
        };
        assert_eq!(read("/work").is_none(), denied);
        assert!(read("/other").is_some());
    }
}

fn timer() -> ReviewedCall {
    ReviewedCall {
        mcp: Some(McpTool::new("nessa-workflows", "schedule_message").unwrap()),
        session_servers_win: true,
        ..ReviewedCall::named(
            "mcp__nessa-workflows__schedule_message",
            r#"{"text":"Time's up","inMinutes":5}"#.to_owned(),
        )
    }
}

#[test]
fn spec_owncall_003_only_the_owners_own_message() {
    let (_directory, memory) = open();
    for (name, standing, rule) in [
        (
            "present",
            TurnStanding::OwnerPresent,
            Some("nessa.harmless"),
        ),
        ("away", TurnStanding::OwnerAway, None),
        ("other", TurnStanding::Other, None),
    ] {
        let turn = armed(&memory, name, standing);
        let settled = memory.settle_own_call("conversation", &turn, "/work", "claude", &timer());
        assert_eq!(
            settled
                .as_ref()
                .map(|settled| settled.reference().rule_id()),
            rule,
            "{standing:?}"
        );
        assert!(memory
            .settle_own_call("elsewhere", &turn, "/work", "claude", &timer())
            .is_none());
    }
}

#[test]
fn spec_owncall_004_a_saved_never_wins() {
    let (_directory, memory) = open();
    remember(&memory, &timer().name, None, PermissionEffect::Deny).unwrap();
    let turn = armed(&memory, "turn", TurnStanding::OwnerPresent);
    let set =
        |workspace| memory.settle_own_call("conversation", &turn, workspace, "claude", &timer());
    assert!(set("/work").is_none());
    assert!(set("/other").is_some());
}

fn bash(command: &str) -> ReviewedCall {
    let arguments = serde_json::json!({ "command": command, "description": "why" });
    ReviewedCall::named("Bash", arguments.to_string())
}

fn on_file(tool: &str, real: &str) -> ReviewedCall {
    on_files(tool, &[real])
}

fn on_files(tool: &str, real: &[&str]) -> ReviewedCall {
    let known = real.iter().map(Into::into).collect();
    ReviewedCall {
        places: Some(CallPlaces::new("/work", known, true)),
        ..ReviewedCall::named(tool, r#"{"file_path":"file"}"#)
    }
}

fn part_of(call: &ReviewedCall) -> Option<CallPlaces> {
    let places = call.places.as_ref()?;
    let known = places.any().to_vec();
    Some(CallPlaces::new(places.project(), known, false))
}

fn answer(memory: &PermissionMemory, call: &ReviewedCall) -> Option<PermissionEffect> {
    let about = RuleSubject::Call(call);
    memory
        .settle(PermissionCaller::Owner, "/work", "claude", about)
        .map(|settled| settled.effect())
}

#[test]
fn spec_lasting_001_one_command_only() {
    let (_directory, memory) = open();
    let test = bash("npm test");
    save(&memory, RuleSubject::Call(&test), PermissionEffect::Allow).unwrap();
    assert_eq!(answer(&memory, &test), Some(PermissionEffect::Allow));
    for other in ["npm test ", "npm test -- --watch", "npm", "rm -rf ."] {
        assert_eq!(answer(&memory, &bash(other)), None, "{other}");
    }
    let mut unsandboxed = test.clone();
    unsandboxed.arguments_json =
        r#"{"command":"npm test","dangerouslyDisableSandbox":true}"#.into();
    assert_eq!(answer(&memory, &unsandboxed), None);
    let about = RuleSubject::Call(&test);
    let elsewhere = |workspace, source| {
        memory
            .settle(PermissionCaller::Owner, workspace, source, about)
            .is_some()
    };
    assert!(elsewhere("/work", "claude"));
    assert!(!elsewhere("/other", "claude"));
    assert!(!elsewhere("/work", "codex"));
}

#[test]
fn spec_lasting_002_one_folder_only() {
    let (_directory, memory) = open();
    let notes = on_file("Edit", "/home/kai/Notes/today.md");
    save(&memory, RuleSubject::Call(&notes), PermissionEffect::Allow).unwrap();
    for (tool, real, answered) in [
        ("Edit", "/home/kai/Notes/today.md", true),
        ("Write", "/home/kai/Notes/a/b.md", true),
        ("Read", "/home/kai/Notes/today.md", false),
        ("Edit", "/home/kai/Notes/.git/config", false),
        ("Edit", "/home/kai/Notes-2/today.md", false),
        ("Edit", "/home/kai/today.md", false),
        ("Edit", "/work/today.md", false),
    ] {
        let expected = answered.then_some(PermissionEffect::Allow);
        assert_eq!(
            answer(&memory, &on_file(tool, real)),
            expected,
            "{tool} {real}"
        );
    }
    let mut unread = notes;
    unread.places = None;
    assert_eq!(answer(&memory, &unread), None);
}

fn fetch(url: &str) -> ReviewedCall {
    let arguments = serde_json::json!({ "url": url, "prompt": "why" });
    ReviewedCall::named("WebFetch", arguments.to_string())
}

#[test]
fn spec_lasting_003_one_site_only() {
    let (_directory, memory) = open();
    let page = fetch("https://docs.example.com/a");
    save(&memory, RuleSubject::Call(&page), PermissionEffect::Allow).unwrap();
    for (url, answered) in [
        ("https://docs.example.com/b?c=d", true),
        ("https://example.com/a", false),
        ("https://docs.example.com.evil.test/a", false),
        ("https://docs.example.com@evil.test/a", false),
        ("https://docs.example.com:8443/a", false),
    ] {
        let expected = answered.then_some(PermissionEffect::Allow);
        assert_eq!(answer(&memory, &fetch(url)), expected, "{url}");
    }
    let mut saving = page;
    saving.arguments_json =
        r#"{"url":"https://docs.example.com/a","output_path":"/home/kai/.zshrc"}"#.into();
    assert_eq!(answer(&memory, &saving), None);
}

#[test]
fn spec_lasting_005_a_never_reaches_the_site_however_it_is_written() {
    let (_directory, memory) = open();
    let page = fetch("https://docs.example.com/a");
    save(&memory, RuleSubject::Call(&page), PermissionEffect::Deny).unwrap();
    for (url, refused) in [
        ("https://docs.example.com/b", true),
        ("https://docs.example.com:8443/b", true),
        ("https://kai@docs.example.com/b", true),
        ("https://docs.example.com./b", true),
        ("https://docs.example.com@evil.test/a", false),
        ("https://example.com/a", false),
    ] {
        let expected = refused.then_some(PermissionEffect::Deny);
        assert_eq!(answer(&memory, &fetch(url)), expected, "{url}");
    }
}

#[test]
fn spec_lasting_005_a_never_meets_a_tool_that_does_not_say_what_it_does() {
    for saved in ["Read", "Edit"] {
        let (_directory, memory) = open();
        let file = on_file(saved, "/home/kai/Private/a.md");
        save(&memory, RuleSubject::Call(&file), PermissionEffect::Deny).unwrap();
        let mut asked = on_file("LSP", "/home/kai/Private/b.md");
        assert_eq!(answer(&memory, &asked), Some(PermissionEffect::Deny));
        asked.kind = Some(ToolKind::Read);
        let refused = (saved == "Read").then_some(PermissionEffect::Deny);
        assert_eq!(answer(&memory, &asked), refused, "{saved}");
    }
}

#[cfg(unix)]
#[test]
fn spec_lasting_005_every_place_against_every_rule() {
    use std::path::Path;
    let places = [
        "/home",
        "/home/kai",
        "/home/kai/Notes",
        "/home/kai/Notes/a",
        "/home/kai/Notes/deep",
        "/home/kai/Notes/deep/a",
        "/home/kai/Other/a",
        "/work/a",
    ];
    let tools = [
        ("Read", ToolKind::Read),
        ("Edit", ToolKind::Edit),
        ("Grep", ToolKind::Search),
        ("LSP", ToolKind::Other),
    ];
    let folder = "/home/kai/Notes";
    let below = |place: &str| Path::new(place).starts_with(folder);
    let above = |place: &str| Path::new(folder).starts_with(place);
    for saved in ["Read", "Edit"] {
        for effect in [PermissionEffect::Allow, PermissionEffect::Deny] {
            let (_directory, memory) = open();
            let rule = on_file(saved, "/home/kai/Notes/a");
            save(&memory, RuleSubject::Call(&rule), effect).unwrap();
            for (tool, kind) in tools {
                for first in places {
                    for second in places {
                        for whole in [true, false] {
                            let mut call = on_files(tool, &[first, second]);
                            call.kind = Some(kind);
                            if !whole {
                                call.places = part_of(&call);
                            }
                            let each = [first, second];
                            let inside = |place: &str| below(place) && place != folder;
                            let covered = match (effect, saved, tool) {
                                (PermissionEffect::Allow, _, _) => {
                                    saved == tool && whole && each.into_iter().all(inside)
                                }
                                (_, "Read", "Edit") | (_, "Edit", "Read" | "Grep") => false,
                                (_, "Read", _) => each.into_iter().any(below),
                                _ => each.into_iter().any(|place| below(place) || above(place)),
                            };
                            assert_eq!(
                                answer(&memory, &call),
                                covered.then_some(effect),
                                "{saved} {effect:?} {tool} {each:?} {whole}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn spec_lasting_005_two_tools_on_one_folder_share_one_rule() {
    let (directory, memory) = open();
    let edit = on_file("Edit", "/home/kai/Notes/a.md");
    let write = on_file("Write", "/home/kai/Notes/b.md");
    save(&memory, RuleSubject::Call(&edit), PermissionEffect::Deny).unwrap();
    save(&memory, RuleSubject::Call(&write), PermissionEffect::Allow).unwrap();
    assert_eq!(answer(&memory, &edit), Some(PermissionEffect::Allow));
    let rules = memory.list(RulePrincipal::Owner).unwrap();
    assert_eq!(rules.len(), 1);
    drop(memory);
    let memory = PermissionMemory::open(&path_of(&directory), clock()).unwrap();
    assert_eq!(memory.list(RulePrincipal::Owner).unwrap(), rules);
    assert_eq!(answer(&memory, &write), Some(PermissionEffect::Allow));
    memory
        .revoke(&rules[0].id, RulePrincipal::Owner, &actor())
        .unwrap();
    assert_eq!(answer(&memory, &edit), None);
    assert_eq!(answer(&memory, &write), None);
}

#[test]
fn spec_lasting_001_two_tools_with_one_name_share_no_always() {
    let (_directory, memory) = open();
    let marked = |server: &str, tool: &str| ReviewedCall {
        mcp: Some(McpTool::new(server, tool).unwrap()),
        ..ReviewedCall::named("execute", "{}")
    };
    let known = marked("a", "b__c");
    save(&memory, RuleSubject::Call(&known), PermissionEffect::Allow).unwrap();
    assert_eq!(answer(&memory, &known), Some(PermissionEffect::Allow));
    assert_eq!(answer(&memory, &marked("a__b", "c")), None);
}

#[test]
fn spec_lasting_007_every_saved_name_reads_back() {
    let (directory, memory) = open();
    let long = "x".repeat(128);
    let call = ReviewedCall {
        mcp: Some(McpTool::new(&long, &long).unwrap()),
        ..ReviewedCall::named("execute", "{}")
    };
    let choices = memory.lasting_choices("/work", "codex", &call);
    assert_eq!(choices, LastingChoices::default());
    let about = RuleSubject::Call(&call);
    assert_eq!(
        save(&memory, about, PermissionEffect::Deny).unwrap_err(),
        RememberError::Refused
    );
    drop(memory);
    PermissionMemory::open(&path_of(&directory), clock()).unwrap();
}

fn never_always() -> Vec<ReviewedCall> {
    let own = |name: &str| ReviewedCall::named(name, "{}");
    let marked = |server: &str, tool: &str, arguments: &str| ReviewedCall {
        names_a_tool: false,
        mcp: Some(McpTool::new(server, tool).unwrap()),
        ..ReviewedCall::named(
            "execute",
            format!(r#"{{"server":"{server}","tool":"{tool}","arguments":{arguments}}}"#),
        )
    };
    let secret = r#"{"command":"ls","secrets":["TOKEN"]}"#;
    let machine = r#"{"command":"ls","reason":"why"}"#;
    vec![
        marked("nessa", "shell", r#"{"command":"git push","reason":"why"}"#),
        marked("nessa-secrets", "run_with_secrets", secret),
        marked("nessa-machines", "run_on_machine", machine),
        ReviewedCall::named("mcp__nessa-secrets__run_with_secrets", secret),
        ReviewedCall::named("mcp__nessa-machines__run_on_machine", machine),
        bash("git push"),
        bash("cd sub && git -C . push origin main --force"),
        own("mcp__nessa-machines__machine_job"),
        own("mcp__nessa-machines__send_file_to_machine"),
        own("mcp__nessa-agents__publish_page"),
        own("mcp__nessa-agents__publish_file"),
        own("mcp__nessa-agents__request_access"),
        own("mcp__nessa-bookmarks__change_bookmarks"),
    ]
}

#[test]
fn spec_lasting_004_never_saved_as_always() {
    let (_directory, memory) = open();
    for call in never_always() {
        assert_eq!(
            memory.lasting_choices("/work", "claude", &call).always,
            None,
            "{call:?}"
        );
        let about = RuleSubject::Call(&call);
        assert_eq!(
            save(&memory, about, PermissionEffect::Allow).unwrap_err(),
            RememberError::Refused,
            "{call:?}"
        );
    }
    assert!(memory.list(RulePrincipal::Owner).unwrap().is_empty());
}

#[test]
fn spec_lasting_005_never_wins() {
    let (_directory, memory) = open();
    let (outer, inner) = (
        on_file("Edit", "/work/a.md"),
        on_file("Edit", "/home/kai/Notes/a.md"),
    );
    save(&memory, RuleSubject::Call(&inner), PermissionEffect::Deny).unwrap();
    save(&memory, RuleSubject::Call(&outer), PermissionEffect::Allow).unwrap();
    save(
        &memory,
        RuleSubject::Call(&on_file("Edit", "/home/kai/Notes/deep/a.md")),
        PermissionEffect::Allow,
    )
    .unwrap();
    for real in ["/home/kai/Notes/deep/b.md", "/home/kai/Notes/.hidden/b.md"] {
        let call = on_file("Write", real);
        assert_eq!(
            answer(&memory, &call),
            Some(PermissionEffect::Deny),
            "{real}"
        );
    }
    let both = on_files("apply_patch", &["/work/a.md", "/home/kai/Notes/b.md"]);
    assert_eq!(answer(&memory, &both), Some(PermissionEffect::Deny));
    let mut part = both;
    part.places = part_of(&part);
    assert_eq!(answer(&memory, &part), Some(PermissionEffect::Deny));
    let read = on_file("Read", "/home/kai/Private/a.md");
    save(&memory, RuleSubject::Call(&read), PermissionEffect::Deny).unwrap();
    for folder in ["/home/kai/Private", "/home/kai/Private/deep"] {
        let search = on_file("Grep", folder);
        assert_eq!(answer(&memory, &search), Some(PermissionEffect::Deny));
    }
    assert_eq!(answer(&memory, &on_file("Grep", "/work")), None);
    let push = bash("git push");
    save(&memory, RuleSubject::Call(&push), PermissionEffect::Deny).unwrap();
    let mut loosened = push;
    loosened.arguments_json = r#"{"command":"git push","dangerouslyDisableSandbox":true}"#.into();
    assert_eq!(answer(&memory, &loosened), Some(PermissionEffect::Deny));
}

const BEFORE: &str = "
DROP TABLE permission_rule;
DROP TABLE permission_rule_audit;
CREATE TABLE permission_rule (
    id TEXT PRIMARY KEY NOT NULL, revision TEXT NOT NULL, workspace TEXT NOT NULL,
    source TEXT NOT NULL, tool TEXT NOT NULL, site TEXT NOT NULL, effect TEXT NOT NULL,
    granted_principal TEXT NOT NULL, granted_surface TEXT NOT NULL,
    granted_request TEXT NOT NULL, UNIQUE (workspace, source, tool, site)
);
CREATE TABLE permission_rule_audit (
    record_id TEXT PRIMARY KEY NOT NULL, rule_id TEXT NOT NULL, revision TEXT NOT NULL,
    workspace TEXT NOT NULL, source TEXT NOT NULL, tool TEXT NOT NULL, site TEXT NOT NULL,
    before_effect TEXT NOT NULL, after_effect TEXT NOT NULL, cause TEXT NOT NULL,
    principal_id TEXT NOT NULL, surface_id TEXT NOT NULL, request_id TEXT NOT NULL,
    observed_at_ms INTEGER NOT NULL
);
INSERT INTO permission_rule VALUES
    ('bash', '2', '/work', 'claude', 'Bash', '', 'allow', 'owner', 's', 'r'),
    ('edit', '1', '/work', 'claude', 'Edit', '', 'allow', 'owner', 's', 'r'),
    ('fetch', '1', '/work', 'claude', 'WebFetch', '', 'deny', 'owner', 's', 'r'),
    ('shell', '1', '/work', 'claude', 'mcp__nessa__shell', '', 'allow', 'owner', 's', 'r'),
    ('codex-shell', '1', '/work', 'codex', 'mcp.nessa.shell', '', 'allow', 'owner', 's', 'r'),
    ('agent', '1', '/work', 'claude', 'Agent', '', 'allow', 'owner', 's', 'r'),
    ('app', '1', '/work', 'claude', 'mcp__linear__create', '', 'allow', 'owner', 's', 'r'),
    ('tabs', '1', '/work', 'claude', 'browser_tabs', 'wiki.test', 'allow', 'owner', 's', 'r'),
    ('site', '1', '/work', 'claude', 'browser_read', 'wiki.test', 'allow', 'owner', 's', 'r');
INSERT INTO permission_rule_audit VALUES
    ('grant:site:1', 'site', '1', '/work', 'claude', 'browser_read', 'wiki.test',
     'absent', 'allow', 'grant', 'owner', 's', 'r', 1);
PRAGMA user_version = 3;
";

#[test]
fn spec_lasting_006_old_always_is_dropped() {
    let (directory, memory) = open();
    drop(memory);
    let path = path_of(&directory);
    Connection::open(&path)
        .unwrap()
        .execute_batch(BEFORE)
        .unwrap();
    for _ in 0..2 {
        let memory = PermissionMemory::open(&path, clock()).unwrap();
        let left: Vec<_> = memory
            .list(RulePrincipal::Owner)
            .unwrap()
            .into_iter()
            .map(|rule| (rule.id, rule.reach))
            .collect();
        let expected = [
            ("fetch", RuleReach::Tool),
            ("app", RuleReach::Tool),
            ("site", RuleReach::Site("wiki.test".to_owned())),
        ];
        assert_eq!(left, expected.map(|(id, reach)| (id.to_owned(), reach)));
        assert_eq!(answer(&memory, &bash("ls")), None);
        assert_eq!(
            answer(&memory, &fetch("https://docs.example.com")),
            Some(PermissionEffect::Deny)
        );
        let audits = lock(&memory.rules).store.audits().unwrap();
        assert_eq!(audits.len(), 7);
        assert_eq!(audits[0].reach, "site");
        let dropped = ["bash", "edit", "shell", "codex-shell", "agent", "tabs"];
        for (audit, id) in audits[1..].iter().zip(dropped) {
            assert_eq!(audit.rule_id, id);
            assert_eq!(audit.cause, "too-broad");
            assert_eq!(
                (&*audit.before_effect, &*audit.after_effect),
                ("allow", "absent")
            );
            assert_eq!(
                (&*audit.principal_id, &*audit.request_id),
                ("nessa", "narrow-rules")
            );
        }
    }
}

#[test]
fn spec_lasting_007_the_choice_says_what_it_covers() {
    let (_directory, memory) = open();
    let mut kind_only = ReviewedCall::named("other", "{}");
    kind_only.names_a_tool = false;
    for (call, always, never) in [
        (
            bash("npm test"),
            Some("Always allow this command"),
            Some("Never allow this command"),
        ),
        (bash("git push"), None, Some("Never allow this command")),
        (
            on_file("Read", "/home/kai/Documents/a.md"),
            Some("Always allow reading in kai/Documents"),
            Some("Never allow reading in kai/Documents"),
        ),
        (
            on_file("Edit", "/work/src/a.rs"),
            Some("Always allow changes in this project"),
            Some("Never allow changes in this project"),
        ),
        (
            fetch("https://docs.example.com/a"),
            Some("Always allow fetching this site"),
            Some("Never allow fetching this site"),
        ),
        (
            ReviewedCall::named("mcp__linear__create", "{}"),
            Some("Always allow create in linear"),
            Some("Never allow create in linear"),
        ),
        (timer(), None, None),
        (kind_only, None, None),
    ] {
        let expected = LastingChoices {
            always: always.map(str::to_owned),
            never: never.map(str::to_owned),
        };
        assert_eq!(
            memory.lasting_choices("/work", "claude", &call),
            expected,
            "{call:?}"
        );
    }
}

#[test]
fn spec_lasting_001_a_rule_answers_a_tool_by_its_one_name() {
    let (_directory, memory) = open();
    let create = ReviewedCall::named("mcp.linear.create", "{}");
    save(&memory, RuleSubject::Call(&create), PermissionEffect::Deny).unwrap();
    let marked = ReviewedCall {
        names_a_tool: false,
        mcp: Some(McpTool::new("linear", "create").unwrap()),
        ..ReviewedCall::named("execute", "{}")
    };
    assert_eq!(answer(&memory, &marked), Some(PermissionEffect::Deny));
    let other = ReviewedCall::named("mcp__linear__delete", "{}");
    assert_eq!(answer(&memory, &other), None);
}

#[test]
fn spec_lasting_007_nothing_is_offered_that_would_not_be_saved() {
    let (_directory, memory) = open();
    for each in 0..super::MAX_RULES {
        let call = bash(&format!("echo {each}"));
        save(&memory, RuleSubject::Call(&call), PermissionEffect::Allow).unwrap();
    }
    let offered = |command| memory.lasting_choices("/work", "claude", &bash(command));
    assert_eq!(offered("ls"), LastingChoices::default());
    assert!(offered("echo 1").never.is_some());
}
