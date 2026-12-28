use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::{json, Value};

use super::change_audit;
use nessa_github::domain::{ConnectEnd, GithubAccount};
use nessa_github_access::{
    AuditUnavailable, EndCause, GithubAudit, GithubAuditEvent, GithubAuditRecord, GithubCaller,
};

pub struct DurableGithubAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableGithubAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }

    fn write(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable> {
        create_directory(&self.directory).map_err(|_| AuditUnavailable)?;
        let id = format!("github-{}-{}", record.operation_id, name(&record.event));
        let mut value = stored(record);
        if let Value::Object(fields) = &mut value {
            fields.insert("recordId".into(), json!(id));
            fields.insert("observedAtMs".into(), json!(self.clock.unix_milliseconds()));
        }
        let mut file = PrivateTempFile::new_in(&self.directory).map_err(|_| AuditUnavailable)?;
        serde_json::to_writer(file.as_file_mut(), &value).map_err(|_| AuditUnavailable)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| AuditUnavailable)?;
        file.publish(&self.directory.join(format!("{id}.json")))
            .map_err(|_| AuditUnavailable)?;
        sync_directory(&self.directory).map_err(|_| AuditUnavailable)?;
        Run::here().raise(fact(record));
        Ok(())
    }
}

fn fact(record: &GithubAuditRecord) -> Fact {
    let name = match &record.event {
        GithubAuditEvent::ConnectRequested => "github.connect_requested",
        GithubAuditEvent::Connected { .. } => "github.connect_approved",
        GithubAuditEvent::ConnectEnded { .. } => "github.connect_ended",
        GithubAuditEvent::ConnectCancelled { .. } => "github.connect_cancelled",
        GithubAuditEvent::DisconnectRequested { .. } => "github.disconnect_requested",
        GithubAuditEvent::Disconnected => "github.disconnected",
        GithubAuditEvent::DisconnectFailed => "github.disconnect_failed",
        GithubAuditEvent::Change { change, step } => change_audit::names(change, step).fact,
    };
    let fact = Fact::new(name)
        .word("cause", cause(&record.event))
        .id("request", &record.operation_id);
    match &record.event {
        GithubAuditEvent::ConnectEnded { end: reason, .. } => fact.word("failure", end(*reason)),
        GithubAuditEvent::Change { step, .. } => match change_audit::failure(step) {
            Some(failure) => fact.word("failure", failure),
            None => fact,
        },
        _ => fact,
    }
}

#[async_trait]
impl GithubAudit for DurableGithubAudit {
    fn record_cleanup(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable> {
        self.write(record)
    }
    async fn record(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable> {
        let audit = Self::new(self.directory.clone(), self.clock.clone());
        let record = record.clone();
        nessa_telemetry::blocking(move || audit.write(&record))
            .await
            .map_err(|_| AuditUnavailable)?
    }
}

fn name(event: &GithubAuditEvent) -> &'static str {
    match event {
        GithubAuditEvent::ConnectRequested => "connect-requested",
        GithubAuditEvent::Connected { .. } => "connected",
        GithubAuditEvent::ConnectEnded { .. } => "connect-ended",
        GithubAuditEvent::ConnectCancelled { .. } => "connect-cancelled",
        GithubAuditEvent::DisconnectRequested { .. } => "disconnect-requested",
        GithubAuditEvent::Disconnected => "disconnected",
        GithubAuditEvent::DisconnectFailed => "disconnect-failed",
        GithubAuditEvent::Change { change, step } => change_audit::names(change, step).record,
    }
}

fn caller(caller: &GithubCaller) -> Value {
    json!({
        "kind": "caller",
        "organizationId": caller.organization_id,
        "principalId": caller.principal_id,
        "credentialId": caller.credential_id,
    })
}

fn account(account: &GithubAccount) -> Value {
    json!({ "id": account.id, "login": account.login })
}

fn end(end: ConnectEnd) -> &'static str {
    match end {
        ConnectEnd::Expired => "expired",
        ConnectEnd::Denied => "denied",
        ConnectEnd::Cancelled => "cancelled",
        ConnectEnd::Rejected => "rejected",
        ConnectEnd::Unreachable => "unreachable",
        ConnectEnd::StoreUnavailable => "store_unavailable",
        ConnectEnd::AuditUnavailable => "audit_unavailable",
    }
}

fn cause(event: &GithubAuditEvent) -> &'static str {
    match event {
        GithubAuditEvent::Connected { .. } => "github_answered",
        GithubAuditEvent::ConnectEnded { cause, .. } => match cause {
            EndCause::GithubAnswered => "github_answered",
            EndCause::DeadlinePassed => "deadline_passed",
            EndCause::GithubUnreachable => "github_unreachable",
            EndCause::StoreFailed => "store_failed",
            EndCause::VaultLocked => "vault_locked",
        },
        GithubAuditEvent::ConnectRequested
        | GithubAuditEvent::ConnectCancelled { .. }
        | GithubAuditEvent::DisconnectRequested { .. }
        | GithubAuditEvent::Disconnected
        | GithubAuditEvent::DisconnectFailed => "caller_requested",
        GithubAuditEvent::Change { step, .. } => change_audit::cause(step),
    }
}

fn stored(record: &GithubAuditRecord) -> Value {
    let detail = match &record.event {
        GithubAuditEvent::Connected { account: signed_in } => {
            json!({ "account": account(signed_in) })
        }
        GithubAuditEvent::DisconnectRequested { account: held } => {
            json!({ "account": account(held) })
        }
        GithubAuditEvent::ConnectEnded { end: reason, .. } => json!({ "reason": end(*reason) }),
        GithubAuditEvent::ConnectCancelled { by } => json!({ "by": caller(by) }),
        GithubAuditEvent::ConnectRequested
        | GithubAuditEvent::Disconnected
        | GithubAuditEvent::DisconnectFailed => Value::Null,
        GithubAuditEvent::Change { change, step } => change_audit::detail(change, step),
    };
    let kind = match &record.event {
        GithubAuditEvent::Change { .. } => change_audit::KIND,
        _ => "github_sign_in",
    };
    json!({
        "kind": kind,
        "operationId": record.operation_id,
        "event": name(&record.event),
        "detail": detail,
        "cause": cause(&record.event),
        "initiator": caller(&record.caller),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;
    impl Clock for Fixed {
        fn unix_milliseconds(&self) -> u64 {
            7
        }
    }

    #[tokio::test]
    async fn spec_devrun_010_a_github_sign_in_is_told_once_its_record_is_kept() {
        let root = tempfile::tempdir().unwrap();
        let audit = DurableGithubAudit::new(root.path().join("github"), Arc::new(Fixed));
        let owner = GithubCaller {
            organization_id: "org".into(),
            principal_id: "owner".into(),
            credential_id: "panel".into(),
        };
        let record = |event| GithubAuditRecord {
            operation_id: "op".into(),
            caller: owner.clone(),
            event,
        };
        let ended = record(GithubAuditEvent::ConnectEnded {
            end: ConnectEnd::Denied,
            cause: EndCause::GithubAnswered,
        });
        let told = nessa_telemetry::testing::told_in(async {
            let asked = record(GithubAuditEvent::ConnectRequested);
            audit.record(&asked).await.unwrap();
            assert_eq!(audit.record(&asked).await, Err(AuditUnavailable));
            audit.record_cleanup(&ended).unwrap();
        })
        .await;
        assert_eq!(told, ["github.connect_requested", "github.connect_ended"]);
        assert_eq!(
            fact(&ended),
            Fact::new("github.connect_ended")
                .word("cause", "github_answered")
                .id("request", "op")
                .word("failure", "denied")
        );
        let approved = GithubAuditEvent::Connected {
            account: GithubAccount {
                id: 7,
                login: "octo".into(),
            },
        };
        assert_eq!(
            fact(&record(approved)),
            Fact::new("github.connect_approved")
                .word("cause", "github_answered")
                .id("request", "op")
        );
    }

    #[tokio::test]
    async fn spec_workarea_049_a_change_on_github_keeps_its_target_and_what_became_of_it() {
        use nessa_github::application::GithubReadFailure;
        use nessa_github::domain::{CommitSha, GithubRepository, MergeMethod, PullMerge};
        use nessa_github_access::{
            GithubChange, GithubChangeStep, GithubChanged, GithubNotChanged, GithubReadError,
        };

        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("github");
        let audit = DurableGithubAudit::new(directory.clone(), Arc::new(Fixed));
        let head = "0123456789abcdef0123456789abcdef01234567";
        let commit = "89abcdef0123456789abcdef0123456789abcdef";
        let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
        let merge = GithubChange::MergePull {
            repository: repository.clone(),
            merge: PullMerge {
                number: 8,
                head: CommitSha::parse(head).unwrap(),
                method: MergeMethod::Squash,
            },
        };
        let issue = GithubChange::CreateIssue {
            repository,
            title: "It breaks".into(),
        };
        let requested = GithubChangeStep::Requested {
            request_id: "tap".into(),
        };
        let unanswered =
            GithubNotChanged::Unknown(GithubReadError::Api(GithubReadFailure::Unreachable));
        let merging = json!({
            "repository": "nessalabs/nessa-agent", "pullRequest": 8, "head": head,
            "method": "squash",
        });
        let making = json!({ "repository": "nessalabs/nessa-agent", "title": "It breaks" });
        let with = |detail: &Value, field: &str, value: Value| {
            let mut detail = detail.clone();
            detail[field] = value;
            detail
        };
        let merged = GithubChanged::Merged {
            commit: CommitSha::parse(commit).unwrap(),
        };
        let told = nessa_telemetry::testing::told_in(async {
            for (change, step, name, cause, detail) in [
                (
                    &merge,
                    requested.clone(),
                    "pull-merge-requested",
                    "caller_requested",
                    with(&merging, "requestId", json!("tap")),
                ),
                (
                    &merge,
                    GithubChangeStep::Ended(Ok(merged)),
                    "pull-merged",
                    "github_answered",
                    with(&merging, "commit", json!(commit)),
                ),
                (
                    &merge,
                    GithubChangeStep::Ended(Err(GithubNotChanged::HeadMoved)),
                    "pull-merge-failed",
                    "github_answered",
                    with(&merging, "reason", json!("head_moved")),
                ),
                (
                    &merge,
                    GithubChangeStep::Ended(Err(unanswered)),
                    "pull-merge-unconfirmed",
                    "github_unreachable",
                    with(&merging, "reason", json!("unreachable")),
                ),
                (
                    &issue,
                    GithubChangeStep::Ended(Ok(GithubChanged::IssueCreated { number: 12 })),
                    "issue-created",
                    "github_answered",
                    with(&making, "issue", json!(12)),
                ),
            ] {
                let record = GithubAuditRecord {
                    operation_id: "op".into(),
                    caller: GithubCaller {
                        organization_id: "org".into(),
                        principal_id: "owner".into(),
                        credential_id: "phone".into(),
                    },
                    event: GithubAuditEvent::Change {
                        change: change.clone(),
                        step,
                    },
                };
                audit.record(&record).await.unwrap();
                let path = directory.join(format!("github-op-{name}.json"));
                let kept: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
                assert_eq!(kept["kind"], "github_change");
                assert_eq!(kept["cause"], cause, "{name}");
                assert_eq!(kept["detail"], detail, "{name}");
                assert_eq!(kept["initiator"]["credentialId"], "phone");
            }
        })
        .await;
        assert_eq!(
            told,
            [
                "github.pull_merge_requested",
                "github.pull_merged",
                "github.pull_merge_failed",
                "github.pull_merge_unconfirmed",
                "github.issue_created"
            ]
        );
    }

    #[tokio::test]
    async fn each_event_is_one_private_file_naming_the_caller_and_no_secret() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("github");
        let audit = DurableGithubAudit::new(directory.clone(), Arc::new(Fixed));
        let owner = GithubCaller {
            organization_id: "org".into(),
            principal_id: "owner".into(),
            credential_id: "panel".into(),
        };
        let mut record = GithubAuditRecord {
            operation_id: "op".into(),
            caller: owner.clone(),
            event: GithubAuditEvent::ConnectRequested,
        };
        assert!(!directory.exists());
        audit.record(&record).await.unwrap();
        record.event = GithubAuditEvent::Connected {
            account: GithubAccount {
                id: 7,
                login: "octo".into(),
            },
        };
        audit.record(&record).await.unwrap();
        assert_eq!(
            audit.record(&record).await,
            Err(AuditUnavailable),
            "one record of each event per operation"
        );
        record.event = GithubAuditEvent::ConnectEnded {
            end: ConnectEnd::StoreUnavailable,
            cause: EndCause::StoreFailed,
        };
        audit.record(&record).await.unwrap();
        record.event = GithubAuditEvent::ConnectCancelled { by: owner };
        audit.record(&record).await.unwrap();
        let read = |name: &str| -> Value {
            serde_json::from_slice(&std::fs::read(directory.join(name)).unwrap()).unwrap()
        };
        let requested = read("github-op-connect-requested.json");
        assert_eq!(requested["initiator"]["principalId"], "owner");
        assert_eq!(requested["observedAtMs"], 7);
        assert_eq!(requested["cause"], "caller_requested");
        let connected = read("github-op-connected.json");
        assert_eq!(connected["detail"]["account"]["login"], "octo");
        assert_eq!(connected["cause"], "github_answered");
        let ended = read("github-op-connect-ended.json");
        assert_eq!(ended["detail"]["reason"], "store_unavailable");
        assert_eq!(ended["cause"], "store_failed");
        assert_eq!(
            read("github-op-connect-cancelled.json")["detail"]["by"]["credentialId"],
            "panel"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(directory.join("github-op-connected.json"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0);
        }
    }
}
