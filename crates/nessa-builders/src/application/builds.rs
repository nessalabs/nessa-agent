use nessa_builders_core::{decide_take, Here, TakeAsk, TakeDecision};
use nessa_cloud_contract::{
    PageKind, PageReach, PageRecord as Page, PrivateIndex, PublicFile, Release, ReleaseContent,
};
use serde::{Deserialize, Serialize};

use super::kept::{Asked, Remembered};
use super::service::{Done, PageBuilders};
use super::standing::{has, of_page, waiting};
use super::{
    Action, Added, Caller, Filed, Filing, How, Locked, Made, Place, ReleaseRecord, TakenHow,
    TakenRecord,
};
use crate::domain::{digest_of, plain_file, start_file, BuildersProblem, NewFile, PagesProblem};

const MOST_INDEX_BYTES: u64 = 1024 * 1024;

const MOST_TAKES: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taken {
    pub filed: Filed,
    pub release: String,
    pub how: How,
}

#[derive(Serialize, Deserialize)]
enum Step {
    Make,
    Add {
        artifact: String,
        over: u32,
        merge: Option<u32>,
    },
    Already(Filed),
}

impl Step {
    fn how(&self) -> How {
        match self {
            Self::Make => How::Made,
            Self::Add { .. } => How::Added,
            Self::Already(_) => How::AlreadyIn,
        }
    }

    fn artifact(&self) -> Option<&str> {
        match self {
            Self::Make => None,
            Self::Add { artifact, .. } | Self::Already(Filed { artifact, .. }) => Some(artifact),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct TakePlan {
    release: String,
    access: PageReach,
    step: Step,
}

#[derive(Serialize, Deserialize)]
struct CopyPlan {
    kind: PageKind,
    release: String,
    digest: String,
    bytes: u64,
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

fn done(taken: Taken) -> Done<Taken> {
    let result = format!("{}@{}", taken.filed.artifact, taken.filed.version);
    Done {
        taken: Some(TakenHow {
            release: taken.release.clone(),
            how: taken.how,
        }),
        ..Done::with(taken, result)
    }
}

fn is_gone(problem: &BuildersProblem) -> bool {
    matches!(
        problem,
        BuildersProblem::PageNotFound
            | BuildersProblem::ReleaseNotFound
            | BuildersProblem::ArtifactNotFound
    )
}

impl PageBuilders {
    pub async fn take_in(
        &self,
        caller: &Caller,
        request: &str,
        page_id: &str,
        access: PageReach,
        over: Option<u32>,
    ) -> Result<Taken, BuildersProblem> {
        let action = Action::TakeIn {
            page: page_id.to_owned(),
            access,
            over,
        };
        let asked = Asked::new(caller, request, &action)?;
        self.audited(caller, request, action, async {
            let taken = self.take(caller, &asked, page_id, access, over).await?;
            Ok(done(taken))
        })
        .await
    }

    async fn take(
        &self,
        caller: &Caller,
        asked: &Asked,
        page_id: &str,
        access: PageReach,
        over: Option<u32>,
    ) -> Result<Taken, BuildersProblem> {
        for _ in 0..MOST_TAKES {
            let (plan, file, again) = match self.recall::<TakePlan, Taken>(asked).await? {
                Some(Remembered {
                    answer: Some(taken),
                    ..
                }) => return Ok(taken),
                Some(Remembered { plan, .. }) => (plan, None, true),
                None => {
                    self.is_new(caller, asked, Filing::Page(page_id)).await?;
                    let (plan, file) = self.plan_take(caller, page_id, access, over).await?;
                    let kept = self.begin(asked, &plan).await?;
                    let file = (kept.release == plan.release).then_some(file);
                    (kept, file, false)
                }
            };
            match self.carry_out(caller, asked, page_id, plan, file).await {
                Ok(Some(taken)) => return Ok(taken),
                Ok(None) => {}
                Err(problem) if is_gone(&problem) => {
                    self.forget(asked).await?;
                    if !again {
                        return Err(problem);
                    }
                }
                Err(problem) => return Err(problem),
            }
        }
        Err(BuildersProblem::StorageUnavailable)
    }

    async fn plan_take(
        &self,
        caller: &Caller,
        page_id: &str,
        access: PageReach,
        over: Option<u32>,
    ) -> Result<(TakePlan, NewFile), BuildersProblem> {
        let page = self.parts.pages.page(page_id).await.map_err(of_page)?;
        if page.reach != access {
            return Err(PagesProblem::Changed.into());
        }
        let release = self
            .live_release(&page)
            .await?
            .ok_or(BuildersProblem::ReleaseNotFound)?;
        let file = self.file_of(&page, &release).await?;
        let step = self
            .next_step(caller, page_id, &release, &file.digest, over)
            .await?;
        let plan = TakePlan {
            release,
            access,
            step,
        };
        Ok((plan, file))
    }

    async fn next_step(
        &self,
        caller: &Caller,
        page_id: &str,
        release: &str,
        digest: &str,
        over: Option<u32>,
    ) -> Result<Step, BuildersProblem> {
        self.parts
            .records
            .keep(
                page_id,
                &ReleaseRecord {
                    release: release.to_owned(),
                    digest: digest.to_owned(),
                    was_live: true,
                },
            )
            .await?;
        let Some(artifact) = self.parts.shelf.artifact_of(caller, page_id).await? else {
            return Ok(Step::Make);
        };
        let versions = self.parts.shelf.versions(caller, &artifact).await?;
        let records = self.parts.records.of(page_id).await?;
        let taken = self.parts.records.taken(page_id, &artifact).await?;
        let here = match versions.first() {
            Some(newest) => {
                let has_live = has(&versions, &records, &taken, Some(release));
                Some(Here {
                    newest: newest.number,
                    has_live,
                    was_live: has_live || self.was_live(page_id, newest, &records).await?,
                    waiting: waiting(&versions, &taken),
                })
            }
            None => None,
        };
        match decide_take(here, over.map_or(TakeAsk::Unasked, TakeAsk::Over)) {
            TakeDecision::Create => Err(BuildersProblem::ArtifactNotFound),
            TakeDecision::AlreadyIn(newest) => {
                let version = versions
                    .iter()
                    .find(|version| version.digest == digest)
                    .map_or(newest, |version| version.number);
                Ok(Step::Already(Filed { artifact, version }))
            }
            TakeDecision::Add { over, merge } => Ok(Step::Add {
                artifact,
                over,
                merge,
            }),
            TakeDecision::Unpublished => Err(BuildersProblem::UnpublishedVersions),
            TakeDecision::Stale(newest) => Err(BuildersProblem::NewerVersion { newest }),
        }
    }

    async fn carry_out(
        &self,
        caller: &Caller,
        asked: &Asked,
        page_id: &str,
        plan: TakePlan,
        file: Option<NewFile>,
    ) -> Result<Option<Taken>, BuildersProblem> {
        let how = plan.step.how();
        if let Some(artifact) = plan.step.artifact() {
            self.parts
                .shelf
                .seen(caller, &asked.key, page_id, artifact, plan.access)
                .await?;
        }
        let filed = match self
            .parts
            .shelf
            .filed(caller, &asked.key, Filing::Page(page_id))
            .await?
        {
            Some(filed) => Some(filed),
            None => self.file_it(caller, asked, page_id, &plan, file).await?,
        };
        let Some(filed) = filed else {
            self.forget(asked).await?;
            return Ok(None);
        };
        let taken = Taken {
            release: match plan.step {
                Step::Already(_) => plan.release,
                Step::Make | Step::Add { .. } => {
                    self.release_in(caller, page_id, &filed, plan.release)
                        .await?
                }
            },
            filed,
            how,
        };
        self.finish(asked, &taken).await;
        Ok(Some(taken))
    }

    async fn release_in(
        &self,
        caller: &Caller,
        page_id: &str,
        filed: &Filed,
        planned: String,
    ) -> Result<String, BuildersProblem> {
        let versions = self.parts.shelf.versions(caller, &filed.artifact).await?;
        let Some(version) = versions
            .into_iter()
            .find(|version| version.number == filed.version)
        else {
            return Ok(planned);
        };
        let records = self.parts.records.of(page_id).await?;
        let same = |record: &&ReleaseRecord| record.digest == version.digest;
        let is_planned = records
            .iter()
            .filter(same)
            .any(|record| record.release == planned);
        Ok(match records.iter().find(same) {
            Some(record) if !is_planned => record.release.clone(),
            _ => planned,
        })
    }

    async fn file_it(
        &self,
        caller: &Caller,
        asked: &Asked,
        page_id: &str,
        plan: &TakePlan,
        file: Option<NewFile>,
    ) -> Result<Option<Filed>, BuildersProblem> {
        let shelf = &self.parts.shelf;
        match &plan.step {
            Step::Already(filed) => Ok(Some(filed.clone())),
            Step::Make => {
                let file = self.file_for(page_id, plan, file).await?;
                match shelf
                    .make_for(caller, &asked.key, page_id, plan.access, file)
                    .await?
                {
                    Made::Filed(filed) => Ok(Some(filed)),
                    Made::AlreadyThere { .. } => Ok(None),
                }
            }
            Step::Add {
                artifact,
                over,
                merge,
            } => {
                let file = self.file_for(page_id, plan, file).await?;
                let record = TakenRecord {
                    artifact: artifact.clone(),
                    over: *over,
                    release: plan.release.clone(),
                    digest: file.digest.clone(),
                    merges: *merge,
                };
                self.parts.records.keep_taken(page_id, &record).await?;
                match shelf.add(caller, &asked.key, artifact, *over, file).await? {
                    Added::Filed(filed) => Ok(Some(filed)),
                    Added::Stale { newest } => {
                        self.forget(asked).await?;
                        Err(BuildersProblem::NewerVersion { newest })
                    }
                }
            }
        }
    }

    async fn file_for(
        &self,
        page_id: &str,
        plan: &TakePlan,
        file: Option<NewFile>,
    ) -> Result<NewFile, BuildersProblem> {
        if let Some(file) = file {
            return Ok(file);
        }
        let page = self.parts.pages.page(page_id).await.map_err(of_page)?;
        self.file_of(&page, &plan.release).await
    }

    async fn file_of(&self, page: &Page, release: &str) -> Result<NewFile, BuildersProblem> {
        let release = self
            .parts
            .pages
            .release(&page.page, release)
            .await
            .map_err(of_page)?;
        let bytes = self.main_bytes(page, &release).await?;
        Ok(new_file(page.kind, &page.address, bytes))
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
                let opened = self
                    .parts
                    .keys
                    .open(page, key, Locked::Index, locked)
                    .await?;
                let index: PrivateIndex = serde_json::from_slice(&opened)
                    .map_err(|_| BuildersProblem::Pages(PagesProblem::Malformed))?;
                let file = plain_file(page.kind, &index.files, most)?;
                let locked = self.part(page, release, file).await?;
                let what = Locked::File { path: &file.path };
                self.parts.keys.open(page, key, what, locked).await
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
            place: place.clone(),
        };
        let asked = Asked::new(caller, request, &action)?;
        self.audited(caller, request, action, async {
            let taken = self.make_copy(caller, &asked, &address, place).await?;
            Ok(done(taken))
        })
        .await
    }

    async fn make_copy(
        &self,
        caller: &Caller,
        asked: &Asked,
        address: &str,
        place: &Place,
    ) -> Result<Taken, BuildersProblem> {
        let plan = match self.recall::<CopyPlan, Taken>(asked).await? {
            Some(Remembered {
                answer: Some(taken),
                ..
            }) => return Ok(taken),
            Some(Remembered { plan, .. }) => plan,
            None => {
                self.is_new(caller, asked, Filing::New).await?;
                let found = self
                    .parts
                    .pages
                    .page_to_copy(address)
                    .await
                    .map_err(of_page)?;
                let ReleaseContent::Public { files } = &found.release.content else {
                    return Err(BuildersProblem::Pages(PagesProblem::Malformed));
                };
                let file = plain_file(found.kind, files, self.parts.most_file_bytes)?;
                let plan = CopyPlan {
                    kind: found.kind,
                    release: found.release.release.clone(),
                    digest: file.digest.clone(),
                    bytes: file.bytes,
                };
                self.begin(asked, &plan).await?
            }
        };
        let filed = match self
            .parts
            .shelf
            .filed(caller, &asked.key, Filing::New)
            .await?
        {
            Some(filed) => filed,
            None => {
                let made = self.make_from(caller, asked, address, place, &plan).await;
                if made.as_ref().is_err_and(is_gone) {
                    self.forget(asked).await?;
                }
                made?
            }
        };
        let taken = Taken {
            filed,
            release: plan.release,
            how: How::Made,
        };
        self.finish(asked, &taken).await;
        Ok(taken)
    }

    async fn make_from(
        &self,
        caller: &Caller,
        asked: &Asked,
        address: &str,
        place: &Place,
        plan: &CopyPlan,
    ) -> Result<Filed, BuildersProblem> {
        let bytes = self
            .parts
            .pages
            .file_to_copy(address, &plan.release, &plan.digest, plan.bytes)
            .await
            .map_err(of_page)?;
        let file = new_file(plan.kind, address, matching(bytes, &plan.digest)?);
        self.parts.shelf.make(caller, &asked.key, place, file).await
    }
}
