use async_trait::async_trait;
use nessa_away::{
    application::{CallsAs, FarMachine, Machines},
    domain::{AwayError, KnownMachine},
};
use nessa_away_core::Stands;
use nessa_gateway_machines::workspaces::{
    application::CloudBoxes,
    domain::{CloudBoxError, CloudBoxId, CloudBoxName, CloudBoxState, MadeFor, RefusedFor},
    infrastructure::{renew_helper, HELPER_IN_HOME as HELPER},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    io::{Seek, SeekFrom, Write},
    os::fd::OwnedFd,
    sync::Arc,
    time::Duration,
};
use workspace_sdk::{
    domain::machines::MachineError,
    moving::{IFolder, MoveError, RemoteFolder},
    ports::{IConnection, ProcessEnd, RunOutput},
};
use zeroize::Zeroizing;

const CALL_WAIT: Duration = Duration::from_secs(90);
const UNKNOWN_CALL: ProcessEnd = ProcessEnd::Exited(2);
const LEND: &str = "awayKeys.lend";
const FITS_IN_A_PIPE: usize = 4096;
const UNSENT: &str = "transport";
const NO_SESSION: [&str; 2] = ["session_not_found", "session_deleted"];
const CONNECT: &str = "connect Boat or another cloud in Settings first";

pub(super) struct BoxMachines {
    boxes: Arc<CloudBoxes>,
}

impl BoxMachines {
    pub(super) fn new(boxes: Arc<CloudBoxes>) -> Self {
        Self { boxes }
    }
}

fn machine(error: CloudBoxError) -> AwayError {
    match error {
        CloudBoxError::MachineGone => AwayError::MachineGone,
        CloudBoxError::Machine(
            MachineError::Timeout
            | MachineError::Provider
            | MachineError::ProvisioningUncertain
            | MachineError::NotRunning,
        ) => AwayError::Lost(error.to_string()),
        error => AwayError::Machine(error.to_string()),
    }
}

fn no_cloud(error: CloudBoxError) -> AwayError {
    AwayError::NoCloud(match error {
        CloudBoxError::AccountDisconnected => CONNECT.into(),
        error => error.to_string(),
    })
}

fn named(id: &str) -> Result<CloudBoxId, AwayError> {
    CloudBoxId::parse(id).map_err(machine)
}

#[async_trait]
impl Machines for BoxMachines {
    async fn known(&self) -> Result<Vec<KnownMachine>, AwayError> {
        let listed = self.boxes.list().await.map_err(machine)?;
        Ok(listed
            .boxes
            .into_iter()
            .filter(|one| {
                one.made_for == MadeFor::Person
                    && !one.on_another_account
                    && matches!(
                        one.state,
                        CloudBoxState::Running | CloudBoxState::Sleeping | CloudBoxState::Stopping
                    )
            })
            .map(|one| KnownMachine {
                id: one.box_id.to_string(),
                name: one.name.as_str().to_owned(),
            })
            .collect())
    }

    async fn can_make(&self) -> Result<(), AwayError> {
        self.boxes.connected().await.map(|_| ()).map_err(no_cloud)
    }

    async fn stands(&self, id: &str) -> Result<Option<Stands>, AwayError> {
        let id = named(id)?;
        let listed = self.boxes.list().await.map_err(machine)?;
        let asked = listed.boxes.iter().find(|one| one.box_id == id);
        Ok(asked.map(|one| match one.refused_for {
            Some(RefusedFor::Gone) => Stands::Gone,
            _ if one.may_run => Stands::MayRun,
            _ => Stands::Rests,
        }))
    }

    async fn make(&self, id: &str, name: &str, who: &str) -> Result<(), AwayError> {
        let cloud = self.boxes.connected().await.map_err(no_cloud)?;
        let name = CloudBoxName::new(name).map_err(machine)?;
        self.boxes
            .create_for(MadeFor::Thread, named(id)?, name, cloud, who)
            .await
            .map(|_| ())
            .map_err(|error| match error {
                CloudBoxError::NotFound => AwayError::MachineGone,
                error => machine(error),
            })
    }

    async fn reach(&self, id: &str, who: &str) -> Result<Arc<dyn FarMachine>, AwayError> {
        let id = named(id)?;
        let connection = self.boxes.reach(&id, who).await.map_err(machine)?;
        let home = printed(connection.as_ref(), "printf %s \"$HOME\"", None).await?;
        Ok(Arc::new(BoxMachine { connection, home }))
    }

    async fn stop(&self, id: &str, who: &str) -> Result<bool, AwayError> {
        match self.boxes.sleep(&named(id)?, who).await {
            Ok(_) => Ok(true),
            Err(CloudBoxError::NotActive) => Ok(false),
            Err(error) => Err(machine(error)),
        }
    }

    async fn delete(&self, id: &str, who: &str) -> Result<bool, AwayError> {
        match self
            .boxes
            .delete_for(&named(id)?, "thread_is_done", who)
            .await
        {
            Err(CloudBoxError::NotFound) => Ok(true),
            Ok(gone) => Ok(gone),
            Err(error) => Err(machine(error)),
        }
    }
}

fn through_a_pipe(params: &Value) -> std::io::Result<std::fs::File> {
    let text = Zeroizing::new(serde_json::to_vec(params)?);
    if text.len() > FITS_IN_A_PIPE {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    let (reader, mut writer) = std::io::pipe()?;
    writer.write_all(&text)?;
    Ok(OwnedFd::from(reader).into())
}

fn through_a_file(params: &Value) -> std::io::Result<std::fs::File> {
    let mut file = tempfile::tempfile()?;
    serde_json::to_writer(&mut file, params)?;
    file.flush()?;
    file.seek(SeekFrom::Start(0))?;
    Ok(file)
}

struct BoxMachine {
    connection: Arc<dyn IConnection>,
    home: String,
}

#[derive(Deserialize)]
struct Refusal {
    code: String,
}

async fn printed(
    connection: &dyn IConnection,
    command: &str,
    input: Option<std::fs::File>,
) -> Result<String, AwayError> {
    said(run(connection, command, input).await?)
}

async fn run(
    connection: &dyn IConnection,
    command: &str,
    input: Option<std::fs::File>,
) -> Result<RunOutput, AwayError> {
    connection
        .run(command, input, CALL_WAIT)
        .await
        .map_err(|error| AwayError::Lost(error.to_string()))
}

async fn asked(
    connection: &dyn IConnection,
    command: &str,
    method: &str,
    params: &Value,
) -> Result<RunOutput, AwayError> {
    let input = if method == LEND {
        through_a_pipe(params)
    } else {
        through_a_file(params)
    }
    .map_err(|error| AwayError::Record(error.to_string()))?;
    run(connection, command, Some(input)).await
}

fn said(ran: RunOutput) -> Result<String, AwayError> {
    if ran.end == ProcessEnd::Exited(0) {
        return Ok(ran.output);
    }
    Err(not_done(&ran.output, &ran.stderr))
}

fn not_done(output: &str, stderr: &str) -> AwayError {
    match serde_json::from_str::<Refusal>(output.trim()) {
        Ok(refusal) if NO_SESSION.contains(&refusal.code.as_str()) => AwayError::NoSession,
        Ok(refusal) if refusal.code != UNSENT => AwayError::Refused(refusal.code),
        _ => {
            let said = stderr.lines().rfind(|line| !line.trim().is_empty());
            AwayError::Lost(said.unwrap_or("it said nothing").to_owned())
        }
    }
}

#[async_trait]
impl FarMachine for BoxMachine {
    async fn home(&self) -> Result<String, AwayError> {
        Ok(self.home.clone())
    }

    async fn folder(&self, root: &str) -> Result<Arc<dyn IFolder>, AwayError> {
        let helper = format!("{}/{HELPER}", self.home);
        let root = format!("{}/{root}", self.home);
        match RemoteFolder::connect(self.connection.clone(), &helper, &root).await {
            Ok(folder) => Ok(Arc::new(folder)),
            Err(error @ MoveError::Lost) => Err(AwayError::Lost(error.to_string())),
            Err(error) => Err(AwayError::Files(error.to_string())),
        }
    }

    async fn call(&self, who: CallsAs, method: &str, params: Value) -> Result<Value, AwayError> {
        let call = match who {
            CallsAs::Gateway => "call",
            CallsAs::Window => "call-as-window",
        };
        let command = format!("\"$HOME/{HELPER}\" {call} {method}");
        let connection = self.connection.as_ref();
        let mut ran = asked(connection, &command, method, &params).await?;
        if ran.end == UNKNOWN_CALL {
            renew_helper(connection).await.map_err(machine)?;
            ran = asked(connection, &command, method, &params).await?;
        }
        let answer = said(ran)?;
        serde_json::from_str(answer.trim())
            .map_err(|error| AwayError::Unreadable(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        async_trait, not_done, AwayError, BoxMachine, CallsAs, Duration, FarMachine, IConnection,
        ProcessEnd, RunOutput, UNKNOWN_CALL,
    };
    use serde_json::json;
    use std::sync::{Arc, Mutex};
    use workspace_sdk::ports::{ConnectionStream, FileChannel};

    #[derive(Default)]
    struct OldHelper {
        ran: Mutex<Vec<String>>,
        stays_old: bool,
    }

    #[async_trait]
    impl IConnection for OldHelper {
        async fn stream(
            self: Arc<Self>,
            _: &str,
            _: Option<&[u8]>,
        ) -> workspace_sdk::Result<ConnectionStream> {
            Err(workspace_sdk::Error::Unsupported("stream".into()))
        }
        async fn run(
            &self,
            command: &str,
            _: Option<std::fs::File>,
            _: Duration,
        ) -> workspace_sdk::Result<RunOutput> {
            let mut ran = self.ran.lock().unwrap();
            let is_new = !self.stays_old && ran.iter().any(|one| one.contains("cat >"));
            let knows = is_new || !command.contains("call-as-window");
            ran.push(command.to_owned());
            Ok(RunOutput {
                end: if knows {
                    ProcessEnd::Exited(0)
                } else {
                    UNKNOWN_CALL
                },
                output: if knows { "{}".into() } else { String::new() },
                stderr: "usage: helper".into(),
            })
        }
        async fn files(self: Arc<Self>) -> workspace_sdk::Result<FileChannel> {
            Err(workspace_sdk::Error::Unsupported("files".into()))
        }
        fn forwarded_socket(&self) -> Option<&str> {
            None
        }
    }

    async fn asks(helper: OldHelper) -> (Result<(), AwayError>, usize) {
        let connection = Arc::new(helper);
        let far = BoxMachine {
            connection: connection.clone(),
            home: "/home/box".into(),
        };
        let asked = far.call(CallsAs::Window, "sessionCopies.get", json!({}));
        let answer = asked.await.map(drop);
        let ran = connection.ran.lock().unwrap().len();
        (answer, ran)
    }

    #[tokio::test]
    async fn spec_chatmove_006_a_box_with_an_older_helper_gets_this_one() {
        assert_eq!(asks(OldHelper::default()).await, (Ok(()), 3));
        let stays_old = OldHelper {
            stays_old: true,
            ..OldHelper::default()
        };
        let lost = AwayError::Lost("usage: helper".into());
        assert_eq!(asks(stays_old).await, (Err(lost), 3));
    }

    #[test]
    fn spec_away_013_only_the_gateways_own_answer_says_that_a_session_is_gone() {
        let gone = r#"{"ok":false,"code":"session_not_found"}"#;
        assert_eq!(not_done(gone, ""), AwayError::NoSession);
        let refused = r#"{"ok":false,"code":"model_unavailable"}"#;
        assert_eq!(
            not_done(refused, ""),
            AwayError::Refused("model_unavailable".into())
        );
        for unsent in ["", r#"{"ok":false,"code":"transport"}"#] {
            assert_eq!(
                not_done(unsent, "starting\nno gateway answers\n"),
                AwayError::Lost("no gateway answers".into())
            );
        }
    }
}
