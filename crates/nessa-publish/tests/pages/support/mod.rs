mod served;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_cloud_contract::{PageOptions, PageStanding};
use nessa_publish::{
    application::*,
    domain::Access,
    infrastructure::{
        stand_in::{JustMe, PagesStandIn},
        SqliteLedger,
    },
};

pub use served::{served, served_while_signed_in};

pub const ACCOUNT: &str = "user_1";

#[derive(Default)]
pub struct Artifacts(
    pub Mutex<HashMap<(String, u32), ArtifactVersion>>,
    pub Mutex<Option<ArtifactProblem>>,
);

#[async_trait]
impl ArtifactVersions for Artifacts {
    async fn version(
        &self,
        caller: &Caller,
        artifact: &str,
        version: u32,
    ) -> Result<ArtifactVersion, ArtifactProblem> {
        if *caller == another_admin() {
            return Err(ArtifactProblem::NotFound);
        }
        self.0
            .lock()
            .unwrap()
            .get(&(artifact.to_owned(), version))
            .cloned()
            .ok_or(ArtifactProblem::NotFound)
    }

    async fn title(
        &self,
        caller: &Caller,
        artifact: &str,
    ) -> Result<Option<String>, ArtifactProblem> {
        if let Some(problem) = *self.1.lock().unwrap() {
            return Err(problem);
        }
        if *caller == another_admin() {
            return Ok(None);
        }
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|((held, _), _)| held == artifact)
            .map(|(_, version)| version.title.clone()))
    }
}

pub struct Signed {
    pub now: Mutex<Result<Session, AccountProblem>>,
}

#[async_trait]
impl Accounts for Signed {
    async fn session(&self) -> Result<Session, AccountProblem> {
        self.now.lock().unwrap().clone()
    }
}

#[derive(Default)]
pub struct Audit {
    pub kept: Mutex<Vec<AuditRecord>>,
    pub fails_after: Mutex<Option<usize>>,
}

#[async_trait]
impl PagesAudit for Audit {
    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable> {
        let mut kept = self.kept.lock().unwrap();
        if self
            .fails_after
            .lock()
            .unwrap()
            .is_some_and(|after| kept.len() >= after)
        {
            return Err(AuditUnavailable);
        }
        kept.push(record.clone());
        Ok(())
    }
}

pub struct Fixture {
    pub cloud: Arc<PagesStandIn>,
    pub artifacts: Arc<Artifacts>,
    pub signed: Arc<Signed>,
    pub audit: Arc<Audit>,
    pub pages: Pages,
    pub world: World,
    pub folder: tempfile::TempDir,
}

fn ledger(folder: &tempfile::TempDir) -> SqliteLedger {
    let private = folder.path().join("private");
    if !private.exists() {
        nessa_local_storage::create_directory(&private).unwrap();
    }
    SqliteLedger::open(&private.join("pages.sqlite3")).unwrap()
}

pub fn caller() -> Caller {
    Caller {
        organization: "org_1".to_owned(),
        principal: "owner".to_owned(),
        credential: "credential_1".to_owned(),
        by: By::Person,
    }
}

pub fn another_admin() -> Caller {
    Caller {
        principal: "another_admin".to_owned(),
        ..caller()
    }
}

pub fn fixture_with(service: impl FnOnce(Arc<PagesStandIn>) -> Arc<dyn PagesService>) -> Fixture {
    let folder = tempfile::tempdir().unwrap();
    let cloud = Arc::new(PagesStandIn::new(ACCOUNT, Some("saurav")));
    let artifacts = Arc::new(Artifacts::default());
    for version in 1..=3 {
        for (artifact, title, media_type) in [
            ("planner", "Trip planner", "text/html"),
            ("plan", "Secret plan", "text/markdown"),
            ("photo", "Photo", "image/png"),
        ] {
            artifacts.0.lock().unwrap().insert(
                (artifact.to_owned(), version),
                ArtifactVersion {
                    title: title.to_owned(),
                    media_type: media_type.to_owned(),
                    bytes: format!("{artifact} {version}").into_bytes(),
                },
            );
        }
    }
    let signed = Arc::new(Signed {
        now: Mutex::new(Ok(Session {
            account: Account {
                id: ACCOUNT.to_owned(),
                username: Some("saurav".to_owned()),
                needs_username: false,
                badge: true,
            },
            pages: service(cloud.clone()),
            builders: Arc::new(JustMe::new(ACCOUNT)),
        })),
    });
    let audit = Arc::new(Audit::default());
    let world = World {
        accounts: signed.clone(),
        artifacts: artifacts.clone(),
        shared: Arc::new(AppsStay),
        ledger: Arc::new(ledger(&folder)),
        audit: audit.clone(),
    };
    Fixture {
        cloud,
        artifacts,
        signed,
        audit,
        pages: Pages::new(world.clone()),
        world,
        folder,
    }
}

pub fn fixture() -> Fixture {
    fixture_with(|cloud| cloud)
}

impl Fixture {
    pub fn builds_with(&self, builders: impl Builders + 'static) {
        let mut now = self.signed.now.lock().unwrap();
        now.as_mut().unwrap().builders = Arc::new(builders);
    }

    pub fn restart(&mut self) {
        self.world.ledger = Arc::new(ledger(&self.folder));
        self.pages = Pages::new(self.world.clone());
    }

    pub async fn published(&self, artifact: &str, access: Access) -> PageView {
        self.pages
            .publish(&caller(), &first("request_first", artifact, access))
            .await
            .unwrap()
    }
}

pub fn public(name: &str) -> Access {
    Access::Public {
        name: name.to_owned(),
    }
}

pub fn first(request: &str, artifact: &str, access: Access) -> Publish {
    Publish {
        request: request.to_owned(),
        artifact: artifact.to_owned(),
        version: 1,
        note: None,
        want: Want::First(PublishFirst {
            access,
            options: PageOptions {
                copies: false,
                searchable: false,
            },
            together: false,
            anyone: None,
        }),
        shown: None,
    }
}

pub fn again(request: &str, artifact: &str, version: u32, view: &PageView) -> Publish {
    Publish {
        request: request.to_owned(),
        artifact: artifact.to_owned(),
        version,
        note: Some(format!("version {version}")),
        want: Want::Again {
            page: view.page.page.clone(),
            change: view.page.revision,
        },
        shown: None,
    }
}

pub fn ask(request: &str, view: &PageView) -> ChangeAsk {
    ChangeAsk {
        request: request.to_owned(),
        page: view.page.page.clone(),
        change: view.page.revision,
    }
}

pub fn earlier(release: &str) -> Restore {
    Restore {
        release: release.to_owned(),
        from_draft: false,
    }
}

pub fn live(view: &PageView) -> String {
    match &view.page.standing {
        PageStanding::Live { release, .. } => release.clone(),
        other => panic!("not live: {other:?}"),
    }
}
