use super::*;
use crate::conversation::application::background_tasks::BackgroundRun;
use crate::test_common::clock::FixedClock;
use nessa_conversation_stores::infrastructure::ShepherdBackgroundTasks;
use nessa_gateway_machines::named_secrets::{
    application::{Asked, KeptIn, NewSecret, Progress, SecretAct, SecretAudit, SecretEvent},
    infrastructure::{CedarSecretPolicy, StoredRing},
};
use nessa_vault::application::{SecretStore, SecretUnavailable};
use std::sync::Mutex;

const KEY: &str = "sk-made-up-0123456789-abcdef-0123";
const NEXT: &str = "el-made-up-fedcba9876543210-32100";
const CHAT: &str = "11111111-1111-4111-8111-111111111111";

struct NoVault;

impl SecretStore for NoVault {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        Ok(None)
    }

    fn write(&self, _: &[u8]) -> Result<(), SecretUnavailable> {
        unreachable!("nothing here is saved")
    }

    fn delete(&self) -> Result<(), SecretUnavailable> {
        unreachable!("nothing here is deleted")
    }
}

#[derive(Default)]
struct Record(Mutex<Vec<(String, Progress)>>, Mutex<Option<&'static str>>);

#[async_trait::async_trait]
impl SecretAudit for Record {
    async fn record(&self, event: SecretEvent) -> Result<(), String> {
        if event.act == SecretAct::Use {
            let name = event.name.as_str().to_owned();
            let ended = event.progress != Progress::Asked;
            if ended && *self.1.lock().unwrap() == Some(name.as_str()) {
                return Err("full".to_owned());
            }
            self.0.lock().unwrap().push((name, event.progress));
        }
        Ok(())
    }
}

fn name(name: &str) -> SecretName {
    SecretName::new(name).unwrap()
}

async fn holding(keys: &[(&str, &str)]) -> (NamedSecrets, Arc<Record>) {
    let record = Arc::new(Record::default());
    let policy = Arc::new(CedarSecretPolicy::new().unwrap());
    let secrets = NamedSecrets::new(
        Arc::new(StoredRing::new(Arc::new(NoVault))),
        policy,
        record.clone(),
        Arc::new(FixedClock(43_200_000)),
    );
    for (key, value) in keys {
        let new = NewSecret {
            name: name(key),
            value: SecretValue::new(Zeroizing::new((*value).to_owned())).unwrap(),
            service: None,
            chat: CHAT.to_owned(),
            keep_in: KeptIn::Memory,
        };
        let asked = Asked {
            request: "r1",
            by: "ada",
        };
        secrets.keep(new, asked).await.unwrap();
    }
    (secrets, record)
}

fn turn() -> Turn<'static> {
    Turn {
        request: "call-1",
        who: "ada",
        chat: CHAT,
    }
}

fn shells() -> Runners {
    let supervisor = shepherd::SupervisorBuilder::new().build();
    let search_path = crate::composition::startup_capture::StartupSearchPath::of(
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
        std::env::var_os("PATH"),
    );
    Box::new(move |environment| {
        Arc::new(ShepherdBackgroundTasks::new(
            supervisor.clone(),
            environment,
            search_path.clone(),
            Arc::new(shepherd::SystemClock),
        ))
    })
}

async fn ran(
    secrets: &NamedSecrets,
    runners: &Runners,
    folder: &std::path::Path,
    names: &[&str],
    command: &str,
    stop: watch::Receiver<bool>,
) -> Result<Value, Refused> {
    let arguments = json!({ "secrets": names, "command": command, "seconds": 20 });
    let Ok(Request::Run { names, command }) = parsed(RUN, arguments) else {
        panic!("a good request")
    };
    let target = BackgroundTarget::Local(folder.to_str().unwrap().to_owned());
    run(secrets, runners, target, names, command, turn(), stop).await
}

#[tokio::test]
async fn spec_namedsecret_009_runs_with_the_key_and_hides_it() {
    let folder = tempfile::tempdir().unwrap();
    let (secrets, record) = holding(&[("ONE_KEY", KEY), ("NEXT_KEY", NEXT)]).await;
    let (_go, stop) = watch::channel(false);
    let command = "printf %s \"$ONE_KEY\" > kept; printf 'is %s' \"$ONE_KEY\"; \
                   printf 'was %s' \"$NEXT_KEY\" >&2; exit 3";
    let names = ["$ONE_KEY", "NEXT_KEY", "ONE_KEY"];
    let said = ran(&secrets, &shells(), folder.path(), &names, command, stop)
        .await
        .unwrap();
    let kept = std::fs::read_to_string(folder.path().join("kept")).unwrap();
    assert_eq!(kept, KEY);
    assert_eq!(said["code"], 3);
    assert_eq!(said["ended"], "exited");
    let (stdout, stderr) = (said["stdout"].as_str(), said["stderr"].as_str());
    assert!(stdout.unwrap().starts_with("is ") && stderr.unwrap().starts_with("was "));
    let told = said.to_string();
    assert!(!told.contains(KEY) && !told.contains(NEXT), "{told}");
    let used = |key: &str, progress| (key.to_owned(), progress);
    assert_eq!(
        *record.0.lock().unwrap(),
        [
            used("ONE_KEY", Progress::Asked),
            used("NEXT_KEY", Progress::Asked),
            used("ONE_KEY", Progress::Done),
            used("NEXT_KEY", Progress::Done),
        ]
    );
}

#[tokio::test]
async fn spec_namedsecret_010_an_end_that_is_not_on_record_is_no_success() {
    let folder = tempfile::tempdir().unwrap();
    let (secrets, record) = holding(&[("ONE_KEY", KEY), ("NEXT_KEY", NEXT)]).await;
    *record.1.lock().unwrap() = Some("ONE_KEY");
    let (_go, stop) = watch::channel(false);
    let names = ["ONE_KEY", "NEXT_KEY"];
    let said = ran(&secrets, &shells(), folder.path(), &names, "true", stop).await;
    let Err(Refused(why)) = said else {
        panic!("its end is not on record")
    };
    assert!(why.starts_with("unrecorded"));
    let last = record.0.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last, ("NEXT_KEY".to_owned(), Progress::Done));
}

#[tokio::test]
async fn spec_namedsecret_009_only_the_named_ones_are_given() {
    let folder = tempfile::tempdir().unwrap();
    let (secrets, _) = holding(&[("ONE_KEY", KEY), ("NEXT_KEY", NEXT)]).await;
    let (_go, stop) = watch::channel(false);
    let runners = shells();
    let command = "echo \"${NEXT_KEY:-none}\"";
    let said = ran(
        &secrets,
        &runners,
        folder.path(),
        &["ONE_KEY"],
        command,
        stop,
    );
    assert_eq!(said.await.unwrap()["stdout"], "none\n");
}

#[tokio::test]
async fn spec_namedsecret_009_nothing_runs_when_one_is_missing() {
    struct Never;
    impl BackgroundRunner for Never {
        fn run(
            &self,
            _: BackgroundCommand,
            _: BackgroundTarget,
            _: watch::Receiver<Option<TaskStop>>,
        ) -> BackgroundRun<'_, TaskOutcome> {
            unreachable!("a secret is missing")
        }

        fn shutdown(
            &self,
        ) -> BackgroundRun<
            '_,
            Result<(), crate::conversation::application::background_tasks::BackgroundTaskError>,
        > {
            Box::pin(async { Ok(()) })
        }
    }
    let (secrets, record) = holding(&[("ONE_KEY", KEY)]).await;
    let (_go, stop) = watch::channel(false);
    let runners: Runners = Box::new(|_| Arc::new(Never));
    let names = ["ONE_KEY", "OTHER_KEY"];
    let folder = std::path::Path::new("/");
    let refused = ran(&secrets, &runners, folder, &names, "true", stop).await;
    let Err(Refused(why)) = refused else {
        panic!("nothing should run")
    };
    assert!(why.starts_with("secret_not_here") && why.contains("OTHER_KEY"));
    let last = record.0.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last, ("ONE_KEY".to_owned(), Progress::Failed("not_run")));
}

#[tokio::test]
async fn spec_namedsecret_009_a_stopped_call_stops_its_command() {
    let folder = tempfile::tempdir().unwrap();
    let (secrets, record) = holding(&[("ONE_KEY", KEY)]).await;
    let (go, stop) = watch::channel(false);
    let runners = shells();
    let command = "touch started; sleep 60";
    let running = ran(
        &secrets,
        &runners,
        folder.path(),
        &["ONE_KEY"],
        command,
        stop,
    );
    let stopping = async {
        while !folder.path().join("started").exists() {
            tokio::task::yield_now().await;
        }
        go.send(true).unwrap();
    };
    let (said, ()) = tokio::join!(running, stopping);
    assert_eq!(said.unwrap()["ended"], "cancelled");
    let last = record.0.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last.1, Progress::Failed("cancelled"));
}

#[tokio::test]
async fn spec_namedsecret_009_a_call_stopped_before_its_command_starts_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let (secrets, record) = holding(&[("ONE_KEY", KEY)]).await;
    let (_go, stop) = watch::channel(true);
    let (names, command) = (["ONE_KEY"], "touch started");
    let said = ran(&secrets, &shells(), folder.path(), &names, command, stop).await;
    assert_eq!(said.unwrap()["ended"], "cancelled");
    assert!(!folder.path().join("started").exists());
    let last = record.0.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last.1, Progress::Failed("cancelled"));
}

#[tokio::test]
async fn spec_namedsecret_008_an_agent_is_told_the_names_only() {
    let (secrets, _) = holding(&[("ONE_KEY", KEY)]).await;
    let said = list(&secrets, turn()).await.unwrap();
    assert_eq!(
        said["secrets"],
        json!([{ "name": "ONE_KEY", "service": null }])
    );
    assert!(!said.to_string().contains("0123"));
    let elsewhere = Turn {
        chat: "22222222-2222-4222-8222-222222222222",
        ..turn()
    };
    let said = list(&secrets, elsewhere).await.unwrap();
    assert_eq!(said["secrets"], json!([]));
}

#[test]
fn spec_namedsecret_009_a_call_that_makes_no_sense_is_refused() {
    let many: Vec<String> = (0..9).map(|nth| format!("KEY_{nth}")).collect();
    for (tool, arguments) in [
        (LIST, json!({"all": true})),
        (RUN, json!({"command": "true"})),
        (RUN, json!({"secrets": [], "command": "true"})),
        (RUN, json!({"secrets": many, "command": "true"})),
        (RUN, json!({"secrets": ["not a name"], "command": "true"})),
        (RUN, json!({"secrets": ["ONE_KEY"], "command": " "})),
        (
            RUN,
            json!({"secrets": ["ONE_KEY"], "command": "true", "seconds": 601}),
        ),
        (ASK, json!({"name": "ONE_KEY", "service": "Stripe"})),
        (
            ASK,
            json!({"name": "one key", "service": "Stripe", "why": "to test"}),
        ),
        (
            ASK,
            json!({"name": "ONE_KEY", "service": " ", "why": "to test"}),
        ),
        (
            ASK,
            json!({"name": "ONE_KEY", "service": "Stripe", "why": "a\nb"}),
        ),
        (
            ASK,
            json!({"name": "ONE_KEY", "service": "Stripe", "why": "to test", "value": KEY}),
        ),
        ("read_secret", json!({"name": "ONE_KEY"})),
    ] {
        assert!(
            parsed(tool, arguments.clone()).is_err(),
            "{tool} {arguments}"
        );
    }
}

#[test]
fn spec_chatsecret_001_an_ask_names_the_key_and_never_its_value() {
    let asked = json!({"name": "ONE_KEY", "service": "Stripe", "why": "to take payments"});
    let Ok(Request::Ask(asked)) = parsed(ASK, asked) else {
        panic!("a good request")
    };
    let key = asked.key.unwrap();
    assert_eq!(
        (&*key.name, &*key.service, &*key.why),
        ("ONE_KEY", "Stripe", "to take payments")
    );
    assert_eq!(asked.actions.len(), 2);
}

#[tokio::test]
async fn spec_chatsecret_001_a_missing_key_tells_the_agent_to_ask() {
    let (secrets, _) = holding(&[]).await;
    let missing = take_all(&secrets, vec![name("ONE_KEY")], turn()).await;
    let Err(Refused(why)) = missing else {
        panic!("nothing is kept")
    };
    assert!(why.contains(ASK), "{why}");
    let tools = SecretTools::new(Arc::new(secrets)).tools();
    let offered: Vec<_> = tools.iter().map(|tool| tool["name"].as_str()).collect();
    assert_eq!(offered, [Some(LIST), Some(ASK), Some(RUN)]);
}

#[test]
fn spec_namedsecret_009_elsewhere_is_refused() {
    let here = BackgroundTarget::Local("/tmp".into());
    assert!(on_this_computer(Some(here)).is_ok());
    for target in [None, Some(BackgroundTarget::Sandbox("box".into()))] {
        assert!(on_this_computer(target).is_err());
    }
}
