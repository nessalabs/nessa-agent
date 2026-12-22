use super::follower::Copies;
use super::halt::{Halt, KEY_NOT_FOUND};
use super::{CopyKey, NewPart, Signature, SourceArtifact, SourceVersion, Unsigned};
use crate::domain::{
    contents_digest, new_id, open_details, seal_details, seal_part, AccountStanding, CloudProblem,
    Item, KeyProblem, Place, SealedDetails, SignedIn, OPENED_DETAILS_BYTES,
};
use nessa_cloud_contract::{Copy, CopyFile, CopyFileKind, CopyPart, SaveCopyRequest};
use nessa_copies_core::artifact::Trouble;
use nessa_copies_core::files::{first_that_fits, parts_of, Room, MOST_PARTS, PART_BYTES};

const COMMENTS_TYPE: &str = "application/json";

struct Group {
    version: SourceVersion,
    files: Vec<CopyFile>,
}

struct Attempt<'a> {
    signed_in: &'a SignedIn,
    place: Place,
    run: u64,
    number: u64,
    revision: Option<u64>,
    key: CopyKey,
}

struct Sent {
    file: CopyFile,
    parts: Vec<CopyPart>,
}

fn json_bytes(value: &impl serde::Serialize) -> Option<usize> {
    serde_json::to_vec(value).ok().map(|bytes| bytes.len() + 1)
}

fn plan(now: &SourceArtifact) -> Option<Vec<Group>> {
    let file = |kind, version: &SourceVersion, mime_type: &str, bytes: u64| {
        Some(CopyFile {
            kind,
            version: version.number,
            name: version.name.clone(),
            mime_type: mime_type.to_owned(),
            bytes,
            parts: parts_of(bytes)?,
            recorded_at_ms: version.recorded_at_ms,
        })
    };
    let newest = now.oldest_first.last()?;
    file(
        CopyFileKind::Content,
        newest,
        &newest.mime_type,
        newest.bytes,
    )?;
    let mut groups = Vec::new();
    for version in &now.oldest_first {
        let content = file(
            CopyFileKind::Content,
            version,
            &version.mime_type,
            version.bytes,
        );
        let mut files: Vec<CopyFile> = content.into_iter().collect();
        if files.is_empty() {
            continue;
        }
        if version.number == newest.number {
            let comments = now.comments.as_ref().filter(|bytes| !bytes.is_empty());
            if let Some(comments) = comments {
                let bytes = comments.len() as u64;
                files.push(file(CopyFileKind::Comments, version, COMMENTS_TYPE, bytes)?);
            }
        }
        groups.push(Group {
            version: version.clone(),
            files,
        });
    }
    let empty = json_bytes(&details_of(now, Vec::new()))?;
    let room = Room {
        parts: MOST_PARTS,
        details: OPENED_DETAILS_BYTES.checked_sub(empty)?,
    };
    let sizes = groups
        .iter()
        .map(|group| {
            Some(Room {
                parts: group.files.iter().map(|file| file.parts).sum(),
                details: group.files.iter().map(json_bytes).sum::<Option<usize>>()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let first = first_that_fits(&sizes, room)?;
    Some(groups.split_off(first))
}

fn details_of(now: &SourceArtifact, files: Vec<CopyFile>) -> SealedDetails {
    SealedDetails {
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

impl Copies {
    pub(super) async fn send(
        &self,
        signed_in: &SignedIn,
        standing: &AccountStanding,
        run: u64,
        item: &Item,
        trust_cloud: bool,
    ) -> Result<(), Halt> {
        let account = &signed_in.account;
        let now = self
            .ports
            .source
            .artifact(&standing.person, &item.artifact)
            .await?;
        let Some(groups) = plan(&now) else {
            let trouble = Trouble::NotCopyable { change: now.change };
            return self
                .troubled(account, run, &item.artifact, (trouble, "not_copyable"))
                .await;
        };
        let key_id = match &item.key {
            Some(key) => key.clone(),
            None => new_id(&*self.ports.entropy, "key_")?,
        };
        let sending = Item {
            key: Some(key_id.clone()),
            fact: item.fact.before_saving(),
            ..item.clone()
        };
        self.keep(account, run, &sending).await?;
        let key = match self.ports.own_key(account, &key_id).await {
            Err(Halt::Artifact(KEY_NOT_FOUND)) => {
                let without_key = Item {
                    key: None,
                    ..sending
                };
                self.keep(account, run, &without_key).await?;
                return Err(Halt::Again);
            }
            answer => answer?,
        };
        let place = Self::place(signed_in, &item.artifact);
        let started = self
            .ports
            .service
            .start_copy(signed_in, &place, run, &self.request_id()?)
            .await?;
        let earlier = self.earlier(signed_in, &place, &key).await?;
        let is_said = earlier
            .as_ref()
            .is_some_and(|(_, said)| said.change == now.change);
        if !(trust_cloud && is_said) {
            let attempt = Attempt {
                signed_in,
                place,
                run,
                number: started.attempt,
                revision: started.revision,
                key,
            };
            self.save(&attempt, &now, &groups, earlier.as_ref()).await?;
        }
        let saved = Item {
            fact: sending.fact.saved(now.change),
            ..sending
        };
        let at = Some(self.now_ms());
        self.ports
            .store
            .write_item(account, run, &saved, at, None)
            .await?;
        Ok(())
    }

    async fn earlier(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        key: &CopyKey,
    ) -> Result<Option<(Copy, SealedDetails)>, Halt> {
        let Some(copy) = self.ports.service.copy(signed_in, place).await? else {
            return Ok(None);
        };
        if copy.key != key.key {
            return Ok(None);
        }
        let details = self.open(place, &copy, key).await?;
        Ok(details.map(|details| (copy, details)))
    }

    pub(super) async fn open(
        &self,
        place: &Place,
        copy: &Copy,
        key: &CopyKey,
    ) -> Result<Option<SealedDetails>, KeyProblem> {
        let Ok(contents) = contents_digest(&copy.parts) else {
            return Ok(None);
        };
        let unsigned = Unsigned {
            place,
            revision: copy.revision,
            key: &copy.key,
            details: &copy.details,
            contents: &contents,
        };
        let signature = Signature {
            account_key_version: copy.account_key_version,
            signature: copy.signature.clone(),
        };
        if !self.ports.keys.is_signed(unsigned, &signature).await? {
            return Ok(None);
        }
        let details = open_details(place, key.pair(), copy.revision, &contents, &copy.details);
        Ok(details
            .ok()
            .filter(|details| details.is_whole(copy.parts.len())))
    }

    async fn save(
        &self,
        attempt: &Attempt<'_>,
        now: &SourceArtifact,
        groups: &[Group],
        earlier: Option<&(Copy, SealedDetails)>,
    ) -> Result<(), Halt> {
        let mut newest_first: Vec<Vec<Sent>> = Vec::new();
        for group in groups.iter().rev() {
            match self.send_group(attempt, now, group, earlier).await {
                Ok(sent) => newest_first.push(sent),
                Err(Halt::Full) if !newest_first.is_empty() => break,
                Err(halt) => return Err(halt),
            }
        }
        match self.save_groups(attempt, now, &newest_first).await {
            Err(Halt::Full) if newest_first.len() > 1 => {
                self.save_groups(attempt, now, &newest_first[..1]).await
            }
            done => done,
        }
    }

    async fn send_group(
        &self,
        attempt: &Attempt<'_>,
        now: &SourceArtifact,
        group: &Group,
        earlier: Option<&(Copy, SealedDetails)>,
    ) -> Result<Vec<Sent>, Halt> {
        let mut sent = Vec::new();
        for file in &group.files {
            let parts = match file.kind {
                CopyFileKind::Comments => {
                    let comments = now.comments.as_deref().unwrap_or_default();
                    let mut parts = Vec::new();
                    for chunk in comments.chunks(PART_BYTES as usize) {
                        parts.push(self.send_part(attempt, chunk).await?);
                    }
                    parts
                }
                CopyFileKind::Content => match already_there(earlier, file) {
                    Some(parts) => parts,
                    None => self.send_content(attempt, &group.version).await?,
                },
            };
            sent.push(Sent {
                file: file.clone(),
                parts,
            });
        }
        Ok(sent)
    }

    async fn send_content(
        &self,
        attempt: &Attempt<'_>,
        version: &SourceVersion,
    ) -> Result<Vec<CopyPart>, Halt> {
        let mut parts = Vec::new();
        let mut offset = 0u64;
        while offset < version.bytes {
            let end = version.bytes.min(offset + PART_BYTES);
            let mut plain = Vec::with_capacity((end - offset) as usize);
            while offset < end {
                let most = (end - offset) as usize;
                let read = self
                    .ports
                    .source
                    .read(&attempt.place.artifact, version.number, offset, most)
                    .await?;
                if read.is_empty() || read.len() > most {
                    return Err(Halt::Artifact("content_changed"));
                }
                offset += read.len() as u64;
                plain.extend_from_slice(&read);
            }
            parts.push(self.send_part(attempt, &plain).await?);
        }
        Ok(parts)
    }

    async fn send_part(&self, attempt: &Attempt<'_>, plain: &[u8]) -> Result<CopyPart, Halt> {
        let (part, sealed) = seal_part(
            &*self.ports.entropy,
            &attempt.place,
            attempt.key.pair(),
            plain,
        )?;
        let new = NewPart {
            run: attempt.run,
            attempt: attempt.number,
            key_version: attempt.key.key.version,
            digest: &part.digest,
            sealed: &sealed,
        };
        self.ports
            .service
            .put_part(attempt.signed_in, &attempt.place, new)
            .await?;
        Ok(part)
    }

    async fn save_groups(
        &self,
        attempt: &Attempt<'_>,
        now: &SourceArtifact,
        newest_first: &[Vec<Sent>],
    ) -> Result<(), Halt> {
        let sent = || newest_first.iter().rev().flatten();
        let details = details_of(now, sent().map(|one| one.file.clone()).collect());
        let parts: Vec<CopyPart> = sent().flat_map(|one| one.parts.clone()).collect();
        let save = self
            .signed_save(
                &attempt.place,
                (attempt.run, attempt.number, attempt.revision),
                &attempt.key,
                &details,
                parts,
            )
            .await?;
        self.save_twice(attempt.signed_in, &attempt.place, &save)
            .await
    }

    pub(super) async fn signed_save(
        &self,
        place: &Place,
        (run, attempt, revision): (u64, u64, Option<u64>),
        key: &CopyKey,
        details: &SealedDetails,
        parts: Vec<CopyPart>,
    ) -> Result<SaveCopyRequest, Halt> {
        let next = revision.unwrap_or_default() + 1;
        let contents = contents_digest(&parts)?;
        let details = seal_details(
            &*self.ports.entropy,
            place,
            key.pair(),
            next,
            &contents,
            details,
        )?;
        let signature = self
            .ports
            .keys
            .sign(Unsigned {
                place,
                revision: next,
                key: &key.key,
                details: &details,
                contents: &contents,
            })
            .await?;
        Ok(SaveCopyRequest {
            request_id: self.request_id()?,
            run,
            attempt,
            revision,
            key: key.key.clone(),
            details,
            account_key_version: signature.account_key_version,
            signature: signature.signature,
            parts,
        })
    }

    pub(super) async fn save_twice(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        save: &SaveCopyRequest,
    ) -> Result<(), Halt> {
        let service = &self.ports.service;
        let mut answer = service.save_copy(signed_in, place, save).await;
        if matches!(answer, Err(CloudProblem::Unavailable)) {
            answer = service.save_copy(signed_in, place, save).await;
        }
        let saved = answer?;
        if saved.details != save.details || saved.parts != save.parts {
            return Err(CloudProblem::Malformed.into());
        }
        Ok(())
    }
}

fn already_there(
    earlier: Option<&(Copy, SealedDetails)>,
    file: &CopyFile,
) -> Option<Vec<CopyPart>> {
    let (copy, details) = earlier?;
    let (index, held) = details.content(file.version)?;
    if held.bytes != file.bytes {
        return None;
    }
    let range = details.part_ranges().get(index)?.clone();
    copy.parts.get(range).map(<[CopyPart]>::to_vec)
}
