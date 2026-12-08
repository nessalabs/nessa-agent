use nessa_backup::application::{
    InventoryAction, InventoryCapturePolicyEvaluator, InventoryCause, InventoryDecision,
    InventoryFacts, RestoreAction, RestoreFacts, RestorePolicyEvaluator,
};
use nessa_backup::infrastructure::CedarInventoryPolicy;
use nessa_policy_table::{check, policies, Change, Decision, Row};

const SCHEMA: &str = include_str!("../../nessa-backup/src/infrastructure/cedar/schema.json");
const POLICIES: &str = include_str!("../../nessa-backup/src/infrastructure/cedar/policies.cedar");

#[derive(Clone, Copy)]
enum Ask {
    Inventory(InventoryAction),
    Restore(RestoreAction),
}

struct Request {
    kind: &'static str,
    cause: InventoryCause,
    ask: Ask,
}

const KINDS: [&str; 7] = [
    "gateway",
    "person",
    "surface",
    "device",
    "peer",
    "environment-peer",
    "worker",
];

fn expected(request: &Request) -> Decision {
    let allowed = matches!(
        (request.ask, request.kind, request.cause),
        (
            Ask::Inventory(InventoryAction::Record),
            "gateway",
            InventoryCause::CommittedFence
        ) | (
            Ask::Inventory(InventoryAction::Capture),
            "person" | "surface",
            InventoryCause::Operator
        ) | (
            Ask::Restore(_),
            "person" | "surface",
            InventoryCause::Operator
        )
    );
    if allowed {
        Decision::Allow
    } else {
        Decision::Deny
    }
}

fn rows() -> Vec<Row<Request>> {
    let asks = [
        Ask::Inventory(InventoryAction::Record),
        Ask::Inventory(InventoryAction::Capture),
        Ask::Restore(RestoreAction::Stage),
        Ask::Restore(RestoreAction::Accept),
        Ask::Restore(RestoreAction::Fetch),
    ];
    let mut table = Vec::new();
    for ask in asks {
        for kind in KINDS {
            for cause in [InventoryCause::CommittedFence, InventoryCause::Operator] {
                let request = Request { kind, cause, ask };
                let action = match ask {
                    Ask::Inventory(action) => action.as_str(),
                    Ask::Restore(action) => action.as_str(),
                };
                let name = format!("{kind} {action} {}", cause.as_str());
                let expected = expected(&request);
                table.push(Row::new(name, request, expected));
            }
        }
    }
    table
}

fn decide(policy: &CedarInventoryPolicy, row: &Row<Request>) -> Decision {
    let request = &row.request;
    let decision = match request.ask {
        Ask::Inventory(action) => InventoryCapturePolicyEvaluator::evaluate(
            policy,
            &InventoryFacts {
                kind: request.kind,
                cause: request.cause,
                action,
            },
        ),
        Ask::Restore(action) => RestorePolicyEvaluator::evaluate(
            policy,
            &RestoreFacts {
                kind: request.kind,
                cause: request.cause,
                action,
            },
        ),
    };
    match decision {
        InventoryDecision::Allow { .. } => Decision::Allow,
        InventoryDecision::Deny(_) => Decision::Deny,
    }
}

#[test]
fn the_backup_table_catches_every_mutant_but_the_redundant_forbids() {
    let report = check(
        POLICIES,
        |policies| CedarInventoryPolicy::from_sources(SCHEMA, policies),
        &rows(),
        decide,
    );
    assert!(report.unnamed.is_empty(), "{:?}", report.unnamed);
    assert!(
        report.original_failures.is_empty(),
        "{:?}",
        report.original_failures
    );
    assert!(report.invalid().is_empty(), "{:?}", report.invalid());
    let survivors: Vec<String> = report.survivors().iter().map(ToString::to_string).collect();
    let refusals: Vec<String> = report
        .outcomes
        .iter()
        .filter(|outcome| outcome.mutant.change == Change::Dropped)
        .filter(|outcome| outcome.mutant.policy.contains(".refuse."))
        .map(|outcome| outcome.mutant.to_string())
        .collect();
    assert_eq!(refusals.len(), 8);
    assert_eq!(survivors, refusals);
}

#[test]
fn the_splitter_finds_the_policies_cedar_parses() {
    let cedar: cedar_policy::PolicySet = POLICIES.parse().expect("the backup policies parse");
    let mut from_cedar: Vec<(String, bool)> = cedar
        .policies()
        .map(|policy| {
            (
                policy.annotation("id").unwrap_or_default().to_string(),
                policy.effect() == cedar_policy::Effect::Permit,
            )
        })
        .collect();
    let mut from_splitter: Vec<(String, bool)> = policies(POLICIES)
        .into_iter()
        .map(|policy| {
            (
                policy.id.unwrap_or_default(),
                policy.effect == nessa_policy_table::Effect::Permit,
            )
        })
        .collect();
    from_cedar.sort();
    from_splitter.sort();
    assert_eq!(from_splitter, from_cedar);
}
