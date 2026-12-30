use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use nessa_app_package::{read_package_folder, FolderRefusal, InlinePackage};
use tauri::{AppHandle, State, WebviewWindow};

use crate::channel_paths::choose_folder;
use crate::composition::InstalledAppDeps;
use crate::desktop_window::only_desktop;
use crate::installed_apps::{HandedAsset, HandedPackage};

pub type Chosen = Pin<Box<dyn Future<Output = Result<Option<PathBuf>, String>> + Send>>;

pub trait AppFolders: Send + Sync {
    fn choose(&self) -> Chosen;
    fn read(&self, folder: &Path) -> Result<InlinePackage, FolderRefusal>;
}

struct NativeAppFolders(AppHandle);

impl AppFolders for NativeAppFolders {
    fn choose(&self) -> Chosen {
        let app = self.0.clone();
        Box::pin(async move { choose_folder(&app, "Choose the app's folder").await })
    }

    fn read(&self, folder: &Path) -> Result<InlinePackage, FolderRefusal> {
        read_package_folder(folder)
    }
}

pub fn native(app: &AppHandle) -> Arc<dyn AppFolders> {
    Arc::new(NativeAppFolders(app.clone()))
}

#[tauri::command]
pub async fn installed_app_from_folder(
    window: WebviewWindow,
    deps: State<'_, InstalledAppDeps>,
) -> Result<Option<HandedPackage>, String> {
    only_desktop(&window)?;
    from_folder(deps.app_folders.clone()).await
}

async fn from_folder(folders: Arc<dyn AppFolders>) -> Result<Option<HandedPackage>, String> {
    let Some(folder) = folders.choose().await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || folders.read(&folder))
        .await
        .map_err(|error| format!("could not finish: {error}"))?
        .map(|package| Some(handed(package)))
        .map_err(|refusal| refusal.code().to_owned())
}

fn handed(package: InlinePackage) -> HandedPackage {
    HandedPackage {
        manifest: package.manifest_base64,
        assets: package
            .assets
            .into_iter()
            .map(|asset| HandedAsset {
                path: asset.path,
                bytes: asset.bytes_base64,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use nessa_app_package::scaffold_inline_package;

    use super::*;

    struct Fake {
        chosen: Result<Option<PathBuf>, String>,
        answer: Result<InlinePackage, FolderRefusal>,
        read: Mutex<Vec<PathBuf>>,
    }

    impl AppFolders for Fake {
        fn choose(&self) -> Chosen {
            let chosen = self.chosen.clone();
            Box::pin(async move { chosen })
        }

        fn read(&self, folder: &Path) -> Result<InlinePackage, FolderRefusal> {
            self.read.lock().unwrap().push(folder.to_owned());
            self.answer.clone()
        }
    }

    fn run(
        chosen: Result<Option<PathBuf>, String>,
        answer: Result<InlinePackage, FolderRefusal>,
    ) -> (Result<Option<HandedPackage>, String>, Vec<PathBuf>) {
        let fake = Arc::new(Fake {
            chosen,
            answer,
            read: Mutex::default(),
        });
        let outcome = tauri::async_runtime::block_on(from_folder(fake.clone()));
        let read = fake.read.lock().unwrap().clone();
        (outcome, read)
    }

    fn app() -> InlinePackage {
        scaffold_inline_package("notes".into(), "1.0.0".into(), None).unwrap()
    }

    #[test]
    fn spec_plugin_023_the_chosen_folder_is_read_and_handed_over() {
        let folder = PathBuf::from("/apps/notes");
        let (outcome, read) = run(Ok(Some(folder.clone())), Ok(app()));
        assert_eq!(outcome, Ok(Some(handed(app()))));
        assert_eq!(read, [folder]);
    }

    #[test]
    fn spec_plugin_023_nothing_is_read_when_no_folder_was_chosen() {
        assert_eq!(run(Ok(None), Ok(app())), (Ok(None), vec![]));
        let closed = Err("the picker did not open".to_string());
        assert_eq!(
            run(closed, Ok(app())),
            (Err("the picker did not open".into()), vec![])
        );
    }

    #[test]
    fn spec_plugin_023_a_refused_folder_is_answered_by_its_code() {
        let (outcome, _) = run(Ok(Some("/apps/notes".into())), Err(FolderRefusal::NoApp));
        assert_eq!(outcome, Err("app_folder_no_app".into()));
    }
}
