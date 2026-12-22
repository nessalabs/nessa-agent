use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_builders::application::{
    AuditRecord, BuildersAudit, BuildersParts, Caller, Handed, KeptRequest, KeptRequests, Outcome,
    PageBuilders, Pages, ReleaseMaker, ReleaseRecord, ReleaseRecords, Source, TakenRecord,
};
use nessa_builders::domain::{digest_of, BuildersProblem, PageHosts};
use nessa_builders::infrastructure::stand_in::{
    StandInKeys, StandInMaker, StandInPages, StandInService, StandInShelf, StandInWire,
};
use nessa_builders::infrastructure::{SqlReleaseRecords, WirePages, SCHEMA};
use nessa_cloud_contract::{Page, PageKind, PageRole};
use nessa_deployment::Epoch;
use nessa_sql::SqlStore;
use tempfile::TempDir;

pub const MOST_FILE_BYTES: u64 = 1000;

#[derive(Clone, Copy, Debug)]
pub enum Via {
    Direct,
    Wire,
}

pub const BOTH: [Via; 2] = [Via::Direct, Via::Wire];

#[derive(Default)]
pub struct KeptAudit {
    records: Mutex<Vec<AuditRecord>>,
    pub fail_from: Mutex<Option<usize>>,
}

impl KeptAudit {
    pub fn records(&self) -> Vec<AuditRecord> {
        self.records.lock().unwrap().clone()
    }

    pub fn outcomes(&self) -> Vec<Outcome> {
        self.records()
            .into_iter()
            .map(|record| record.outcome)
            .collect()
    }
}

#[async_trait]
impl BuildersAudit for KeptAudit {
    async fn record(&self, record: &AuditRecord) -> Result<(), BuildersProblem> {
        let mut records = self.records.lock().unwrap();
        if self
            .fail_from
            .lock()
            .unwrap()
            .is_some_and(|from| records.len() >= from)
        {
            return Err(BuildersProblem::AuditUnavailable);
        }
        records.push(record.clone());
        Ok(())
    }
}

pub struct Records {
    kept: SqlReleaseRecords,
    pub broken: Mutex<bool>,
}

#[async_trait]
impl ReleaseRecords for Records {
    async fn of(&self, page: &str) -> Result<Vec<ReleaseRecord>, BuildersProblem> {
        self.kept.of(page).await
    }

    async fn keep(&self, page: &str, record: &ReleaseRecord) -> Result<(), BuildersProblem> {
        if *self.broken.lock().unwrap() {
            return Err(BuildersProblem::StorageUnavailable);
        }
        self.kept.keep(page, record).await
    }

    async fn taken(&self, page: &str, artifact: &str) -> Result<Vec<TakenRecord>, BuildersProblem> {
        self.kept.taken(page, artifact).await
    }

    async fn keep_taken(&self, page: &str, record: &TakenRecord) -> Result<(), BuildersProblem> {
        if *self.broken.lock().unwrap() {
            return Err(BuildersProblem::StorageUnavailable);
        }
        self.kept.keep_taken(page, record).await
    }

    async fn forget(&self, page: &str) -> Result<(), BuildersProblem> {
        ReleaseRecords::forget(&self.kept, page).await
    }
}

pub struct Requests {
    kept: SqlReleaseRecords,
    pub forget_answers: Mutex<bool>,
}

#[async_trait]
impl KeptRequests for Requests {
    async fn find(&self, key: &str) -> Result<Option<KeptRequest>, BuildersProblem> {
        self.kept.find(key).await
    }

    async fn begin(
        &self,
        key: &str,
        ask: &str,
        plan: &str,
    ) -> Result<KeptRequest, BuildersProblem> {
        self.kept.begin(key, ask, plan).await
    }

    async fn finish(&self, key: &str, answer: &str) -> Result<(), BuildersProblem> {
        if *self.forget_answers.lock().unwrap() {
            return Err(BuildersProblem::StorageUnavailable);
        }
        self.kept.finish(key, answer).await
    }

    async fn forget(&self, key: &str) -> Result<(), BuildersProblem> {
        KeptRequests::forget(&self.kept, key).await
    }
}

pub struct Nessa {
    pub pages: Arc<StandInPages>,
    pub cloud: Arc<dyn Pages>,
    pub shelf: Arc<StandInShelf>,
    pub keys: Arc<StandInKeys>,
    pub audit: Arc<KeptAudit>,
    pub records: Arc<Records>,
    pub requests: Arc<Requests>,
    pub builders: PageBuilders,
    maker: Arc<StandInMaker>,
    disk: TempDir,
}

pub fn caller() -> Caller {
    Caller {
        organization_id: "org".into(),
        principal_id: "me".into(),
        credential_id: "window".into(),
    }
}

pub fn open_records(disk: &TempDir) -> SqlReleaseRecords {
    let private = disk.path().join("private");
    if !private.exists() {
        nessa_local_storage::create_directory(&private).unwrap();
    }
    let store =
        SqlStore::sqlite(&private.join("records.db"), SCHEMA, Epoch::new(1).unwrap()).unwrap();
    SqlReleaseRecords::new(store)
}

impl Nessa {
    pub fn of(service: &Arc<StandInService>, account: &str, via: Via) -> Self {
        Self::on(
            tempfile::tempdir().unwrap(),
            service.as_account(account),
            StandInShelf::new(),
            via,
        )
    }

    pub fn holding(
        service: &Arc<StandInService>,
        account: &str,
        shelf: Arc<StandInShelf>,
        via: Via,
    ) -> Self {
        let disk = tempfile::tempdir().unwrap();
        Self::on(disk, service.as_account(account), shelf, via)
    }

    fn on(disk: TempDir, pages: Arc<StandInPages>, shelf: Arc<StandInShelf>, via: Via) -> Self {
        let cloud: Arc<dyn Pages> = match via {
            Via::Direct => pages.clone(),
            Via::Wire => Arc::new(WirePages::new(Arc::new(StandInWire::new(pages.clone())))),
        };
        let keys = StandInKeys::new(Handed::NoKeyNeeded);
        let audit = Arc::new(KeptAudit::default());
        let records = Arc::new(Records {
            kept: open_records(&disk),
            broken: Mutex::new(false),
        });
        let requests = Arc::new(Requests {
            kept: records.kept.clone(),
            forget_answers: Mutex::new(false),
        });
        let maker = StandInMaker::new(pages.clone(), shelf.clone());
        let builders = PageBuilders::new(BuildersParts {
            pages: cloud.clone(),
            shelf: shelf.clone(),
            records: records.clone(),
            keys: keys.clone(),
            maker: maker.clone(),
            requests: requests.clone(),
            audit: audit.clone(),
            hosts: PageHosts::new("nessa.page"),
            most_file_bytes: MOST_FILE_BYTES,
        });
        Self {
            pages,
            cloud,
            shelf,
            keys,
            audit,
            records,
            requests,
            builders,
            maker,
            disk,
        }
    }

    pub fn restarted(self, via: Via) -> Self {
        let Self {
            pages, shelf, disk, ..
        } = self;
        Self::on(disk, pages, shelf, via)
    }

    pub async fn read(&self, page: &str) -> Page {
        self.cloud.page(page).await.unwrap()
    }

    pub async fn make(
        &self,
        page: &str,
        artifact: &str,
        version: u32,
    ) -> Result<String, BuildersProblem> {
        let made = self
            .maker
            .make_release(
                &caller(),
                &format!("make-{artifact}-{version}"),
                page,
                artifact,
                version,
            )
            .await?;
        let bytes = self.shelf.versions_of(artifact)[version as usize - 1].clone();
        let source = Source {
            artifact: artifact.to_owned(),
            version,
            note: None,
        };
        self.builders
            .made(page, &made.release, &digest_of(&bytes), source)
            .await?;
        Ok(made.release)
    }

    pub async fn publish(
        &self,
        page: &str,
        artifact: &str,
        version: u32,
    ) -> Result<String, BuildersProblem> {
        let read = self.read(page).await;
        self.publish_over(&read, artifact, version).await
    }

    pub async fn publish_over(
        &self,
        read: &Page,
        artifact: &str,
        version: u32,
    ) -> Result<String, BuildersProblem> {
        self.builders
            .may_go_live(&caller(), read, artifact, version)
            .await?;
        let release = self.make(&read.page, artifact, version).await?;
        self.switch(read, &release).await?;
        Ok(release)
    }

    pub async fn switch(&self, read: &Page, release: &str) -> Result<Page, BuildersProblem> {
        let switched =
            self.pages
                .service()
                .switch(&read.page, self.pages.as_whom(), read.revision, release);
        match switched {
            Err(nessa_builders::domain::PagesProblem::Changed) => {
                let now = self.read(&read.page).await;
                let who = self.builders.who_published(&now).await.unwrap();
                Err(BuildersProblem::Behind(Box::new(who)))
            }
            other => other.map_err(BuildersProblem::from),
        }
    }
}

pub struct TwoBuilders {
    pub service: Arc<StandInService>,
    pub page: String,
    pub first: String,
    pub dana: Nessa,
    pub maya: Nessa,
}

pub async fn two_builders(via: Via) -> TwoBuilders {
    let service = StandInService::new();
    let page = service.add_page("trip-planner-dana", PageKind::App, ("user_dana", "Dana"));
    service.join(&page, "user_maya", "Maya", PageRole::Build);
    let dana = Nessa::of(&service, "user_dana", via);
    let maya = Nessa::of(&service, "user_maya", via);
    dana.shelf.put("app", Some(&page), b"first");
    let first = dana.publish(&page, "app", 1).await.unwrap();
    TwoBuilders {
        service,
        page,
        first,
        dana,
        maya,
    }
}
