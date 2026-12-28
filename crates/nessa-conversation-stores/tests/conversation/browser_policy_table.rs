use nessa_policy_table::{Decision, Row};

use super::CedarBrowserPolicyEvaluator;
use crate::application::{
    BrowserDecision, BrowserPolicyEvaluator, BrowserReview, BrowserUse, RulePrincipal,
};
use crate::domain::{AgentAccess, BrowserTool, ChatAccess, Site};

const SCHEMA: &str = include_str!("../../src/infrastructure/browser_policy/cedar/schema.json");
const POLICIES: &str = include_str!("../../src/infrastructure/browser_policy/cedar/policies.cedar");

#[derive(Clone, Copy)]
enum Ask {
    Use {
        who: RulePrincipal,
        access: AgentAccess,
        gateway_local: bool,
        listed: bool,
    },
    Skip {
        who: RulePrincipal,
        tool: BrowserTool,
        mode: ChatAccess,
    },
}

fn site() -> Site {
    Site::parse("wiki.corp.example").unwrap()
}

fn rows() -> Vec<Row<Ask>> {
    use AgentAccess::{LocalGatewayOnly, Off, On};
    use Ask::{Skip, Use};
    use BrowserTool::{Act, Navigate, Read, Screenshot, Tabs};
    use ChatAccess::{Ask as Asked, Auto, Full};
    use Decision::{Allow, Deny};
    use RulePrincipal::{Grant, Owner};
    let mut rows = vec![
        Row::new(
            "owner on a listed site",
            Use {
                who: Owner,
                access: On,
                gateway_local: false,
                listed: true,
            },
            Allow,
        ),
        Row::new(
            "owner on the local gateway for a listed site",
            Use {
                who: Owner,
                access: LocalGatewayOnly,
                gateway_local: true,
                listed: true,
            },
            Allow,
        ),
        Row::new(
            "local-only access from another gateway",
            Use {
                who: Owner,
                access: LocalGatewayOnly,
                gateway_local: false,
                listed: true,
            },
            Deny,
        ),
        Row::new(
            "owner when agent access is off",
            Use {
                who: Owner,
                access: Off,
                gateway_local: true,
                listed: true,
            },
            Deny,
        ),
        Row::new(
            "owner when the site is not listed",
            Use {
                who: Owner,
                access: On,
                gateway_local: true,
                listed: false,
            },
            Deny,
        ),
        Row::new(
            "local gateway when the site is not listed",
            Use {
                who: Owner,
                access: LocalGatewayOnly,
                gateway_local: true,
                listed: false,
            },
            Deny,
        ),
        Row::new(
            "a shared chat when agent access is on",
            Use {
                who: Grant,
                access: On,
                gateway_local: true,
                listed: true,
            },
            Deny,
        ),
        Row::new(
            "a shared chat on the local gateway",
            Use {
                who: Grant,
                access: LocalGatewayOnly,
                gateway_local: true,
                listed: true,
            },
            Deny,
        ),
    ];
    for tool in BrowserTool::ALL {
        rows.push(Row::new(
            format!("full access skips {}", tool.name()),
            Skip {
                who: Owner,
                tool,
                mode: Full,
            },
            Allow,
        ));
        rows.push(Row::new(
            format!("ask asks {}", tool.name()),
            Skip {
                who: Owner,
                tool,
                mode: Asked,
            },
            Deny,
        ));
    }
    for tool in [Tabs, Read, Screenshot, Navigate] {
        rows.push(Row::new(
            format!("auto skips {}", tool.name()),
            Skip {
                who: Owner,
                tool,
                mode: Auto,
            },
            Allow,
        ));
    }
    rows.push(Row::new(
        "auto asks browser_act",
        Skip {
            who: Owner,
            tool: Act,
            mode: Auto,
        },
        Deny,
    ));
    for mode in [Auto, Full] {
        rows.push(Row::new(
            format!("a shared chat does not skip a read in {mode:?}"),
            Skip {
                who: Grant,
                tool: Read,
                mode,
            },
            Deny,
        ));
    }
    rows
}

fn decide(evaluator: &CedarBrowserPolicyEvaluator, row: &Row<Ask>) -> Decision {
    let decision = match row.request {
        Ask::Use {
            who,
            access,
            gateway_local,
            listed,
        } => {
            let site = site();
            let allowed = if listed {
                vec![site.clone()]
            } else {
                Vec::new()
            };
            evaluator
                .use_browser(BrowserUse {
                    principal: who,
                    site: &site,
                    agent_access: access,
                    gateway_local,
                    allowed_sites: &allowed,
                })
                .unwrap()
        }
        Ask::Skip { who, tool, mode } => evaluator
            .skip_review(BrowserReview {
                principal: who,
                tool,
                mode,
            })
            .unwrap(),
    };
    match decision {
        BrowserDecision::Allow { .. } => Decision::Allow,
        BrowserDecision::Refuse { .. } => Decision::Deny,
    }
}

#[test]
fn browser_policies_change_a_row_when_weakened() {
    let report = nessa_policy_table::check(
        POLICIES,
        |policies| CedarBrowserPolicyEvaluator::from_sources(SCHEMA, policies),
        &rows(),
        decide,
    );
    report.assert_every_policy_caught(&[]);
}

#[test]
fn every_browser_tool_is_named_where_a_policy_matches_it() {
    let rules = include_str!("../../src/infrastructure/permission_rules/cedar/rules.cedar");
    for tool in BrowserTool::ALL {
        assert!(
            rules.contains(tool.name()),
            "{} is missing from the grant forbids",
            tool.name()
        );
    }
    for tool in [
        BrowserTool::Tabs,
        BrowserTool::Read,
        BrowserTool::Screenshot,
        BrowserTool::Navigate,
    ] {
        assert!(
            POLICIES.contains(tool.name()),
            "{} is missing from browser.skipReview",
            tool.name()
        );
    }
}
