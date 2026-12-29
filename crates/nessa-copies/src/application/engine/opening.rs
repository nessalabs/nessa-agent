use super::packing::{artifact_says, ArtifactPacking, Contents};
use super::{CopyHost, Entry, ListedCopy, Session};
use crate::application::files::FilesOf;
use crate::application::CopyRow;
use nessa_copies_core::files::PART_BYTES;
use nessa_sync::publishing::application::{
    self as engine, FileInEntry, Listed, OnShelf, Opened, Opening, PackingProblem, Says, Why,
};
use std::sync::Arc;

type Answer<T> = Result<Option<Opened<CopyHost, T>>, PackingProblem>;

fn opened<T>(what: T) -> Opened<CopyHost, T> {
    let key = Arc::new(());
    Opened { key, what }
}

fn row_of(artifact: &str, listed: &ListedCopy) -> Option<CopyRow> {
    let newest = listed.details.newest()?;
    Some(CopyRow {
        artifact: artifact.to_owned(),
        name: newest.name.clone(),
        mime_type: newest.mime_type.clone(),
        bytes: newest.bytes,
        version: newest.version,
        recorded_at_ms: newest.recorded_at_ms,
        copied_at_ms: listed.saved_at_ms,
    })
}

pub(in crate::application) fn same_span(before: &Session, now: &Session) -> Result<(), Why> {
    let (before, now) = (&before.signed_in.span, &now.signed_in.span);
    if before.vault != now.vault {
        Err(Why::Host("vault_locked"))
    } else if before.sign_in != now.sign_in {
        Err(Why::SignIn)
    } else {
        Ok(())
    }
}

impl Opening<CopyHost> for ArtifactPacking {
    type KeyName = ();
    type Row = CopyRow;
    type File = u32;

    fn may_go_on(&self, before: &Session, now: &Session) -> Result<(), Why> {
        same_span(before, now)
    }

    fn key_of_listed(&self, _: &Option<ListedCopy>) {}

    fn key_of(&self, _: &Entry) {}

    async fn open_listed(
        &self,
        listed: &Listed<Option<ListedCopy>>,
        _: Option<Arc<()>>,
    ) -> Answer<CopyRow> {
        let artifact = listed.place.item.as_str();
        let row = listed.summary.as_ref();
        Ok(row.and_then(|one| row_of(artifact, one)).map(opened))
    }

    async fn open_entry(
        &self,
        place: &engine::Place,
        entry: &OnShelf<Entry>,
        _: Option<Arc<()>>,
    ) -> Answer<Says<CopyHost>> {
        let entry = &entry.entry;
        let is_whole = entry.details.is_whole(entry.parts.len());
        let artifact = place.item.as_str().to_owned();
        Ok(is_whole.then(|| opened(artifact_says(artifact, entry))))
    }

    fn find(&self, says: &Says<CopyHost>, version: &u32) -> Option<FileInEntry> {
        let Contents { details, .. } = &says.contents;
        let (index, file) = details.content(*version)?;
        Some(FileInEntry {
            parts: details.part_ranges().get(index)?.clone(),
            bytes: file.bytes,
            part_bytes: PART_BYTES,
        })
    }
}
