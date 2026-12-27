use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use tauri::async_runtime::channel;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    Files(Vec<PathBuf>),
    Cancelled,
    Unavailable(String),
}

pub trait FilePicker: Send + Sync {
    fn choose(&self) -> Pin<Box<dyn Future<Output = Picked> + Send>>;
}

struct NativePicker(AppHandle);

impl FilePicker for NativePicker {
    fn choose(&self) -> Pin<Box<dyn Future<Output = Picked> + Send>> {
        let app = self.0.clone();
        Box::pin(async move {
            let (answered, mut answer) = channel(1);
            app.dialog().file().pick_files(move |chosen| {
                let _ = answered.try_send(chosen);
            });

            let Some(chosen) = answer.recv().await else {
                return Picked::Unavailable("the file picker did not open".to_string());
            };
            let Some(chosen) = chosen else {
                return Picked::Cancelled;
            };

            let mut paths = Vec::with_capacity(chosen.len());
            for file in chosen {
                match file.into_path() {
                    Ok(path) => paths.push(path),
                    Err(error) => {
                        return Picked::Unavailable(format!(
                            "the file picker answered with something that is not a file on this \
                             machine: {error}"
                        ))
                    }
                }
            }
            Picked::Files(paths)
        })
    }
}

pub fn file_picker(app: &AppHandle) -> Arc<dyn FilePicker> {
    Arc::new(NativePicker(app.clone()))
}
