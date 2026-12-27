use super::{InvitationDesk, ParcelKeys};
use crate::domain::{AwayError, Between};
use nessa_cloud_contract::{
    InvitationWithMissing, NewParcel, Parcel, ParcelLabel, ParcelPart, ParcelWay,
};
use nessa_cloud_sealing::{
    open_parcel_label, open_parcel_part, parcel_part_digest, seal_parcel_label, seal_parcel_part,
    Entropy, SealingProblem,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

const PART: u64 = 8 * 1024 * 1024;
const MOST_PARTS: u64 = 256;
const LONGEST_NAME: usize = 256;
const LONGEST_TITLE: usize = 120;
const HISTORY: &str = "history";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sent {
    pub title: Option<String>,
    pub agent: String,
    pub model: String,
}

impl Sent {
    fn read(plain: &[u8]) -> Result<Self, AwayError> {
        let sent: Self = serde_json::from_slice(plain).map_err(broken)?;
        let is_fit = |name: &str| (1..=LONGEST_NAME).contains(&name.len());
        if is_fit(&sent.agent) && is_fit(&sent.model) {
            Ok(sent)
        } else {
            Err(broken("its agent isn't named"))
        }
    }
}

pub(super) struct Parcels {
    pub(super) desk: Arc<dyn InvitationDesk>,
    pub(super) keys: Arc<dyn ParcelKeys>,
    pub(super) entropy: Arc<dyn Entropy>,
}

fn disk(error: std::io::Error) -> AwayError {
    AwayError::Record(error.to_string())
}

fn broken(error: impl std::fmt::Display) -> AwayError {
    AwayError::Parcel(error.to_string())
}

fn unsealed(problem: SealingProblem) -> AwayError {
    match problem {
        SealingProblem::NoRandomness => AwayError::Record("no randomness".into()),
        problem => AwayError::Parcel(format!("{problem:?}")),
    }
}

fn sealed_at(folder: &Path, digest: &str) -> PathBuf {
    folder.join(format!("{}.sealed", digest.trim_start_matches("sha256:")))
}

async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AwayError> + Send + 'static,
) -> Result<T, AwayError> {
    nessa_telemetry::blocking(work)
        .await
        .map_err(|error| AwayError::Record(error.to_string()))?
}

fn unsigned(parcel: &Parcel) -> NewParcel {
    NewParcel {
        key: parcel.key.clone(),
        locked_for: parcel.locked_for,
        locked: parcel.locked.clone(),
        label: parcel.label.clone(),
        signed_with: parcel.signed_with,
        signature: parcel.signature.clone(),
        parts: parcel.parts.clone(),
    }
}

impl Parcels {
    async fn seal(
        &self,
        between: &Between,
        way: ParcelWay,
        sent: &Sent,
        folder: &Path,
    ) -> Result<NewParcel, AwayError> {
        let lock = self.keys.lock(between.place(way)).await?;
        let (entropy, between_too) = (self.entropy.clone(), between.clone());
        let (sent, folder) = (sent.clone(), folder.to_owned());
        let parcel = aside(move || {
            let place = between_too.place(way);
            let (key, secret) = (lock.key.as_str(), &lock.secret);
            let mut parts = Vec::new();
            let mut seal = |plain: &[u8]| {
                let sealed = seal_parcel_part(entropy.as_ref(), secret, place, key, plain)
                    .map_err(unsealed)?;
                let digest = parcel_part_digest(&sealed);
                fs::write(sealed_at(&folder, &digest), &sealed).map_err(disk)?;
                parts.push(ParcelPart {
                    digest,
                    bytes: sealed.len() as u64,
                });
                Ok::<_, AwayError>(())
            };
            let said = |error: serde_json::Error| AwayError::Record(error.to_string());
            let mut history = File::open(folder.join(HISTORY)).map_err(disk)?;
            let bytes = history.metadata().map_err(disk)?.len();
            if bytes.div_ceil(PART) >= MOST_PARTS {
                return Err(AwayError::Stays(
                    "this chat is too long to be handed over".into(),
                ));
            }
            seal(&serde_json::to_vec(&sent).map_err(said)?)?;
            loop {
                let mut plain = Vec::new();
                let read = Read::by_ref(&mut history)
                    .take(PART)
                    .read_to_end(&mut plain);
                if read.map_err(disk)? == 0 {
                    break;
                }
                seal(&plain)?;
            }
            let label = ParcelLabel {
                title: sent.title.unwrap_or_else(|| "Untitled chat".into()),
                bytes,
            };
            let label = serde_json::to_vec(&label).map_err(said)?;
            Ok(NewParcel {
                label: seal_parcel_label(entropy.as_ref(), secret, place, key, &label)
                    .map_err(unsealed)?,
                key: lock.key.clone(),
                locked_for: lock.locked_for,
                locked: lock.locked,
                signed_with: lock.locked_for,
                signature: String::new(),
                parts,
            })
        })
        .await?;
        self.keys.sign(between.place(way), parcel).await
    }

    async fn asks(
        &self,
        between: &Between,
        way: ParcelWay,
        parcel: &NewParcel,
    ) -> Result<InvitationWithMissing, AwayError> {
        let invitation = &between.invitation;
        match way {
            ParcelWay::Out => {
                let to = &between.receiver;
                self.desk.offer(invitation, to, parcel).await
            }
            ParcelWay::Back => self.desk.give_back(invitation, parcel).await,
        }
    }

    pub(super) async fn send(
        &self,
        between: &Between,
        way: ParcelWay,
        sent: &Sent,
        folder: &Path,
    ) -> Result<(), AwayError> {
        let parcel = self.seal(between, way, sent, folder).await?;
        let missing = self.asks(between, way, &parcel).await?.missing;
        if missing.is_empty() {
            return Ok(());
        }
        for digest in missing {
            let file = sealed_at(folder, &digest);
            let sealed = aside(move || fs::read(file).map_err(disk)).await?;
            self.desk
                .put_part(&between.invitation, way, &digest, sealed)
                .await?;
        }
        self.asks(between, way, &parcel).await.map(drop)
    }

    pub(super) async fn label(
        &self,
        between: &Between,
        way: ParcelWay,
        parcel: &Parcel,
    ) -> Result<String, AwayError> {
        let place = between.place(way);
        let secret = self.keys.open(place, &unsigned(parcel)).await?;
        let label = open_parcel_label(&secret, place, &parcel.key, &parcel.label);
        let label: ParcelLabel =
            serde_json::from_slice(&label.map_err(unsealed)?).map_err(broken)?;
        let line = label.title.lines().next().unwrap_or_default();
        Ok(line.chars().take(LONGEST_TITLE).collect())
    }

    pub(super) async fn fetch(
        &self,
        between: &Between,
        way: ParcelWay,
        parcel: &Parcel,
        folder: &Path,
    ) -> Result<Sent, AwayError> {
        let place = between.place(way);
        let secret = self.keys.open(place, &unsigned(parcel)).await?;
        let at = folder.join(HISTORY);
        let made = folder.to_owned();
        aside(move || {
            let _ = fs::remove_dir_all(&made);
            fs::create_dir_all(&made).map_err(disk)
        })
        .await?;
        let mut sent = None;
        for part in &parcel.parts {
            let invitation = &between.invitation;
            let sealed = self.desk.part(invitation, way, &part.digest).await?;
            let plain = open_parcel_part(&secret, place, &parcel.key, &part.digest, &sealed)
                .map_err(unsealed)?;
            if sent.is_none() {
                sent = Some(Sent::read(&plain)?);
                continue;
            }
            let at = at.clone();
            aside(move || {
                let mut history = File::options().create(true).append(true).open(at);
                let history = history
                    .as_mut()
                    .map_err(|error| AwayError::Record(error.to_string()))?;
                history.write_all(&plain).map_err(disk)
            })
            .await?;
        }
        sent.ok_or_else(|| broken("it is empty"))
    }
}
