use crate::host_client::application::Claims;
use fs2::FileExt;
use nessa_host_core::client::GatewayId;
use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

#[derive(Debug)]
pub struct HostRunLock {
    file: File,
}

impl Drop for HostRunLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

impl HostRunLock {
    pub fn acquire(directory: &Path, alias: &str) -> Result<Self, String> {
        Self::named(
            directory,
            &format!("host-{alias}"),
            &format!("another nessa host command for {alias} is running on this computer"),
        )
    }

    fn named(directory: &Path, stem: &str, contended: &str) -> Result<Self, String> {
        let path = directory.join(format!("{stem}.lock"));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&path)
            .map_err(|error| format!("{} could not be opened: {error}", path.display()))?;
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Self { file }),
            Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                Err(contended.to_owned())
            }
            Err(error) => Err(format!("{} could not be locked: {error}", path.display())),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GatewayClaims {
    pub directory: std::path::PathBuf,
}

impl Claims for GatewayClaims {
    fn hold(&self, gateway_id: &GatewayId) -> Result<Box<dyn std::any::Any>, String> {
        HostRunLock::named(
            &self.directory,
            &format!("gateway-{gateway_id}"),
            &format!(
                "another nessa host command for gateway {gateway_id} is running on this computer"
            ),
        )
        .map(|held| Box::new(held) as Box<dyn std::any::Any>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_run_for_one_host_is_refused_until_the_first_ends() {
        let dir = tempfile::tempdir().unwrap();
        let first = HostRunLock::acquire(dir.path(), "box").unwrap();
        assert!(HostRunLock::acquire(dir.path(), "box")
            .unwrap_err()
            .contains("running"));
        assert!(HostRunLock::acquire(dir.path(), "other").is_ok());
        drop(first);
        assert!(HostRunLock::acquire(dir.path(), "box").is_ok());
    }

    #[test]
    fn a_gateway_is_claimed_by_one_run_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let claims = GatewayClaims {
            directory: dir.path().to_path_buf(),
        };
        let gateway = GatewayId::parse("g1").unwrap();
        let first = claims.hold(&gateway).unwrap();
        assert!(claims.hold(&gateway).unwrap_err().contains("gateway g1"));
        assert!(HostRunLock::acquire(dir.path(), "g1").is_ok());
        drop(first);
        assert!(claims.hold(&gateway).is_ok());
    }

    #[test]
    fn dropping_the_lock_releases_it_even_with_a_cloned_descriptor() {
        let dir = tempfile::tempdir().unwrap();
        let first = HostRunLock::acquire(dir.path(), "box").unwrap();
        let inherited = first.file.try_clone().unwrap();
        assert!(HostRunLock::acquire(dir.path(), "box").is_err());
        drop(first);
        assert!(HostRunLock::acquire(dir.path(), "box").is_ok());
        drop(inherited);
    }
}
