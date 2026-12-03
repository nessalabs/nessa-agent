#![allow(clippy::disallowed_types)]
use crate::host_install::application::{GatewayUnit, HostFailure, UnitReadiness};
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

pub const UNIT_NAME: &str = "nessa-host.service";

pub fn unit_text() -> String {
    [
        "[Unit]",
        "Description=Nessa gateway (SSH host)",
        "ConditionPathIsDirectory=%h/.nessa/host/data",
        "",
        "[Service]",
        "Type=simple",
        "Environment=NESSA_STAGE=prod NESSA_HOST=127.0.0.1 NESSA_PORT=0",
        "Environment=NESSA_DATA_DIR=%h/.nessa/host/data NESSA_SOCKET_DIR=%t/nessa",
        "ExecStart=%h/.nessa/host/current/nessa server --provision-local --runtime %h/.nessa/host/current --vault-passphrase-file %h/.nessa/host/vault-passphrase",
        "Restart=on-failure",
        "RestartSec=5s",
        "TimeoutStopSec=30s",
        "",
        "[Install]",
        "WantedBy=default.target",
        "",
    ]
    .join("\n")
}

pub struct SystemdUserUnit {
    systemctl: OsString,
    loginctl: OsString,
    unit_directory: PathBuf,
    passphrase: PathBuf,
    user: String,
}

impl SystemdUserUnit {
    pub fn new(systemctl: OsString, loginctl: OsString, home: &Path, user: String) -> Self {
        Self {
            systemctl,
            loginctl,
            unit_directory: home.join(".config/systemd/user"),
            passphrase: crate::env::host_install_root(home).join("vault-passphrase"),
            user,
        }
    }

    fn systemctl(&self, arguments: &[&str]) -> Result<Output, HostFailure> {
        Ok(Command::new(&self.systemctl)
            .arg("--user")
            .args(arguments)
            .stdin(Stdio::null())
            .output()?)
    }

    fn expect(&self, arguments: &[&str]) -> Result<(), HostFailure> {
        let output = self.systemctl(arguments)?;
        if output.status.success() {
            Ok(())
        } else {
            Err(HostFailure(format!(
                "systemctl --user {} failed: {}",
                arguments.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    }

    fn ensure_passphrase(&self) -> Result<(), HostFailure> {
        if self.passphrase.exists() {
            return Ok(());
        }
        let mut secret = [0u8; 36];
        getrandom::fill(&mut secret).map_err(|error| HostFailure(error.to_string()))?;
        let text = format!("{}\n", hex::encode(secret));
        let temporary = self.passphrase.with_file_name(format!(
            ".vault-passphrase-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temporary, &self.passphrase)?;
        Ok(())
    }
}

impl GatewayUnit for SystemdUserUnit {
    fn readiness(&self) -> Result<UnitReadiness, HostFailure> {
        let reachable = Command::new(&self.systemctl)
            .args(["--user", "show-environment"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !reachable {
            return Ok(UnitReadiness::NoSystemd);
        }
        let linger = Command::new(&self.loginctl)
            .args(["show-user", &self.user, "--property=Linger", "--value"])
            .stdin(Stdio::null())
            .output()?;
        if String::from_utf8_lossy(&linger.stdout).trim() == "yes" {
            Ok(UnitReadiness::Ready)
        } else {
            Ok(UnitReadiness::LingerDisabled)
        }
    }

    fn install(&self) -> Result<(), HostFailure> {
        self.ensure_passphrase()?;
        let path = self.unit_directory.join(UNIT_NAME);
        let text = unit_text();
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            std::fs::create_dir_all(&self.unit_directory)?;
            let temporary = self
                .unit_directory
                .join(format!(".{UNIT_NAME}-{}", uuid::Uuid::new_v4().simple()));
            std::fs::write(&temporary, text)?;
            std::fs::rename(&temporary, &path)?;
            self.expect(&["daemon-reload"])?;
        }
        self.expect(&["enable", UNIT_NAME])
    }

    fn start(&self) -> Result<(), HostFailure> {
        self.expect(&["start", UNIT_NAME])
    }

    fn stop(&self) -> Result<(), HostFailure> {
        if !self.unit_directory.join(UNIT_NAME).exists() {
            return Ok(());
        }
        self.expect(&["stop", UNIT_NAME])
    }

    fn is_active(&self) -> Result<bool, HostFailure> {
        let output = self.systemctl(&["is-active", UNIT_NAME])?;
        Ok(String::from_utf8_lossy(&output.stdout).trim() == "active")
    }

    fn uninstall(&self) -> Result<(), HostFailure> {
        let path = self.unit_directory.join(UNIT_NAME);
        if !path.exists() {
            return Ok(());
        }
        self.expect(&["disable", "--now", UNIT_NAME])?;
        std::fs::remove_file(&path)?;
        self.expect(&["daemon-reload"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_runs_whatever_current_names_on_its_own_data_and_socket() {
        let text = unit_text();
        assert!(text.contains("ExecStart=%h/.nessa/host/current/nessa server --provision-local --runtime %h/.nessa/host/current"));
        assert!(text.contains("NESSA_SOCKET_DIR=%t/nessa"));
        assert!(text.contains("NESSA_PORT=0"));
        assert!(text.contains("NESSA_DATA_DIR=%h/.nessa/host/data"));
        assert!(text.contains("ConditionPathIsDirectory=%h/.nessa/host/data"));
        let home = Path::new("/home/me");
        assert_eq!(
            crate::env::host_data_root(home),
            home.join(".nessa/host/data")
        );
        assert_eq!(
            crate::env::host_install_root(home).join("current"),
            home.join(".nessa/host/current")
        );
    }
}
