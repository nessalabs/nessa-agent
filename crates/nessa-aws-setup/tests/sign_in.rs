use async_trait::async_trait;
use nessa_aws::AwsCredentials as _;
use nessa_aws_setup::application::{
    Access, Asker, BrowserReturn, BrowserReturns, CenterGrant, ConsoleGrant, Desk, Form, Picked,
    Press, ProfileStore, Release, ReleaseSource, SignIn, SignInAudit, SignInEnd, SignInError,
    SignInEvidence, SignInView, Sizes, StackError, Visit,
};
use nessa_aws_setup::domain::{
    Lifetime, Offer, Profile, ProfileKind, SignInCause, SignInStage, SignedIn, Step,
};
use nessa_aws_setup::infrastructure::fake::{FakeCloudFormation, ACCESS_KEY, ACCOUNT};
use nessa_aws_setup::infrastructure::{
    AwsDoors, AwsFiles, FileSetupAudit, KeyExport, MemoryAudit, ProfileAccounts, Reach,
    SignedInKeys, Template, Timing,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, Semaphore};

const REDIRECT: &str = "http://127.0.0.1:5555/oauth/callback";
const PERSON: &str = "person-1";
fn asker() -> Asker {
    Asker {
        person: PERSON.to_owned(),
        request: "press-1".to_owned(),
    }
}

fn ada() -> Access {
    Access {
        account: Some(ACCOUNT.to_owned()),
        role: None,
        identity: Some("ada".to_owned()),
    }
}

const COMPANY: &str = "example.awsapps.com/start/";

#[derive(Clone, Default)]
struct Browser(Arc<Mutex<Option<mpsc::Sender<Visit>>>>);

struct Tab(mpsc::Receiver<Visit>);

#[async_trait]
impl BrowserReturns for Browser {
    async fn open(&self) -> std::io::Result<Box<dyn BrowserReturn>> {
        let (sender, visits) = mpsc::channel(4);
        *self.0.lock().unwrap() = Some(sender);
        Ok(Box::new(Tab(visits)))
    }
}

#[async_trait]
impl BrowserReturn for Tab {
    fn redirect_uri(&self) -> String {
        REDIRECT.to_owned()
    }

    async fn arrived(&mut self) -> Option<Visit> {
        self.0.recv().await
    }
}

impl Browser {
    async fn comes_back(&self, query: &BTreeMap<String, String>) -> Option<bool> {
        let (signed_in, page) = oneshot::channel();
        let visit = Visit {
            state: query.get("state").cloned(),
            code: query.get("code").cloned(),
            error: query.get("error").cloned(),
            signed_in,
        };
        let sender = self.0.lock().unwrap().clone()?;
        sender.send(visit).await.ok()?;
        page.await.ok()
    }
}

#[derive(Clone, Default)]
struct Kept {
    records: Arc<Mutex<Vec<SignInEvidence>>>,
    refuses: Arc<Mutex<Option<SignInEnd>>>,
}

impl SignInAudit for Kept {
    fn record_sign_in(&self, evidence: &SignInEvidence) -> Result<(), String> {
        if self.refuses.lock().unwrap().as_ref() == Some(&evidence.end) {
            return Err("the disk is full".to_owned());
        }
        self.records.lock().unwrap().push(evidence.clone());
        Ok(())
    }
}

struct Rig {
    aws: FakeCloudFormation,
    folder: tempfile::TempDir,
    files: Arc<AwsFiles>,
    doors: AwsDoors,
    browser: Browser,
    kept: Kept,
    sign_in: SignIn,
}

async fn rig_waiting(deadline: Duration) -> Rig {
    let aws = FakeCloudFormation::serve().await.unwrap();
    let folder = tempfile::tempdir().unwrap();
    let files = Arc::new(AwsFiles::in_folder(&folder.path().join(".aws")));
    let doors = AwsDoors::new(Reach::StandIn(aws.endpoint()), Duration::from_secs(5)).unwrap();
    let browser = Browser::default();
    let kept = Kept::default();
    let sign_in = SignIn::new(
        Arc::new(doors.clone()),
        Arc::new(browser.clone()),
        files.clone(),
        Arc::new(kept.clone()),
        deadline,
        Lifetime::new(7),
    );
    Rig {
        aws,
        folder,
        files,
        doors,
        browser,
        kept,
        sign_in,
    }
}

async fn rig() -> Rig {
    rig_waiting(Duration::from_secs(60)).await
}

impl Rig {
    async fn until(&self, there: impl Fn(&SignInStage) -> bool) -> SignInView {
        for _ in 0..1000 {
            if let Some(view) = self.sign_in.read().filter(|view| there(&view.stage)) {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("it stayed at {:?}", self.sign_in.read());
    }

    async fn approves(&self) -> BTreeMap<String, String> {
        let view = self
            .until(|stage| matches!(stage, SignInStage::Waiting { .. }))
            .await;
        let SignInStage::Waiting { url } = view.stage else {
            unreachable!()
        };
        nessa_aws::install_tls_backend();
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let answer = http.get(url).send().await.unwrap();
        let to = answer
            .headers()
            .get("location")
            .expect("AWS sends the browser back")
            .to_str()
            .unwrap()
            .to_owned();
        assert!(to.starts_with(REDIRECT), "{to}");
        url::Url::parse(&to)
            .unwrap()
            .query_pairs()
            .into_owned()
            .collect()
    }

    async fn over(&self) -> SignInStage {
        self.until(SignInStage::is_over).await.stage
    }

    async fn signs_in(&self, company: Option<&str>) -> SignInStage {
        self.sign_in.begin("us-west-2", company, &asker()).unwrap();
        let query = self.approves().await;
        assert_eq!(self.browser.comes_back(&query).await, Some(true));
        self.until(|stage| {
            !matches!(
                stage,
                SignInStage::Waiting { .. } | SignInStage::Finishing | SignInStage::Saving
            )
        })
        .await
        .stage
    }

    fn config(&self) -> String {
        std::fs::read_to_string(self.folder.path().join(".aws/config")).unwrap_or_default()
    }

    async fn keys(&self, profile: &str) -> SignedInKeys {
        let known = self.files.profiles().await;
        let known = known
            .into_iter()
            .find(|known| known.name == profile)
            .expect("the profile");
        SignedInKeys::new(
            known.signed_in.expect("a sign-in"),
            known.region,
            self.files.clone(),
            self.doors.clone(),
        )
    }

    fn ends(&self) -> Vec<SignInEnd> {
        let records = self.kept.records.lock().unwrap();
        records.iter().map(|record| record.end.clone()).collect()
    }
}

fn done(profile: &str) -> SignInStage {
    SignInStage::Done {
        profile: profile.to_owned(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_001_signing_in_with_the_browser_leaves_a_profile_that_works() {
    let rig = rig().await;
    let profile = format!("nessa-{ACCOUNT}");
    assert_eq!(rig.signs_in(None).await, done(&profile));
    let known = rig.files.profiles().await;
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].kind, ProfileKind::Console);
    assert_eq!(known[0].region.as_deref(), Some("us-west-2"));
    let signed_in = known[0].signed_in.as_ref().unwrap();
    assert_eq!(
        (signed_in.account(), signed_in.identity()),
        (Some(ACCOUNT), Some("ada"))
    );
    let keys = rig.keys(&profile).await.keys().await.unwrap();
    assert_eq!(keys.access_key, ACCESS_KEY);
    assert_eq!(rig.signs_in(None).await, done(&profile));
    assert_eq!(rig.files.profiles().await.len(), 1, "one per identity");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_005_a_company_sign_in_needs_only_its_address_then_an_account_and_a_role() {
    let rig = rig().await;
    let SignInStage::Account { accounts, .. } = rig.signs_in(Some(COMPANY)).await else {
        panic!("two accounts are a choice")
    };
    let names: Vec<&str> = accounts.iter().map(|known| known.name.as_str()).collect();
    assert_eq!(names, ["Production", "Sandbox"]);
    let attempt = rig.sign_in.read().unwrap().attempt;
    assert_eq!(
        rig.sign_in.choose(attempt, "999999999999", None, &asker()),
        Err(SignInError::MovedOn)
    );
    rig.sign_in
        .choose(attempt, ACCOUNT, None, &asker())
        .unwrap();
    rig.until(|stage| matches!(stage, SignInStage::Role { roles, .. } if roles.len() == 2))
        .await;
    rig.sign_in
        .choose(attempt, ACCOUNT, Some("AdministratorAccess"), &asker())
        .unwrap();
    assert_eq!(rig.over().await, done("AdministratorAccess-Production"));
    let config = rig.config();
    assert!(config.contains("[sso-session example]\nsso_start_url = https://example.awsapps.com/start\nsso_region = eu-west-1\n"), "{config}");
    let keys = rig.keys("AdministratorAccess-Production").await;
    assert_eq!(keys.keys().await.unwrap().access_key, ACCESS_KEY);

    rig.signs_in(Some(COMPANY)).await;
    let attempt = rig.sign_in.read().unwrap().attempt;
    rig.sign_in
        .choose(attempt, "000000000001", None, &asker())
        .unwrap();
    assert_eq!(
        rig.over().await,
        done("AdministratorAccess-Sandbox"),
        "one role is no choice"
    );
    assert_eq!(rig.config().matches("[sso-session").count(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_005_an_address_aws_does_not_know_says_so() {
    let rig = rig().await;
    for address in ["https://nobody.awsapps.com/start", "not an address"] {
        rig.sign_in
            .begin("us-west-2", Some(address), &asker())
            .unwrap();
        assert_eq!(
            rig.over().await,
            SignInStage::Failed(SignInCause::UnknownAddress)
        );
    }
    assert_eq!(rig.config(), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_002_a_stale_tab_is_told_no_and_waited_past() {
    let rig = rig().await;
    rig.sign_in.begin("us-west-2", None, &asker()).unwrap();
    let mut query = rig.approves().await;
    let ours = query.insert("state".to_owned(), "another".to_owned());
    assert_eq!(rig.browser.comes_back(&query).await, Some(false));
    assert!(matches!(
        rig.sign_in.read().unwrap().stage,
        SignInStage::Waiting { .. }
    ));
    query.insert("state".to_owned(), ours.unwrap());
    assert_eq!(rig.browser.comes_back(&query).await, Some(true));
    assert!(matches!(rig.over().await, SignInStage::Done { .. }));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_002_a_sign_in_ends_when_it_is_refused_left_or_replaced() {
    let rig = rig().await;
    rig.aws.lock().sign_in.refuse = Some("access_denied".to_owned());
    rig.sign_in.begin("us-west-2", None, &asker()).unwrap();
    let query = rig.approves().await;
    assert_eq!(rig.browser.comes_back(&query).await, Some(false));
    assert_eq!(rig.over().await, SignInStage::Failed(SignInCause::Refused));
    rig.aws.lock().sign_in.refuse = None;

    let first = rig.sign_in.begin("us-west-2", None, &asker()).unwrap();
    let query = rig.approves().await;
    let second = rig.sign_in.begin("us-west-2", None, &asker()).unwrap();
    assert_ne!(first.attempt, second.attempt);
    assert_eq!(
        rig.sign_in.cancel(first.attempt, &asker()),
        Err(SignInError::MovedOn)
    );
    rig.until(|stage| matches!(stage, SignInStage::Waiting { .. }))
        .await;
    assert_eq!(rig.browser.comes_back(&query).await, Some(false));
    let left = rig.sign_in.cancel(second.attempt, &asker()).unwrap();
    assert_eq!(left.stage, SignInStage::Failed(SignInCause::Cancelled));
    assert_eq!(rig.config(), "");
    let cancelled = SignInEnd::Failed(SignInCause::Cancelled);
    assert_eq!(
        rig.ends(),
        [
            SignInEnd::Asked,
            SignInEnd::Failed(SignInCause::Refused),
            SignInEnd::Asked,
            cancelled.clone(),
            SignInEnd::Asked,
            cancelled,
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_002_nobody_coming_back_ends_it() {
    let rig = rig_waiting(Duration::from_millis(50)).await;
    rig.sign_in.begin("us-west-2", None, &asker()).unwrap();
    assert_eq!(rig.over().await, SignInStage::Failed(SignInCause::Expired));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_002_an_answer_that_comes_after_the_ten_minutes_saves_nothing() {
    let answers = [
        (None, "/token"),
        (Some(COMPANY), "/client/register"),
        (Some(COMPANY), "/token"),
        (Some(COMPANY), "/assignment/accounts"),
    ];
    for (company, path) in answers {
        let rig = rig_waiting(Duration::from_millis(600)).await;
        rig.aws.lock().sign_in.slow = Some((path, Duration::from_millis(900)));
        rig.sign_in.begin("us-west-2", company, &asker()).unwrap();
        if path != "/client/register" {
            let query = rig.approves().await;
            tokio::spawn({
                let browser = rig.browser.clone();
                async move { browser.comes_back(&query).await }
            });
        }
        let expired = SignInCause::Expired;
        assert_eq!(rig.over().await, SignInStage::Failed(expired), "{path}");
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(
            rig.sign_in.read().unwrap().stage,
            SignInStage::Failed(expired)
        );
        assert_eq!(rig.config(), "", "{path}");
        assert_eq!(rig.ends(), [SignInEnd::Asked, SignInEnd::Failed(expired)]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_007_nothing_is_saved_that_was_not_recorded_first() {
    let rig = rig().await;
    *rig.kept.refuses.lock().unwrap() = Some(SignInEnd::Asked);
    assert!(matches!(
        rig.sign_in.begin("us-west-2", None, &asker()),
        Err(SignInError::Unrecorded(_))
    ));
    assert_eq!(rig.sign_in.read(), None);
    *rig.kept.refuses.lock().unwrap() = Some(SignInEnd::Saving(ada()));
    assert_eq!(
        rig.signs_in(None).await,
        SignInStage::Failed(SignInCause::NotSaved)
    );
    assert_eq!(rig.config(), "");
    *rig.kept.refuses.lock().unwrap() = None;
    rig.kept.records.lock().unwrap().clear();
    rig.signs_in(None).await;
    let profile = format!("nessa-{ACCOUNT}");
    assert_eq!(
        rig.ends(),
        [
            SignInEnd::Asked,
            SignInEnd::Saving(ada()),
            SignInEnd::Saved { profile }
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_007_a_saved_sign_in_that_was_not_recorded_is_said_and_recorded_later() {
    let rig = rig().await;
    let saved = SignInEnd::Saved {
        profile: format!("nessa-{ACCOUNT}"),
    };
    *rig.kept.refuses.lock().unwrap() = Some(saved.clone());
    assert_eq!(
        rig.signs_in(None).await,
        SignInStage::Failed(SignInCause::NotRecorded)
    );
    assert!(rig.config().contains(ACCOUNT));
    assert_eq!(rig.ends(), [SignInEnd::Asked, SignInEnd::Saving(ada())]);
    assert!(matches!(
        rig.sign_in.begin("us-west-2", None, &asker()),
        Err(SignInError::Unrecorded(_))
    ));
    *rig.kept.refuses.lock().unwrap() = None;
    rig.sign_in.begin("us-west-2", None, &asker()).unwrap();
    assert_eq!(
        rig.ends(),
        [
            SignInEnd::Asked,
            SignInEnd::Saving(ada()),
            saved,
            SignInEnd::Asked
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_007_a_file_that_cannot_be_written_is_said_and_recorded() {
    let rig = rig().await;
    std::fs::write(rig.folder.path().join(".aws"), "a file").unwrap();
    assert_eq!(
        rig.signs_in(None).await,
        SignInStage::Failed(SignInCause::NotSaved)
    );
    assert_eq!(
        rig.ends().last(),
        Some(&SignInEnd::Failed(SignInCause::NotSaved))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_004_keys_near_their_end_are_renewed_without_asking_the_person() {
    let rig = rig().await;
    rig.aws.lock().sign_in.token_seconds = 1;
    let profile = format!("nessa-{ACCOUNT}");
    rig.signs_in(None).await;
    let renewals = |rig: &Rig, way: &str| {
        let grants = rig.aws.lock().sign_in.grants.clone();
        grants
            .iter()
            .filter(|grant| **grant == format!("{way} refresh_token"))
            .count()
    };
    let keys = rig.keys(&profile).await;
    keys.keys().await.unwrap();
    keys.keys().await.unwrap();
    assert_eq!(renewals(&rig, "console"), 2, "each spends the newest token");
    rig.aws.lock().sign_in.token_seconds = 900;
    keys.keys().await.unwrap();
    keys.keys().await.unwrap();
    assert_eq!(renewals(&rig, "console"), 3);
    rig.keys(&profile).await.keys().await.unwrap();
    assert_eq!(renewals(&rig, "console"), 3, "the renewed keys were kept");

    rig.aws.lock().sign_in.token_seconds = 1;
    rig.signs_in(Some(COMPANY)).await;
    let attempt = rig.sign_in.read().unwrap().attempt;
    rig.sign_in
        .choose(attempt, "000000000001", None, &asker())
        .unwrap();
    rig.over().await;
    let keys = rig.keys("AdministratorAccess-Sandbox").await;
    keys.keys().await.unwrap();
    assert_eq!(renewals(&rig, "company"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_008_signing_in_again_brings_the_same_profile_back() {
    let rig = rig().await;
    rig.aws.lock().sign_in.token_seconds = 1;
    let console = format!("nessa-{ACCOUNT}");
    rig.signs_in(None).await;
    rig.signs_in(Some(COMPANY)).await;
    let attempt = rig.sign_in.read().unwrap().attempt;
    rig.sign_in
        .choose(attempt, "000000000001", None, &asker())
        .unwrap();
    rig.over().await;
    let before = rig.config();
    for profile in [console.as_str(), "AdministratorAccess-Sandbox"] {
        rig.aws.lock().sign_in = nessa_aws_setup::infrastructure::fake::FakeSignIn::default();
        let out = rig.keys(profile).await.check().await;
        assert!(matches!(out, Err(StackError::SignedOut(_))), "{out:?}");
        rig.sign_in.renew(profile, &asker()).await.unwrap();
        let query = rig.approves().await;
        rig.browser.comes_back(&query).await;
        assert_eq!(rig.over().await, done(profile));
        rig.keys(profile).await.check().await.unwrap();
    }
    assert_eq!(rig.config(), before);
    assert_eq!(
        rig.sign_in.renew("nobody", &asker()).await,
        Err(SignInError::UnknownProfile)
    );

    rig.aws.lock().sign_in.session = format!("arn:aws:iam::{ACCOUNT}:user/grace");
    rig.sign_in.renew(&console, &asker()).await.unwrap();
    let query = rig.approves().await;
    rig.browser.comes_back(&query).await;
    assert_eq!(rig.over().await, done(&format!("{console}-2")));
    let known = rig.files.profiles().await;
    let who = |name: &str| {
        let profile = known.iter().find(|known| known.name == name).unwrap();
        profile.signed_in.as_ref().and_then(SignedIn::identity)
    };
    assert_eq!(
        (who(&console), who(&format!("{console}-2"))),
        (Some("ada"), Some("grace"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_008_a_profile_with_keys_has_no_browser_sign_in() {
    let rig = rig().await;
    std::fs::create_dir_all(rig.folder.path().join(".aws")).unwrap();
    std::fs::write(
        rig.folder.path().join(".aws/credentials"),
        "[ci]\naws_access_key_id = A\naws_secret_access_key = B\n",
    )
    .unwrap();
    assert_eq!(
        rig.sign_in.renew("ci", &asker()).await,
        Err(SignInError::NoBrowserSignIn)
    );
    assert_eq!(
        rig.sign_in.begin("mars-1", None, &asker()),
        Err(SignInError::UnknownRegion)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_007_the_record_holds_who_and_what_and_no_secret() {
    let rig = rig().await;
    let folder = tempfile::tempdir().unwrap();
    let audit = Arc::new(FileSetupAudit::new(folder.path().join("audit")));
    let sign_in = SignIn::new(
        Arc::new(rig.doors.clone()),
        Arc::new(rig.browser.clone()),
        rig.files.clone(),
        audit,
        Duration::from_secs(60),
        Lifetime::new(7),
    );
    let rig = Rig { sign_in, ..rig };
    rig.signs_in(None).await;
    let kept = std::fs::read_to_string(folder.path().join("audit/sign-ins.jsonl")).unwrap();
    let lines: Vec<serde_json::Value> = kept
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let stages: Vec<&str> = lines
        .iter()
        .map(|line| line["stage"].as_str().unwrap())
        .collect();
    assert_eq!(stages, ["asked", "saving", "saved"]);
    assert_eq!(lines[2]["profile"], format!("nessa-{ACCOUNT}"));
    assert_eq!(
        (&lines[1]["account"], &lines[1]["identity"]),
        (&ACCOUNT.into(), &"ada".into())
    );
    assert!(lines
        .iter()
        .all(|line| line["initiator"] == PERSON && line["way"] == "console"));
    for secret in ["code-", "refresh-", "fake-", ACCESS_KEY] {
        assert!(!kept.contains(secret), "{kept}");
    }
}

impl Rig {
    async fn signs_in_to_the_sandbox(&self) -> String {
        self.signs_in(Some(COMPANY)).await;
        let attempt = self.sign_in.read().unwrap().attempt;
        self.sign_in
            .choose(attempt, "000000000001", None, &asker())
            .unwrap();
        assert_eq!(self.over().await, done("AdministratorAccess-Sandbox"));
        "AdministratorAccess-Sandbox".to_owned()
    }

    fn cache(&self, folder: &str) -> std::path::PathBuf {
        let folder = self.folder.path().join(".aws").join(folder).join("cache");
        std::fs::read_dir(folder)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path()
    }

    fn renewals(&self) -> usize {
        let cloud = self.aws.lock();
        cloud
            .sign_in
            .grants
            .iter()
            .filter(|grant| grant.ends_with("refresh_token"))
            .count()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_007_the_record_names_the_account_and_role_nobody_had_to_choose() {
    let rig = rig().await;
    rig.signs_in_to_the_sandbox().await;
    assert!(rig.ends().contains(&SignInEnd::Saving(Access {
        account: Some("000000000001".to_owned()),
        role: Some("AdministratorAccess".to_owned()),
        identity: None,
    })));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_008_a_company_sign_in_that_cannot_reach_the_profile_saves_nothing() {
    let rig = rig().await;
    let profile = rig.signs_in_to_the_sandbox().await;
    let before = std::fs::read(rig.cache("sso")).unwrap();
    rig.aws.lock().sign_in.company.accounts.pop();
    rig.sign_in.renew(&profile, &asker()).await.unwrap();
    let query = rig.approves().await;
    rig.browser.comes_back(&query).await;
    assert_eq!(rig.over().await, SignInStage::Failed(SignInCause::NoAccess));
    assert_eq!(std::fs::read(rig.cache("sso")).unwrap(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_008_a_profile_that_changed_while_signing_in_again_saves_nothing() {
    let rig = rig().await;
    let profile = rig.signs_in_to_the_sandbox().await;
    let before = std::fs::read(rig.cache("sso")).unwrap();
    rig.sign_in.renew(&profile, &asker()).await.unwrap();
    let query = rig.approves().await;
    let config = rig.config();
    let role = config
        .lines()
        .find(|line| line.starts_with("sso_role_name"))
        .unwrap();
    let changed = config.replace(role, "sso_role_name = Other");
    std::fs::write(rig.folder.path().join(".aws/config"), changed).unwrap();
    rig.browser.comes_back(&query).await;
    assert_eq!(rig.over().await, SignInStage::Failed(SignInCause::NotSaved));
    assert_eq!(std::fs::read(rig.cache("sso")).unwrap(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_008_signing_in_again_names_no_region_of_its_own() {
    let rig = rig().await;
    rig.signs_in(None).await;
    let bare = rig.config().replace("region = us-west-2\n", "");
    std::fs::write(rig.folder.path().join(".aws/config"), &bare).unwrap();
    let profile = format!("nessa-{ACCOUNT}");
    rig.sign_in.renew(&profile, &asker()).await.unwrap();
    let query = rig.approves().await;
    rig.browser.comes_back(&query).await;
    assert_eq!(rig.over().await, done(&profile));
    assert_eq!(rig.config(), bare);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_004_a_renewal_outlives_whoever_asked_for_it() {
    let rig = rig().await;
    rig.aws.lock().sign_in.token_seconds = 1;
    rig.signs_in(None).await;
    rig.aws.lock().sign_in.token_seconds = 900;
    let cache = rig.cache("login");
    let before = std::fs::read(&cache).unwrap();
    let keys = rig.keys(&format!("nessa-{ACCOUNT}")).await;
    tokio::select! {
        biased;
        _ = keys.keys() => panic!("it answered at once"),
        _ = std::future::ready(()) => {}
    }
    for _ in 0..1000 {
        if std::fs::read(&cache).unwrap() != before {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_ne!(std::fs::read(&cache).unwrap(), before);
    keys.keys().await.unwrap();
    assert_eq!(rig.renewals(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_004_a_sign_in_another_tool_renewed_first_is_taken_from_it() {
    let rig = rig().await;
    rig.aws.lock().sign_in.token_seconds = 1;
    rig.signs_in(None).await;
    let profile = format!("nessa-{ACCOUNT}");
    let cache = rig.cache("login");
    let old = std::fs::read(&cache).unwrap();
    rig.aws.lock().sign_in.token_seconds = 900;
    rig.keys(&profile).await.keys().await.unwrap();
    let new = std::fs::read(&cache).unwrap();
    std::fs::write(&cache, &old).unwrap();
    rig.aws.lock().sign_in.before_renewal =
        Some(Box::new(move || std::fs::write(&cache, &new).unwrap()));
    rig.keys(&profile).await.keys().await.unwrap();
    assert_eq!(rig.renewals(), 1);
}

struct Slow {
    files: Arc<AwsFiles>,
    may_save: Arc<Semaphore>,
}

#[async_trait]
impl ProfileStore for Slow {
    async fn profiles(&self) -> Vec<Profile> {
        self.files.profiles().await
    }

    async fn keep_console(
        &self,
        grant: &ConsoleGrant,
        region: Option<&str>,
    ) -> Result<String, String> {
        self.may_save.acquire().await.unwrap().forget();
        self.files.keep_console(grant, region).await
    }

    async fn keep_center(&self, grant: &CenterGrant, picked: &Picked) -> Result<String, String> {
        self.files.keep_center(grant, picked).await
    }

    async fn renew_center(
        &self,
        grant: &CenterGrant,
        profile: &str,
        access: (&str, &str),
    ) -> Result<String, String> {
        self.files.renew_center(grant, profile, access).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_007_a_save_that_lands_after_another_sign_in_began_is_still_recorded() {
    let rig = rig().await;
    let may_save = Arc::new(Semaphore::new(0));
    let slow = Slow {
        files: rig.files.clone(),
        may_save: may_save.clone(),
    };
    let sign_in = SignIn::new(
        Arc::new(rig.doors.clone()),
        Arc::new(rig.browser.clone()),
        Arc::new(slow),
        Arc::new(rig.kept.clone()),
        Duration::from_secs(60),
        Lifetime::new(7),
    );
    let rig = Rig { sign_in, ..rig };
    let first = rig.sign_in.begin("us-west-2", None, &asker()).unwrap();
    let query = rig.approves().await;
    rig.browser.comes_back(&query).await;
    rig.until(|stage| *stage == SignInStage::Saving).await;
    let kept = rig.sign_in.cancel(first.attempt, &asker()).unwrap();
    assert_eq!(kept.stage, SignInStage::Saving);
    let second = rig.sign_in.begin("us-west-2", None, &asker()).unwrap();
    may_save.add_permits(1);
    let saved = SignInEnd::Saved {
        profile: format!("nessa-{ACCOUNT}"),
    };
    for _ in 0..1000 {
        if rig.ends().contains(&saved) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let records = rig.kept.records.lock().unwrap().clone();
    let late = records.iter().find(|record| record.end == saved).unwrap();
    assert_eq!(late.attempt, first.attempt);
    assert_eq!(rig.sign_in.read().unwrap().attempt, second.attempt);
}

struct NoCli;

#[async_trait]
impl KeyExport for NoCli {
    async fn export(&self, _profile: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
}

struct Shipped;

#[async_trait]
impl ReleaseSource for Shipped {
    async fn current(&self) -> Result<Release, StackError> {
        Ok(Release {
            version: "1.1.0".to_owned(),
            bundle_url: "https://example.invalid/bundle.tar.zst".to_owned(),
            bundle_sha256: "1".repeat(64),
            sandbox: None,
        })
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_008_a_sign_in_that_ends_in_the_middle_of_a_setup_is_said_to_have_ended() {
    let rig = rig().await;
    rig.aws.lock().sign_in.token_seconds = 1;
    rig.signs_in(None).await;
    let accounts = ProfileAccounts {
        files: rig.files.clone(),
        doors: rig.doors.clone(),
        export: Arc::new(NoCli),
        template: Template::shipped().unwrap(),
        reach: Reach::StandIn(rig.aws.endpoint()),
        timing: Timing {
            poll: Duration::from_millis(5),
            release_poll: Duration::from_millis(5),
            ..Timing::default()
        },
    };
    let desk = Desk::new(
        Arc::new(accounts),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(MemoryAudit::default()),
        Duration::from_millis(5),
        Lifetime::new(1),
    );
    let profile = format!("nessa-{ACCOUNT}");
    let until = |there: fn(&nessa_aws_setup::application::View) -> bool| {
        let desk = &desk;
        async move {
            for _ in 0..1000 {
                if let Some(view) = desk.read().filter(|view| there(&view.view)) {
                    return view;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            panic!("it stayed at {:?}", desk.read());
        }
    };
    desk.begin(&profile, None, PERSON).await.unwrap();
    let offered = until(|view| view.step == Step::Offering(Offer::Create)).await;
    rig.aws.lock().sign_in = nessa_aws_setup::infrastructure::fake::FakeSignIn::default();
    let form = Form {
        gateway_address: "team.example.com".to_owned(),
        admin_email: "admin@example.com".to_owned(),
        sizes: Sizes {
            gateway: "t3.small".to_owned(),
            database: "db.t4g.micro".to_owned(),
            two_zones: false,
        },
        sign_in: None,
    };
    desk.press(
        offered.setup,
        offered.view.run.get(),
        Press::Plan(Some(form)),
        PERSON,
    )
    .unwrap();
    let stopped = until(|view| view.trouble.is_some()).await;
    assert!(
        matches!(stopped.view.trouble, Some(StackError::SignedOut(_))),
        "{stopped:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_002_choosing_does_not_start_the_ten_minutes_again() {
    let rig = rig_waiting(Duration::from_secs(3)).await;
    let began = nessa_timer::clock::now();
    rig.signs_in(Some(COMPANY)).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let attempt = rig.sign_in.read().unwrap().attempt;
    rig.sign_in
        .choose(attempt, ACCOUNT, None, &asker())
        .unwrap();
    rig.until(|stage| matches!(stage, SignInStage::Role { .. }))
        .await;
    assert_eq!(rig.over().await, SignInStage::Failed(SignInCause::Expired));
    let took = nessa_timer::clock::now() - began;
    assert!(took < Duration::from_millis(4000), "{took:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_005_a_list_of_roles_that_was_cut_says_so() {
    let rig = rig().await;
    rig.aws.lock().sign_in.company.accounts = vec![(
        ACCOUNT.to_owned(),
        "Production".to_owned(),
        (0..300).map(|role| format!("role-{role}")).collect(),
    )];
    let SignInStage::Role {
        roles, truncated, ..
    } = rig.signs_in(Some(COMPANY)).await
    else {
        panic!("{:?}", rig.sign_in.read());
    };
    assert_eq!((roles.len(), truncated), (256, true));
}
