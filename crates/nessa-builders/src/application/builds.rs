use nessa_builders_core::{decide_take, Here, TakeAsk, TakeDecision};
use nessa_cloud_contract::{Page, PageKind, PrivateIndex, PublicFile, Release, ReleaseContent};

use super::service::{Done, PageBuilders};
use super::standing::{has, of_page};
use super::{Action, Added, Caller, Filed, Place, ReleaseRecord};
use crate::domain::{digest_of, plain_file, start_file, BuildersProblem, NewFile, PagesProblem};

const MOST_INDEX_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub filed: Filed,
    pub release: String,
}

fn new_file(kind: PageKind, address: &str, bytes: Vec<u8>) -> NewFile {
    let main = start_file(kind);
    NewFile {
        name: format!("{address}.{}", main.extension),
        media_type: main.media_type,
        digest: digest_of(&bytes),
        bytes,
    }
}

fn matching(bytes: Vec<u8>, digest: &str) -> Result<Vec<u8>, BuildersProblem> {
    if digest_of(&bytes) == digest {
        Ok(bytes)
    } else {
        Err(BuildersProblem::Pages(PagesProblem::Malformed))
    }
}

impl PageBuilders {
    pub async fn take_in(
        &self,
        caller: &Caller,
        request: &str,
        page_id: &str,
        over: Option<u32>,
    ) -> Result<Taken, BuildersProblem> {
        let action = Action::TakeIn {
            page: page_id.to_owned(),
            over,
        };
        self.audited(caller, request, action, async {
            let taken = self.take(caller, request, page_id, over).await?;
            let result = format!("{}@{}", taken.filed.artifact, taken.filed.version);
            Ok(Done::with(taken, result))
        })
        .await
    }

    async fn take(
        &self,
        caller: &Caller,
        request: &str,
        page_id: &str,
        over: Option<u32>,
    ) -> Result<Taken, BuildersProblem> {
        let page = self.parts.pages.page(page_id).await.map_err(of_page)?;
        let release_id = self
            .live_release(&page)
            .await?
            .ok_or(BuildersProblem::ReleaseNotFound)?;
        let release = self
            .parts
            .pages
            .release(page_id, &release_id)
            .await
            .map_err(of_page)?;
        let file = new_file(
            page.kind,
            &page.address,
            self.main_bytes(&page, &release).await?,
        );
        let mut record = ReleaseRecord {
            release: release_id.clone(),
            digest: file.digest.clone(),
            taken: false,
            merges: None,
            source: None,
        };
        let artifact = self.parts.shelf.artifact_of(caller, page_id).await?;
        let versions = match &artifact {
            Some(artifact) => self.parts.shelf.versions(caller, artifact).await?,
            None => Vec::new(),
        };
        let mut records = self.parts.records.of(page_id).await?;
        if !records.iter().any(|known| known.release == release_id) {
            records.push(record.clone());
        }
        let here = match versions.first() {
            Some(newest) => Some(Here {
                newest: newest.number,
                has_live: has(&versions, &records, Some(&release_id)),
                was_live: self.was_live(page_id, newest, &records).await?,
            }),
            None => None,
        };
        let filed = match (
            decide_take(here, over.map_or(TakeAsk::Unasked, TakeAsk::Over)),
            artifact,
        ) {
            (TakeDecision::Create, _) | (_, None) => {
                self.parts.records.keep(page_id, &record).await?;
                let filed = self
                    .parts
                    .shelf
                    .make(caller, request, &Place::default(), file)
                    .await?;
                self.parts
                    .shelf
                    .link(caller, page_id, &filed.artifact)
                    .await?;
                filed
            }
            (TakeDecision::AlreadyIn(newest), Some(artifact)) => {
                self.parts.records.keep(page_id, &record).await?;
                let version = versions
                    .iter()
                    .find(|version| version.digest == file.digest)
                    .map_or(newest, |version| version.number);
                Filed { artifact, version }
            }
            (TakeDecision::Add { over, merge }, Some(artifact)) => {
                record.taken = true;
                record.merges = merge.then_some(over);
                self.parts.records.keep(page_id, &record).await?;
                match self
                    .parts
                    .shelf
                    .add(caller, request, &artifact, over, file)
                    .await?
                {
                    Added::Filed(filed) => filed,
                    Added::Stale { newest } => {
                        return Err(BuildersProblem::NewerVersion { newest });
                    }
                }
            }
            (TakeDecision::Unpublished, Some(_)) => {
                return Err(BuildersProblem::UnpublishedVersions);
            }
            (TakeDecision::Stale(newest), Some(_)) => {
                return Err(BuildersProblem::NewerVersion { newest });
            }
        };
        Ok(Taken {
            filed,
            release: release_id,
        })
    }

    async fn main_bytes(&self, page: &Page, release: &Release) -> Result<Vec<u8>, BuildersProblem> {
        let most = self.parts.most_file_bytes;
        match &release.content {
            ReleaseContent::Public { files } => {
                let file = plain_file(page.kind, files, most)?;
                self.part(page, release, file).await
            }
            ReleaseContent::Private { key, index, .. } => {
                let locked = self.locked(page, release, index, MOST_INDEX_BYTES).await?;
                let opened = self.parts.keys.open(&page.page, key, index, locked).await?;
                let index: PrivateIndex = serde_json::from_slice(&opened)
                    .map_err(|_| BuildersProblem::Pages(PagesProblem::Malformed))?;
                let file = plain_file(page.kind, &index.files, most)?;
                let locked = self.part(page, release, file).await?;
                self.parts
                    .keys
                    .open(&page.page, key, &file.digest, locked)
                    .await
            }
        }
    }

    async fn part(
        &self,
        page: &Page,
        release: &Release,
        file: &PublicFile,
    ) -> Result<Vec<u8>, BuildersProblem> {
        self.locked(page, release, &file.digest, file.bytes).await
    }

    async fn locked(
        &self,
        page: &Page,
        release: &Release,
        digest: &str,
        most_bytes: u64,
    ) -> Result<Vec<u8>, BuildersProblem> {
        let bytes = self
            .parts
            .pages
            .file(&page.page, &release.release, digest, most_bytes)
            .await
            .map_err(of_page)?;
        matching(bytes, digest)
    }

    pub async fn copy(
        &self,
        caller: &Caller,
        request: &str,
        link: &str,
        place: &Place,
    ) -> Result<Taken, BuildersProblem> {
        let address = self
            .parts
            .hosts
            .address_in(link)
            .ok_or(BuildersProblem::InvalidLink)?;
        let action = Action::Copy {
            address: address.clone(),
        };
        self.audited(caller, request, action, async {
            let found = self
                .parts
                .pages
                .page_to_copy(&address)
                .await
                .map_err(of_page)?;
            let ReleaseContent::Public { files } = &found.release.content else {
                return Err(BuildersProblem::Pages(PagesProblem::Malformed));
            };
            let file = plain_file(found.kind, files, self.parts.most_file_bytes)?;
            let bytes = self
                .parts
                .pages
                .file_to_copy(&address, &found.release.release, &file.digest, file.bytes)
                .await
                .map_err(of_page)?;
            let file = new_file(found.kind, &address, matching(bytes, &file.digest)?);
            let filed = self.parts.shelf.make(caller, request, place, file).await?;
            let result = format!("{}@{}", filed.artifact, filed.version);
            Ok(Done::with(
                Taken {
                    filed,
                    release: found.release.release,
                },
                result,
            ))
        })
        .await
    }
}
