use super::application::{
    AlertChange, AlertKind, AlertsRefused, DeviceToken, Forgotten, PhoneAlerts, PushService,
    WantedAlerts,
};
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, OpenMode, PrivateDirectory};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

const PHONES: &str = "phones.json";
const EVENTS: &str = "events.jsonl";
const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
enum StoredKind {
    NeedsYou,
    Finished,
    Failed,
    Handoff,
}

impl From<AlertKind> for StoredKind {
    fn from(kind: AlertKind) -> Self {
        match kind {
            AlertKind::NeedsYou => Self::NeedsYou,
            AlertKind::Finished => Self::Finished,
            AlertKind::Failed => Self::Failed,
            AlertKind::Handoff => Self::Handoff,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum StoredService {
    Development,
    Production,
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stored {
    token: String,
    service: StoredService,
    kinds: BTreeSet<StoredKind>,
}

impl From<StoredKind> for AlertKind {
    fn from(kind: StoredKind) -> Self {
        match kind {
            StoredKind::NeedsYou => Self::NeedsYou,
            StoredKind::Finished => Self::Finished,
            StoredKind::Failed => Self::Failed,
            StoredKind::Handoff => Self::Handoff,
        }
    }
}

impl Stored {
    fn wanted(&self) -> Option<WantedAlerts> {
        Some(WantedAlerts {
            token: DeviceToken::new(&self.token)?,
            service: match self.service {
                StoredService::Development => PushService::Development,
                StoredService::Production => PushService::Production,
            },
            kinds: self.kinds.iter().copied().map(AlertKind::from).collect(),
        })
    }
}

impl From<WantedAlerts> for Stored {
    fn from(wanted: WantedAlerts) -> Self {
        Self {
            token: wanted.token.expose().to_owned(),
            service: match wanted.service {
                PushService::Development => StoredService::Development,
                PushService::Production => StoredService::Production,
            },
            kinds: wanted.kinds.into_iter().map(StoredKind::from).collect(),
        }
    }
}

type Phones = BTreeMap<String, Stored>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Standing<'a> {
    token_fingerprint: String,
    service: StoredService,
    kinds: &'a BTreeSet<StoredKind>,
}

impl<'a> Standing<'a> {
    fn of(stored: &'a Stored) -> io::Result<Self> {
        let token = DeviceToken::new(&stored.token);
        Ok(Self {
            token_fingerprint: token.ok_or(ErrorKind::InvalidData)?.fingerprint(),
            service: stored.service,
            kinds: &stored.kinds,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event<'a> {
    observed_at_ms: u64,
    phase: &'static str,
    credential_id: &'a str,
    before: Option<Standing<'a>>,
    after: Option<Standing<'a>>,
    cause: &'static str,
    initiator: &'a str,
    request_id: &'a str,
}

struct Move<'a> {
    credential: &'a str,
    before: Option<&'a Stored>,
    after: Option<&'a Stored>,
    cause: &'static str,
}

pub struct FilePhoneAlerts {
    root: PathBuf,
    audit: PathBuf,
    clock: Arc<dyn Clock>,
    owed: Mutex<Vec<u8>>,
}

impl FilePhoneAlerts {
    pub fn open(namespace: &Path, clock: Arc<dyn Clock>) -> Self {
        let audit = namespace.join("conversations").join("audit");
        Self {
            root: namespace.join("phone-alerts"),
            audit: audit.join("phone-alerts"),
            clock,
            owed: Mutex::default(),
        }
    }

    fn read(&self) -> io::Result<Phones> {
        let opened = PrivateDirectory::open_root(&self.root)
            .and_then(|root| root.open_file(OsStr::new(PHONES), OpenMode::ReadNonblocking));
        let file = match opened {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Phones::new()),
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    fn write(&self, phones: &Phones) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(phones)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(ErrorKind::StorageFull.into());
        }
        create_directory(&self.root)?;
        let root = PrivateDirectory::open_root(&self.root)?;
        let next = root.reserve_temp()?;
        next.as_file().write_all(&bytes)?;
        next.as_file().sync_all()?;
        let published = next.replace(OsStr::new(PHONES));
        published.map(drop).map_err(io::Error::other)
    }

    fn record(
        &self,
        owed: &mut Vec<u8>,
        phase: &'static str,
        moves: &[Move<'_>],
        change: &AlertChange<'_>,
    ) -> io::Result<()> {
        let mut lines = Vec::new();
        for moved in moves {
            let event = Event {
                observed_at_ms: self.clock.unix_milliseconds(),
                phase,
                credential_id: moved.credential,
                before: moved.before.map(Standing::of).transpose()?,
                after: moved.after.map(Standing::of).transpose()?,
                cause: moved.cause,
                initiator: change.by,
                request_id: change.request,
            };
            serde_json::to_writer(&mut lines, &event)?;
            lines.push(b'\n');
        }
        owed.append(&mut lines);
        self.settle(owed)
    }

    fn settle(&self, owed: &mut Vec<u8>) -> io::Result<()> {
        if owed.is_empty() {
            return Ok(());
        }
        let is_new = !self.audit.exists();
        create_directory(&self.audit)?;
        if let Some(parent) = self.audit.parent().filter(|_| is_new) {
            sync_directory(parent)?;
        }
        let folder = PrivateDirectory::open_root(&self.audit)?;
        let mut file = folder.open_file(OsStr::new(EVENTS), OpenMode::OpenOrCreate)?;
        if file.seek(SeekFrom::End(0))? > 0 {
            let mut last = [0];
            file.seek(SeekFrom::End(-1))?;
            file.read_exact(&mut last)?;
            if last != *b"\n" {
                file.write_all(b"\n")?;
            }
        }
        file.write_all(owed)?;
        file.sync_all()?;
        folder.sync()?;
        owed.clear();
        Ok(())
    }

    fn carry_out(
        &self,
        owed: &mut Vec<u8>,
        phones: &Phones,
        must: bool,
        moves: &[Move<'_>],
        change: &AlertChange<'_>,
    ) -> Result<(), AlertsRefused> {
        let earlier = owed.len();
        let asked = self.record(owed, "asked", moves, change);
        if let Err(error) = &asked {
            tracing::warn!(%error, "a change of a phone's alerts can't be recorded");
            if !must {
                owed.truncate(earlier);
                return Err(AlertsRefused::NotRecorded);
            }
        }
        let written = self.write(phones);
        let phase = match &written {
            Ok(()) => "done",
            Err(error) => {
                tracing::warn!(%error, "a phone's alerts can't be saved");
                "not_confirmed"
            }
        };
        let recorded = self.record(owed, phase, moves, change);
        if let Err(error) = &recorded {
            tracing::warn!(%error, phase, "how a change of a phone's alerts ended can't be recorded");
        }
        written
            .and(asked)
            .and(recorded)
            .map_err(|_| AlertsRefused::NotConfirmed)
    }

    fn drop_phone(
        &self,
        change: &AlertChange<'_>,
        cause: &'static str,
        must: bool,
        is_it: impl FnOnce(&Stored) -> bool,
    ) -> Result<(), AlertsRefused> {
        let mut owed = self.owed.lock().unwrap_or_else(PoisonError::into_inner);
        let mut after = self.phones()?;
        let dropped = after.remove(change.credential).filter(is_it);
        let Some(dropped) = dropped else {
            return self.unchanged(&mut owed);
        };
        let moves = [Move {
            credential: change.credential,
            before: Some(&dropped),
            after: None,
            cause,
        }];
        self.carry_out(&mut owed, &after, must, &moves, change)
    }

    fn unchanged(&self, owed: &mut Vec<u8>) -> Result<(), AlertsRefused> {
        self.settle(owed).map_err(|error| {
            tracing::warn!(%error, "how a change of a phone's alerts ended can't be recorded");
            AlertsRefused::NotConfirmed
        })
    }

    fn phones(&self) -> Result<Phones, AlertsRefused> {
        self.read().map_err(|error| {
            tracing::warn!(%error, "the alerts phones want can't be read");
            AlertsRefused::NotKept
        })
    }
}

impl PhoneAlerts for FilePhoneAlerts {
    fn set(&self, change: AlertChange<'_>, wanted: WantedAlerts) -> Result<(), AlertsRefused> {
        let mut owed = self.owed.lock().unwrap_or_else(PoisonError::into_inner);
        let before = self.phones()?;
        let wanted = Stored::from(wanted);
        if before.get(change.credential) == Some(&wanted) {
            return self.unchanged(&mut owed);
        }
        let mut moves = vec![Move {
            credential: change.credential,
            before: before.get(change.credential),
            after: Some(&wanted),
            cause: "set",
        }];
        let same_phone = before.iter().filter(|(credential, stored)| {
            credential.as_str() != change.credential && stored.token == wanted.token
        });
        moves.extend(same_phone.map(|(credential, stored)| Move {
            credential,
            before: Some(stored),
            after: None,
            cause: "set_under_another_credential",
        }));
        let mut after = before.clone();
        after.retain(|_, stored| stored.token != wanted.token);
        after.insert(change.credential.to_owned(), wanted.clone());
        self.carry_out(&mut owed, &after, false, &moves, &change)
    }

    fn forget(&self, change: AlertChange<'_>, cause: Forgotten) -> Result<(), AlertsRefused> {
        let said = match cause {
            Forgotten::Asked => "removed",
            Forgotten::CredentialRevoked => "credential_revoked",
            Forgotten::Unpaired => "unpaired",
        };
        self.drop_phone(&change, said, cause != Forgotten::Asked, |_| true)
    }

    fn forget_gone(
        &self,
        change: AlertChange<'_>,
        token: &DeviceToken,
    ) -> Result<(), AlertsRefused> {
        let is_it = |stored: &Stored| stored.token == token.expose();
        self.drop_phone(&change, "gone_at_apple", true, is_it)
    }

    fn kept(&self) -> Result<Vec<(String, WantedAlerts)>, AlertsRefused> {
        let _one_at_a_time = self.owed.lock().unwrap_or_else(PoisonError::into_inner);
        let phones = self.phones()?.into_iter();
        let wanted = phones.map(|(credential, stored)| Some((credential, stored.wanted()?)));
        wanted.collect::<Option<_>>().ok_or(AlertsRefused::NotKept)
    }
}

#[cfg(test)]
#[path = "../../tests/alerts.rs"]
mod tests;
