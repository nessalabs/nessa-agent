use std::{ffi::OsString, io::Write, net::IpAddr, path::PathBuf, sync::Arc};

use nessa_local_storage::{create_directory, PrivateTempFile};
use nessa_ssh_forward::domain::quoted;
use zeroize::Zeroizing;

use crate::{
    domain::{Command, CommandEnd, ComputeError, MachineId, MOST_OUTPUT_BYTES},
    infrastructure::{Program, ProgramError, Programs},
};

const USER: &str = "ubuntu";
const SSH_FAILED: i32 = 255;
const REACHED: &[u8] = b"nessa-reached\n";

pub struct Ssh {
    pub program: PathBuf,
    pub env: Vec<(OsString, OsString)>,
    pub folder: PathBuf,
    pub programs: Arc<dyn Programs>,
}

impl Ssh {
    fn known_host(&self, machine: &MachineId) -> PathBuf {
        self.folder.join(format!("{}.host", machine.as_str()))
    }

    pub fn forget(&self, machines: &[MachineId]) {
        for machine in machines {
            let _ = std::fs::remove_file(self.known_host(machine));
        }
    }

    pub async fn run(
        &self,
        machine: &MachineId,
        address: IpAddr,
        key: &str,
        command: &Command,
    ) -> Result<CommandEnd, ComputeError> {
        let not_kept = |error: std::io::Error| {
            ComputeError::Unavailable(format!("the SSH key could not be written: {error}"))
        };
        create_directory(&self.folder).map_err(not_kept)?;
        let mut identity = PrivateTempFile::new_in(&self.folder).map_err(not_kept)?;
        identity
            .as_file_mut()
            .write_all(key.as_bytes())
            .map_err(not_kept)?;
        let option = |name: &str, value: OsString| {
            let mut text = OsString::from(format!("{name}="));
            text.push(value);
            [OsString::from("-o"), text]
        };
        let mut known = OsString::from("\"");
        known.push(self.known_host(machine));
        known.push("\"");
        let mut args: Vec<OsString> = ["-T", "-F", "none", "-i"].map(OsString::from).into();
        args.push(identity.path().into());
        for (name, value) in [
            ("IdentitiesOnly", "yes".into()),
            ("BatchMode", "yes".into()),
            ("StrictHostKeyChecking", "accept-new".into()),
            ("UserKnownHostsFile", known),
            ("GlobalKnownHostsFile", "none".into()),
            ("ConnectTimeout", "10".into()),
            ("ServerAliveInterval", "15".into()),
            ("LogLevel", "ERROR".into()),
        ] {
            args.extend(option(name, value));
        }
        args.push("--".into());
        args.push(format!("{USER}@{address}").into());
        args.push(
            format!(
                "echo nessa-reached >&2; exec sh -c {}",
                quoted(command.script())
            )
            .into(),
        );
        let ended = self
            .programs
            .run(Program {
                path: self.program.clone(),
                args,
                env: self.env.clone(),
                input: Zeroizing::new(command.input().to_vec()),
                time: command.time(),
                keep: MOST_OUTPUT_BYTES + REACHED.len(),
            })
            .await
            .map_err(|error| match error {
                ProgramError::NotStarted(detail) => ComputeError::Unavailable(detail),
                ProgramError::TimedOut => ComputeError::Uncertain(
                    "the command took longer than its time and may still be running".to_owned(),
                ),
                ProgramError::Lost(detail) => ComputeError::Uncertain(detail),
            })?;
        let mut stderr = ended.stderr;
        let Some(at) = stderr
            .bytes
            .windows(REACHED.len())
            .position(|part| part == REACHED)
        else {
            let said: String = String::from_utf8_lossy(&stderr.bytes)
                .chars()
                .take(300)
                .collect();
            return Err(ComputeError::Unavailable(format!(
                "SSH could not run the command: {}",
                said.trim()
            )));
        };
        stderr.bytes.drain(..at + REACHED.len());
        match ended.code {
            Some(SSH_FAILED) | None => Err(ComputeError::Uncertain(
                "the connection to the machine was lost".to_owned(),
            )),
            Some(code) => Ok(CommandEnd {
                code,
                stdout: ended.stdout,
                stderr,
            }),
        }
    }
}
