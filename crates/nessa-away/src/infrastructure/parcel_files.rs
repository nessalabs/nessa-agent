use crate::{application::ParcelFiles, domain::AwayError};
use async_trait::async_trait;
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    path::Path,
};

pub struct DiskParcels;

async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T, AwayError> {
    nessa_telemetry::blocking(work)
        .await
        .map_err(|error| AwayError::Record(error.to_string()))?
        .map_err(|error| AwayError::Record(error.to_string()))
}

#[async_trait]
impl ParcelFiles for DiskParcels {
    async fn empty(&self, folder: &Path) -> Result<(), AwayError> {
        let folder = folder.to_owned();
        aside(move || {
            match fs::remove_dir_all(&folder) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
                _ => {}
            }
            fs::create_dir_all(&folder)
        })
        .await
    }

    async fn size(&self, file: &Path) -> Result<u64, AwayError> {
        let file = file.to_owned();
        aside(move || Ok(fs::metadata(file)?.len())).await
    }

    async fn read(&self, file: &Path, from: u64, most: u64) -> Result<Vec<u8>, AwayError> {
        let file = file.to_owned();
        aside(move || {
            let mut file = File::open(file)?;
            file.seek(SeekFrom::Start(from))?;
            let mut bytes = Vec::new();
            file.take(most).read_to_end(&mut bytes)?;
            Ok(bytes)
        })
        .await
    }

    async fn write(&self, file: &Path, bytes: Vec<u8>) -> Result<(), AwayError> {
        let file = file.to_owned();
        aside(move || fs::write(file, bytes)).await
    }

    async fn append(&self, file: &Path, bytes: Vec<u8>) -> Result<(), AwayError> {
        let file = file.to_owned();
        aside(move || {
            let mut file = File::options().create(true).append(true).open(file)?;
            file.write_all(&bytes)
        })
        .await
    }
}
