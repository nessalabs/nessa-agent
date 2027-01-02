#![allow(clippy::disallowed_types)]

use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};

use super::server::{ServerLaunch, ServerProcess, ServerProcesses};

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemServerProcesses;

impl ServerProcesses for SystemServerProcesses {
    fn launch(&self, launch: ServerLaunch) -> Result<Box<dyn ServerProcess>, String> {
        let log = private_log(&launch.log)
            .map_err(|error| format!("{}: {error}", launch.log.display()))?;
        let errors = log.try_clone().map_err(|error| error.to_string())?;
        let mut command = Command::new(&launch.program);
        command.env_clear();
        if let Some(path) = std::env::var_os("PATH") {
            command.env("PATH", path);
        }
        if let Some(lang) = std::env::var_os("LANG") {
            command.env("LANG", lang);
        }
        #[cfg(windows)]
        {
            for name in ["WINDIR", "PATHEXT", "COMSPEC"] {
                if let Some(value) = std::env::var_os(name) {
                    command.env(name, value);
                }
            }
            command
                .env("USERPROFILE", &launch.dir)
                .env("TEMP", &launch.dir)
                .env("TMP", &launch.dir);
        }
        command
            .env("HOME", &launch.dir)
            .env("TMPDIR", &launch.dir)
            .arg(&launch.script)
            .current_dir(&launch.dir)
            .envs(
                launch
                    .env
                    .into_iter()
                    .filter(|(key, _)| !cfg!(windows) || !key.eq_ignore_ascii_case("SystemRoot")),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(errors));
        #[cfg(windows)]
        if let Some(system_root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", system_root);
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("{}: {error}", launch.program.display()))?;
        let stdin = child.stdin.take();
        Ok(Box::new(SystemServerProcess { child, stdin }))
    }
}

struct SystemServerProcess {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl ServerProcess for SystemServerProcess {
    fn running(&mut self) -> Result<bool, String> {
        self.child
            .try_wait()
            .map(|status| status.is_none())
            .map_err(|error| error.to_string())
    }

    fn close_input(&mut self) {
        drop(self.stdin.take());
    }

    fn kill(&mut self) -> Result<(), String> {
        let killed = self.child.kill().map_err(|error| error.to_string());
        let waited = self
            .child
            .wait()
            .map(|_| ())
            .map_err(|error| error.to_string());
        killed.and(waited)
    }
}

fn private_log(path: &Path) -> io::Result<File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(0o600);
        let file = options.open(path)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        Ok(file)
    }
    #[cfg(not(unix))]
    options.open(path)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::thread::sleep;
    use std::time::Duration;

    #[test]
    fn launch_clears_host_environment_and_scopes_home_and_tmpdir() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("dump-env.sh");
        fs::write(&script, "env\n").unwrap();
        let log = dir.path().join("server.log");
        let launch = ServerLaunch {
            program: PathBuf::from("/bin/sh"),
            script: script.to_string_lossy().into_owned(),
            dir: dir.path().to_path_buf(),
            log: log.clone(),
            env: vec![("EXPLICIT_APP_VAR".to_owned(), "allowed".to_owned())],
        };
        let mut process = SystemServerProcesses.launch(launch).unwrap();
        for _ in 0..100 {
            if !process.running().unwrap() {
                break;
            }
            sleep(Duration::from_millis(10));
        }
        let output = fs::read_to_string(&log).unwrap();
        let expected_home = format!("HOME={}", dir.path().display());
        let expected_tmpdir = format!("TMPDIR={}", dir.path().display());
        assert!(output.lines().any(|line| line == expected_home), "{output}");
        assert!(
            output.lines().any(|line| line == expected_tmpdir),
            "{output}"
        );
        assert!(
            output
                .lines()
                .any(|line| line == "EXPLICIT_APP_VAR=allowed"),
            "{output}"
        );
        for line in output.lines() {
            let Some((key, _)) = line.split_once('=') else {
                continue;
            };
            assert!(
                matches!(
                    key,
                    "PATH"
                        | "LANG"
                        | "HOME"
                        | "TMPDIR"
                        | "EXPLICIT_APP_VAR"
                        | "PWD"
                        | "SHLVL"
                        | "_"
                ),
                "unexpected inherited env var: {line}"
            );
        }
    }
}
