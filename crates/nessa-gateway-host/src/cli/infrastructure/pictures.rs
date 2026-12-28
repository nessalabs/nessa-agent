use std::{io::Write, path::PathBuf};

use crate::cli::application::PictureFiles;

pub struct TemporaryPictures;

impl PictureFiles for TemporaryPictures {
    fn save(&self, ending: &str, picture: &[u8]) -> Result<PathBuf, String> {
        let not_saved = |error: std::io::Error| format!("The picture was not saved: {error}");
        let mut file = tempfile::Builder::new()
            .prefix("nessa-picture-")
            .suffix(ending)
            .tempfile()
            .map_err(not_saved)?;
        file.write_all(picture).map_err(not_saved)?;
        let (_, path) = file.keep().map_err(|kept| not_saved(kept.error))?;
        Ok(path)
    }
}
