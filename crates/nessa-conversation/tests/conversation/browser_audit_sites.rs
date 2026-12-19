use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;

use super::stored;
use crate::application::{BrowserAuditOutcome, BrowserAuditRecord, ConversationCaller};

#[test]
fn spec_bread_005_a_tab_card_keeps_every_site_it_asked_about() {
    let sites: Vec<String> = (0..40).map(|n| format!("site{n}.example")).collect();
    let record = BrowserAuditRecord {
        operation_id: "call".into(),
        caller: ConversationCaller {
            organization_id: OrganizationId::new("org").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "surface".into(),
            action_id: "call".into(),
            person: None,
        },
        conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        execution: "turn-1".into(),
        call: "call".into(),
        tool: "browser_tabs".into(),
        tab: None,
        site: None,
        policies: Vec::new(),
        basis: None,
        outcome: BrowserAuditOutcome::ReviewAsked {
            sites: sites.clone(),
        },
    };
    let row = stored(&record);
    let kept: Vec<String> = serde_json::from_value(row["outcome"]["sites"].clone()).unwrap();
    assert_eq!(kept, sites);
    assert_eq!(row["outcome"]["sitesAsked"], 40);
}
