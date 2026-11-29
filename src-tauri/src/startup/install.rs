//! Explicit first-launch app installation. Intent must be acknowledged before
//! copy; the physical result gets a separate immutable receipt before reply.

use super::AppInstallOutcome;
use std::{
    io,
    panic::{catch_unwind, AssertUnwindSafe},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", content = "outcome", rename_all = "kebab-case")]
pub(super) enum InstallEffect {
    Intent,
    Settled(AppInstallOutcome),
}

pub(super) fn copy_with_receipt(
    mut record: impl FnMut(InstallEffect) -> io::Result<()>,
    copy: impl FnOnce() -> AppInstallOutcome,
) -> AppInstallOutcome {
    if record(InstallEffect::Intent).is_err() {
        return AppInstallOutcome::Failed;
    }
    let outcome = catch_unwind(AssertUnwindSafe(copy)).unwrap_or(AppInstallOutcome::Uncertain);
    if record(InstallEffect::Settled(outcome)).is_err() {
        return AppInstallOutcome::Uncertain;
    }
    outcome
}

#[cfg(target_os = "macos")]
mod receipt {
    use super::InstallEffect;
    use nessa_local_storage::PrivateDirectory;
    use std::{
        ffi::OsStr,
        io::{self, Write},
        path::Path,
        time::SystemTime,
    };

    pub(in crate::startup) struct FileInstallReceipt<'a> {
        directory: PrivateDirectory,
        attempt: String,
        source: &'a Path,
        destination: &'static str,
    }

    #[derive(serde::Serialize)]
    struct InstallRecord<'a> {
        attempt: &'a str,
        initiator: &'static str,
        source_executable: &'a Path,
        destination: &'static str,
        recorded_at: SystemTime,
        effect: InstallEffect,
    }

    impl<'a> FileInstallReceipt<'a> {
        pub(in crate::startup) fn new(
            root: &Path,
            source: &'a Path,
            destination: &'static str,
        ) -> io::Result<Self> {
            let mut random = [0u8; 16];
            getrandom::fill(&mut random).map_err(|error| io::Error::other(error.to_string()))?;
            Ok(Self {
                directory: PrivateDirectory::create_path(root, &root.join("app-install-receipts"))?,
                attempt: random.iter().map(|byte| format!("{byte:02x}")).collect(),
                source,
                destination,
            })
        }

        pub(in crate::startup) fn record(&self, effect: InstallEffect) -> io::Result<()> {
            let suffix = match effect {
                InstallEffect::Intent => "intent",
                InstallEffect::Settled(_) => "outcome",
            };
            let name = format!("{}-{suffix}.json", self.attempt);
            let payload = serde_json::to_vec(&InstallRecord {
                attempt: &self.attempt,
                initiator: "desktop-install-button",
                source_executable: self.source,
                destination: self.destination,
                recorded_at: nessa_timer::clock::wall_now(),
                effect,
            })?;
            let mut temporary = self.directory.reserve_temp()?;
            temporary.as_file_mut().write_all(&payload)?;
            temporary
                .publish_new(OsStr::new(&name))
                .map_err(io::Error::other)?;
            Ok(())
        }
    }
}

#[cfg(target_os = "macos")]
pub(super) use receipt::FileInstallReceipt;

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_refused_intent_never_starts_a_copy() {
        let result = copy_with_receipt(
            |effect| {
                assert_eq!(effect, InstallEffect::Intent);
                Err(io::Error::other("no audit"))
            },
            || panic!("copy must not run"),
        );
        assert_eq!(result, AppInstallOutcome::Failed);
    }

    #[test]
    fn a_copy_is_reported_only_after_both_receipts() {
        for outcome in [AppInstallOutcome::Installed, AppInstallOutcome::Failed] {
            let effects = RefCell::new(Vec::new());
            let result = copy_with_receipt(
                |effect| {
                    effects.borrow_mut().push(effect);
                    Ok(())
                },
                || {
                    assert_eq!(*effects.borrow(), [InstallEffect::Intent]);
                    outcome
                },
            );
            assert_eq!(result, outcome);
            assert_eq!(
                *effects.borrow(),
                [InstallEffect::Intent, InstallEffect::Settled(outcome)]
            );
        }
    }

    #[test]
    fn losing_the_outcome_receipt_does_not_claim_that_nothing_was_copied() {
        let result = copy_with_receipt(
            |effect| match effect {
                InstallEffect::Intent => Ok(()),
                InstallEffect::Settled(AppInstallOutcome::Installed) => {
                    Err(io::Error::other("no audit"))
                }
                _ => unreachable!(),
            },
            || AppInstallOutcome::Installed,
        );
        assert_eq!(result, AppInstallOutcome::Uncertain);
    }

    #[test]
    fn a_copy_panic_records_an_uncertain_result() {
        let mut effects = Vec::new();
        let outcome = copy_with_receipt(
            |effect| {
                effects.push(effect);
                Ok(())
            },
            || panic!("lost copy"),
        );
        assert_eq!(outcome, AppInstallOutcome::Uncertain);
        assert_eq!(
            effects,
            [
                InstallEffect::Intent,
                InstallEffect::Settled(AppInstallOutcome::Uncertain)
            ]
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_file_receipt_retains_target_initiator_and_outcome() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().canonicalize().unwrap().join("private");
        let source = std::path::Path::new("/Volumes/Nessa/Nessa.app/Contents/MacOS/nessa-app");
        let destination = crate::platform::APP_INSTALL_DESTINATION;
        let receipt = FileInstallReceipt::new(&root, source, destination).unwrap();
        let result = copy_with_receipt(
            |effect| receipt.record(effect),
            || AppInstallOutcome::Installed,
        );
        assert_eq!(result, AppInstallOutcome::Installed);
        drop(receipt);
        let directory = root.join("app-install-receipts");
        let records: Vec<serde_json::Value> = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| {
                serde_json::from_slice(&std::fs::read(entry.unwrap().path()).unwrap()).unwrap()
            })
            .collect();
        assert_eq!(records.len(), 2);
        for record in &records {
            assert_eq!(record["attempt"], records[0]["attempt"]);
            assert_eq!(record["initiator"], "desktop-install-button");
            assert_eq!(record["source_executable"], source.to_str().unwrap());
            assert_eq!(record["destination"], destination);
        }
        assert!(records
            .iter()
            .any(|record| record["effect"]["state"] == "intent"));
        assert!(records
            .iter()
            .any(|record| record["effect"]["outcome"] == "installed"));
    }
}
