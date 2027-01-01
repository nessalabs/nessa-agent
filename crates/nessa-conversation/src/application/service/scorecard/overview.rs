use super::{
    super::reading::changes::ConversationChanges, ConversationCaller, ConversationError,
    ConversationService, ScorecardChanges, ScorecardExternalWait, ScorecardOverview,
};
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_changes::application::ChangesRead;
use nessa_chat_ports::scorecard::{
    assemble_scorecard_overview, extract_session_tool_facts, fallback_changes,
    sum_snapshot_usd_cost_micros, ScorecardOverviewInputs,
};
use nessa_conversation_core::{scorecard::ScorecardAction, ConversationId};

impl ConversationService {
    pub async fn scorecard_overview(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
    ) -> Result<ScorecardOverview, ConversationError> {
        let _admission = self.admit().await?;
        let target = self
            .authorize_scorecard(&caller, &session_id, ScorecardAction::Overview, None)
            .await?;
        let now_ms = self.inner.clock.unix_milliseconds();
        let snapshot = self.scorecard_snapshot(&session_id, &caller).await?;
        let live_turn_ids = self.live_unfinished_turn_ids(&session_id, &caller).await;
        let tool_facts = extract_session_tool_facts(snapshot.as_ref(), &live_turn_ids);
        let (waiting_tool, waiting_question, app_waits) =
            self.live_waiting_prompts(&session_id, &caller).await;
        let changes = self
            .resolve_scorecard_changes(&session_id, tool_facts.diff_totals)
            .await;
        let cost_micros = self
            .resolve_scorecard_cost_micros(
                target.record.organization(),
                &session_id,
                snapshot.as_ref(),
            )
            .await;
        let decisions = self
            .inner
            .summaries
            .decisions(&session_id)
            .await
            .map(|d| d.decisions)
            .unwrap_or_default();
        let conv_str = session_id.to_string();
        Ok(assemble_scorecard_overview(ScorecardOverviewInputs {
            snapshot: snapshot.as_ref(),
            tool_facts: &tool_facts,
            live_turn_ids: &live_turn_ids,
            waiting_tool,
            waiting_question,
            app_waits: &app_waits,
            decisions: &decisions,
            changes,
            cost_micros,
            store: self.scorecard_store().map(|s| s.as_ref()),
            org_id: target.record.organization().as_str(),
            conv_id: &conv_str,
            now_ms,
        }))
    }

    async fn live_waiting_prompts(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> (Option<String>, Option<String>, Vec<ScorecardExternalWait>) {
        let map_waits = |apps: &crate::application::service::AppReviews| {
            apps.waits()
                .into_iter()
                .map(|w| ScorecardExternalWait {
                    execution_id: w.execution_id,
                    tool_name: w.tool_name,
                    requested_at_ms: w.requested_at_ms,
                    ended_at_ms: w.ended_at_ms,
                })
                .collect::<Vec<_>>()
        };
        let mut waiting_tool = None;
        let mut waiting_question = None;
        let mut app_waits = Vec::new();
        if let Some(live) = self.live_now(id, caller).await.ok().flatten() {
            app_waits = map_waits(&live.app_reviews);
            waiting_tool = live
                .app_reviews
                .entries()
                .into_iter()
                .next()
                .map(|e| e.tool_name)
                .or_else(|| {
                    live.permission(|_| true).and_then(|p| {
                        p.waits().map(|waits| {
                            let raw = waits.content.tool_name();
                            if raw.trim().is_empty() {
                                waits.content.title().unwrap_or("Permission").to_owned()
                            } else {
                                raw.to_owned()
                            }
                        })
                    })
                });
            waiting_question = live.question(|_| true).and_then(|q| {
                q.waits().map(|waits| {
                    waits
                        .question
                        .questions()
                        .first()
                        .map_or_else(|| waits.question.message(), |f| f.prompt())
                        .to_owned()
                })
            });
        } else if let Some(apps) = self.inner.records.with(id, |kept| kept.apps.clone()) {
            app_waits = map_waits(&apps);
        }
        if waiting_question.is_none() {
            if let Ok(Some(summary)) = self.inner.summaries.load(id).await {
                waiting_question = summary
                    .ask()
                    .filter(|a| a.shown_at_ms.is_some())
                    .map(|a| a.question.clone());
            }
        }
        (waiting_tool, waiting_question, app_waits)
    }

    async fn resolve_scorecard_changes(
        &self,
        id: &ConversationId,
        fallback_diffs: Option<(u64, u64)>,
    ) -> Option<ScorecardChanges> {
        if let Ok(ConversationChanges::Read(ChangesRead::Ready(page))) =
            self.scorecard_git_changes(id).await
        {
            let (additions, deletions) =
                page.listing.files().iter().fold((0u64, 0u64), |(a, d), f| {
                    (a.saturating_add(f.additions), d.saturating_add(f.deletions))
                });
            return Some(ScorecardChanges {
                additions,
                deletions,
            });
        }
        fallback_changes(fallback_diffs)
    }

    async fn scorecard_git_changes(
        &self,
        id: &ConversationId,
    ) -> Result<ConversationChanges, super::super::reading::changes::ChangesFailure> {
        let changes = self.changes_service()?;
        Ok(match self.conversation_folder(id).await? {
            super::super::ConversationFolder::Folder(folder) => {
                let with = self.compared_with(id, &folder).await?;
                ConversationChanges::Read(changes.read(&folder, with.as_ref()).await?)
            }
            super::super::ConversationFolder::Elsewhere => ConversationChanges::Elsewhere,
            super::super::ConversationFolder::Missing => {
                ConversationChanges::Read(ChangesRead::FolderMissing)
            }
        })
    }

    async fn resolve_scorecard_cost_micros(
        &self,
        org_id: &nessa_auth_ports::domain::OrganizationId,
        id: &ConversationId,
        snapshot: Option<&SessionSnapshot>,
    ) -> Option<u64> {
        if let Some(reader) = self.inner.scorecard.cost_reader.as_ref() {
            if let Ok(Some(cost)) = reader.conversation_cost_micros(org_id, id).await {
                return Some(cost);
            }
        }
        snapshot.and_then(sum_snapshot_usd_cost_micros)
    }
}
