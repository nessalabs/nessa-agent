pub(crate) mod commands;
mod download;
mod recognizer;
mod shelf;
mod wire;

#[cfg(test)]
pub(crate) use shelf::FolderShelf;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::AppHandle;

use crate::speech::application::{Hearing, SpeechModel};
use crate::speech::domain::SpeechFiles;

#[derive(Clone)]
pub struct SpeechDeps {
    pub model: Arc<SpeechModel>,
    pub hearing: Arc<Hearing>,
}

pub fn speech(app: &AppHandle, config_root: Option<PathBuf>) -> SpeechDeps {
    let files = SpeechFiles::pinned();
    let shelf = shelf::FolderShelf::new(
        config_root.map(|root| root.join("speech-model")),
        files.clone(),
    );
    let model = Arc::new(SpeechModel::new(
        files,
        Arc::new(shelf),
        Arc::new(download::HttpsSource),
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
