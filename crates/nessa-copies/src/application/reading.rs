use super::engine::{reader, same_span, Reader, Session};
use super::CopyPorts;
use crate::domain::{Id, KeyProblem};
use nessa_sync::publishing::application::{self as engine, Why};

pub const MOST_READ_BYTES: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadProblem {
    VaultLocked,
    NotConnected,
    AccountKeyMissing,
    CloudUnavailable,
    ComputerNotFound,
    CopyNotFound,
    Unreadable,
    InvalidRequest,
    StorageUnavailable,
}

impl From<Why> for ReadProblem {
    fn from(why: Why) -> Self {
        match why {
            Why::SignIn => Self::NotConnected,
            Why::Storage | Why::Host("storage_unavailable") => Self::StorageUnavailable,
            Why::Host("vault_locked") => Self::VaultLocked,
            Why::Host("account_key_missing") => Self::AccountKeyMissing,
            Why::Shelf
            | Why::Host(_)
            | Why::Item(_)
            | Why::Full
            | Why::Changed
            | Why::RequestReused
            | Why::OtherAccount
            | Why::Untrusted => Self::CloudUnavailable,
        }
    }
}

impl From<engine::ReadProblem> for ReadProblem {
    fn from(problem: engine::ReadProblem) -> Self {
        match problem {
            engine::ReadProblem::NoDevice => Self::ComputerNotFound,
            engine::ReadProblem::NoEntry | engine::ReadProblem::NoFile => Self::CopyNotFound,
            engine::ReadProblem::PastTheEnd | engine::ReadProblem::ListMoved => {
                Self::InvalidRequest
            }
            engine::ReadProblem::Unreadable => Self::Unreadable,
            engine::ReadProblem::Not(why) => why.into(),
        }
    }
}

impl From<KeyProblem> for ReadProblem {
    fn from(problem: KeyProblem) -> Self {
        Why::from(problem).into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyComputer {
    pub computer: String,
    pub copies: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyRow {
    pub artifact: String,
    pub name: String,
    pub mime_type: String,
    pub bytes: u64,
    pub version: u32,
    pub recorded_at_ms: u64,
    pub copied_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyRows {
    pub rows: Vec<CopyRow>,
    pub unreadable: u32,
    pub next: Option<String>,
}

pub struct CopyReader {
    ports: CopyPorts,
    reader: Reader,
}

pub struct Reading(Session);

impl CopyReader {
    pub fn new(ports: CopyPorts) -> Self {
        Self {
            reader: reader(&ports),
            ports,
        }
    }

    pub fn forget(&self) {
        self.reader.forget();
    }

    pub async fn reading(&self) -> Result<Reading, ReadProblem> {
        let signed_in = self.ports.signed_in().await?;
        let signed_in = signed_in.ok_or(ReadProblem::NotConnected)?;
        let session = Session::new(signed_in).ok_or(ReadProblem::StorageUnavailable)?;
        Ok(Reading(session))
    }

    pub async fn still(&self, reading: &Reading) -> Result<(), ReadProblem> {
        let Reading(now) = self.reading().await?;
        if now.signed_in.account != reading.0.signed_in.account {
            return Err(ReadProblem::NotConnected);
        }
        Ok(same_span(&reading.0, &now)?)
    }

    pub async fn computers(
        &self,
        after: Option<&str>,
    ) -> Result<(Vec<CopyComputer>, Option<String>), ReadProblem> {
        let page = self.reader.devices(after).await?;
        let computers = page.items.into_iter().map(|one| CopyComputer {
            computer: one.device.as_str().to_owned(),
            copies: one.entries,
        });
        Ok((computers.collect(), page.next))
    }

    pub async fn list(&self, computer: &str, after: Option<&str>) -> Result<CopyRows, ReadProblem> {
        let computer = Id::new(computer).map_err(|_| ReadProblem::ComputerNotFound)?;
        let found = self.reader.list(&computer, after).await?;
        for artifact in &found.unreadable {
            let artifact = artifact.as_str();
            tracing::warn!(artifact, "cloud copies: a copy can't be read");
        }
        Ok(CopyRows {
            unreadable: u32::try_from(found.unreadable.len()).unwrap_or(u32::MAX),
            rows: found.rows.into_iter().map(|(_, row)| row).collect(),
            next: found.next,
        })
    }

    pub async fn read(
        &self,
        computer: &str,
        artifact: &str,
        version: u32,
        offset: u64,
    ) -> Result<Vec<u8>, ReadProblem> {
        let computer = Id::new(computer).map_err(|_| ReadProblem::CopyNotFound)?;
        let artifact = Id::new(artifact).map_err(|_| ReadProblem::CopyNotFound)?;
        let read = self.reader.read(&computer, &artifact, &version, offset);
        Ok(read.await?)
    }
}
