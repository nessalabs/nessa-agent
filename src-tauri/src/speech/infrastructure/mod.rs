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

use crate::app_link::Role;
use crate::ask::infrastructure::ASK_WINDOW;
use crate::desktop_window::DESKTOP_WINDOW;
use crate::speech::application::{Hearing, SpeechModel};
use crate::speech::domain::{NotFetched, SpeechFiles};

fn speaking_window(role: Role) -> &'static str {
    match role {
        Role::Nessa => DESKTOP_WINDOW,
        Role::Panel => ASK_WINDOW,
    }
}

#[derive(Clone)]
pub struct SpeechDeps {
    pub window: &'static str,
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

pub fn speech(app: &AppHandle, config_root: Option<PathBuf>, role: Role) -> SpeechDeps {
    let files = SpeechFiles::pinned();
    let shelf = shelf::FolderShelf::new(
        config_root.map(|root| root.join("speech-model")),
        files.clone(),
        Box::new(archives),
    );
    let model = Arc::new(SpeechModel::new(
        files,
        Arc::new(shelf),
        Arc::new(commands::WindowTold {
            app: app.clone(),
            window: speaking_window(role),
        }),
    ));
    SpeechDeps {
        window: speaking_window(role),
        hearing: Arc::new(Hearing::new(
            Arc::clone(&model),
            Arc::new(recognizer::TinyAsr),
        )),
        model,
    }
}
