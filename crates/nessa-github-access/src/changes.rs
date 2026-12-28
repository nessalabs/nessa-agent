use std::future::Future;

use nessa_github::application::{GithubReadFailure, GithubWriteRefusal};
use nessa_github::domain::{
    CommitSha, GithubReadKind, GithubRepository, GithubWriteKind, PullMerge,
};
use serde_json::{json, Value};
use tokio::sync::watch;
use uuid::Uuid;

use super::connections::{GithubConnections, GithubReadError};
use super::ports::{
    GithubAuditEvent, GithubAuditRecord, GithubCaller, GithubChange, GithubChangeStep,
    GithubChanged, GithubNotChanged,
};
use super::tasks::outcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubChangeError {
    Unrecorded,
    NotChanged(GithubNotChanged),
    DoneUnrecorded,
}

struct Stands {
    head: CommitSha,
    merged: Option<CommitSha>,
}

impl GithubConnections {
    pub async fn merge_pull(
        &self,
        caller: GithubCaller,
        request_id: String,
        repository: GithubRepository,
        merge: PullMerge,
    ) -> Result<CommitSha, GithubChangeError> {
        let change = GithubChange::MergePull {
            repository: repository.clone(),
            merge,
        };
        self.change(caller, request_id, change, move |github, signed_in| async move {
            github.merge(signed_in, &repository, merge).await
        })
        .await
    }

    pub async fn create_issue(
        &self,
        caller: GithubCaller,
        request_id: String,
        repository: GithubRepository,
        title: String,
        body: String,
    ) -> Result<Value, GithubChangeError> {
        let change = GithubChange::CreateIssue {
            repository: repository.clone(),
            title: title.clone(),
        };
        self.change(
            caller,
            request_id,
            change,
            move |github, signed_in| async move {
                let payload = json!({ "title": title, "body": body });
                let issue = github
                    .send(signed_in, &repository, GithubWriteKind::Issue, payload)
                    .await?;
                let number = issue["number"]
                    .as_u64()
                    .filter(|number| *number > 0)
                    .ok_or(UNREADABLE)?;
                Ok((issue, GithubChanged::IssueCreated { number }))
            },
        )
        .await
    }

    async fn change<Out, Work>(
        &self,
        caller: GithubCaller,
        request_id: String,
        change: GithubChange,
        work: impl FnOnce(GithubConnections, u64) -> Work + Send + 'static,
    ) -> Result<Out, GithubChangeError>
    where
        Out: Send + 'static,
        Work: Future<Output = Result<(Out, GithubChanged), GithubNotChanged>> + Send,
    {
        let github = self.shared();
        let not_connected = GithubNotChanged::Refused(GithubReadError::NotConnected);
        let (signed_in, _) = self
            .signed_in()
            .ok_or(GithubChangeError::NotChanged(not_connected))?;
        let audit = self.audit();
        let recorded = async move {
            let operation_id = Uuid::new_v4().to_string();
            let record = |step| GithubAuditRecord {
                operation_id: operation_id.clone(),
                caller: caller.clone(),
                event: GithubAuditEvent::Change {
                    change: change.clone(),
                    step,
                },
            };
            audit
                .record(&record(GithubChangeStep::Requested { request_id }))
                .await
                .map_err(|_| GithubChangeError::Unrecorded)?;
            let (answer, end) = match work(github, signed_in).await {
                Ok((out, changed)) => (Ok(out), Ok(changed)),
                Err(why) => (Err(why), Err(why)),
            };
            let kept = audit.record(&record(GithubChangeStep::Ended(end))).await;
            if kept.is_err() {
                tracing::error!(?end, "the end of a change on GitHub could not be recorded");
            }
            match answer {
                Ok(_) if kept.is_err() => Err(GithubChangeError::DoneUnrecorded),
                Ok(out) => Ok(out),
                Err(why) => Err(GithubChangeError::NotChanged(why)),
            }
        };
        let broken_off = GithubNotChanged::Unknown(GithubReadError::Cancelled);
        outcome(&*self.tasks(), recorded)
            .await
            .unwrap_or(Err(GithubChangeError::NotChanged(broken_off)))
    }

    async fn send(
        &self,
        signed_in: u64,
        repository: &GithubRepository,
        kind: GithubWriteKind,
        payload: Value,
    ) -> Result<Value, GithubNotChanged> {
        let unlocked = self.generation();
        match self
            .write_as(Some(signed_in), repository, kind, payload)
            .await
        {
            Ok(written) => Ok(written.value),
            Err(error) => {
                let locked_since = unlocked.is_some() && self.generation() != unlocked;
                Err(if locked_since || error.may_have_landed() {
                    GithubNotChanged::Unknown(error)
                } else {
                    GithubNotChanged::Refused(error)
                })
            }
        }
    }

    async fn merge(
        &self,
        signed_in: u64,
        repository: &GithubRepository,
        merge: PullMerge,
    ) -> Result<(CommitSha, GithubChanged), GithubNotChanged> {
        let kind = GithubWriteKind::PullMerge {
            number: merge.number,
        };
        let payload = json!({
            "sha": merge.head.as_str(),
            "merge_method": merge.method.as_str(),
        });
        let sent = self.send(signed_in, repository, kind, payload).await;
        let why = match sent {
            Ok(answer) => match answer["sha"].as_str().and_then(CommitSha::parse) {
                Some(commit) => return Ok((commit, GithubChanged::Merged { commit })),
                None => UNREADABLE,
            },
            Err(why) => why,
        };
        let turned_down = matches!(
            why,
            GithubNotChanged::Refused(GithubReadError::Api(GithubReadFailure::NotWritten(
                GithubWriteRefusal::Conflict | GithubWriteRefusal::NotAllowed,
            )))
        );
        if !turned_down && !matches!(why, GithubNotChanged::Unknown(_)) {
            return Err(why);
        }
        match self.stands(repository, merge.number).await {
            Ok(Stands {
                head,
                merged: Some(commit),
            }) if head == merge.head => Ok((commit, GithubChanged::FoundMerged { commit })),
            _ if !turned_down => Err(why),
            Ok(stands) if stands.head != merge.head => Err(GithubNotChanged::HeadMoved),
            Ok(_) => Err(GithubNotChanged::NotMergeable),
            Err(unread) => Err(GithubNotChanged::Unknown(unread)),
        }
    }

    async fn stands(
        &self,
        repository: &GithubRepository,
        number: u64,
    ) -> Result<Stands, GithubReadError> {
        let (_stop, stop) = watch::channel(false);
        let pull = self
            .read_repository(repository, GithubReadKind::PullRequest(number), stop)
            .await?;
        let commit = |value: &Value| {
            value
                .as_str()
                .and_then(CommitSha::parse)
                .ok_or(GithubReadError::Api(GithubReadFailure::InvalidAnswer))
        };
        Ok(Stands {
            head: commit(&pull["head"]["sha"])?,
            merged: match pull["merged"].as_bool() {
                Some(true) => Some(commit(&pull["merge_commit_sha"])?),
                _ => None,
            },
        })
    }
}

const UNREADABLE: GithubNotChanged =
    GithubNotChanged::Unknown(GithubReadError::Api(GithubReadFailure::InvalidAnswer));
