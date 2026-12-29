use super::{artifacts_failed, CopyHost, Entry};
use crate::application::files::{digest_of, FilesOf};
use crate::application::{CopySource, SourceArtifact, SourceVersion};
use crate::domain::SourceProblem;
use nessa_cloud_contract::{CopyDetails, CopyFile, CopyFileKind, CopyPart};
use nessa_copies_core::files::{
    first_that_fits, parts_of, Room, MOST_DETAILS_BYTES, MOST_PARTS, PART_BYTES,
};
use nessa_sync::publishing::application::{
    OnShelf, Opening, Packing, PackingProblem, Place, Plan, Says,
};
use nessa_sync::publishing::domain::Id;
use std::sync::Arc;

const COMMENTS_TYPE: &str = "application/json";

pub struct ArtifactPacking {
    pub source: Arc<dyn CopySource>,
}

pub struct Contents {
    pub(super) details: CopyDetails,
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

fn source_failed(problem: SourceProblem) -> PackingProblem {
    match problem {
        SourceProblem::Gone => PackingProblem::Changed,
        SourceProblem::Unavailable(detail) => {
            artifacts_failed(&detail);
            PackingProblem::Unavailable("storage_unavailable")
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

pub(super) fn artifact_says(artifact: String, entry: &Entry) -> Says<CopyHost> {
    Says {
        change: entry.details.change,
        contents: Contents {
            details: entry.details.clone(),
            newest_first: Vec::new(),
            artifact,
            comments: Vec::new(),
        },
        parts: entry.parts.clone(),
    }
}

impl Packing<CopyHost> for ArtifactPacking {
    async fn ready(&self) -> Result<(), PackingProblem> {
        Ok(())
    }

    async fn hold(&self, _: &String, _: &Id) -> Result<(), PackingProblem> {
        Ok(())
    }

    async fn open(&self, (): &()) -> Result<Option<()>, PackingProblem> {
        Ok(Some(()))
    }

    async fn release(&self, (): &()) -> Result<(), PackingProblem> {
        Ok(())
    }

    fn is_held(&self, (): &(), (): &()) -> bool {
        true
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

    fn already_there(&self, earlier: &Says<CopyHost>, piece: &Piece) -> Option<CopyPart> {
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
        (): &(),
        _: &Place,
        plain: &[u8],
    ) -> Result<(CopyPart, Vec<u8>), PackingProblem> {
        let part = CopyPart {
            digest: digest_of(plain),
            bytes: plain.len() as u64,
        };
        Ok((part, plain.to_vec()))
    }

    fn open_part(
        &self,
        (): &(),
        _: &Place,
        part: &CopyPart,
        bytes: &[u8],
    ) -> Result<Vec<u8>, PackingProblem> {
        if digest_of(bytes) == part.digest {
            Ok(bytes.to_vec())
        } else {
            Err(PackingProblem::Refused("part_changed"))
        }
    }

    fn cut(&self, contents: &Contents, sent: &[Vec<CopyPart>]) -> (Contents, Vec<CopyPart>) {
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
        (): &(),
        _: &Place,
        _: u64,
        contents: &Contents,
        parts: &[CopyPart],
    ) -> Result<Entry, PackingProblem> {
        Ok(Entry {
            details: contents.details.clone(),
            parts: parts.to_vec(),
        })
    }

    fn is_sealed_with(&self, _: &Entry, (): &()) -> bool {
        true
    }

    async fn check(
        &self,
        place: &Place,
        entry: &OnShelf<Entry>,
        (): &(),
    ) -> Result<Option<Says<CopyHost>>, PackingProblem> {
        let opened = self.open_entry(place, entry, None).await?;
        Ok(opened.map(|one| one.what))
    }
}
