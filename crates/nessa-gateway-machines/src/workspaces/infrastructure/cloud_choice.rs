//! The cloud someone chose for new thread VMs, in one private file. Missing
//! means that nobody chose.
use crate::workspaces::{
    application::CloudChoice,
    domain::{Cloud, Failure},
};
use async_trait::async_trait;
use std::{io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};

pub struct FileCloudChoice(pub PathBuf);
#[async_trait]
impl CloudChoice for FileCloudChoice {
    async fn read(&self) -> Result<Option<Cloud>, Failure> {
        let path = self.0.clone();
        nessa_telemetry::blocking(move || match std::fs::read(&path) {
            Ok(bytes) => match bytes.as_slice() {
                b"boat" => Ok(Some(Cloud::Boat)),
                b"agent37" => Ok(Some(Cloud::Agent37)),
                _ => Err(Failure::Storage),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(Failure::Storage),
        })
        .await
        .map_err(|_| Failure::Storage)?
    }
    async fn save(&self, cloud: Option<Cloud>) -> Result<(), Failure> {
        let path = self.0.clone();
        nessa_telemetry::blocking(move || {
            let next = path.with_extension("next");
            let _ = std::fs::remove_file(&next);
            if let Some(cloud) = cloud {
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&next)?;
                file.write_all(cloud.as_str().as_bytes())?;
                file.sync_all()?;
                std::fs::rename(&next, &path)?;
            } else {
                match std::fs::remove_file(&path) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        return Err(error)
                    }
                    _ => {}
                }
            }
            if let Some(parent) = path.parent() {
                std::fs::File::open(parent)?.sync_all()?;
            }
            tracing::info!(
                target: "nessa_server::workspaces",
                cloud = cloud.map_or("none", Cloud::as_str),
                "the cloud chosen for new thread VMs"
            );
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|_| Failure::Storage)?
        .map_err(|_| Failure::Storage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn nobody_chose_until_a_cloud_is_saved_and_it_survives_a_restart() {
        let place = tempfile::tempdir().unwrap();
        let path = place.path().join("cloud");
        assert_eq!(FileCloudChoice(path.clone()).read().await, Ok(None));
        FileCloudChoice(path.clone())
            .save(Some(Cloud::Agent37))
            .await
            .unwrap();
        assert_eq!(
            FileCloudChoice(path.clone()).read().await,
            Ok(Some(Cloud::Agent37))
        );
        for _ in 0..2 {
            FileCloudChoice(path.clone()).save(None).await.unwrap();
            assert_eq!(FileCloudChoice(path.clone()).read().await, Ok(None));
        }
        std::fs::write(&path, "elsewhere").unwrap();
        assert_eq!(FileCloudChoice(path).read().await, Err(Failure::Storage));
    }
}
