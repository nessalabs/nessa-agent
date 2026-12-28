use super::packing::{artifact_says, key_failed, ArtifactPacking, Contents};
use super::shelf::place_of;
use super::{CopyHost, Entry, SealedDetails, Session, Summary};
use crate::application::sealing::{contents_digest, open_details, FilesOf};
use crate::application::{CopyKey, CopyKeys, CopyRow, Signature, Unsigned};
use crate::domain::{KeyProblem, Place};
use nessa_cloud_contract::{CopyDetails, KeyRef};
use nessa_copies_core::files::PART_BYTES;
use nessa_sync::publishing::application::{
    self as engine, FileInEntry, Listed, OnShelf, Opened, Opening, PackingProblem, Says, Why,
};
use std::sync::Arc;

type Answer<T> = Result<Option<Opened<CopyHost, T>>, PackingProblem>;

async fn signed_details(
    keys: &dyn CopyKeys,
    copy: Unsigned<'_>,
    signature: &Signature,
    known: Option<Arc<CopyKey>>,
) -> Result<Option<(Arc<CopyKey>, CopyDetails)>, KeyProblem> {
    if !keys.is_signed(copy, signature).await? {
        return Ok(None);
    }
    let key = match known {
        Some(key) => key,
        None => Arc::new(keys.open_key(&copy.place.owner, copy.key).await?),
    };
    let details = open_details(
        copy.place,
        key.pair(),
        copy.revision,
        copy.contents,
        copy.details,
    );
    Ok(details.ok().map(|details| (key, details)))
}

fn row_of(place: Place, details: &CopyDetails, saved_at_ms: u64) -> Option<CopyRow> {
    let newest = details.newest()?;
    Some(CopyRow {
        artifact: place.artifact,
        name: newest.name.clone(),
        mime_type: newest.mime_type.clone(),
        bytes: newest.bytes,
        version: newest.version,
        recorded_at_ms: newest.recorded_at_ms,
        copied_at_ms: saved_at_ms,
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
    type KeyName = KeyRef;
    type Row = CopyRow;
    type File = u32;

    fn may_go_on(&self, before: &Session, now: &Session) -> Result<(), Why> {
        same_span(before, now)
    }

    fn key_of_listed(&self, summary: &Summary) -> KeyRef {
        summary.key.clone()
    }

    fn key_of(&self, entry: &Entry) -> KeyRef {
        entry.key.clone()
    }

    async fn open_listed(
        &self,
        listed: &Listed<Summary>,
        known: Option<Arc<CopyKey>>,
    ) -> Answer<CopyRow> {
        let summary = &listed.summary;
        let Some(sealed) = &summary.sealed else {
            return Ok(None);
        };
        let SealedDetails {
            details,
            contents,
            signature,
            saved_at_ms,
        } = sealed;
        let place = place_of(&listed.place);
        let unsigned = Unsigned {
            place: &place,
            revision: listed.revision,
            key: &summary.key,
            details,
            contents,
        };
        let signature = Signature {
            account_key_version: summary.account_key_version,
            signature: signature.clone(),
        };
        let opened = signed_details(&*self.keys, unsigned, &signature, known).await;
        let opened = opened.map_err(key_failed)?;
        Ok(opened.and_then(|(key, details)| {
            let what = row_of(place, &details, *saved_at_ms)?;
            Some(Opened { key, what })
        }))
    }

    async fn open_entry(
        &self,
        place: &engine::Place,
        entry: &OnShelf<Entry>,
        known: Option<Arc<CopyKey>>,
    ) -> Answer<Says<CopyHost>> {
        let OnShelf { revision, entry } = entry;
        let Ok(digest) = contents_digest(&entry.parts) else {
            return Ok(None);
        };
        let place = place_of(place);
        let unsigned = Unsigned {
            place: &place,
            revision: *revision,
            key: &entry.key,
            details: &entry.details,
            contents: &digest,
        };
        let signature = Signature {
            account_key_version: entry.account_key_version,
            signature: entry.signature.clone(),
        };
        let opened = signed_details(&*self.keys, unsigned, &signature, known).await;
        let opened = opened.map_err(key_failed)?;
        let whole = opened.filter(|(_, details)| details.is_whole(entry.parts.len()));
        Ok(whole.map(|(key, details)| Opened {
            key,
            what: artifact_says(place.artifact, details, entry),
        }))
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
