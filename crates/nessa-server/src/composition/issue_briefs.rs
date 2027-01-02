use crate::conversation::application::{
    ConversationService, SubmissionMode, SubmissionSettled, SubmittedMessage,
};
use nessa_deployment::application::each_run;
use nessa_issues::application::{BriefRow, BriefState, IssuesService, LeadBriefs};
use nessa_sdk::executions::Initiation;
use nessa_session_view::{domain::ConversationId, view::ISSUES_SURFACE};
use nessa_timer::again::contained;
use sha2::{Digest, Sha256};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const POLL: Duration = Duration::from_secs(1);
const BATCH: usize = 8;
const RETRY_MS: i64 = 2_000;
const MAX_BACKOFF_MS: i64 = 5 * 60 * 1000;
const MAX_TEXT_BYTES: usize = 8 * 1024;
const CUT_NOTE: &str = "\n\n[Cut. read_issue has the whole description.]";

pub(super) fn brief_text(row: &BriefRow) -> String {
    let head = format!(
        "# {}\n\nYou lead issue #{} ({}). Work on it until it is done.\n\n",
        row.title.as_str(),
        row.number.get(),
        row.issue.as_str()
    );
    let foot = format!(
        "\n\nUse the nessa-issues tools: read_issue {{\"issueId\": \"{}\"}} reads the issue and \
         its comments, post_to_issue posts your plan, progress and questions to it, and \
         move_issue moves it to review when it is ready.",
        row.issue.as_str()
    );
    let body = row.description.as_str();
    if head.len() + body.len() + foot.len() <= MAX_TEXT_BYTES {
        return format!("{head}{body}{foot}");
    }
    let mut cut = MAX_TEXT_BYTES
        .saturating_sub(head.len() + foot.len() + CUT_NOTE.len())
        .min(body.len());
    while !body.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{head}{}{CUT_NOTE}{foot}", &body[..cut])
}

pub(super) struct SendKey {
    pub(super) request: String,
    pub(super) execution: String,
}

pub(super) fn send_key(row: &BriefRow) -> SendKey {
    let digest = Sha256::digest(
        format!(
            "issue-brief\n{}\n{}\n{}\n{}\n{}",
            row.owner.organization().as_str(),
            row.owner.subject().cedar_id(),
            row.issue.as_str(),
            row.assignment.0,
            row.generation
        )
        .as_bytes(),
    );
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    SendKey {
        request: format!(
            "issbrief-{}",
            digest
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        ),
        execution: uuid::Uuid::from_bytes(bytes).to_string(),
    }
}

fn backoff(attempts: u32) -> i64 {
    RETRY_MS
        .saturating_mul(1_i64 << attempts.min(16))
        .min(MAX_BACKOFF_MS)
}

pub(super) struct IssueBriefs {
    briefs: Arc<dyn LeadBriefs>,
    issues: Arc<IssuesService>,
    conversations: OnceLock<ConversationService>,
}

impl IssueBriefs {
    pub(super) fn new(briefs: Arc<dyn LeadBriefs>, issues: Arc<IssuesService>) -> Arc<Self> {
        Arc::new(Self {
            briefs,
            issues,
            conversations: OnceLock::new(),
        })
    }

    pub(super) fn attach(
        self: &Arc<Self>,
        service: ConversationService,
        scheduler: &dyn nessa_deployment::application::Scheduler,
    ) {
        if self.conversations.set(service).is_err() {
            return;
        }
        let relay = self.clone();
        scheduler.keep("issue_briefs", each_run(relay, Self::run));
    }

    fn now() -> i64 {
        nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
            })
    }

    async fn run(self: Arc<Self>) {
        loop {
            if self.pass().await < BATCH {
                nessa_timer::clock::sleep(POLL).await;
            }
        }
    }

    pub(super) async fn pass(&self) -> usize {
        let Ok(rows) = self.briefs.due_briefs(Self::now(), BATCH).await else {
            return 0;
        };
        let taken = rows.len();
        for row in rows {
            if let Err(crash) = contained(self.send(&row)).await {
                tracing::error!(%crash, assignment = row.assignment.0, "sending an issue's brief crashed; it is sent later");
                let now = Self::now();
                let later = now + backoff(row.attempts);
                let _ = self.briefs.defer_brief(row.assignment, later, now).await;
            }
        }
        taken
    }

    async fn send(&self, row: &BriefRow) {
        let Some(service) = self.conversations.get().cloned() else {
            return;
        };
        if !matches!(
            self.briefs.brief_state(row.assignment).await,
            Ok(Some(BriefState::Owed))
        ) {
            return;
        }
        let Ok(id) = ConversationId::new(row.thread.as_str()) else {
            self.dead(row).await;
            return;
        };
        let Some(storage) = service.commands() else {
            return;
        };
        let key = send_key(row);
        let caller = match service.maker_of(&id, ISSUES_SURFACE, &key.request).await {
            Ok(Some(caller)) => caller,
            Ok(None) => {
                self.dead(row).await;
                return;
            }
            Err(_) => return,
        };
        let answer = service
            .submit_command(
                storage,
                id.clone(),
                caller,
                Initiation::owner(),
                false,
                key.execution.clone(),
                SubmittedMessage {
                    text: brief_text(row),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            )
            .await;
        let now = Self::now();
        let settled = service
            .settle_submission(&id, &key.execution, &answer)
            .await;
        match settled {
            SubmissionSettled::Taken | SubmissionSettled::Conflict { other_taken: true } => {
                let _ = self
                    .briefs
                    .settle_brief(row.assignment, BriefState::Sent, now)
                    .await;
            }
            SubmissionSettled::Gone => self.dead(row).await,
            SubmissionSettled::Spent | SubmissionSettled::Conflict { other_taken: false } => {
                let _ = self
                    .briefs
                    .renew_brief(
                        row.assignment,
                        row.generation,
                        now + backoff(row.attempts),
                        now,
                    )
                    .await;
            }
            SubmissionSettled::Later => {
                tracing::warn!(
                    issue = row.issue.as_str(),
                    attempts = row.attempts,
                    "an issue's brief did not reach its lead thread yet"
                );
                let _ = self
                    .briefs
                    .defer_brief(row.assignment, now + backoff(row.attempts), now)
                    .await;
            }
        }
    }

    async fn dead(&self, row: &BriefRow) {
        let ended = self
            .issues
            .end_dead_lead(row.owner.clone(), row.issue.clone(), row.assignment)
            .await;
        if ended.is_err() {
            let now = Self::now();
            let _ = self
                .briefs
                .defer_brief(row.assignment, now + backoff(row.attempts), now)
                .await;
        }
    }
}

#[cfg(test)]
#[path = "../../tests/composition/issue_briefs.rs"]
mod tests;
