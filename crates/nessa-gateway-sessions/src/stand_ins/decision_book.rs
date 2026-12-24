use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_conversation::application::{
    is_against_recommendation, ConversationCaller, DecisionExplainOutcome, DecisionLogEntry,
    DecisionLogPageResult, DecisionOverview, DecisionOverviewTotals, DecisionsRead,
    HelperSettingsChange, HelperSettingsFlags, HelperSettingsKey, StoredDecisionLogRow,
    StoredHelperQueue, StoredHelperSettings,
};
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::{
    is_interaction_key, DecisionActor, OwnerAsk, OwnerDecision, OwnerDecisionOutcome, SettleKind,
    Settlement, MAX_AUTO_PICK_SECONDS, MIN_AUTO_PICK_SECONDS,
};

use crate::decisions::{ChatDecisions, DecisionHelper, DecisionHistory, Explanation, LogPage};
use crate::door::Opened;
use crate::failed::Failed;

type Person = (String, String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookFault {
    Breaks,
    LosesTheAnswer,
}

#[derive(Clone, Debug)]
struct Page {
    row: StoredDecisionLogRow,
    paused: bool,
}

#[derive(Debug, Default)]
struct Book {
    pages: Vec<Page>,
    settings: HashMap<(Person, String), (HelperSettingsFlags, u64)>,
    notes: Vec<(Person, String)>,
    faults: VecDeque<BookFault>,
    changed_by: Vec<ConversationCaller>,
}

#[derive(Debug, Default)]
pub struct KeptDecisionBook(Mutex<Book>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    Waiting,
    Answered,
    SentBackByHelper,
}

pub const SENT_BACK: Settlement = Settlement {
    by: DecisionActor::Helper,
    kind: SettleKind::Returned,
};

const LOST: Failed = Failed {
    code: Code::TemporarilyUnavailable,
    applied: Applied::Unknown,
};

const fn refused(code: Code) -> Failed {
    Failed {
        code,
        applied: Applied::No,
    }
}

fn person(by: &ConversationCaller) -> Person {
    (
        by.organization_id.as_str().to_owned(),
        by.answerer().as_str().to_owned(),
    )
}

fn known(project: Option<&str>) -> Result<(), Failed> {
    match project {
        None | Some("default") => Ok(()),
        Some(_) => Err(refused(Code::ChannelNotFound)),
    }
}

fn asked_of(row: &StoredDecisionLogRow, by: &ConversationCaller) -> bool {
    row.organization_id == by.organization_id.as_str()
        && row.asked_of.as_deref() == Some(by.answerer().as_str())
}

impl Book {
    fn change<T>(
        &mut self,
        by: &ConversationCaller,
        change: impl FnOnce(&mut Self) -> Result<T, Failed>,
    ) -> Result<T, Failed> {
        let fault = self.faults.pop_front();
        if fault == Some(BookFault::Breaks) {
            return Err(LOST);
        }
        let changed = change(self)?;
        self.changed_by.push(by.clone());
        match fault {
            Some(_) => Err(LOST),
            None => Ok(changed),
        }
    }

    fn look(&mut self) -> Result<&mut Self, Failed> {
        match self.faults.pop_front() {
            Some(_) => Err(Failed {
                applied: Applied::No,
                ..LOST
            }),
            None => Ok(self),
        }
    }

    fn settings_of(&self, by: &ConversationCaller, project: Option<&str>) -> StoredHelperSettings {
        let kept = |at: &str| self.settings.get(&(person(by), at.to_owned())).cloned();
        let (defaults, rev) = kept("").unwrap_or((HelperSettingsFlags::default(), 1));
        let own = project.and_then(kept);
        StoredHelperSettings {
            defaults,
            rev: own.as_ref().map_or(rev, |(_, own_rev)| rev.max(*own_rev)),
            own: own.map(|(flags, _)| flags),
        }
    }
}

impl KeptDecisionBook {
    fn book(&self) -> MutexGuard<'_, Book> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put(&self, by: &ConversationCaller, chat: &ConversationId, ask: OwnerAsk, came: Came) {
        let at_ms = ask.asked_at_ms + 1;
        let settled =
            |text, settlement| Some(OwnerDecisionOutcome::settled(&ask, text, at_ms, settlement));
        let outcome = match came {
            Came::Waiting => None,
            Came::Answered => settled("Keep", Settlement::decided(DecisionActor::Pill)),
            Came::SentBackByHelper => settled("Ask again.", SENT_BACK),
        };
        let mut book = self.book();
        let rowid = book.pages.iter().map(|page| page.row.rowid).max();
        let settled_at_ms = outcome.as_ref().map(|_| at_ms);
        book.pages.push(Page {
            row: StoredDecisionLogRow {
                rowid: rowid.unwrap_or(0) + 1,
                conversation_id: chat.clone(),
                organization_id: by.organization_id.as_str().to_owned(),
                project_id: "default".to_owned(),
                asked_at_ms: ask.asked_at_ms,
                shown_at_ms: ask.shown_at_ms,
                changes: Vec::new(),
                prediction_choice: None,
                surface_cause: None,
                reopened_ask_id: None,
                asked_of: ask.asked_of.clone(),
                settled_by_principal: settled_at_ms.map(|_| by.answerer().as_str().to_owned()),
                settled_at_ms,
                reason: None,
                explained_at_ms: None,
                ask,
                outcome,
            },
            paused: false,
        });
    }

    pub fn put_note(&self, by: &ConversationCaller, note: &str) {
        self.book().notes.push((person(by), note.to_owned()));
    }

    pub fn next(&self, fault: BookFault) {
        self.book().faults.push_back(fault);
    }

    pub fn changed_by(&self) -> Vec<ConversationCaller> {
        self.book().changed_by.clone()
    }
}

#[async_trait]
impl ChatDecisions for KeptDecisionBook {
    async fn asked_in(&self, chat: Opened) -> Result<DecisionsRead, Failed> {
        let mut book = self.book();
        let decisions = book.look()?.pages.iter().rev();
        Ok(DecisionsRead {
            decisions: decisions
                .filter(|page| {
                    page.row.conversation_id == chat.chat && asked_of(&page.row, &chat.acting)
                })
                .map(|page| OwnerDecision {
                    ask: page.row.ask.clone(),
                    outcome: page.row.outcome.clone(),
                    auto_pick_paused: page.paused,
                    auto_pick_due_at_ms: None,
                    can_show_anyway: page.row.can_show_anyway(),
                })
                .collect(),
            complete: true,
        })
    }

    async fn pause_pick(&self, chat: Opened, ask: &str, paused: bool) -> Result<bool, Failed> {
        self.book().change(&chat.acting, |book| {
            let waiting = book.pages.iter_mut().find(|page| {
                page.row.conversation_id == chat.chat
                    && page.row.ask.ask_id == ask
                    && page.row.outcome.is_none()
                    && asked_of(&page.row, &chat.acting)
                    && page.paused != paused
            });
            let found = waiting.is_some();
            if let Some(page) = waiting {
                page.paused = paused;
            }
            Ok(found)
        })
    }
}

#[async_trait]
impl DecisionHistory for KeptDecisionBook {
    async fn log(
        &self,
        by: ConversationCaller,
        page: LogPage,
    ) -> Result<DecisionLogPageResult, Failed> {
        let invalid = refused(Code::InvalidRequest);
        let before = match page.cursor {
            Some(cursor) if cursor.starts_with(|first| matches!(first, '1'..='9')) => {
                Some(cursor.parse::<i64>().map_err(|_| invalid)?)
            }
            Some(_) => return Err(invalid),
            None => None,
        };
        let limit = page.limit.unwrap_or(50);
        if !(1..=100).contains(&limit) {
            return Err(invalid);
        }
        let mut book = self.book();
        let mut rows: Vec<_> = book
            .look()?
            .pages
            .iter()
            .map(|page| &page.row)
            .filter(|row| asked_of(row, &by) && before.is_none_or(|rowid| row.rowid < rowid))
            .filter(|row| page.project.as_ref().is_none_or(|id| &row.project_id == id))
            .cloned()
            .collect();
        rows.sort_by_key(|row| -row.rowid);
        let more = rows.len() > limit;
        rows.truncate(limit);
        Ok(DecisionLogPageResult {
            next_cursor: rows
                .last()
                .filter(|_| more)
                .map(|row| row.rowid.to_string()),
            rows: rows
                .into_iter()
                .map(|row| DecisionLogEntry {
                    against_recommendation: is_against_recommendation(
                        &row.ask,
                        row.outcome.as_ref(),
                    ),
                    row,
                })
                .collect(),
        })
    }

    async fn overview(
        &self,
        by: ConversationCaller,
        project: Option<String>,
    ) -> Result<DecisionOverview, Failed> {
        let mut book = self.book();
        let book = book.look()?;
        let helper = book.settings_of(&by, project.as_deref());
        let decided = book
            .pages
            .iter()
            .filter(|page| asked_of(&page.row, &by))
            .filter(|page| project.as_ref().is_none_or(|id| &page.row.project_id == id))
            .filter(|page| matches!(page.row.outcome, Some(OwnerDecisionOutcome::Decided { .. })))
            .count() as u64;
        Ok(DecisionOverview {
            project_id: project,
            days: Vec::new(),
            totals: DecisionOverviewTotals {
                decided,
                by_you: decided,
                ..DecisionOverviewTotals::default()
            },
            projects: Vec::new(),
            recent: Vec::new(),
            proposals: Vec::new(),
            guesses: Vec::new(),
            next_question: None,
            helper,
            notes: Vec::new(),
            notes_truncated: false,
            truncated: false,
        })
    }

    async fn explain(
        &self,
        by: ConversationCaller,
        why: Explanation,
    ) -> Result<DecisionExplainOutcome, Failed> {
        self.book().change(&by, |book| {
            let reason = why.reason.trim().to_owned();
            if reason.is_empty() || !is_interaction_key(&why.ask) {
                return Err(refused(Code::InvalidRequest));
            }
            let page = book
                .pages
                .iter_mut()
                .find(|page| {
                    page.row.ask.ask_id == why.ask
                        && asked_of(&page.row, &by)
                        && why
                            .chat
                            .as_ref()
                            .is_none_or(|chat| chat == &page.row.conversation_id)
                })
                .ok_or(refused(Code::ConversationNotFound))?;
            let settled = page.row.settled_at_ms;
            let explained_at_ms = settled.ok_or(refused(Code::AskNotSettled))?;
            page.row.reason = Some(reason.clone());
            page.row.explained_at_ms = Some(explained_at_ms);
            Ok(DecisionExplainOutcome {
                ask_id: why.ask,
                reason,
                explained_at_ms,
            })
        })
    }
}

fn changed(mut flags: HelperSettingsFlags, change: HelperSettingsChange) -> HelperSettingsFlags {
    match change {
        HelperSettingsChange::Set { key, value } => {
            *match key {
                HelperSettingsKey::Screen => &mut flags.screen,
                HelperSettingsKey::SendBack => &mut flags.send_back,
                HelperSettingsKey::AskWhy => &mut flags.ask_why,
                HelperSettingsKey::RuleQuestions => &mut flags.rule_questions,
            } = value;
        }
        HelperSettingsChange::SetEasyChoices {
            level,
            after_seconds,
        } => {
            flags.easy_choices = level;
            flags.easy_after_seconds = after_seconds;
        }
        HelperSettingsChange::SetModel { agent, model } => {
            flags.agent = Some(agent);
            flags.model = Some(model);
        }
        HelperSettingsChange::ClearModel => {
            flags.agent = None;
            flags.model = None;
        }
        HelperSettingsChange::Inherit | HelperSettingsChange::Own => {}
    }
    flags
}

#[async_trait]
impl DecisionHelper for KeptDecisionBook {
    async fn settings(
        &self,
        by: ConversationCaller,
        project: Option<String>,
    ) -> Result<StoredHelperSettings, Failed> {
        let mut book = self.book();
        let book = book.look()?;
        known(project.as_deref())?;
        Ok(book.settings_of(&by, project.as_deref()))
    }

    async fn set(
        &self,
        by: ConversationCaller,
        project: Option<String>,
        change: HelperSettingsChange,
        base_rev: u64,
    ) -> Result<StoredHelperSettings, Failed> {
        self.book().change(&by, |book| {
            if base_rev == 0 {
                return Err(refused(Code::InvalidRequest));
            }
            known(project.as_deref())?;
            match &change {
                HelperSettingsChange::SetEasyChoices { after_seconds, .. }
                    if !(MIN_AUTO_PICK_SECONDS..=MAX_AUTO_PICK_SECONDS).contains(after_seconds) =>
                {
                    return Err(refused(Code::InvalidRequest))
                }
                HelperSettingsChange::SetModel { agent, .. }
                    if agent != super::offered_agent().name() =>
                {
                    return Err(refused(Code::AgentNotConfigured))
                }
                _ => {}
            }
            let now = book.settings_of(&by, project.as_deref());
            if now.rev != base_rev {
                return Err(refused(Code::RuleStale));
            }
            let place = |at: &str| (person(&by), at.to_owned());
            let flags = now.effective();
            let (at, flags) = match (project.as_deref(), change) {
                (None, HelperSettingsChange::Inherit | HelperSettingsChange::Own) => {
                    return Err(refused(Code::InvalidRequest))
                }
                (Some(own), HelperSettingsChange::Inherit) => {
                    book.settings.remove(&place(own));
                    (place(""), now.defaults)
                }
                (at, change) => (place(at.unwrap_or_default()), changed(flags, change)),
            };
            book.settings.insert(at, (flags, base_rev + 1));
            Ok(book.settings_of(&by, project.as_deref()))
        })
    }

    async fn queue(
        &self,
        by: ConversationCaller,
        project: Option<String>,
    ) -> Result<StoredHelperQueue, Failed> {
        let mut book = self.book();
        let book = book.look()?;
        known(project.as_deref())?;
        let theirs = || {
            let pages = book.pages.iter().rev();
            pages.filter(|page| asked_of(&page.row, &by))
        };
        Ok(StoredHelperQueue {
            screening: 0,
            returned: theirs()
                .filter(|page| page.row.can_show_anyway())
                .map(|page| page.row.clone())
                .collect(),
            answered: theirs()
                .filter(|page| page.row.helper_answer().is_some())
                .map(|page| page.row.clone())
                .collect(),
            truncated: false,
        })
    }

    async fn show_anyway(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        ask: String,
    ) -> Result<OwnerAsk, Failed> {
        self.book().change(&by, |book| {
            let newest = book.pages.iter().map(|page| page.row.rowid).max();
            let newest = newest.unwrap_or(0);
            let waits = book
                .pages
                .iter()
                .any(|page| page.row.conversation_id == chat && page.row.outcome.is_none());
            let page = book
                .pages
                .iter_mut()
                .find(|page| {
                    page.row.conversation_id == chat
                        && page.row.ask.ask_id == ask
                        && asked_of(&page.row, &by)
                })
                .ok_or(refused(Code::ConversationNotFound))?;
            if !page.row.can_show_anyway() {
                return Err(refused(Code::AskNotReturned));
            }
            if waits {
                return Err(refused(Code::StalePermission));
            }
            let ask_id = uuid::Uuid::new_v4().simple().to_string();
            page.row.reopened_ask_id = Some(ask_id.clone());
            let again = OwnerAsk {
                ask_id,
                shown_at_ms: Some(page.row.asked_at_ms),
                ..page.row.ask.clone()
            };
            let row = StoredDecisionLogRow {
                rowid: newest + 1,
                ask: again.clone(),
                outcome: None,
                settled_at_ms: None,
                settled_by_principal: None,
                reopened_ask_id: None,
                ..page.row.clone()
            };
            book.pages.push(Page { row, paused: false });
            Ok(again)
        })
    }

    async fn forget_note(&self, by: ConversationCaller, note: String) -> Result<bool, Failed> {
        if note.is_empty() || note.len() > 64 {
            return Err(refused(Code::InvalidRequest));
        }
        self.book().change(&by, |book| {
            let kept = book.notes.len();
            book.notes
                .retain(|theirs| theirs != &(person(&by), note.clone()));
            Ok(book.notes.len() < kept)
        })
    }
}
