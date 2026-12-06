use crate::application::{Answer, Evidence, SetupAudit, StackError, Stage, Write};
use crate::domain::{ChangeSetId, ExecuteAnswer, Lifetime, Offer, Settled};
use nessa_local_storage::{create_directory, OpenMode, PrivateDirectory};
use std::ffi::OsStr;
use std::io::{Seek, SeekFrom, Write as _};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

const EVENTS: &str = "events.jsonl";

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
            let (StackError::Denied(why) | StackError::Unavailable(why) | StackError::Stuck(why)) =
                error;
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

impl SetupAudit for FileSetupAudit {
    fn record(&self, evidence: &Evidence) -> Result<(), String> {
        let at_ms = nessa_timer::clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|since| u64::try_from(since.as_millis()).ok())
            .unwrap_or(0);
        let (action, change_set) = write_words(&evidence.write);
        let (stage, detail) = stage_words(&evidence.stage);
        let mut line = serde_json::to_vec(&serde_json::json!({
            "id": record_id()?,
            "at_ms": at_ms,
            "setup": evidence.subject.setup,
            "run": evidence.run,
            "profile": evidence.subject.profile,
            "region": evidence.subject.region,
            "action": action,
            "change_set": change_set,
            "stage": stage,
            "detail": detail,
            "initiator": evidence.by,
        }))
        .map_err(|error| error.to_string())?;
        line.push(b'\n');
        let _writing = self
            .writing
            .lock()
            .map_err(|_| "audit lock poisoned".to_owned())?;
        create_directory(&self.root).map_err(|error| error.to_string())?;
        let folder = PrivateDirectory::open_root(&self.root).map_err(|error| error.to_string())?;
        let mut file = folder
            .open_file(OsStr::new(EVENTS), OpenMode::OpenOrCreate)
            .map_err(|error| error.to_string())?;
        file.seek(SeekFrom::End(0))
            .map_err(|error| error.to_string())?;
        file.write_all(&line).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())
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
}
