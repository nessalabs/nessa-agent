pub(crate) mod commands;
mod recognizer;
mod shelf;
mod wire;

#[cfg(test)]
pub(crate) use shelf::FolderShelf;

use std::path::PathBuf;
use std::sync::Arc;

use nessa_https_archives::application::ArchiveSource;
use nessa_https_archives::infrastructure::HttpsArchives;
use tauri::AppHandle;

use crate::speech::application::{Hearing, SpeechModel};
use crate::speech::domain::{NotFetched, SpeechFiles};

#[derive(Clone)]
pub struct SpeechDeps {
    pub model: Arc<SpeechModel>,
    pub hearing: Arc<Hearing>,
}

fn archives() -> Result<Arc<dyn ArchiveSource>, NotFetched> {
    let archives = HttpsArchives::new().map_err(|error| {
        eprintln!("[nessa] the speech model was not fetched: {error}");
        NotFetched::Unreachable
    })?;
    Ok(Arc::new(archives))
}

pub fn speech(app: &AppHandle, config_root: Option<PathBuf>) -> SpeechDeps {
    let files = SpeechFiles::pinned();
    let shelf = shelf::FolderShelf::new(
        config_root.map(|root| root.join("speech-model")),
        files.clone(),
        Box::new(archives),
    );
    let model = Arc::new(SpeechModel::new(
        files,
        Arc::new(shelf),
        Arc::new(commands::WindowTold(app.clone())),
    ));
    SpeechDeps {
        hearing: Arc::new(Hearing::new(
            Arc::clone(&model),
            Arc::new(recognizer::TinyAsr),
        )),
        model,
    }
}
