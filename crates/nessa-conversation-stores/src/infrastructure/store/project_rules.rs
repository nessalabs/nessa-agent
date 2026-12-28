use super::{failed, unreadable};
use crate::application::{
    ConversationError, HelperSettingsChange, HelperSettingsFlags, HelperSettingsKey,
    ProjectRuleWrite, ProjectRuleWriteOutcome, StoredHelperSettings, StoredProjectRule,
    StoredProjectRuleHistoryEntry, StoredProjectRuleProposal, StoredRuleQuestion, StoredRuleSource,
};
use nessa_conversation_core::decision_helper::EasyChoices;
use nessa_conversation_core::project_rules::{
    next_rule_transition, normalize_topic_key, rules_are_personal, RuleMutationKind, RuleState,
    RuleWriteError, ALL_PROJECTS, MAX_PROJECT_RULES, MAX_RULE_HISTORY_PER_RULE, MAX_RULE_PROPOSALS,
};
use nessa_conversation_core::ConversationId;
use nessa_data::local::rusqlite::{
    params, Connection, Error as SqliteError, ErrorCode, OptionalExtension, Row,
    TransactionBehavior,
};

use crate::domain::ChannelId;

const RULE_COLUMNS: &str = "rule_id, project_id, text, state, revision, source_json, topic_key, created_by, created_at_ms, updated_by, updated_at_ms";
const PROPOSAL_COLUMNS: &str = "proposal_id, project_id, rule_id, base_rev, proposed_text, proposer, source_json, state, created_at_ms, resolved_by, resolved_at_ms";
const QUESTION_COLUMNS: &str = "project_id, owner_scope, ask_id, conversation_id, source_ask_id, topic_key, rule_id, base_rev, rule_text, question, state, created_at_ms, resolved_at_ms";

fn map_write_error(error: RuleWriteError) -> ConversationError {
    match error {
        RuleWriteError::NotFound => ConversationError::RuleNotFound,
        RuleWriteError::StaleRevision { .. } | RuleWriteError::AlreadyTerminal => {
            ConversationError::RuleStale
        }
        RuleWriteError::RevisionOverflow => ConversationError::RuleLimitReached,
    }
}

fn to_i64(value: u64) -> Result<i64, ConversationError> {
    i64::try_from(value).map_err(|_| ConversationError::InvalidInput)
}

fn from_i64(value: i64) -> Result<u64, ConversationError> {
    u64::try_from(value).map_err(|_| ConversationError::Metadata)
}

fn decode_rule_row(row: &Row<'_>) -> Result<Option<StoredProjectRule>, ConversationError> {
    let id: String = row.get(0).map_err(failed)?;
    let project_id: String = row.get(1).map_err(failed)?;
    let text: String = row.get(2).map_err(failed)?;
    let state_raw: String = row.get(3).map_err(failed)?;
    let rev_raw: i64 = row.get(4).map_err(failed)?;
    let source_json: String = row.get(5).map_err(failed)?;
    let topic_key: Option<String> = row.get(6).map_err(failed)?;
    let created_by: String = row.get(7).map_err(failed)?;
    let created_at_raw: i64 = row.get(8).map_err(failed)?;
    let updated_by: String = row.get(9).map_err(failed)?;
    let updated_at_raw: i64 = row.get(10).map_err(failed)?;

    let Some(state) = RuleState::parse(&state_raw) else {
        unreadable("project_rules", &id);
        return Ok(None);
    };
    let Ok(source) = serde_json::from_str::<StoredRuleSource>(&source_json) else {
        unreadable("project_rules", &id);
        return Ok(None);
    };
    Ok(Some(StoredProjectRule {
        id,
        project_id,
        text,
        state,
        rev: from_i64(rev_raw)?,
        source,
        topic_key,
        created_by,
        created_at_ms: from_i64(created_at_raw)?,
        updated_by,
        updated_at_ms: from_i64(updated_at_raw)?,
        history: Vec::new(),
    }))
}

fn load_rule_history(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
    rule_id: &str,
) -> Result<Vec<StoredProjectRuleHistoryEntry>, ConversationError> {
    let mut statement = connection
        .prepare_cached(
            "SELECT revision, action, actor_id, text, at_ms
             FROM project_rule_history
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3 AND rule_id = ?4
             ORDER BY revision ASC",
        )
        .map_err(failed)?;
    let mut rows = statement
        .query(params![organization, project_id, owner_scope, rule_id])
        .map_err(failed)?;
    let mut history = Vec::new();
    while let Some(row) = rows.next().map_err(failed)? {
        let rev: i64 = row.get(0).map_err(failed)?;
        let action: String = row.get(1).map_err(failed)?;
        let actor_id: String = row.get(2).map_err(failed)?;
        let text: String = row.get(3).map_err(failed)?;
        let at_ms: i64 = row.get(4).map_err(failed)?;
        history.push(StoredProjectRuleHistoryEntry {
            rev: from_i64(rev)?,
            action,
            actor_id,
            text,
            at_ms: from_i64(at_ms)?,
        });
    }
    Ok(history)
}

fn load_single_rule(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
    rule_id: &str,
    include_history: bool,
) -> Result<Option<StoredProjectRule>, ConversationError> {
    let mut statement = connection
        .prepare_cached(&format!(
            "SELECT {RULE_COLUMNS}
             FROM project_rules
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3 AND rule_id = ?4"
        ))
        .map_err(failed)?;
    let row = statement
        .query_row(
            params![organization, project_id, owner_scope, rule_id],
            |row| Ok(decode_rule_row(row)),
        )
        .optional()
        .map_err(failed)?;
    let Some(decoded) = row.transpose()?.flatten() else {
        return Ok(None);
    };
    let mut rule = decoded;
    if include_history {
        rule.history =
            load_rule_history(connection, organization, project_id, owner_scope, rule_id)?;
    }
    Ok(Some(rule))
}

fn decode_proposal_row(
    row: &Row<'_>,
) -> Result<Option<StoredProjectRuleProposal>, ConversationError> {
    let id: String = row.get(0).map_err(failed)?;
    let project_id: String = row.get(1).map_err(failed)?;
    let rule_id: Option<String> = row.get(2).map_err(failed)?;
    let base_rev: i64 = row.get(3).map_err(failed)?;
    let proposed_text: String = row.get(4).map_err(failed)?;
    let proposer: String = row.get(5).map_err(failed)?;
    let source_json: String = row.get(6).map_err(failed)?;
    let state: String = row.get(7).map_err(failed)?;
    let created_at_ms: i64 = row.get(8).map_err(failed)?;
    let resolved_by: Option<String> = row.get(9).map_err(failed)?;
    let resolved_at_ms: Option<i64> = row.get(10).map_err(failed)?;

    let Ok(source) = serde_json::from_str::<StoredRuleSource>(&source_json) else {
        unreadable("project_rule_proposals", &id);
        return Ok(None);
    };
    Ok(Some(StoredProjectRuleProposal {
        id,
        project_id,
        rule_id,
        base_rev: from_i64(base_rev)?,
        proposed_text,
        proposer,
        source,
        state,
        created_at_ms: from_i64(created_at_ms)?,
        resolved_by,
        resolved_at_ms: resolved_at_ms.map(from_i64).transpose()?,
    }))
}

fn decode_question_row(row: &Row<'_>) -> Result<Option<StoredRuleQuestion>, ConversationError> {
    let project_id: String = row.get(0).map_err(failed)?;
    let owner_scope: String = row.get(1).map_err(failed)?;
    let ask_id: String = row.get(2).map_err(failed)?;
    let conversation_str: String = row.get(3).map_err(failed)?;
    let source_ask_id: String = row.get(4).map_err(failed)?;
    let topic_key: String = row.get(5).map_err(failed)?;
    let rule_id: Option<String> = row.get(6).map_err(failed)?;
    let base_rev: Option<i64> = row.get(7).map_err(failed)?;
    let rule_text: String = row.get(8).map_err(failed)?;
    let question: String = row.get(9).map_err(failed)?;
    let state: String = row.get(10).map_err(failed)?;
    let created_at_ms: i64 = row.get(11).map_err(failed)?;
    let resolved_at_ms: Option<i64> = row.get(12).map_err(failed)?;

    let Ok(conversation_id) = ConversationId::new(&conversation_str) else {
        unreadable("project_rule_questions", &ask_id);
        return Ok(None);
    };
    Ok(Some(StoredRuleQuestion {
        project_id,
        owner_scope,
        ask_id,
        conversation_id,
        source_ask_id,
        topic_key,
        rule_id,
        base_rev: base_rev.map(from_i64).transpose()?,
        rule_text,
        question,
        state,
        created_at_ms: from_i64(created_at_ms)?,
        resolved_at_ms: resolved_at_ms.map(from_i64).transpose()?,
    }))
}

pub(super) fn list_project_rules(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
    include_inactive: bool,
    include_history: bool,
) -> Result<Vec<StoredProjectRule>, ConversationError> {
    let sql = if include_inactive {
        format!(
            "SELECT {RULE_COLUMNS}
             FROM project_rules
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3
             ORDER BY created_at_ms ASC, rule_id ASC"
        )
    } else {
        format!(
            "SELECT {RULE_COLUMNS}
             FROM project_rules
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3 AND state = 'confirmed'
             ORDER BY created_at_ms ASC, rule_id ASC"
        )
    };
    let mut statement = connection.prepare_cached(&sql).map_err(failed)?;
    let mut query_rows = statement
        .query(params![organization, project_id, owner_scope])
        .map_err(failed)?;
    let mut rules = Vec::new();
    while let Some(row) = query_rows.next().map_err(failed)? {
        if let Some(mut rule) = decode_rule_row(row)? {
            if include_history {
                rule.history =
                    load_rule_history(connection, organization, project_id, owner_scope, &rule.id)?;
            }
            rules.push(rule);
        }
    }
    Ok(rules)
}

pub(super) fn list_org_project_rules(
    connection: &Connection,
    organization: &str,
    owner_principal: &str,
) -> Result<Vec<StoredProjectRule>, ConversationError> {
    let mut statement = connection
        .prepare_cached(&format!(
            "SELECT {RULE_COLUMNS}
             FROM project_rules
             WHERE organization_id = ?1
               AND ((project_id NOT IN (?2, ?4) AND owner_scope = '')
                    OR (project_id IN (?2, ?4) AND owner_scope = ?3))
             ORDER BY created_at_ms ASC, rule_id ASC"
        ))
        .map_err(failed)?;
    let mut query_rows = statement
        .query(params![
            organization,
            ChannelId::DEFAULT,
            owner_principal,
            ALL_PROJECTS
        ])
        .map_err(failed)?;
    let mut rules = Vec::new();
    while let Some(row) = query_rows.next().map_err(failed)? {
        if let Some(rule) = decode_rule_row(row)? {
            rules.push(rule);
        }
    }
    Ok(rules)
}

pub(super) fn list_project_rule_proposals(
    connection: &Connection,
    organization: &str,
    project_id: Option<&str>,
    owner_principal: &str,
) -> Result<Vec<StoredProjectRuleProposal>, ConversationError> {
    let mut proposals = Vec::new();
    if let Some(project_id) = project_id {
        let owner_scope = if rules_are_personal(project_id) {
            owner_principal
        } else {
            ""
        };
        let mut statement = connection
            .prepare_cached(&format!(
                "SELECT {PROPOSAL_COLUMNS}
                 FROM project_rule_proposals
                 WHERE organization_id = ?1
                   AND project_id = ?2
                   AND owner_scope = ?3
                   AND state = 'open'
                 ORDER BY created_at_ms ASC, proposal_id ASC"
            ))
            .map_err(failed)?;
        let mut query_rows = statement
            .query(params![organization, project_id, owner_scope])
            .map_err(failed)?;
        while let Some(row) = query_rows.next().map_err(failed)? {
            if let Some(proposal) = decode_proposal_row(row)? {
                proposals.push(proposal);
            }
        }
    } else {
        let mut statement = connection
            .prepare_cached(&format!(
                "SELECT {PROPOSAL_COLUMNS}
                 FROM project_rule_proposals
                 WHERE organization_id = ?1
                   AND ((project_id NOT IN (?2, ?4) AND owner_scope = '')
                        OR (project_id IN (?2, ?4) AND owner_scope = ?3))
                   AND state = 'open'
                 ORDER BY created_at_ms ASC, proposal_id ASC"
            ))
            .map_err(failed)?;
        let mut query_rows = statement
            .query(params![
                organization,
                ChannelId::DEFAULT,
                owner_principal,
                ALL_PROJECTS
            ])
            .map_err(failed)?;
        while let Some(row) = query_rows.next().map_err(failed)? {
            if let Some(proposal) = decode_proposal_row(row)? {
                proposals.push(proposal);
            }
        }
    }
    Ok(proposals)
}

fn count_project_rules(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
) -> Result<usize, ConversationError> {
    let count: i64 = connection
        .prepare_cached(
            "SELECT COUNT(*) FROM project_rules
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3",
        )
        .map_err(failed)?
        .query_row(params![organization, project_id, owner_scope], |row| {
            row.get(0)
        })
        .map_err(failed)?;
    usize::try_from(count).map_err(|_| ConversationError::Metadata)
}

fn count_open_proposals(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
) -> Result<usize, ConversationError> {
    let count: i64 = connection
        .prepare_cached(
            "SELECT COUNT(*) FROM project_rule_proposals
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3 AND state = 'open'",
        )
        .map_err(failed)?
        .query_row(params![organization, project_id, owner_scope], |row| {
            row.get(0)
        })
        .map_err(failed)?;
    usize::try_from(count).map_err(|_| ConversationError::Metadata)
}

fn count_rule_history(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
    rule_id: &str,
) -> Result<usize, ConversationError> {
    let count: i64 = connection
        .prepare_cached(
            "SELECT COUNT(*) FROM project_rule_history
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3 AND rule_id = ?4",
        )
        .map_err(failed)?
        .query_row(
            params![organization, project_id, owner_scope, rule_id],
            |row| row.get(0),
        )
        .map_err(failed)?;
    usize::try_from(count).map_err(|_| ConversationError::Metadata)
}

struct HistoryEntry<'a> {
    organization: &'a str,
    project_id: &'a str,
    owner_scope: &'a str,
    rule_id: &'a str,
    rev: u64,
    action: &'a str,
    actor_id: &'a str,
    text: &'a str,
    at_ms: u64,
}

fn insert_history(
    connection: &Connection,
    entry: HistoryEntry<'_>,
) -> Result<(), ConversationError> {
    if count_rule_history(
        connection,
        entry.organization,
        entry.project_id,
        entry.owner_scope,
        entry.rule_id,
    )? >= MAX_RULE_HISTORY_PER_RULE
    {
        return Err(ConversationError::RuleLimitReached);
    }
    connection
        .prepare_cached(
            "INSERT INTO project_rule_history
                (organization_id, project_id, owner_scope, rule_id, revision, action, actor_id, text, at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )
        .map_err(failed)?
        .execute(params![
            entry.organization,
            entry.project_id,
            entry.owner_scope,
            entry.rule_id,
            to_i64(entry.rev)?,
            entry.action,
            entry.actor_id,
            entry.text,
            to_i64(entry.at_ms)?,
        ])
        .map_err(failed)?;
    Ok(())
}

pub(super) fn apply_project_rule_write(
    connection: &mut Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
    write: ProjectRuleWrite,
) -> Result<ProjectRuleWriteOutcome, ConversationError> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    let outcome = match write {
        ProjectRuleWrite::ConfirmNew {
            rule_id,
            base_rev,
            text,
            source,
            topic_key,
            actor_id,
            at_ms,
        } => {
            if count_project_rules(&tx, organization, project_id, owner_scope)? >= MAX_PROJECT_RULES
            {
                return Err(ConversationError::RuleLimitReached);
            }
            let transition = next_rule_transition(None, RuleMutationKind::ConfirmNew, base_rev)
                .map_err(map_write_error)?;
            let source_json =
                serde_json::to_string(&source).map_err(|_| ConversationError::InvalidInput)?;
            let final_topic_key = topic_key.unwrap_or_else(|| normalize_topic_key(&text));
            tx.prepare_cached(
                "INSERT INTO project_rules
                    (organization_id, project_id, owner_scope, rule_id, text, state, revision, source_kind, source_json, topic_key, created_by, created_at_ms, updated_by, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?11, ?12)",
            )
            .map_err(failed)?
            .execute(params![
                organization,
                project_id,
                owner_scope,
                rule_id,
                text,
                transition.next_state.as_str(),
                to_i64(transition.next_rev)?,
                source.kind,
                source_json,
                final_topic_key,
                actor_id,
                to_i64(at_ms)?,
            ])
            .map_err(failed)?;
            insert_history(
                &tx,
                HistoryEntry {
                    organization,
                    project_id,
                    owner_scope,
                    rule_id: &rule_id,
                    rev: transition.next_rev,
                    action: "confirm",
                    actor_id: &actor_id,
                    text: &text,
                    at_ms,
                },
            )?;
            let rule =
                load_single_rule(&tx, organization, project_id, owner_scope, &rule_id, true)?;
            ProjectRuleWriteOutcome {
                rule,
                proposal: None,
            }
        }
        ProjectRuleWrite::Propose {
            proposal_id,
            rule_id,
            base_rev,
            text,
            proposer,
            source,
            at_ms,
        } => {
            if count_open_proposals(&tx, organization, project_id, owner_scope)?
                >= MAX_RULE_PROPOSALS
            {
                return Err(ConversationError::RuleLimitReached);
            }
            if let Some(target_id) = rule_id.as_deref() {
                let Some(existing) =
                    load_single_rule(&tx, organization, project_id, owner_scope, target_id, false)?
                else {
                    return Err(ConversationError::RuleNotFound);
                };
                if existing.state != RuleState::Confirmed
                    || base_rev == 0
                    || existing.rev != base_rev
                {
                    return Err(ConversationError::RuleStale);
                }
            } else if base_rev != 0 {
                return Err(ConversationError::InvalidInput);
            }
            let source_json =
                serde_json::to_string(&source).map_err(|_| ConversationError::InvalidInput)?;
            tx.prepare_cached(
                "INSERT INTO project_rule_proposals
                    (organization_id, project_id, owner_scope, proposal_id, rule_id, base_rev, proposed_text, proposer, source_kind, source_json, state, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'open', ?11)",
            )
            .map_err(failed)?
            .execute(params![
                organization,
                project_id,
                owner_scope,
                proposal_id,
                rule_id,
                to_i64(base_rev)?,
                text,
                proposer,
                source.kind,
                source_json,
                to_i64(at_ms)?,
            ])
            .map_err(failed)?;
            let proposal = StoredProjectRuleProposal {
                id: proposal_id,
                project_id: project_id.to_owned(),
                rule_id,
                base_rev,
                proposed_text: text,
                proposer,
                source,
                state: "open".to_owned(),
                created_at_ms: at_ms,
                resolved_by: None,
                resolved_at_ms: None,
            };
            ProjectRuleWriteOutcome {
                rule: None,
                proposal: Some(proposal),
            }
        }
        ProjectRuleWrite::AcceptProposal {
            proposal_id,
            new_rule_id,
            expected_base_rev,
            override_text,
            topic_key,
            actor_id,
            at_ms,
        } => {
            let mut stmt = tx
                .prepare_cached(&format!(
                    "SELECT {PROPOSAL_COLUMNS}
                     FROM project_rule_proposals
                     WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3 AND proposal_id = ?4 AND state = 'open'"
                ))
                .map_err(failed)?;
            let Some(mut proposal) = stmt
                .query_row(
                    params![organization, project_id, owner_scope, proposal_id],
                    |row| Ok(decode_proposal_row(row)),
                )
                .optional()
                .map_err(failed)?
                .transpose()?
                .flatten()
            else {
                return Err(ConversationError::RuleNotFound);
            };
            drop(stmt);

            let final_text = override_text.unwrap_or_else(|| proposal.proposed_text.clone());
            let final_topic_key = topic_key.unwrap_or_else(|| normalize_topic_key(&final_text));
            let target_rule_id = if let Some(existing_id) = proposal.rule_id.clone() {
                if let Some(caller_base) = expected_base_rev {
                    if caller_base != proposal.base_rev {
                        return Err(ConversationError::RuleStale);
                    }
                }
                let Some(existing) = load_single_rule(
                    &tx,
                    organization,
                    project_id,
                    owner_scope,
                    &existing_id,
                    false,
                )?
                else {
                    return Err(ConversationError::RuleStale);
                };
                let transition = next_rule_transition(
                    Some((existing.state, existing.rev)),
                    RuleMutationKind::AcceptProposal,
                    Some(proposal.base_rev),
                )
                .map_err(map_write_error)?;
                tx.prepare_cached(
                    "UPDATE project_rules
                     SET text = ?1, state = ?2, revision = ?3, topic_key = ?4, updated_by = ?5, updated_at_ms = ?6
                     WHERE organization_id = ?7 AND project_id = ?8 AND owner_scope = ?9 AND rule_id = ?10 AND revision = ?11",
                )
                .map_err(failed)?
                .execute(params![
                    final_text,
                    transition.next_state.as_str(),
                    to_i64(transition.next_rev)?,
                    final_topic_key,
                    actor_id,
                    to_i64(at_ms)?,
                    organization,
                    project_id,
                    owner_scope,
                    existing_id,
                    to_i64(existing.rev)?,
                ])
                .map_err(failed)?;
                insert_history(
                    &tx,
                    HistoryEntry {
                        organization,
                        project_id,
                        owner_scope,
                        rule_id: &existing_id,
                        rev: transition.next_rev,
                        action: "edit",
                        actor_id: &actor_id,
                        text: &final_text,
                        at_ms,
                    },
                )?;
                existing_id
            } else {
                if count_project_rules(&tx, organization, project_id, owner_scope)?
                    >= MAX_PROJECT_RULES
                {
                    return Err(ConversationError::RuleLimitReached);
                }
                let transition = next_rule_transition(
                    None,
                    RuleMutationKind::AcceptProposal,
                    expected_base_rev.or(Some(proposal.base_rev)),
                )
                .map_err(map_write_error)?;
                let source_json = serde_json::to_string(&proposal.source)
                    .map_err(|_| ConversationError::InvalidInput)?;
                tx.prepare_cached(
                    "INSERT INTO project_rules
                        (organization_id, project_id, owner_scope, rule_id, text, state, revision, source_kind, source_json, topic_key, created_by, created_at_ms, updated_by, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?11, ?12)",
                )
                .map_err(failed)?
                .execute(params![
                    organization,
                    project_id,
                    owner_scope,
                    new_rule_id,
                    final_text,
                    transition.next_state.as_str(),
                    to_i64(transition.next_rev)?,
                    proposal.source.kind,
                    source_json,
                    final_topic_key,
                    actor_id,
                    to_i64(at_ms)?,
                ])
                .map_err(failed)?;
                insert_history(
                    &tx,
                    HistoryEntry {
                        organization,
                        project_id,
                        owner_scope,
                        rule_id: &new_rule_id,
                        rev: transition.next_rev,
                        action: "confirm",
                        actor_id: &actor_id,
                        text: &final_text,
                        at_ms,
                    },
                )?;
                new_rule_id
            };

            tx.prepare_cached(
                "UPDATE project_rule_proposals
                 SET state = 'accepted', resolved_by = ?1, resolved_at_ms = ?2
                 WHERE organization_id = ?3 AND project_id = ?4 AND owner_scope = ?5 AND proposal_id = ?6 AND state = 'open'",
            )
            .map_err(failed)?
            .execute(params![
                actor_id,
                to_i64(at_ms)?,
                organization,
                project_id,
                owner_scope,
                proposal.id,
            ])
            .map_err(failed)?;
            proposal.state = "accepted".to_owned();
            proposal.resolved_by = Some(actor_id);
            proposal.resolved_at_ms = Some(at_ms);

            let rule = load_single_rule(
                &tx,
                organization,
                project_id,
                owner_scope,
                &target_rule_id,
                true,
            )?;
            ProjectRuleWriteOutcome {
                rule,
                proposal: Some(proposal),
            }
        }
        ProjectRuleWrite::RejectProposal {
            proposal_id,
            actor_id,
            at_ms,
        } => {
            let mut stmt = tx
                .prepare_cached(&format!(
                    "SELECT {PROPOSAL_COLUMNS}
                     FROM project_rule_proposals
                     WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3 AND proposal_id = ?4 AND state = 'open'"
                ))
                .map_err(failed)?;
            let Some(mut proposal) = stmt
                .query_row(
                    params![organization, project_id, owner_scope, proposal_id],
                    |row| Ok(decode_proposal_row(row)),
                )
                .optional()
                .map_err(failed)?
                .transpose()?
                .flatten()
            else {
                return Err(ConversationError::RuleNotFound);
            };
            drop(stmt);
            tx.prepare_cached(
                "UPDATE project_rule_proposals
                 SET state = 'rejected', resolved_by = ?1, resolved_at_ms = ?2
                 WHERE organization_id = ?3 AND project_id = ?4 AND owner_scope = ?5 AND proposal_id = ?6 AND state = 'open'",
            )
            .map_err(failed)?
            .execute(params![
                actor_id,
                to_i64(at_ms)?,
                organization,
                project_id,
                owner_scope,
                proposal.id,
            ])
            .map_err(failed)?;
            proposal.state = "rejected".to_owned();
            proposal.resolved_by = Some(actor_id);
            proposal.resolved_at_ms = Some(at_ms);
            ProjectRuleWriteOutcome {
                rule: None,
                proposal: Some(proposal),
            }
        }
        ProjectRuleWrite::Edit {
            rule_id,
            base_rev,
            text,
            topic_key,
            actor_id,
            at_ms,
        } => {
            let existing =
                load_single_rule(&tx, organization, project_id, owner_scope, &rule_id, false)?;
            let current = existing.as_ref().map(|rule| (rule.state, rule.rev));
            let transition = next_rule_transition(current, RuleMutationKind::Edit, Some(base_rev))
                .map_err(map_write_error)?;
            let final_topic_key = topic_key.unwrap_or_else(|| normalize_topic_key(&text));
            let updated = tx
                .prepare_cached(
                    "UPDATE project_rules
                     SET text = ?1, state = ?2, revision = ?3, topic_key = ?4, updated_by = ?5, updated_at_ms = ?6
                     WHERE organization_id = ?7 AND project_id = ?8 AND owner_scope = ?9 AND rule_id = ?10 AND revision = ?11",
                )
                .map_err(failed)?
                .execute(params![
                    text,
                    transition.next_state.as_str(),
                    to_i64(transition.next_rev)?,
                    final_topic_key,
                    actor_id,
                    to_i64(at_ms)?,
                    organization,
                    project_id,
                    owner_scope,
                    rule_id,
                    to_i64(base_rev)?,
                ])
                .map_err(failed)?;
            if updated == 0 {
                return Err(ConversationError::RuleStale);
            }
            insert_history(
                &tx,
                HistoryEntry {
                    organization,
                    project_id,
                    owner_scope,
                    rule_id: &rule_id,
                    rev: transition.next_rev,
                    action: "edit",
                    actor_id: &actor_id,
                    text: &text,
                    at_ms,
                },
            )?;
            let rule =
                load_single_rule(&tx, organization, project_id, owner_scope, &rule_id, true)?;
            ProjectRuleWriteOutcome {
                rule,
                proposal: None,
            }
        }
        ProjectRuleWrite::Retire {
            rule_id,
            base_rev,
            actor_id,
            at_ms,
        } => {
            let existing =
                load_single_rule(&tx, organization, project_id, owner_scope, &rule_id, false)?;
            let current = existing.as_ref().map(|rule| (rule.state, rule.rev));
            let transition =
                next_rule_transition(current, RuleMutationKind::Retire, Some(base_rev))
                    .map_err(map_write_error)?;
            let existing_text = existing
                .as_ref()
                .map(|rule| rule.text.clone())
                .ok_or(ConversationError::RuleNotFound)?;
            let updated = tx
                .prepare_cached(
                    "UPDATE project_rules
                     SET state = ?1, revision = ?2, updated_by = ?3, updated_at_ms = ?4
                     WHERE organization_id = ?5 AND project_id = ?6 AND owner_scope = ?7 AND rule_id = ?8 AND revision = ?9",
                )
                .map_err(failed)?
                .execute(params![
                    transition.next_state.as_str(),
                    to_i64(transition.next_rev)?,
                    actor_id,
                    to_i64(at_ms)?,
                    organization,
                    project_id,
                    owner_scope,
                    rule_id,
                    to_i64(base_rev)?,
                ])
                .map_err(failed)?;
            if updated == 0 {
                return Err(ConversationError::RuleStale);
            }
            insert_history(
                &tx,
                HistoryEntry {
                    organization,
                    project_id,
                    owner_scope,
                    rule_id: &rule_id,
                    rev: transition.next_rev,
                    action: "retire",
                    actor_id: &actor_id,
                    text: &existing_text,
                    at_ms,
                },
            )?;
            let rule =
                load_single_rule(&tx, organization, project_id, owner_scope, &rule_id, true)?;
            ProjectRuleWriteOutcome {
                rule,
                proposal: None,
            }
        }
        ProjectRuleWrite::Decline {
            rule_id,
            new_rule_id,
            base_rev,
            text,
            source,
            topic_key,
            actor_id,
            at_ms,
        } => {
            if let Some(target_id) = rule_id {
                let existing = load_single_rule(
                    &tx,
                    organization,
                    project_id,
                    owner_scope,
                    &target_id,
                    false,
                )?
                .ok_or(ConversationError::RuleNotFound)?;
                let transition = next_rule_transition(
                    Some((existing.state, existing.rev)),
                    RuleMutationKind::Decline,
                    base_rev,
                )
                .map_err(map_write_error)?;
                let final_text = text.unwrap_or(existing.text);
                let final_topic_key = topic_key
                    .or(existing.topic_key)
                    .unwrap_or_else(|| normalize_topic_key(&final_text));
                let updated = tx
                    .prepare_cached(
                        "UPDATE project_rules
                         SET text = ?1, state = ?2, revision = ?3, topic_key = ?4, updated_by = ?5, updated_at_ms = ?6
                         WHERE organization_id = ?7 AND project_id = ?8 AND owner_scope = ?9 AND rule_id = ?10 AND revision = ?11",
                    )
                    .map_err(failed)?
                    .execute(params![
                        final_text,
                        transition.next_state.as_str(),
                        to_i64(transition.next_rev)?,
                        final_topic_key,
                        actor_id,
                        to_i64(at_ms)?,
                        organization,
                        project_id,
                        owner_scope,
                        target_id,
                        to_i64(existing.rev)?,
                    ])
                    .map_err(failed)?;
                if updated == 0 {
                    return Err(ConversationError::RuleStale);
                }
                insert_history(
                    &tx,
                    HistoryEntry {
                        organization,
                        project_id,
                        owner_scope,
                        rule_id: &target_id,
                        rev: transition.next_rev,
                        action: "decline",
                        actor_id: &actor_id,
                        text: &final_text,
                        at_ms,
                    },
                )?;
                let rule =
                    load_single_rule(&tx, organization, project_id, owner_scope, &target_id, true)?;
                ProjectRuleWriteOutcome {
                    rule,
                    proposal: None,
                }
            } else {
                let final_text = text.ok_or(ConversationError::InvalidInput)?;
                if count_project_rules(&tx, organization, project_id, owner_scope)?
                    >= MAX_PROJECT_RULES
                {
                    return Err(ConversationError::RuleLimitReached);
                }
                let transition = next_rule_transition(None, RuleMutationKind::Decline, base_rev)
                    .map_err(map_write_error)?;
                let source_json =
                    serde_json::to_string(&source).map_err(|_| ConversationError::InvalidInput)?;
                let final_topic_key = topic_key.unwrap_or_else(|| normalize_topic_key(&final_text));
                tx.prepare_cached(
                    "INSERT INTO project_rules
                        (organization_id, project_id, owner_scope, rule_id, text, state, revision, source_kind, source_json, topic_key, created_by, created_at_ms, updated_by, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?11, ?12)",
                )
                .map_err(failed)?
                .execute(params![
                    organization,
                    project_id,
                    owner_scope,
                    new_rule_id,
                    final_text,
                    transition.next_state.as_str(),
                    to_i64(transition.next_rev)?,
                    source.kind,
                    source_json,
                    final_topic_key,
                    actor_id,
                    to_i64(at_ms)?,
                ])
                .map_err(failed)?;
                insert_history(
                    &tx,
                    HistoryEntry {
                        organization,
                        project_id,
                        owner_scope,
                        rule_id: &new_rule_id,
                        rev: transition.next_rev,
                        action: "decline",
                        actor_id: &actor_id,
                        text: &final_text,
                        at_ms,
                    },
                )?;
                let rule = load_single_rule(
                    &tx,
                    organization,
                    project_id,
                    owner_scope,
                    &new_rule_id,
                    true,
                )?;
                ProjectRuleWriteOutcome {
                    rule,
                    proposal: None,
                }
            }
        }
    };
    tx.commit().map_err(failed)?;
    Ok(outcome)
}

pub(super) fn record_rule_question(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
    row: StoredRuleQuestion,
) -> Result<(), ConversationError> {
    let result = connection
        .prepare_cached(
            "INSERT INTO project_rule_questions
                (organization_id, project_id, owner_scope, ask_id, conversation_id, source_ask_id, topic_key, rule_id, base_rev, rule_text, question, state, created_at_ms, resolved_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        )
        .map_err(failed)?
        .execute(params![
            organization,
            project_id,
            owner_scope,
            row.ask_id,
            row.conversation_id.to_string(),
            row.source_ask_id,
            row.topic_key,
            row.rule_id,
            row.base_rev.map(to_i64).transpose()?,
            row.rule_text,
            row.question,
            row.state,
            to_i64(row.created_at_ms)?,
            row.resolved_at_ms.map(to_i64).transpose()?,
        ]);
    match result {
        Ok(_) => Ok(()),
        Err(SqliteError::SqliteFailure(err, _))
            if matches!(err.code, ErrorCode::ConstraintViolation) =>
        {
            Err(ConversationError::RuleQuestionNotAllowed)
        }
        Err(other) => Err(failed(other)),
    }
}

pub(super) fn open_rule_questions(
    connection: &Connection,
    organization: &str,
    project_id: Option<&str>,
    owner_principal: &str,
) -> Result<Vec<StoredRuleQuestion>, ConversationError> {
    let mut questions = Vec::new();
    if let Some(project_id) = project_id {
        let owner_scope = if rules_are_personal(project_id) {
            owner_principal
        } else {
            ""
        };
        let mut stmt = connection
            .prepare_cached(&format!(
                "SELECT {QUESTION_COLUMNS}
                 FROM project_rule_questions
                 WHERE organization_id = ?1
                   AND project_id = ?2
                   AND owner_scope = ?3
                   AND state = 'open'
                 ORDER BY created_at_ms ASC, ask_id ASC"
            ))
            .map_err(failed)?;
        let mut rows = stmt
            .query(params![organization, project_id, owner_scope])
            .map_err(failed)?;
        while let Some(row) = rows.next().map_err(failed)? {
            if let Some(question) = decode_question_row(row)? {
                questions.push(question);
            }
        }
    } else {
        let mut stmt = connection
            .prepare_cached(&format!(
                "SELECT {QUESTION_COLUMNS}
                 FROM project_rule_questions
                 WHERE organization_id = ?1
                   AND ((project_id NOT IN (?2, ?4) AND owner_scope = '')
                        OR (project_id IN (?2, ?4) AND owner_scope = ?3))
                   AND state = 'open'
                 ORDER BY created_at_ms ASC, ask_id ASC"
            ))
            .map_err(failed)?;
        let mut rows = stmt
            .query(params![
                organization,
                ChannelId::DEFAULT,
                owner_principal,
                ALL_PROJECTS
            ])
            .map_err(failed)?;
        while let Some(row) = rows.next().map_err(failed)? {
            if let Some(question) = decode_question_row(row)? {
                questions.push(question);
            }
        }
    }
    Ok(questions)
}

pub(super) fn rule_question_by_ask(
    connection: &Connection,
    organization: &str,
    ask_id: &str,
) -> Result<Option<StoredRuleQuestion>, ConversationError> {
    let mut stmt = connection
        .prepare_cached(&format!(
            "SELECT {QUESTION_COLUMNS}
             FROM project_rule_questions
             WHERE organization_id = ?1 AND ask_id = ?2
             LIMIT 1"
        ))
        .map_err(failed)?;
    let row = stmt
        .query_row(params![organization, ask_id], |row| {
            Ok(decode_question_row(row))
        })
        .optional()
        .map_err(failed)?;
    Ok(row.transpose()?.flatten())
}

pub(super) fn rule_question_exists_for_source(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
    source_ask_id: &str,
) -> Result<bool, ConversationError> {
    let found: Option<i64> = connection
        .prepare_cached(
            "SELECT 1 FROM project_rule_questions
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_scope = ?3 AND source_ask_id = ?4
             LIMIT 1",
        )
        .map_err(failed)?
        .query_row(
            params![organization, project_id, owner_scope, source_ask_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)?;
    Ok(found.is_some())
}

pub(super) fn resolve_rule_question(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_scope: &str,
    resolution: crate::application::RuleQuestionResolution<'_>,
) -> Result<bool, ConversationError> {
    let updated = connection
        .prepare_cached(
            "UPDATE project_rule_questions
             SET state = ?1, rule_id = COALESCE(?2, rule_id), resolved_at_ms = ?3
             WHERE organization_id = ?4 AND project_id = ?5 AND owner_scope = ?6 AND ask_id = ?7 AND state = 'open'",
        )
        .map_err(failed)?
        .execute(params![
            resolution.state,
            resolution.rule_id,
            to_i64(resolution.at_ms)?,
            organization,
            project_id,
            owner_scope,
            resolution.ask_id,
        ])
        .map_err(failed)?;
    Ok(updated > 0)
}

pub(super) fn waiting_ask_conversations_in_project(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner_principal: Option<&str>,
) -> Result<Vec<ConversationId>, ConversationError> {
    let mut conversations = Vec::new();
    if let Some(owner) = owner_principal {
        let mut stmt = connection
            .prepare_cached(
                "SELECT DISTINCT od.conversation_id
                 FROM owner_decisions od
                 JOIN conversations c ON c.id = od.conversation_id
                 WHERE od.organization_id = ?1
                   AND (od.project_id = ?2 OR ?2 = ?4)
                   AND od.outcome IS NULL
                   AND c.owner_kind = 'person'
                   AND c.owner_id = ?3",
            )
            .map_err(failed)?;
        let mut rows = stmt
            .query(params![organization, project_id, owner, ALL_PROJECTS])
            .map_err(failed)?;
        while let Some(row) = rows.next().map_err(failed)? {
            let raw: String = row.get(0).map_err(failed)?;
            if let Ok(id) = ConversationId::new(&raw) {
                conversations.push(id);
            }
        }
    } else {
        let mut stmt = connection
            .prepare_cached(
                "SELECT DISTINCT conversation_id
                 FROM owner_decisions
                 WHERE organization_id = ?1 AND project_id = ?2 AND outcome IS NULL",
            )
            .map_err(failed)?;
        let mut rows = stmt
            .query(params![organization, project_id])
            .map_err(failed)?;
        while let Some(row) = rows.next().map_err(failed)? {
            let raw: String = row.get(0).map_err(failed)?;
            if let Ok(id) = ConversationId::new(&raw) {
                conversations.push(id);
            }
        }
    }
    Ok(conversations)
}

struct HelperSettingsRow {
    screen: i64,
    send_back: i64,
    easy_choices: String,
    easy_after_seconds: i64,
    ask_why: i64,
    rule_questions: i64,
    agent: Option<String>,
    model: Option<String>,
    rev: i64,
}

fn read_helper_row(
    connection: &Connection,
    organization: &str,
    owner: &str,
    project_key: &str,
) -> Result<Option<(HelperSettingsFlags, u64)>, ConversationError> {
    let row = connection
        .prepare_cached(
            "SELECT screen, send_back, easy_choices, easy_after_seconds, ask_why, rule_questions, agent, model, rev
             FROM helper_settings
             WHERE organization_id = ?1 AND owner_id = ?2 AND project_id = ?3",
        )
        .map_err(failed)?
        .query_row(params![organization, owner, project_key], |row| {
            Ok(HelperSettingsRow {
                screen: row.get(0)?,
                send_back: row.get(1)?,
                easy_choices: row.get(2)?,
                easy_after_seconds: row.get(3)?,
                ask_why: row.get(4)?,
                rule_questions: row.get(5)?,
                agent: row.get(6)?,
                model: row.get(7)?,
                rev: row.get(8)?,
            })
        })
        .optional()
        .map_err(failed)?;
    match row {
        None => Ok(None),
        Some(row) => Ok(Some((
            HelperSettingsFlags {
                screen: row.screen != 0,
                send_back: row.send_back != 0,
                easy_choices: EasyChoices::named(&row.easy_choices)
                    .ok_or(ConversationError::Unavailable)?,
                easy_after_seconds: u32::try_from(row.easy_after_seconds)
                    .map_err(|_| ConversationError::Unavailable)?,
                ask_why: row.ask_why != 0,
                rule_questions: row.rule_questions != 0,
                agent: row.agent,
                model: row.model,
            },
            from_i64(row.rev)?,
        ))),
    }
}

pub(super) fn helper_settings(
    connection: &Connection,
    organization: &str,
    owner: &str,
    project_id: Option<&str>,
) -> Result<StoredHelperSettings, ConversationError> {
    let (defaults, defaults_rev) = read_helper_row(connection, organization, owner, "")?
        .unwrap_or((HelperSettingsFlags::default(), 1));
    let Some(project_id) = project_id else {
        return Ok(StoredHelperSettings {
            defaults,
            own: None,
            rev: defaults_rev,
        });
    };
    let own_row = read_helper_row(connection, organization, owner, project_id)?;
    let (own, rev) = match own_row {
        Some((flags, own_rev)) => (Some(flags), own_rev.max(defaults_rev)),
        None => (None, defaults_rev),
    };
    Ok(StoredHelperSettings { defaults, own, rev })
}

pub(super) fn update_helper_settings(
    connection: &mut Connection,
    organization: &str,
    owner: &str,
    project_id: Option<&str>,
    change: HelperSettingsChange,
    base_rev: u64,
) -> Result<StoredHelperSettings, ConversationError> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    let current = helper_settings(&tx, organization, owner, project_id)?;
    if current.rev != base_rev {
        return Err(ConversationError::RuleStale);
    }
    let next_rev = current
        .rev
        .checked_add(1)
        .ok_or(ConversationError::RuleLimitReached)?;

    match (project_id, change) {
        (None, HelperSettingsChange::Set { key, value }) => {
            let mut next = current.defaults.clone();
            apply_flag_change(&mut next, key, value);
            upsert_helper_row(&tx, organization, owner, "", &next, next_rev)?;
        }
        (
            None,
            HelperSettingsChange::SetEasyChoices {
                level,
                after_seconds,
            },
        ) => {
            let mut next = current.defaults.clone();
            next.easy_choices = level;
            next.easy_after_seconds = after_seconds;
            upsert_helper_row(&tx, organization, owner, "", &next, next_rev)?;
        }
        (None, HelperSettingsChange::SetModel { agent, model }) => {
            let mut next = current.defaults.clone();
            next.agent = Some(agent);
            next.model = Some(model);
            upsert_helper_row(&tx, organization, owner, "", &next, next_rev)?;
        }
        (None, HelperSettingsChange::ClearModel) => {
            let mut next = current.defaults.clone();
            next.agent = None;
            next.model = None;
            upsert_helper_row(&tx, organization, owner, "", &next, next_rev)?;
        }
        (None, HelperSettingsChange::Inherit | HelperSettingsChange::Own) => {
            return Err(ConversationError::InvalidInput);
        }
        (Some(project), HelperSettingsChange::Inherit) => {
            tx.prepare_cached(
                "DELETE FROM helper_settings
                 WHERE organization_id = ?1 AND owner_id = ?2 AND project_id = ?3",
            )
            .map_err(failed)?
            .execute(params![organization, owner, project])
            .map_err(failed)?;
            upsert_helper_row(&tx, organization, owner, "", &current.defaults, next_rev)?;
        }
        (Some(project), HelperSettingsChange::Own) => {
            let next = current
                .own
                .clone()
                .unwrap_or_else(|| current.defaults.clone());
            upsert_helper_row(&tx, organization, owner, project, &next, next_rev)?;
        }
        (Some(project), HelperSettingsChange::Set { key, value }) => {
            let mut next = current
                .own
                .clone()
                .unwrap_or_else(|| current.defaults.clone());
            apply_flag_change(&mut next, key, value);
            upsert_helper_row(&tx, organization, owner, project, &next, next_rev)?;
        }
        (
            Some(project),
            HelperSettingsChange::SetEasyChoices {
                level,
                after_seconds,
            },
        ) => {
            let mut next = current
                .own
                .clone()
                .unwrap_or_else(|| current.defaults.clone());
            next.easy_choices = level;
            next.easy_after_seconds = after_seconds;
            upsert_helper_row(&tx, organization, owner, project, &next, next_rev)?;
        }
        (Some(project), HelperSettingsChange::SetModel { agent, model }) => {
            let mut next = current
                .own
                .clone()
                .unwrap_or_else(|| current.defaults.clone());
            next.agent = Some(agent);
            next.model = Some(model);
            upsert_helper_row(&tx, organization, owner, project, &next, next_rev)?;
        }
        (Some(project), HelperSettingsChange::ClearModel) => {
            let mut next = current
                .own
                .clone()
                .unwrap_or_else(|| current.defaults.clone());
            next.agent = None;
            next.model = None;
            upsert_helper_row(&tx, organization, owner, project, &next, next_rev)?;
        }
    }

    let updated = helper_settings(&tx, organization, owner, project_id)?;
    tx.commit().map_err(failed)?;
    Ok(updated)
}

fn apply_flag_change(flags: &mut HelperSettingsFlags, key: HelperSettingsKey, value: bool) {
    match key {
        HelperSettingsKey::Screen => flags.screen = value,
        HelperSettingsKey::SendBack => flags.send_back = value,
        HelperSettingsKey::AskWhy => flags.ask_why = value,
        HelperSettingsKey::RuleQuestions => flags.rule_questions = value,
    }
}

fn upsert_helper_row(
    connection: &Connection,
    organization: &str,
    owner: &str,
    project_key: &str,
    flags: &HelperSettingsFlags,
    rev: u64,
) -> Result<(), ConversationError> {
    connection
        .prepare_cached(
            "INSERT INTO helper_settings (
                organization_id, owner_id, project_id, rev,
                screen, send_back, easy_choices, easy_after_seconds, ask_why, rule_questions,
                agent, model
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT (organization_id, owner_id, project_id) DO UPDATE SET
                 rev = excluded.rev,
                 screen = excluded.screen,
                 send_back = excluded.send_back,
                 easy_choices = excluded.easy_choices,
                 easy_after_seconds = excluded.easy_after_seconds,
                 ask_why = excluded.ask_why,
                 rule_questions = excluded.rule_questions,
                 agent = excluded.agent,
                 model = excluded.model",
        )
        .map_err(failed)?
        .execute(params![
            organization,
            owner,
            project_key,
            to_i64(rev)?,
            i64::from(flags.screen),
            i64::from(flags.send_back),
            flags.easy_choices.name(),
            i64::from(flags.easy_after_seconds),
            i64::from(flags.ask_why),
            i64::from(flags.rule_questions),
            flags.agent.as_deref(),
            flags.model.as_deref(),
        ])
        .map_err(failed)?;
    Ok(())
}

pub(super) fn delete_project_rule_rows(
    connection: &Connection,
    organization: &str,
    project_id: &str,
) -> Result<(), ConversationError> {
    connection
        .prepare_cached(
            "DELETE FROM project_rule_questions
             WHERE organization_id = ?1 AND project_id = ?2",
        )
        .map_err(failed)?
        .execute(params![organization, project_id])
        .map_err(failed)?;
    connection
        .prepare_cached(
            "DELETE FROM project_rule_proposals
             WHERE organization_id = ?1 AND project_id = ?2",
        )
        .map_err(failed)?
        .execute(params![organization, project_id])
        .map_err(failed)?;
    connection
        .prepare_cached(
            "DELETE FROM project_rule_history
             WHERE organization_id = ?1 AND project_id = ?2",
        )
        .map_err(failed)?
        .execute(params![organization, project_id])
        .map_err(failed)?;
    connection
        .prepare_cached(
            "DELETE FROM project_rules
             WHERE organization_id = ?1 AND project_id = ?2",
        )
        .map_err(failed)?
        .execute(params![organization, project_id])
        .map_err(failed)?;
    connection
        .prepare_cached(
            "DELETE FROM helper_notes
             WHERE organization_id = ?1 AND project_id = ?2",
        )
        .map_err(failed)?
        .execute(params![organization, project_id])
        .map_err(failed)?;
    connection
        .prepare_cached(
            "DELETE FROM channel_helpers
             WHERE organization_id = ?1 AND project_id = ?2",
        )
        .map_err(failed)?
        .execute(params![organization, project_id])
        .map_err(failed)?;
    if !project_id.is_empty() {
        connection
            .prepare_cached(
                "DELETE FROM helper_settings
                 WHERE organization_id = ?1 AND project_id = ?2",
            )
            .map_err(failed)?
            .execute(params![organization, project_id])
            .map_err(failed)?;
    }
    Ok(())
}
