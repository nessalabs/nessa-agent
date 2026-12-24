use nessa_contract_sessions::shapes::{
    ProjectRuleHistoryEntry, ProjectRuleProposal, ProjectRuleRecord, ProjectRuleSource,
};
use nessa_conversation::application::{
    ProjectRuleProposalView, StoredProjectRule, StoredRuleSource,
};

fn source(source: StoredRuleSource) -> ProjectRuleSource {
    ProjectRuleSource {
        kind: source.kind,
        label: source.label,
        ask_id: source.ask_id,
        assumption: source.assumption.map(u64::from),
        vision_url: source.vision_url,
        content_hash: source.content_hash,
    }
}

pub(super) fn rule(rule: StoredProjectRule) -> ProjectRuleRecord {
    let history = (!rule.history.is_empty()).then(|| {
        rule.history
            .into_iter()
            .map(|entry| ProjectRuleHistoryEntry {
                revision: entry.rev,
                action: entry.action,
                actor: entry.actor_id,
                at_ms: entry.at_ms,
                text: entry.text,
            })
            .collect()
    });
    ProjectRuleRecord {
        rule_id: rule.id,
        project_id: rule.project_id,
        text: rule.text,
        state: rule.state.as_str().to_owned(),
        revision: rule.rev,
        source: source(rule.source),
        updated_at_ms: rule.updated_at_ms,
        history,
    }
}

pub(crate) fn proposal(view: ProjectRuleProposalView) -> ProjectRuleProposal {
    ProjectRuleProposal {
        proposal_id: view.proposal.id,
        project_id: view.proposal.project_id,
        text: view.proposal.proposed_text,
        proposer: view.proposal.proposer,
        source: source(view.proposal.source),
        rule_id: view.proposal.rule_id,
        base_revision: view.proposal.base_rev,
        stale: view.stale,
        created_at_ms: view.proposal.created_at_ms,
    }
}
