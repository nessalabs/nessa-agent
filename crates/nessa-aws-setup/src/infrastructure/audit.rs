use crate::application::{
    Access, Answer, Evidence, SetupAudit, SignInAudit, SignInEnd, SignInEvidence, SignInWay,
    StackError, Stage, Write,
};
use crate::domain::{ChangeSetId, ExecuteAnswer, Lifetime, Offer, Settled, SignInCause};
use nessa_local_storage::{create_directory, OpenMode, PrivateDirectory};
use nessa_telemetry::{Fact, Run};
use std::ffi::OsStr;
use std::io::{Seek, SeekFrom, Write as _};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

const EVENTS: &str = "events.jsonl";
const SIGN_INS: &str = "sign-ins.jsonl";

pub struct FileSetupAudit {
    root: PathBuf,
    writing: Mutex<()>,
}

impl FileSetupAudit {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            writing: Mutex::new(()),
        }
    }
}

fn write_words(write: &Write) -> (&'static str, Option<&str>) {
    match write {
        Write::Plan(Offer::Create) => ("plan_create", None),
        Write::Plan(Offer::Update) => ("plan_update", None),
        Write::Discard(set) => ("discard_change_set", Some(set.as_str())),
        Write::Execute(set) => ("execute_change_set", Some(set.as_str())),
        Write::Protect => ("protect_stack", None),
        Write::Remove => ("remove_stack", None),
    }
}

fn stage_words(stage: &Stage) -> (&'static str, serde_json::Value) {
    let text = |words: &str| serde_json::Value::String(words.to_owned());
    match stage {
        Stage::Asked => ("asked", serde_json::Value::Null),
        Stage::Answered(Ok(Answer::Done)) => ("answered", text("done")),
        Stage::Answered(Ok(Answer::Planned(Some(set)))) => ("answered", text(set.as_str())),
        Stage::Answered(Ok(Answer::Planned(None))) => ("answered", text("nothing to change")),
        Stage::Answered(Ok(Answer::Executed(answer))) => (
            "answered",
            text(match answer {
                ExecuteAnswer::Started => "started",
                ExecuteAnswer::AlreadyRan => "already ran",
                ExecuteAnswer::NoLongerFits => "no longer fits",
                ExecuteAnswer::Lost => "answer lost",
            }),
        ),
        Stage::Answered(Err(error)) => {
            let (StackError::SignedOut(why)
            | StackError::Denied(why)
            | StackError::Unavailable(why)
            | StackError::Stuck(why)) = error;
            (
                "failed",
                serde_json::json!({ "code": error.code(), "message": why }),
            )
        }
        Stage::Settled(Settled::Applied(by)) => (
            "settled",
            serde_json::json!({ "outcome": "applied", "change_set": by.as_ref().map(ChangeSetId::as_str) }),
        ),
        Stage::Settled(Settled::Undone(by)) => (
            "settled",
            serde_json::json!({ "outcome": "undone", "change_set": by.as_ref().map(ChangeSetId::as_str) }),
        ),
        Stage::Unfollowed => (
            "unfollowed",
            text("the setup stopped following the change before it saw how it ended"),
        ),
        Stage::Left => (
            "left",
            text("the setup was left before the outcome was known"),
        ),
    }
}

const fn step(write: &Write) -> &'static str {
    match write {
        Write::Plan(_) => "plan",
        Write::Discard(_) => "discard",
        Write::Execute(_) => "apply",
        Write::Protect => "protect",
        Write::Remove => "remove",
    }
}

const fn failure_word(error: &StackError) -> &'static str {
    match error {
        StackError::SignedOut(_) => "signed_out",
        StackError::Denied(_) => "denied",
        StackError::Unavailable(_) => "unavailable",
        StackError::Stuck(_) => "stuck",
    }
}

fn fact(evidence: &Evidence) -> Fact {
    let undoing = evidence.write == Write::Remove;
    let failed = |failure| {
        let name = if undoing {
            "aws_setup.undo_failed"
        } else {
            "aws_setup.step_failed"
        };
        Fact::new(name).word("failure", failure)
    };
    let fact = match &evidence.stage {
        Stage::Asked if undoing => Fact::new("aws_setup.undo_requested"),
        Stage::Asked => Fact::new("aws_setup.requested"),
        Stage::Answered(Err(error)) => failed(failure_word(error)),
        Stage::Answered(Ok(Answer::Executed(ExecuteAnswer::Lost))) => failed("answer_lost"),
        Stage::Answered(Ok(Answer::Executed(ExecuteAnswer::NoLongerFits))) => {
            failed("no_longer_fits")
        }
        Stage::Answered(Ok(_)) if undoing => Fact::new("aws_setup.undone"),
        Stage::Answered(Ok(_)) => Fact::new("aws_setup.step_done"),
        Stage::Settled(Settled::Applied(_)) => Fact::new("aws_setup.finished"),
        Stage::Settled(Settled::Undone(_)) => {
            Fact::new("aws_setup.failed").word("failure", "rolled_back")
        }
        Stage::Unfollowed => Fact::new("aws_setup.left_behind").word("cause", "not_followed"),
        Stage::Left => Fact::new("aws_setup.left_behind").word("cause", "closed"),
    };
    fact.word("step", step(&evidence.write))
}

pub fn lifetime() -> Result<Lifetime, String> {
    let mut bytes = [0u8; 4];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    Ok(Lifetime::new(u32::from_be_bytes(bytes)))
}

fn record_id() -> Result<String, String> {
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn at_ms() -> u64 {
    nessa_timer::clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| u64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

impl FileSetupAudit {
    fn keep(&self, file: &str, line: &serde_json::Value) -> Result<(), String> {
        let mut line = serde_json::to_vec(line).map_err(|error| error.to_string())?;
        line.push(b'\n');
        let _writing = self
            .writing
            .lock()
            .map_err(|_| "audit lock poisoned".to_owned())?;
        create_directory(&self.root).map_err(|error| error.to_string())?;
        let folder = PrivateDirectory::open_root(&self.root).map_err(|error| error.to_string())?;
        let mut file = folder
            .open_file(OsStr::new(file), OpenMode::OpenOrCreate)
            .map_err(|error| error.to_string())?;
        file.seek(SeekFrom::End(0))
            .map_err(|error| error.to_string())?;
        file.write_all(&line).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())
    }
}

impl SetupAudit for FileSetupAudit {
    fn record(&self, evidence: &Evidence) -> Result<(), String> {
        let (action, change_set) = write_words(&evidence.write);
        let (stage, detail) = stage_words(&evidence.stage);
        self.keep(
            EVENTS,
            &serde_json::json!({
                "id": record_id()?,
                "at_ms": at_ms(),
                "setup": evidence.subject.setup,
                "run": evidence.run,
                "profile": evidence.subject.profile,
                "region": evidence.subject.region,
                "action": action,
                "change_set": change_set,
                "stage": stage,
                "detail": detail,
                "initiator": evidence.by,
            }),
        )?;
        Run::here().raise(fact(evidence));
        Ok(())
    }
}

const fn cause_word(cause: SignInCause) -> &'static str {
    match cause {
        SignInCause::Cancelled => "cancelled",
        SignInCause::Expired => "expired",
        SignInCause::NotAllowed => "not_allowed",
        SignInCause::Refused => "refused",
        SignInCause::Unreachable => "unreachable",
        SignInCause::UnknownAddress => "unknown_address",
        SignInCause::NoAccess => "no_access",
        SignInCause::NotSaved => "not_saved",
        SignInCause::NotRecorded => "not_recorded",
    }
}

impl SignInAudit for FileSetupAudit {
    fn record_sign_in(&self, evidence: &SignInEvidence) -> Result<(), String> {
        let (stage, profile, cause) = match &evidence.end {
            SignInEnd::Asked => ("asked", None, None),
            SignInEnd::Chose { .. } => ("chose", None, None),
            SignInEnd::Saving(_) => ("saving", None, None),
            SignInEnd::Saved { profile } => ("saved", Some(profile), None),
            SignInEnd::Failed(cause) => ("failed", None, Some(cause_word(*cause))),
        };
        let (account, role, identity) = match &evidence.end {
            SignInEnd::Chose { account, role } => (Some(account), role.as_ref(), None),
            SignInEnd::Saving(Access {
                account,
                role,
                identity,
            }) => (account.as_ref(), role.as_ref(), identity.as_ref()),
            _ => (None, None, None),
        };
        self.keep(
            SIGN_INS,
            &serde_json::json!({
                "id": record_id()?,
                "at_ms": at_ms(),
                "attempt": evidence.attempt,
                "way": match evidence.way {
                    SignInWay::Console => "console",
                    SignInWay::IdentityCenter => "identity_center",
                },
                "renews": evidence.renews,
                "stage": stage,
                "profile": profile,
                "account": account,
                "role": role,
                "identity": identity,
                "cause": cause,
                "initiator": evidence.asker.person,
                "request": evidence.asker.request,
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::Subject;

    #[test]
    fn spec_awsdep_017_evidence_is_kept_on_disk_in_the_order_it_was_given() {
        let folder = tempfile::tempdir().unwrap();
        let audit = FileSetupAudit::new(folder.path().join("aws-setup-audit"));
        let set = ChangeSetId::new("arn:aws:cloudformation:eu-west-1:1:changeSet/nessa-1/a");
        let evidence = |stage| Evidence {
            subject: Subject {
                setup: 3,
                profile: "team".to_owned(),
                region: "eu-west-1".to_owned(),
            },
            run: 2,
            by: "person-1".to_owned(),
            write: Write::Execute(set.clone()),
            stage,
        };
        audit.record(&evidence(Stage::Asked)).unwrap();
        audit
            .record(&evidence(Stage::Answered(Err(StackError::Denied(
                "no".to_owned(),
            )))))
            .unwrap();
        let kept =
            std::fs::read_to_string(folder.path().join("aws-setup-audit").join(EVENTS)).unwrap();
        let lines: Vec<serde_json::Value> = kept
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["stage"], "asked");
        assert_eq!(lines[0]["action"], "execute_change_set");
        assert_eq!(lines[0]["change_set"], set.as_str());
        assert_eq!(lines[0]["initiator"], "person-1");
        assert_eq!(lines[0]["setup"], 3);
        assert_eq!(lines[0]["run"], 2);
        assert_eq!(lines[0]["profile"], "team");
        assert_ne!(lines[0]["id"], lines[1]["id"]);
        assert_eq!(lines[1]["stage"], "failed");
        assert_eq!(lines[1]["detail"]["code"], "aws_denied");
    }

    #[test]
    fn spec_awsdep_017_a_folder_that_cannot_be_written_is_an_answer() {
        let folder = tempfile::tempdir().unwrap();
        let blocked = folder.path().join("file");
        std::fs::write(&blocked, b"x").unwrap();
        let audit = FileSetupAudit::new(blocked.join("aws-setup-audit"));
        let refused = audit.record(&Evidence {
            subject: Subject {
                setup: 1,
                profile: "team".to_owned(),
                region: "eu-west-1".to_owned(),
            },
            run: 1,
            by: "person-1".to_owned(),
            write: Write::Remove,
            stage: Stage::Asked,
        });
        assert!(refused.is_err());
    }

    #[tokio::test]
    async fn each_kept_record_is_told_as_an_event_without_the_account_or_the_region() {
        let folder = tempfile::tempdir().unwrap();
        let audit = FileSetupAudit::new(folder.path().join("audit"));
        let set = ChangeSetId::new("arn:aws:cloudformation:eu-west-1:123456789012:changeSet/n/a");
        let denied = || StackError::Denied("arn:aws:iam::123456789012:role/r".to_owned());
        let told = nessa_telemetry::testing::told_lines_in(async {
            for (write, stage) in [
                (Write::Plan(Offer::Create), Stage::Asked),
                (
                    Write::Plan(Offer::Create),
                    Stage::Answered(Ok(Answer::Planned(Some(set.clone())))),
                ),
                (Write::Protect, Stage::Answered(Err(denied()))),
                (
                    Write::Execute(set.clone()),
                    Stage::Answered(Ok(Answer::Executed(ExecuteAnswer::Lost))),
                ),
                (
                    Write::Execute(set.clone()),
                    Stage::Settled(Settled::Applied(Some(set.clone()))),
                ),
                (
                    Write::Execute(set.clone()),
                    Stage::Settled(Settled::Undone(None)),
                ),
                (Write::Remove, Stage::Asked),
                (Write::Remove, Stage::Answered(Ok(Answer::Done))),
                (Write::Remove, Stage::Answered(Err(denied()))),
                (Write::Execute(set.clone()), Stage::Left),
            ] {
                let evidence = Evidence {
                    subject: Subject {
                        setup: 3,
                        profile: "team".to_owned(),
                        region: "eu-west-1".to_owned(),
                    },
                    run: 2,
                    by: "person-1".to_owned(),
                    write,
                    stage,
                };
                audit.record(&evidence).unwrap();
            }
        })
        .await;
        let expected = [
            ("aws_setup.requested", "plan"),
            ("aws_setup.step_done", "plan"),
            ("aws_setup.step_failed", "protect"),
            ("aws_setup.step_failed", "apply"),
            ("aws_setup.finished", "apply"),
            ("aws_setup.failed", "apply"),
            ("aws_setup.undo_requested", "remove"),
            ("aws_setup.undone", "remove"),
            ("aws_setup.undo_failed", "remove"),
            ("aws_setup.left_behind", "apply"),
        ];
        assert_eq!(told.len(), expected.len(), "{told:#?}");
        for (line, (name, step)) in told.iter().zip(expected) {
            assert!(line.contains(name) && line.contains(step), "{line}");
            for private in ["1234", "arn", "eu-west", "team", "person"] {
                assert!(!line.contains(private), "{line}");
            }
        }
    }

    #[tokio::test]
    async fn a_record_that_was_not_kept_tells_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let blocked = folder.path().join("audit");
        std::fs::write(&blocked, "a file").unwrap();
        let audit = FileSetupAudit::new(blocked);
        let told = nessa_telemetry::testing::told_in(async {
            let kept = audit.record(&Evidence {
                subject: Subject {
                    setup: 1,
                    profile: "team".to_owned(),
                    region: "eu-west-1".to_owned(),
                },
                run: 1,
                by: "person-1".to_owned(),
                write: Write::Protect,
                stage: Stage::Asked,
            });
            assert!(kept.is_err());
        })
        .await;
        assert_eq!(told, Vec::<String>::new());
    }
}
