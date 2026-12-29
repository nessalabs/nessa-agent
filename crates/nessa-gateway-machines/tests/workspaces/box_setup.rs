use super::*;
use crate::workspaces::application::BoxFuture;
use std::{io::Read, sync::Mutex};
use workspace_sdk::ports::{ConnectionStream, FileChannel, RunOutput};

struct Machine {
    ran: Mutex<Vec<String>>,
    read: Mutex<Vec<String>>,
    says: &'static str,
    ends: ProcessEnd,
    ends_only: Option<&'static str>,
}

impl Machine {
    fn saying(says: &'static str) -> Self {
        Self {
            ran: Mutex::default(),
            read: Mutex::default(),
            says,
            ends: ProcessEnd::Exited(0),
            ends_only: None,
        }
    }
    fn ending(mut self, ends: ProcessEnd, at: Option<&'static str>) -> Self {
        self.ends = ends;
        self.ends_only = at;
        self
    }
}

#[async_trait]
impl IConnection for Machine {
    async fn stream(
        self: Arc<Self>,
        _command: &str,
        _first_line: Option<&[u8]>,
    ) -> workspace_sdk::Result<ConnectionStream> {
        Err(workspace_sdk::Error::Unsupported("stream".into()))
    }
    async fn run(
        &self,
        command: &str,
        input: Option<std::fs::File>,
        _timeout: Duration,
    ) -> workspace_sdk::Result<RunOutput> {
        let mut text = String::new();
        if let Some(mut input) = input {
            input.read_to_string(&mut text).unwrap();
        }
        self.read.lock().unwrap().push(text);
        self.ran.lock().unwrap().push(command.to_owned());
        let applies = self.ends_only.is_none_or(|part| command.contains(part));
        Ok(RunOutput {
            end: match applies {
                true => self.ends.clone(),
                false => ProcessEnd::Exited(0),
            },
            output: self.says.into(),
            stderr: String::new(),
        })
    }
    async fn files(self: Arc<Self>) -> workspace_sdk::Result<FileChannel> {
        Err(workspace_sdk::Error::Unsupported("files".into()))
    }
    fn forwarded_socket(&self) -> Option<&str> {
        None
    }
}

struct Releases(Option<BoxRelease>);
impl BoxReleases for Releases {
    fn release(&self) -> BoxFuture<'_, Result<BoxRelease, CloudBoxError>> {
        Box::pin(async {
            self.0
                .clone()
                .ok_or_else(|| CloudBoxError::NoRelease("no release".into()))
        })
    }
}

fn release() -> BoxRelease {
    BoxRelease {
        version: "9.9.9".into(),
        bundle_url: "https://example.com/nessa-host.tar.zst".into(),
        bundle_sha256: "a".repeat(64),
        cloudflared_url: "https://example.com/cloudflared".into(),
        cloudflared_sha256: "b".repeat(64),
    }
}

fn setup() -> HelperBoxSetup {
    HelperBoxSetup::new(Arc::new(Releases(Some(release()))))
}

#[tokio::test]
async fn a_new_box_gets_the_helper_and_then_this_builds_release() {
    let machine = Machine::saying("");
    setup().install(&machine, MadeFor::Person).await.unwrap();
    let ran = machine.ran.lock().unwrap().clone();
    assert_eq!(ran.len(), 4);
    assert!(ran[0].contains("bin/nessa-gateway-bootstrap.new"));
    assert!(ran[1].contains("gateway.env.new"));
    assert!(ran[2].contains("install-cloud-box.new"));
    let (bundle, tunnel) = ("a".repeat(64), "b".repeat(64));
    assert_eq!(
        ran[3],
        format!(
            "bash {BOX_DIR}/install-cloud-box https://example.com/nessa-host.tar.zst {bundle} 9.9.9 https://example.com/cloudflared {tunnel}"
        )
    );
}

#[tokio::test]
async fn spec_threadkey_003_only_a_machine_of_a_thread_is_told_that_it_is_one() {
    for (made_for, told) in [(MadeFor::Person, false), (MadeFor::Thread, true)] {
        let machine = Machine::saying("");
        setup().install(&machine, made_for).await.unwrap();
        let settings = machine.read.lock().unwrap()[1].clone();
        assert!(settings.ends_with('\n') && settings.contains("NESSA_PORT=7420\n"));
        let says = settings
            .lines()
            .any(|line| line == "NESSA_THREAD_MACHINE=yes");
        assert_eq!(says, told, "{settings}");
    }
}

#[tokio::test]
async fn a_command_that_ended_badly_or_was_lost_is_a_failure() {
    for ends in [ProcessEnd::Exited(1), ProcessEnd::Lost] {
        let machine = Machine::saying("").ending(ends, Some("bash "));
        let error = setup()
            .install(&machine, MadeFor::Person)
            .await
            .unwrap_err();
        assert!(matches!(error, CloudBoxError::SetupFailed(_)));
        let machine = Machine::saying(r#"{"drained":true}"#).ending(ProcessEnd::Exited(2), None);
        assert!(setup().drain(&machine).await.is_err());
    }
}

#[tokio::test]
async fn only_a_whole_answer_of_the_helper_is_taken() {
    let good = "starting\n{\"url\":\"wss://gw.example.com\",\"credential\":\" key \"}\n\n";
    let enrolled = setup().enroll(&Machine::saying(good)).await.unwrap();
    assert_eq!(enrolled.url.as_str(), "wss://gw.example.com/");
    assert_eq!(*enrolled.credential, "key");
    for says in [
        "",
        "not json",
        r#"{"url":"wss://gw.example.com","credential":" "}"#,
        r#"{"url":"http://gw.example.com","credential":"key"}"#,
    ] {
        assert!(
            setup().enroll(&Machine::saying(says)).await.is_err(),
            "{says}"
        );
    }
    let started = setup()
        .start(&Machine::saying(r#"{"url":"wss://gw.example.com"}"#))
        .await;
    assert_eq!(started.unwrap().as_str(), "wss://gw.example.com/");
    assert!(setup()
        .drain(&Machine::saying(r#"{"drained":true}"#))
        .await
        .unwrap());
    assert!(!setup()
        .drain(&Machine::saying(r#"{"drained":false}"#))
        .await
        .unwrap());
}

#[tokio::test]
async fn a_build_without_a_release_says_so_before_anything_runs() {
    let machine = Machine::saying("");
    let unreleased = HelperBoxSetup::new(Arc::new(Releases(None)));
    let unmade = unreleased.check().await.unwrap_err();
    assert!(matches!(unmade, CloudBoxError::NoRelease(_)));
    let made = unreleased.install(&machine, MadeFor::Person).await;
    assert!(matches!(made, Err(CloudBoxError::SetupFailed(_))));
    assert!(machine.ran.lock().unwrap().is_empty());
    assert!(setup().check().await.is_ok());
}

#[test]
fn the_published_port_is_read_from_the_boxes_gateway_env() {
    assert_eq!(box_gateway_port(), Some(7420));
}

#[tokio::test]
async fn spec_boxmachine_015_a_test_build_is_carried_to_the_machine() {
    let here = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(here.path(), "the bundle").unwrap();
    let carried = |bundle: String| {
        HelperBoxSetup::new(Arc::new(Releases(Some(BoxRelease {
            bundle_url: format!("file://{bundle}"),
            ..release()
        }))))
    };
    let machine = Machine::saying("file:///home/box/.nessa-box/bundle");
    let bundle = here.path().display().to_string();
    let setup = carried(bundle.clone());
    setup.install(&machine, MadeFor::Thread).await.unwrap();
    assert_eq!(machine.read.lock().unwrap()[3], "the bundle");
    let ran = machine.ran.lock().unwrap().clone();
    let there = "install-cloud-box file:///home/box/.nessa-box/bundle aaaa";
    assert!(ran[4].contains(there), "{}", ran[4]);
    assert!(!ran.iter().any(|command| command.contains(&bundle)));

    let machine = Machine::saying("");
    let gone = carried("/no/such/bundle".into());
    assert!(gone.install(&machine, MadeFor::Thread).await.is_err());
    let ran = machine.ran.lock().unwrap().clone();
    assert!(!ran.iter().any(|command| command.starts_with("bash ")));
}
