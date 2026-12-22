use super::{artifacts_failed, CopyHost, Entry, SealedPart};
use crate::application::engine::shelf::place_of;
use crate::application::opening::signed_details;
use crate::application::sealing::{
    contents_digest, new_id, open_part, seal_details, seal_part, FilesOf,
};
use crate::application::{
    CopyKey, CopyKeys, CopySource, Signature, SourceArtifact, SourceVersion, Unsigned,
};
use crate::domain::{KeyProblem, SourceProblem};
use nessa_cloud_contract::{CopyDetails, CopyFile, CopyFileKind, CopyPart};
use nessa_cloud_sealing::{Entropy, SealingProblem};
use nessa_copies_core::files::{
    first_that_fits, parts_of, Room, MOST_DETAILS_BYTES, MOST_PARTS, PART_BYTES,
};
use nessa_sync::publishing::application::{OnShelf, Packing, PackingProblem, Place, Plan, Says};
use nessa_sync::publishing::domain::Id;
use std::sync::Arc;
use std::time::Duration;

const COMMENTS_TYPE: &str = "application/json";

pub struct ArtifactPacking {
    pub source: Arc<dyn CopySource>,
    pub keys: Arc<dyn CopyKeys>,
    pub entropy: Arc<dyn Entropy>,
}

pub struct Contents {
    details: CopyDetails,
    newest_first: Vec<usize>,
    artifact: String,
    comments: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Piece {
    kind: CopyFileKind,
    version: u32,
    file_bytes: u64,
    index: u32,
}

impl Piece {
    fn all_of(file: &CopyFile) -> impl Iterator<Item = Self> + '_ {
        (0..file.parts).map(|index| Self {
            kind: file.kind,
            version: file.version,
            file_bytes: file.bytes,
            index,
        })
    }

    fn span(&self) -> (u64, u64) {
        let start = u64::from(self.index) * PART_BYTES;
        (start, self.file_bytes.min(start + PART_BYTES))
    }
}

fn key_failed(problem: KeyProblem) -> PackingProblem {
    match problem {
        KeyProblem::VaultLocked => PackingProblem::NotNow("vault_locked"),
        KeyProblem::Missing => PackingProblem::NotNow("account_key_missing"),
        KeyProblem::NotSignedIn => PackingProblem::SignedOut,
        KeyProblem::Changing | KeyProblem::Unavailable => {
            PackingProblem::Unavailable("cloud_unavailable")
        }
        KeyProblem::SlowDown { seconds } => {
            PackingProblem::SlowDown(Duration::from_secs(seconds.into()))
        }
        KeyProblem::StorageUnavailable => PackingProblem::Unavailable("storage_unavailable"),
        KeyProblem::NotFound => PackingProblem::Refused("key_not_found"),
        KeyProblem::NotTrusted => PackingProblem::Refused("key_not_trusted"),
    }
}

fn source_failed(problem: SourceProblem) -> PackingProblem {
    match problem {
        SourceProblem::Gone => PackingProblem::Changed,
        SourceProblem::Unavailable(detail) => {
            artifacts_failed(&detail);
            PackingProblem::Unavailable("storage_unavailable")
        }
    }
}

fn sealing_failed(problem: SealingProblem) -> PackingProblem {
    match problem {
        SealingProblem::NoRandomness => PackingProblem::Unavailable("storage_unavailable"),
        SealingProblem::Malformed | SealingProblem::CannotOpen | SealingProblem::UnusableKey => {
            PackingProblem::Refused("cannot_be_sealed")
        }
    }
}

fn json_bytes(value: &impl serde::Serialize) -> Option<usize> {
    serde_json::to_vec(value).ok().map(|bytes| bytes.len() + 1)
}

fn file(kind: CopyFileKind, version: &SourceVersion, bytes: u64) -> Option<CopyFile> {
    Some(CopyFile {
        kind,
        version: version.number,
        name: version.name.clone(),
        mime_type: match kind {
            CopyFileKind::Content => version.mime_type.clone(),
            CopyFileKind::Comments => COMMENTS_TYPE.to_owned(),
        },
        bytes,
        parts: parts_of(bytes)?,
        recorded_at_ms: version.recorded_at_ms,
    })
}

fn details_of(now: &SourceArtifact, files: Vec<CopyFile>) -> CopyDetails {
    CopyDetails {
        change: now.change,
        conversation_id: now.conversation.clone(),
        chat_title: now
            .chat_title
            .as_ref()
            .filter(|title| !title.is_empty())
            .map(|title| title.chars().take(256).collect()),
        files,
    }
}

fn oldest_first_that_fit(now: &SourceArtifact) -> Option<Vec<Vec<CopyFile>>> {
    let newest = now.oldest_first.last()?;
    file(CopyFileKind::Content, newest, newest.bytes)?;
    let mut groups = Vec::new();
    for version in &now.oldest_first {
        let Some(content) = file(CopyFileKind::Content, version, version.bytes) else {
            continue;
        };
        let mut files = vec![content];
        let comments = now.comments.as_deref().unwrap_or_default();
        if version.number == newest.number && !comments.is_empty() {
            let bytes = comments.len() as u64;
            files.push(file(CopyFileKind::Comments, version, bytes)?);
        }
        groups.push(files);
    }
    let empty = json_bytes(&details_of(now, Vec::new()))?;
    let room = Room {
        parts: MOST_PARTS,
        details: MOST_DETAILS_BYTES.checked_sub(empty)?,
    };
    let sizes = groups
        .iter()
        .map(|files| {
            Some(Room {
                parts: files.iter().map(|file| file.parts).sum(),
                details: files.iter().map(json_bytes).sum::<Option<usize>>()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let first = first_that_fits(&sizes, room)?;
    Some(groups.split_off(first))
}

fn plan_of(artifact: &Id, now: SourceArtifact) -> Option<Plan<CopyHost>> {
    let oldest_first = oldest_first_that_fit(&now)?;
    let groups = oldest_first
        .iter()
        .rev()
        .map(|files| files.iter().flat_map(Piece::all_of).collect())
        .collect();
    let mut newest_first = Vec::with_capacity(oldest_first.len());
    let mut files = Vec::new();
    for group in oldest_first {
        newest_first.push(files.len());
        files.extend(group);
    }
    newest_first.reverse();
    Some(Plan {
        change: now.change,
        contents: Contents {
            details: details_of(&now, files),
            newest_first,
            artifact: artifact.as_str().to_owned(),
            comments: now.comments.unwrap_or_default(),
        },
        groups,
    })
}

impl ArtifactPacking {
    async fn read_content(
        &self,
        contents: &Contents,
        piece: &Piece,
    ) -> Result<Vec<u8>, PackingProblem> {
        let (mut offset, end) = piece.span();
        let mut plain = Vec::with_capacity((end - offset) as usize);
        while offset < end {
            let most = (end - offset) as usize;
            let read = self
                .source
                .read(&contents.artifact, piece.version, offset, most)
                .await
                .map_err(source_failed)?;
            if read.is_empty() || read.len() > most {
                return Err(PackingProblem::Refused("content_changed"));
            }
            offset += read.len() as u64;
            plain.extend_from_slice(&read);
        }
        Ok(plain)
    }
}

impl Packing<CopyHost> for ArtifactPacking {
    async fn ready(&self) -> Result<(), PackingProblem> {
        self.keys.ready().await.map_err(key_failed)
    }

    async fn hold(&self, _: &String, _: &Id) -> Result<String, PackingProblem> {
        new_id(&*self.entropy, "key_").map_err(sealing_failed)
    }

    async fn open(&self, held: &String) -> Result<Option<CopyKey>, PackingProblem> {
        match self.keys.key_for(held).await {
            Err(KeyProblem::NotFound) => Ok(None),
            answer => answer.map(Some).map_err(key_failed),
        }
    }

    async fn release(&self, held: &String) -> Result<(), PackingProblem> {
        match self.keys.remove_key(held).await {
            Ok(()) | Err(KeyProblem::NotFound) => Ok(()),
            Err(problem) => Err(key_failed(problem)),
        }
    }

    fn is_held(&self, held: &String, key: &CopyKey) -> bool {
        *held == key.key.key
    }

    async fn plan(&self, owner: &String, item: &Id) -> Result<Plan<CopyHost>, PackingProblem> {
        let now = self.source.artifact(owner, item.as_str()).await;
        let now = now.map_err(source_failed)?;
        plan_of(item, now).ok_or(PackingProblem::Refused("too_large_or_empty"))
    }

    async fn read(&self, contents: &Contents, piece: &Piece) -> Result<Vec<u8>, PackingProblem> {
        match piece.kind {
            CopyFileKind::Content => self.read_content(contents, piece).await,
            CopyFileKind::Comments => {
                let (start, end) = piece.span();
                let part = contents.comments.get(start as usize..end as usize);
                Ok(part.unwrap_or_default().to_vec())
            }
        }
    }

    fn already_there(&self, earlier: &Says<CopyHost>, piece: &Piece) -> Option<SealedPart> {
        if piece.kind != CopyFileKind::Content {
            return None;
        }
        let details = &earlier.contents.details;
        let (index, held) = details.content(piece.version)?;
        if held.bytes != piece.file_bytes {
            return None;
        }
        let first = details.part_ranges().get(index)?.start;
        earlier.parts.get(first + piece.index as usize).cloned()
    }

    fn seal_part(
        &self,
        key: &CopyKey,
        place: &Place,
        plain: &[u8],
    ) -> Result<(SealedPart, Vec<u8>), PackingProblem> {
        let place = place_of(place);
        let sealed = seal_part(&*self.entropy, &place, key.pair(), plain);
        let (part, sealed) = sealed.map_err(sealing_failed)?;
        let key_version = key.key.version;
        Ok((SealedPart { part, key_version }, sealed))
    }

    fn open_part(
        &self,
        key: &CopyKey,
        place: &Place,
        part: &SealedPart,
        sealed: &[u8],
    ) -> Result<Vec<u8>, PackingProblem> {
        let plain = open_part(&place_of(place), key.pair(), &part.part, sealed);
        Ok(plain.map_err(sealing_failed)?.to_vec())
    }

    fn cut(&self, contents: &Contents, sent: &[Vec<SealedPart>]) -> (Contents, Vec<SealedPart>) {
        let first = sent.len().checked_sub(1);
        let first = first.and_then(|last| contents.newest_first.get(last).copied());
        let files = contents.details.files.get(first.unwrap_or_default()..);
        let contents = Contents {
            details: CopyDetails {
                files: files.unwrap_or_default().to_vec(),
                ..contents.details.clone()
            },
            newest_first: Vec::new(),
            artifact: contents.artifact.clone(),
            comments: Vec::new(),
        };
        (contents, sent.iter().rev().flatten().cloned().collect())
    }

    async fn seal_entry(
        &self,
        key: &CopyKey,
        place: &Place,
        revision: u64,
        contents: &Contents,
        parts: &[SealedPart],
    ) -> Result<Entry, PackingProblem> {
        let place = place_of(place);
        let parts: Vec<CopyPart> = parts.iter().map(|one| one.part.clone()).collect();
        let digest = contents_digest(&parts).map_err(sealing_failed)?;
        let details = seal_details(
            &*self.entropy,
            &place,
            key.pair(),
            revision,
            &digest,
            &contents.details,
        )
        .map_err(sealing_failed)?;
        let signature = self.keys.sign(Unsigned {
            place: &place,
            revision,
            key: &key.key,
            details: &details,
            contents: &digest,
        });
        let signature = signature.await.map_err(key_failed)?;
        Ok(Entry {
            key: key.key.clone(),
            details,
            parts,
            account_key_version: signature.account_key_version,
            signature: signature.signature,
        })
    }

    fn is_sealed_with(&self, entry: &Entry, key: &CopyKey) -> bool {
        entry.key == key.key
    }

    async fn check(
        &self,
        place: &Place,
        entry: &OnShelf<Entry>,
        key: &CopyKey,
    ) -> Result<Option<Says<CopyHost>>, PackingProblem> {
        let OnShelf { revision, entry } = entry;
        let Ok(digest) = contents_digest(&entry.parts) else {
            return Ok(None);
        };
        let cloud = place_of(place);
        let unsigned = Unsigned {
            place: &cloud,
            revision: *revision,
            key: &entry.key,
            details: &entry.details,
            contents: &digest,
        };
        let signature = Signature {
            account_key_version: entry.account_key_version,
            signature: entry.signature.clone(),
        };
        let opened = signed_details(&*self.keys, unsigned, &signature, Some(key.clone())).await;
        let opened = opened.map_err(key_failed)?;
        let details = opened
            .map(|(_, details)| details)
            .filter(|details| details.is_whole(entry.parts.len()));
        Ok(details.map(|details| Says {
            change: details.change,
            contents: Contents {
                details,
                newest_first: Vec::new(),
                artifact: cloud.artifact,
                comments: Vec::new(),
            },
            parts: entry
                .parts
                .iter()
                .map(|part| SealedPart {
                    part: part.clone(),
                    key_version: entry.key.version,
                })
                .collect(),
        }))
    }
}
