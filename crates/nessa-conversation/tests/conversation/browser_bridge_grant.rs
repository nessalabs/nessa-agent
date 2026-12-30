use std::sync::Arc;

use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::PermissionEffect;
use nessa_agent_domain::agent_execution::permissions::{ReviewedCall, RuleSubject, TurnStanding};
use nessa_agent_ports::agent_execution::permissions::{
    IdlePermissionRules, PermissionCaller, PermissionRules, RememberError, RememberRequest,
};
use nessa_auth_ports::application::ports::Clock;

use super::{
    open_browser_bridge, recheck_browser_send, BridgeRefusal, BrowserFacts, BrowserSend,
    OpenBrowserBridge,
};
use crate::application::RulePrincipal;
use crate::domain::{
    AgentAccess, AnswerRefusal, BrowserBridgeGrant, BrowserBridgeRecord, ChatAccess, GrantBasis,
    GrantInitiator, Site,
};
use crate::infrastructure::PermissionMemory;

struct FixedClock;

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        1_700_000_000_000
    }
}

fn clock() -> Arc<dyn Clock> {
    Arc::new(FixedClock)
}

fn site(host: &str) -> Site {
    Site::parse(host).unwrap()
}

fn initiator() -> GrantInitiator {
    GrantInitiator::new("owner", "surface", "request").unwrap()
}

fn facts<'a>(
    host: &'a str,
    mode: ChatAccess,
    access: AgentAccess,
    gateway_local: bool,
    allowed: &'a [Site],
    revision: u64,
) -> BrowserFacts<'a> {
    BrowserFacts {
        principal: RulePrincipal::Owner,
        site: host,
        agent_access: access,
        gateway_local,
        allowed_sites: allowed,
        policy_revision: revision,
        mode,
        workspace: "/work",
        source: "claude",
    }
}

fn open_at(
    rules: &dyn PermissionRules,
    tool: &str,
    host: &str,
    mode: ChatAccess,
    revision: u64,
) -> Result<BrowserBridgeGrant, BridgeRefusal> {
    let browser = crate::infrastructure::CedarBrowserPolicyEvaluator::validated().unwrap();
    let allowed = [site("wiki.corp.example"), site("grafana.acme.example")];
    let who = initiator();
    open_browser_bridge(
        &browser,
        rules,
        OpenBrowserBridge {
            facts: facts(host, mode, AgentAccess::On, true, &allowed, revision),
            tool,
            initiator: &who,
        },
    )
}

fn send_of<'a>(
    host: &'a str,
    mode: ChatAccess,
    access: AgentAccess,
    gateway_local: bool,
    allowed: &'a [Site],
    revision: u64,
) -> BrowserSend<'a> {
    BrowserSend {
        facts: facts(host, mode, access, gateway_local, allowed, revision),
    }
}

fn recheck(
    grant: &BrowserBridgeGrant,
    rules: &dyn PermissionRules,
    send: BrowserSend<'_>,
) -> Result<(), BridgeRefusal> {
    let browser = crate::infrastructure::CedarBrowserPolicyEvaluator::validated().unwrap();
    recheck_browser_send(grant, &browser, rules, send)
}

fn memory() -> (tempfile::TempDir, PermissionMemory) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("rules");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("permission-rules.sqlite3");
    let memory = PermissionMemory::open(&path, clock()).unwrap();
    (directory, memory)
}

fn remember(memory: &PermissionMemory, tool: &str, host: Option<&str>, effect: PermissionEffect) {
    let call = ReviewedCall::named(tool, "{}");
    let execution = ExecutionId::new("turn-1").unwrap();
    memory.arm("conversation", &execution, TurnStanding::OwnerPresent);
    memory
        .remember(RememberRequest {
            workspace: "/work",
            source: "claude",
            about: match host {
                Some(site) => RuleSubject::Site { tool, site },
                None => RuleSubject::Call(&call),
            },
            effect,
            granted_by: &nessa_agent_ports::agent_execution::permissions::ActionContext::new(
                "owner", "surface", "request",
            )
            .unwrap(),
            caller: PermissionCaller::Owner,
            execution_id: &execution,
            conversation_id: "conversation",
        })
        .unwrap();
}

fn record_holds(grant: &BrowserBridgeGrant, issued: &BrowserBridgeRecord) {
    assert_eq!(grant.record(), *issued);
    assert_eq!(grant.policy_revision(), issued.policy_revision());
    assert_eq!(grant.issued(), issued.issued());
}

#[test]
fn spec_bridge_001_acts_follow_the_access_level_and_remember_one_site() {
    let (_dir, memory) = memory();
    for tool in ["browser_navigate", "browser_act"] {
        let execution = ExecutionId::new("turn-1").unwrap();
        memory.arm("conversation", &execution, TurnStanding::OwnerPresent);
        memory
            .remember(RememberRequest {
                workspace: "/work",
                source: "claude",
                about: RuleSubject::Site {
                    tool,
                    site: "wiki.corp.example",
                },
                effect: PermissionEffect::Allow,
                granted_by: &nessa_agent_ports::agent_execution::permissions::ActionContext::new(
                    "owner", "surface", "request",
                )
                .unwrap(),
                caller: PermissionCaller::Owner,
                execution_id: &execution,
                conversation_id: "conversation",
            })
            .unwrap();
        let remembered = open_at(&memory, tool, "wiki.corp.example", ChatAccess::Ask, 4).unwrap();
        assert!(matches!(remembered.basis(), GrantBasis::Remembered { .. }));
        let elsewhere = open_at(&memory, tool, "grafana.acme.example", ChatAccess::Ask, 4).unwrap();
        assert_eq!(elsewhere.basis(), &GrantBasis::Review);
    }
    let idle = IdlePermissionRules;
    let allowed = [site("wiki.corp.example")];
    for (tool, mode, basis) in [
        ("browser_navigate", ChatAccess::Ask, GrantBasis::Review),
        (
            "browser_navigate",
            ChatAccess::Auto,
            GrantBasis::AccessLevel,
        ),
        (
            "browser_navigate",
            ChatAccess::Full,
            GrantBasis::AccessLevel,
        ),
        ("browser_act", ChatAccess::Ask, GrantBasis::Review),
        ("browser_act", ChatAccess::Auto, GrantBasis::Review),
        ("browser_act", ChatAccess::Full, GrantBasis::AccessLevel),
    ] {
        let grant = open_at(&idle, tool, "wiki.corp.example", mode, 4).unwrap();
        assert_eq!(grant.basis(), &basis, "{tool} in {mode:?}");
        if basis != GrantBasis::Review {
            continue;
        }
        let issued = grant.record();
        assert_eq!(
            recheck(
                &grant,
                &idle,
                send_of(
                    "wiki.corp.example",
                    mode,
                    AgentAccess::On,
                    true,
                    &allowed,
                    4
                ),
            )
            .unwrap_err(),
            BridgeRefusal::AwaitingReview
        );
        record_holds(&grant, &issued);
        let answered = grant.clone().answer().unwrap();
        assert_eq!(answered.basis(), &GrantBasis::Explicit);
        assert_eq!(answered.issued(), &GrantBasis::Review);
        recheck(
            &answered,
            &idle,
            send_of(
                "wiki.corp.example",
                mode,
                AgentAccess::On,
                true,
                &allowed,
                4,
            ),
        )
        .unwrap();
    }
    let act = open_at(
        &idle,
        "browser_act",
        "wiki.corp.example",
        ChatAccess::Full,
        4,
    )
    .unwrap();
    assert_eq!(
        recheck(
            &act,
            &idle,
            send_of(
                "wiki.corp.example",
                ChatAccess::Auto,
                AgentAccess::On,
                true,
                &allowed,
                4
            ),
        )
        .unwrap_err(),
        BridgeRefusal::ModeChanged
    );
}

#[test]
fn rules_are_scoped_to_one_site() {
    let (_dir, memory) = memory();
    for tool in ["browser_tabs", "browser_read", "browser_screenshot"] {
        let execution = ExecutionId::new("turn-1").unwrap();
        memory.arm("conversation", &execution, TurnStanding::OwnerPresent);
        assert_eq!(
            memory
                .remember(RememberRequest {
                    workspace: "/work",
                    source: "claude",
                    about: RuleSubject::Call(&ReviewedCall::named(tool, "{}")),
                    effect: PermissionEffect::Allow,
                    granted_by:
                        &nessa_agent_ports::agent_execution::permissions::ActionContext::new(
                            "owner", "surface", "request",
                        )
                        .unwrap(),
                    caller: PermissionCaller::Owner,
                    execution_id: &execution,
                    conversation_id: "conversation",
                })
                .unwrap_err(),
            RememberError::Refused
        );
    }
    remember(
        &memory,
        "browser_read",
        Some("wiki.corp.example"),
        PermissionEffect::Allow,
    );
    let wiki = open_at(
        &memory,
        "browser_read",
        "wiki.corp.example",
        ChatAccess::Ask,
        9,
    )
    .unwrap();
    assert!(matches!(wiki.basis(), GrantBasis::Remembered { .. }));
    let other = open_at(
        &memory,
        "browser_read",
        "grafana.acme.example",
        ChatAccess::Ask,
        9,
    )
    .unwrap();
    assert_eq!(other.basis(), &GrantBasis::Review);
    let allowed = [site("wiki.corp.example"), site("grafana.acme.example")];
    let issued = wiki.record();
    assert_eq!(
        recheck(
            &wiki,
            &memory,
            send_of(
                "grafana.acme.example",
                ChatAccess::Ask,
                AgentAccess::On,
                true,
                &allowed,
                9,
            ),
        )
        .unwrap_err(),
        BridgeRefusal::OtherSite
    );
    record_holds(&wiki, &issued);
    assert!(memory
        .settle(
            PermissionCaller::Owner,
            "/work",
            "claude",
            RuleSubject::Site {
                tool: "browser_read",
                site: "grafana.acme.example"
            },
        )
        .is_none());
}

#[test]
fn a_stale_policy_revision_is_rejected_and_the_stamp_stays() {
    let idle = IdlePermissionRules;
    let grant = open_at(
        &idle,
        "browser_read",
        "wiki.corp.example",
        ChatAccess::Full,
        11,
    )
    .unwrap();
    assert_eq!(grant.basis(), &GrantBasis::AccessLevel);
    assert_eq!(grant.record().use_rules(), ["browser.use.on"]);
    assert_eq!(grant.record().principal_id(), "owner");
    assert_eq!(grant.record().surface_id(), "surface");
    assert_eq!(grant.record().request_id(), "request");
    let issued = grant.record();
    let allowed = [site("wiki.corp.example")];
    assert_eq!(
        recheck(
            &grant,
            &idle,
            send_of(
                "wiki.corp.example",
                ChatAccess::Full,
                AgentAccess::On,
                true,
                &allowed,
                12,
            ),
        )
        .unwrap_err(),
        BridgeRefusal::StaleRevision
    );
    record_holds(&grant, &issued);
    recheck(
        &grant,
        &idle,
        send_of(
            "wiki.corp.example",
            ChatAccess::Full,
            AgentAccess::On,
            true,
            &allowed,
            11,
        ),
    )
    .unwrap();
}

#[test]
fn spec_bridge_002_a_skipped_card_is_rechecked_when_the_chat_moves_to_ask() {
    let idle = IdlePermissionRules;
    let grant = open_at(
        &idle,
        "browser_read",
        "wiki.corp.example",
        ChatAccess::Full,
        3,
    )
    .unwrap();
    let issued = grant.record();
    let allowed = [site("wiki.corp.example")];
    assert_eq!(
        recheck(
            &grant,
            &idle,
            send_of(
                "wiki.corp.example",
                ChatAccess::Ask,
                AgentAccess::On,
                true,
                &allowed,
                3
            ),
        )
        .unwrap_err(),
        BridgeRefusal::ModeChanged
    );
    record_holds(&grant, &issued);
    for mode in [ChatAccess::Auto, ChatAccess::Full] {
        recheck(
            &grant,
            &idle,
            send_of(
                "wiki.corp.example",
                mode,
                AgentAccess::On,
                true,
                &allowed,
                3,
            ),
        )
        .unwrap();
    }
    recheck(
        &grant,
        &idle,
        send_of(
            "wiki.corp.example",
            ChatAccess::Full,
            AgentAccess::On,
            true,
            &allowed,
            3,
        ),
    )
    .unwrap();
    assert_eq!(
        grant.clone().answer().unwrap_err(),
        AnswerRefusal::NotReviewing
    );
}

#[test]
fn a_remembered_site_rule_still_sends_after_the_chat_leaves_full_access() {
    let (_dir, memory) = memory();
    remember(
        &memory,
        "browser_read",
        Some("wiki.corp.example"),
        PermissionEffect::Allow,
    );
    let grant = open_at(
        &memory,
        "browser_screenshot",
        "wiki.corp.example",
        ChatAccess::Full,
        5,
    )
    .unwrap();
    assert!(matches!(grant.basis(), GrantBasis::Remembered { .. }));
    let allowed = [site("wiki.corp.example")];
    recheck(
        &grant,
        &memory,
        send_of(
            "wiki.corp.example",
            ChatAccess::Ask,
            AgentAccess::On,
            true,
            &allowed,
            5,
        ),
    )
    .unwrap();
}

#[test]
fn the_organization_and_the_allowlist_and_a_shared_chat_refuse_use() {
    let idle = IdlePermissionRules;
    let browser = crate::infrastructure::CedarBrowserPolicyEvaluator::validated().unwrap();
    let who = initiator();
    let wiki = site("wiki.corp.example");
    let listed = [wiki.clone()];
    let open = |access, gateway_local, allowed: &[Site], principal| {
        let mut facts = facts(
            "wiki.corp.example",
            ChatAccess::Full,
            access,
            gateway_local,
            allowed,
            1,
        );
        facts.principal = principal;
        open_browser_bridge(
            &browser,
            &idle,
            OpenBrowserBridge {
                facts,
                tool: "browser_read",
                initiator: &who,
            },
        )
    };
    assert!(matches!(
        open(AgentAccess::Off, true, &listed, RulePrincipal::Owner).unwrap_err(),
        BridgeRefusal::UseRefused { .. }
    ));
    assert!(matches!(
        open(
            AgentAccess::LocalGatewayOnly,
            false,
            &listed,
            RulePrincipal::Owner
        )
        .unwrap_err(),
        BridgeRefusal::UseRefused { .. }
    ));
    let local = open(
        AgentAccess::LocalGatewayOnly,
        true,
        &listed,
        RulePrincipal::Owner,
    )
    .unwrap();
    assert_eq!(local.record().use_rules(), ["browser.use.local_gateway"]);
    assert!(matches!(
        open(AgentAccess::On, true, &[], RulePrincipal::Owner).unwrap_err(),
        BridgeRefusal::UseRefused { .. }
    ));
    match open(AgentAccess::On, true, &listed, RulePrincipal::Grant).unwrap_err() {
        BridgeRefusal::UseRefused { rules } => {
            assert!(rules.iter().any(|rule| rule == "browser.use.shared_chat"));
        }
        other => panic!("shared chat opened as {other:?}"),
    }
}

#[test]
fn a_deny_rule_stamps_nothing() {
    let (_dir, memory) = memory();
    remember(
        &memory,
        "browser_read",
        Some("wiki.corp.example"),
        PermissionEffect::Deny,
    );
    match open_at(
        &memory,
        "browser_tabs",
        "wiki.corp.example",
        ChatAccess::Full,
        2,
    )
    .unwrap_err()
    {
        BridgeRefusal::DeniedByRule { rule_id } => assert!(!rule_id.is_empty()),
        other => panic!("deny stamped as {other:?}"),
    }
}

#[test]
fn an_answer_keeps_the_revision_while_the_card_was_open() {
    let idle = IdlePermissionRules;
    let grant = open_at(
        &idle,
        "browser_navigate",
        "wiki.corp.example",
        ChatAccess::Ask,
        8,
    )
    .unwrap();
    let answered = grant.answer().unwrap();
    assert_eq!(answered.policy_revision(), 8);
    assert_eq!(answered.issued(), &GrantBasis::Review);
    assert_eq!(answered.basis(), &GrantBasis::Explicit);
    assert_eq!(answered.record().site(), "wiki.corp.example");
    assert_eq!(answered.record().tool(), "browser_navigate");
}

#[test]
fn a_host_that_is_not_a_site_or_a_tool_the_bridge_does_not_name_stamps_nothing() {
    let idle = IdlePermissionRules;
    assert_eq!(
        open_at(&idle, "browser_read", "not a host", ChatAccess::Full, 1).unwrap_err(),
        BridgeRefusal::InvalidSite
    );
    assert_eq!(
        open_at(&idle, "Bash", "wiki.corp.example", ChatAccess::Full, 1).unwrap_err(),
        BridgeRefusal::NotABrowserTool
    );
}

#[test]
fn spec_bread_011_cedar_refuses_exactly_the_reads_that_follow_another_rule() {
    let (_dir, memory) = memory();
    for tool in crate::domain::BrowserTool::ALL {
        if tool.rule_tool() == tool.name() {
            continue;
        }
        let execution = ExecutionId::new("turn-1").unwrap();
        memory.arm("conversation", &execution, TurnStanding::OwnerPresent);
        assert!(
            memory
                .remember(RememberRequest {
                    workspace: "/work",
                    source: "claude",
                    about: RuleSubject::Site {
                        tool: tool.name(),
                        site: "wiki.corp.example"
                    },
                    effect: PermissionEffect::Allow,
                    granted_by:
                        &nessa_agent_ports::agent_execution::permissions::ActionContext::new(
                            "owner", "surface", "request"
                        )
                        .unwrap(),
                    caller: PermissionCaller::Owner,
                    execution_id: &execution,
                    conversation_id: "conversation",
                })
                .is_err(),
            "{} settles under {}, so it may not be stored on its own",
            tool.name(),
            tool.rule_tool()
        );
    }
}
