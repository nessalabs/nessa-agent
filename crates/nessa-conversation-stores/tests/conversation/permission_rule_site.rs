use std::sync::Arc;

use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::PermissionEffect;
use nessa_agent_domain::agent_execution::permissions::TurnStanding;
use nessa_agent_domain::agent_execution::tools::McpTool;
use nessa_agent_ports::agent_execution::permissions::{
    ActionContext, PermissionCaller, PermissionRules, RememberError, RememberRequest,
    ReviewedMcpCall,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_data::local::rusqlite::Connection;
use nessa_data::local::OpenError;

use super::{lock, PermissionMemory, RulesOpenError};
use crate::application::{PermissionRuleCatalog, RulePrincipal};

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
    let execution = ExecutionId::new("turn-1").unwrap();
    memory.arm("conversation", &execution, TurnStanding::OwnerPresent);
    memory.remember(RememberRequest {
        workspace: "/work",
        source: "claude",
        tool,
        site,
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
    assert_eq!(listed[0].site.as_deref(), Some("wiki.corp.example"));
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
    assert_eq!(audits[0].site, "wiki.corp.example");
    assert_eq!(
        memory
            .settle(
                PermissionCaller::Owner,
                "/work",
                "claude",
                "browser_read",
                Some("wiki.corp.example"),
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
            "browser_read",
            Some("grafana.acme.example"),
        )
        .is_none());
    assert!(memory
        .settle(PermissionCaller::Owner, "/work", "claude", "Bash", None)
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
    assert!(listed.iter().any(|rule| {
        rule.site.as_deref() == Some("grafana.acme.example") && rule.effect == "allow"
    }));
    assert!(listed.iter().any(|rule| {
        rule.id == wiki.reference().rule_id()
            && rule.site.as_deref() == Some("wiki.corp.example")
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
    assert_eq!(replacement.site, "wiki.corp.example");
    assert!(memory
        .revoke(
            grafana.reference().rule_id(),
            RulePrincipal::Owner,
            &actor()
        )
        .unwrap());
    let left = memory.list(RulePrincipal::Owner).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].site.as_deref(), Some("wiki.corp.example"));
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
    assert_eq!(revoked.site, "grafana.acme.example");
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
            .settle(PermissionCaller::Owner, "/work", "claude", tool, Some(site))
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
    assert_eq!(granted.site, "expenses.test");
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
            expected: 3,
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
            id, revision, workspace, source, tool, site, effect,
            granted_principal, granted_surface, granted_request
         ) VALUES (
            'pr_bad', '1', '/work', 'claude', 'browser_read', 'not a host', 'allow',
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
            "SELECT site FROM permission_rule WHERE id = 'pr_bad'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(site, "not a host");
}

#[test]
fn a_smuggled_site_on_bash_is_listed_and_does_not_settle() {
    let (directory, memory) = open();
    drop(memory);
    let path = path_of(&directory);
    let db = Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO permission_rule (
            id, revision, workspace, source, tool, site, effect,
            granted_principal, granted_surface, granted_request
         ) VALUES (
            'pr_bash', '1', '/work', 'claude', 'Bash', 'wiki.corp.example', 'allow',
            'owner', 'surface', 'request'
         )",
        [],
    )
    .unwrap();
    drop(db);
    let memory = PermissionMemory::open(&path, clock()).unwrap();
    assert!(memory
        .settle(
            PermissionCaller::Owner,
            "/work",
            "claude",
            "Bash",
            Some("wiki.corp.example"),
        )
        .is_none());
    assert!(memory
        .settle(PermissionCaller::Owner, "/work", "claude", "Bash", None)
        .is_none());
    let listed = memory.list(RulePrincipal::Owner).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "pr_bash");
    assert_eq!(listed[0].tool, "Bash");
    assert_eq!(listed[0].site.as_deref(), Some("wiki.corp.example"));
    assert!(memory
        .revoke("pr_bash", RulePrincipal::Owner, &actor())
        .unwrap());
    assert!(memory.list(RulePrincipal::Owner).unwrap().is_empty());
    let audits = lock(&memory.rules).store.audits().unwrap();
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].cause, "revoke");
    assert_eq!(audits[0].before_effect, "allow");
    assert_eq!(audits[0].after_effect, "absent");
    assert_eq!(audits[0].principal_id, "owner");
    assert_eq!(audits[0].request_id, "request");
    assert_eq!(audits[0].rule_id, "pr_bash");
    assert_eq!(audits[0].site, "wiki.corp.example");
}

#[test]
fn a_smuggled_tabs_rule_is_listed_and_does_not_settle() {
    let (directory, memory) = open();
    drop(memory);
    let path = path_of(&directory);
    let db = Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO permission_rule (
            id, revision, workspace, source, tool, site, effect,
            granted_principal, granted_surface, granted_request
         ) VALUES (
            'pr_tabs', '1', '/work', 'claude', 'browser_tabs', 'wiki.corp.example', 'allow',
            'owner', 'surface', 'request'
         )",
        [],
    )
    .unwrap();
    drop(db);
    let memory = PermissionMemory::open(&path, clock()).unwrap();
    assert!(memory
        .settle(
            PermissionCaller::Owner,
            "/work",
            "claude",
            "browser_tabs",
            Some("wiki.corp.example"),
        )
        .is_none());
    let listed = memory.list(RulePrincipal::Owner).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "pr_tabs");
    assert_eq!(listed[0].tool, "browser_tabs");
    assert_eq!(listed[0].site.as_deref(), Some("wiki.corp.example"));
    assert!(memory
        .revoke("pr_tabs", RulePrincipal::Owner, &actor())
        .unwrap());
    assert!(memory.list(RulePrincipal::Owner).unwrap().is_empty());
    let audits = lock(&memory.rules).store.audits().unwrap();
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].cause, "revoke");
    assert_eq!(audits[0].before_effect, "allow");
    assert_eq!(audits[0].after_effect, "absent");
    assert_eq!(audits[0].principal_id, "owner");
    assert_eq!(audits[0].request_id, "request");
    assert_eq!(audits[0].rule_id, "pr_tabs");
    assert_eq!(audits[0].site, "wiki.corp.example");
}

fn history(arguments: &str) -> ReviewedMcpCall {
    ReviewedMcpCall {
        name: "mcp__nessa-agents__read_transcript".to_owned(),
        tool: McpTool::new("nessa-agents", "read_transcript").unwrap(),
        arguments_json: arguments.to_owned(),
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
    for effect in [PermissionEffect::Allow, PermissionEffect::Deny] {
        let (_directory, memory) = open();
        remember(&memory, &history("{}").name, None, effect).unwrap();
        let turn = armed(&memory, "turn", TurnStanding::OwnerPresent);
        let read = |workspace| {
            memory.settle_own_call("conversation", &turn, workspace, "claude", &history("{}"))
        };
        assert_eq!(read("/work").is_some(), effect == PermissionEffect::Allow);
        assert!(read("/other").is_some());
    }
}

fn timer() -> ReviewedMcpCall {
    ReviewedMcpCall {
        name: "mcp__nessa-workflows__schedule_message".to_owned(),
        tool: McpTool::new("nessa-workflows", "schedule_message").unwrap(),
        arguments_json: r#"{"text":"Time's up","inMinutes":5}"#.to_owned(),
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
