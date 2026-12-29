use super::{InvitationDesk, ParcelFiles};
use crate::domain::{AwayError, Between};
use nessa_cloud_contract::{
    InvitationWithMissing, NewParcel, Parcel, ParcelLabel, ParcelPart, ParcelWay,
    MOST_PARCEL_PARTS, MOST_PARCEL_PART_BYTES,
};
use nessa_cloud_sealing::{random_id, Entropy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

const LONGEST_NAME: usize = 256;
const LONGEST_TITLE: usize = 120;
const HISTORY: &str = "history";
const UNTITLED: &str = "Untitled chat";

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
    pub(super) files: Arc<dyn ParcelFiles>,
    pub(super) entropy: Arc<dyn Entropy>,
}

fn broken(error: impl std::fmt::Display) -> AwayError {
    AwayError::Parcel(error.to_string())
}

fn digest_of(bytes: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(bytes)))
}

fn part_at(folder: &Path, digest: &str) -> PathBuf {
    folder.join(format!("{}.part", digest.trim_start_matches("sha256:")))
}

fn title_of(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    line.chars().take(LONGEST_TITLE).collect()
}

impl Parcels {
    pub(super) fn new_id(&self, prefix: &str) -> Result<String, AwayError> {
        random_id(self.entropy.as_ref(), prefix)
            .map_err(|_| AwayError::Record("no randomness".into()))
    }

    async fn pack(&self, sent: &Sent, folder: &Path) -> Result<NewParcel, AwayError> {
        let history = folder.join(HISTORY);
        let bytes = self.files.size(&history).await?;
        if bytes.div_ceil(MOST_PARCEL_PART_BYTES) >= MOST_PARCEL_PARTS {
            return Err(AwayError::Stays(
                "this chat is too long to be handed over".into(),
            ));
        }
        let mut parts = Vec::new();
        let mut part =
            serde_json::to_vec(sent).map_err(|error| AwayError::Record(error.to_string()))?;
        let mut read = 0;
        while !part.is_empty() {
            let digest = digest_of(&part);
            let size = part.len() as u64;
            self.files.write(&part_at(folder, &digest), part).await?;
            parts.push(ParcelPart {
                digest,
                bytes: size,
            });
            part = self
                .files
                .read(&history, read, MOST_PARCEL_PART_BYTES)
                .await?;
            read += part.len() as u64;
        }
        let title = title_of(sent.title.as_deref().unwrap_or_default());
        Ok(NewParcel {
            parcel: self.new_id("parcel_")?,
            label: ParcelLabel {
                title: if title.trim().is_empty() {
                    UNTITLED.into()
                } else {
                    title
                },
                bytes,
            },
            parts,
        })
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
        let parcel = self.pack(sent, folder).await?;
        let missing = self.asks(between, way, &parcel).await?.missing;
        if missing.is_empty() {
            return Ok(());
        }
        for digest in missing {
            let file = part_at(folder, &digest);
            let part = self.files.read(&file, 0, MOST_PARCEL_PART_BYTES).await?;
            self.desk
                .put_part(&between.invitation, way, &digest, part)
                .await?;
        }
        self.asks(between, way, &parcel).await.map(drop)
    }

    pub(super) fn title(parcel: &Parcel) -> String {
        parcel
            .label
            .as_ref()
            .map(|label| title_of(&label.title))
            .unwrap_or_default()
    }

    pub(super) async fn fetch(
        &self,
        between: &Between,
        way: ParcelWay,
        parcel: &Parcel,
        folder: &Path,
    ) -> Result<Sent, AwayError> {
        let at = folder.join(HISTORY);
        self.files.empty(folder).await?;
        let mut sent = None;
        for part in &parcel.parts {
            let invitation = &between.invitation;
            let bytes = self.desk.part(invitation, way, &part.digest).await?;
            if digest_of(&bytes) != part.digest {
                return Err(broken("a part of it is damaged"));
            }
            if sent.is_none() {
                sent = Some(Sent::read(&bytes)?);
                continue;
            }
            self.files.append(&at, bytes).await?;
        }
        sent.ok_or_else(|| broken("it is empty"))
    }
}
