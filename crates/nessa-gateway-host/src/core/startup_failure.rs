use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::launch::Managed;
use super::{exit_code, RunError};

const FILE: &str = "gateway-startup-failure.json";

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StartupFailure {
    reason: String,
    exit_code: u8,
    message: String,
    service_generation: String,
    process_id: u32,
}

fn path(logs: &Path) -> PathBuf {
    logs.join(FILE)
}

pub fn record(error: &RunError, managed: &Managed) -> io::Result<()> {
    let record = StartupFailure {
        reason: exit_code::reason(error).to_owned(),
        exit_code: exit_code::exit_code(error),
        message: error.to_string(),
        service_generation: managed.generation().to_owned(),
        process_id: std::process::id(),
    };
    let logs = managed.logs();
    nessa_local_storage::create_directory(logs)?;
    let mut file = nessa_local_storage::PrivateTempFile::new_in(logs)?;
    serde_json::to_writer(file.as_file_mut(), &record)?;
    file.as_file().sync_all()?;
    file.persist(&path(logs))?;
    nessa_local_storage::sync_directory(logs)
}

pub fn forget(managed: &Managed) {
    let path = path(managed.logs());
    match read(&path) {
        Ok(None) => return,
        Ok(Some(record)) if record.service_generation == managed.generation() => {}
        Ok(Some(record)) => {
            return tracing::info!(
                generation = record.service_generation,
                "leaving a gateway startup failure recorded by another registration"
            )
        }
        Err(error) => {
            return tracing::error!(
                %error,
                "could not read the last gateway startup failure; leaving it where it is"
            )
        }
    }
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            tracing::error!(%error, "could not forget the last gateway startup failure");
        }
    }
}

fn read(path: &Path) -> io::Result<Option<StartupFailure>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(io::Error::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth::application::credential_registry::LocalStoreError;
    use serde_json::Value;

    const GENERATION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    struct Stage(tempfile::TempDir);
    impl Stage {
        fn new() -> Self {
            Self(tempfile::tempdir().expect("temporary directory"))
        }
        fn managed(&self, generation: &str) -> Managed {
            Managed::new(generation.to_owned(), self.0.path().join("logs"))
        }
    }

    fn written(error: &RunError, managed: &Managed) -> Value {
        record(error, managed).expect("record written");
        serde_json::from_slice(&std::fs::read(path(managed.logs())).expect("record")).expect("json")
    }

    #[test]
    fn the_record_carries_the_reason_the_exit_code_could_not() {
        let stage = Stage::new();
        let managed = stage.managed(GENERATION);
        let record = written(
            &RunError::registry(LocalStoreError::Corrupt, None),
            &managed,
        );
        assert_eq!(record["reason"], "credentialRegistryInvalid");
        assert_eq!(record["exitCode"], 28);
        assert_eq!(record["serviceGeneration"], GENERATION);
        assert!(
            record["message"]
                .as_str()
                .expect("message")
                .contains("authentication setup failed"),
            "{record}"
        );
        assert_eq!(record["processId"], std::process::id());
    }

    #[test]
    fn a_later_failure_replaces_the_earlier_one_and_serving_forgets_it() {
        let stage = Stage::new();
        let managed = stage.managed(GENERATION);
        written(
            &RunError::registry(LocalStoreError::Corrupt, None),
            &managed,
        );
        let record = written(
            &RunError::Environment(crate::env::EnvironmentError::Empty {
                variable: crate::env::HOST,
            }),
            &managed,
        );
        assert_eq!(record["reason"], "configuration");

        forget(&managed);
        assert!(!path(managed.logs()).exists());
        forget(&managed);
    }

    #[test]
    fn only_the_generation_a_record_names_may_forget_it() {
        let stage = Stage::new();
        let ours = stage.managed(GENERATION);
        written(&RunError::registry(LocalStoreError::Corrupt, None), &ours);
        let before = std::fs::read(path(ours.logs())).expect("record");

        forget(&stage.managed(OTHER));
        assert_eq!(std::fs::read(path(ours.logs())).expect("record"), before);

        std::fs::write(path(ours.logs()), b"not a record").expect("write");
        forget(&ours);
        assert_eq!(
            std::fs::read(path(ours.logs())).expect("record"),
            b"not a record"
        );
    }

    #[test]
    fn writing_the_record_leaves_no_temporary_behind() {
        let stage = Stage::new();
        let managed = stage.managed(GENERATION);
        written(
            &RunError::registry(LocalStoreError::Corrupt, None),
            &managed,
        );
        let names: Vec<_> = std::fs::read_dir(managed.logs())
            .expect("directory")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(names, [FILE]);
        assert!(nessa_local_storage::open(
            &path(managed.logs()),
            nessa_local_storage::OpenMode::Read
        )
        .is_ok());
    }

    #[test]
    fn a_record_that_cannot_be_written_says_so() {
        let stage = Stage::new();
        std::fs::write(stage.0.path().join("logs"), b"not a directory").expect("obstruction");
        let managed = stage.managed(GENERATION);
        assert!(record(
            &RunError::registry(LocalStoreError::Corrupt, None),
            &managed
        )
        .is_err());
    }
}
