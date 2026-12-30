use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::async_runtime::channel;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::attachments::{answered_within, ChosenFiles, Kind};
use crate::desktop_window::DESKTOP_WINDOW;
use crate::host::{PATHS_DRAGGING, PATHS_DROPPED, PATHS_DROP_BEGAN};

fn texts(chosen: Vec<FilePath>) -> Result<Vec<String>, String> {
    chosen
        .into_iter()
        .map(|file| {
            let path: PathBuf = file
                .into_path()
                .map_err(|error| format!("the picker answered with no path: {error}"))?;
            path.into_os_string()
                .into_string()
                .map_err(|_| "the picker answered with a path that is not text".to_string())
        })
        .collect()
}

async fn answered<T: Send + 'static>(
    ask: impl FnOnce(Box<dyn FnOnce(Option<T>) + Send>),
) -> Result<Option<T>, String> {
    let (answer, mut answers) = channel(1);
    ask(Box::new(move |chosen| {
        let _ = answer.try_send(chosen);
    }));
    answers
        .recv()
        .await
        .ok_or_else(|| "the picker did not open".to_string())
}

pub(crate) async fn choose_folder(app: &AppHandle, title: &str) -> Result<Option<PathBuf>, String> {
    answered(|done| app.dialog().file().set_title(title).pick_folder(done))
        .await?
        .map(FilePath::into_path)
        .transpose()
        .map_err(|error| format!("the picker answered with no path: {error}"))
}

#[tauri::command]
pub async fn choose_channel_resources(
    window: tauri::WebviewWindow,
    app: AppHandle,
    folders: bool,
) -> Result<Vec<String>, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::DESKTOP_ONLY)?;
    let chosen = answered(|done| {
        let dialog = app.dialog().file().set_title("Attach to the channel");
        if folders {
            dialog.pick_folders(done)
        } else {
            dialog.pick_files(done)
        }
    })
    .await?;
    texts(chosen.unwrap_or_default())
}

#[tauri::command]
pub async fn choose_agent_program(
    window: tauri::WebviewWindow,
    app: AppHandle,
) -> Result<Option<String>, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::DESKTOP_ONLY)?;
    let chosen = answered(|done| {
        app.dialog()
            .file()
            .set_title("Choose the agent's program")
            .pick_file(done)
    })
    .await?;
    Ok(match chosen {
        Some(file) => texts(vec![file])?.pop(),
        None => None,
    })
}

#[tauri::command]
pub fn home_folder(window: tauri::WebviewWindow, app: AppHandle) -> Result<Option<String>, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::DESKTOP_ONLY)?;
    Ok(app
        .path()
        .home_dir()
        .ok()
        .and_then(|home| home.into_os_string().into_string().ok()))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DroppedPath {
    pub path: String,
    pub kind: DroppedKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DroppedKind {
    File,
    Folder,
}

const KIND_WAIT: Duration = Duration::from_secs(2);

const PRODUCT_PROTOCOL: &str = include_str!("../../protocol/product/meta.json");

fn most_dropped() -> usize {
    static MOST: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| {
        let rules: serde_json::Value =
            serde_json::from_str(PRODUCT_PROTOCOL).expect("bundled product protocol must parse");
        rules["schema"]["x-channelRules"]["maxResources"]
            .as_u64()
            .and_then(|most| usize::try_from(most).ok())
            .expect("product protocol must say schema.x-channelRules.maxResources")
    });
    *MOST
}

fn dragging_after(event: &DragDropEvent) -> Option<bool> {
    match event {
        DragDropEvent::Enter { paths, .. } => Some(!paths.is_empty()),
        DragDropEvent::Leave | DragDropEvent::Drop { .. } => Some(false),
        _ => None,
    }
}

async fn described(
    paths: Vec<PathBuf>,
    files: Arc<dyn ChosenFiles>,
    wait: Duration,
) -> Vec<DroppedPath> {
    let looks: Vec<_> = paths
        .into_iter()
        .filter_map(|path| {
            let text = path.to_str()?.to_owned();
            let files = files.clone();
            let look = answered_within(wait, move || files.look(&path));
            Some((text, tauri::async_runtime::spawn(look)))
        })
        .collect();
    let mut described = Vec::with_capacity(looks.len());
    for (path, look) in looks {
        let kind = match look.await {
            Ok(Ok(Ok(found))) if found.kind == Kind::Directory => DroppedKind::Folder,
            Ok(Ok(Ok(_))) => DroppedKind::File,
            Ok(Ok(Err(_))) => continue,
            Ok(Err(_)) | Err(_) => DroppedKind::File,
        };
        described.push(DroppedPath { path, kind });
    }
    described
}

fn next_drop() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("d{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

fn within_bound(mut paths: Vec<PathBuf>) -> (Vec<PathBuf>, usize) {
    let most = most_dropped();
    let unread = paths.len().saturating_sub(most);
    paths.truncate(most);
    (paths, unread)
}

pub fn dropped_on_desktop(app: &AppHandle, event: &DragDropEvent) {
    if let Some(over) = dragging_after(event) {
        let _ = app.emit_to(
            DESKTOP_WINDOW,
            PATHS_DRAGGING,
            serde_json::json!({ "dragging": over }),
        );
    }
    let DragDropEvent::Drop { paths, .. } = event else {
        return;
    };
    if paths.is_empty() {
        return;
    }
    let Some(files) = app
        .try_state::<crate::composition::AttachmentDeps>()
        .map(|deps| deps.files.clone())
    else {
        return;
    };
    let drop = next_drop();
    let _ = app.emit_to(
        DESKTOP_WINDOW,
        PATHS_DROP_BEGAN,
        serde_json::json!({ "drop": drop }),
    );
    let app = app.clone();
    let paths = paths.clone();
    tauri::async_runtime::spawn(async move {
        let (looked, unread) = within_bound(paths);
        let paths = described(looked, files, KIND_WAIT).await;
        let _ = app.emit_to(
            DESKTOP_WINDOW,
            PATHS_DROPPED,
            serde_json::json!({ "drop": drop, "paths": paths, "unread": unread }),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attachments::{DirectoryEntries, OnDisk, Stored};
    use std::path::Path;
    use tauri::PhysicalPosition;

    fn entering(paths: &[&Path]) -> DragDropEvent {
        DragDropEvent::Enter {
            paths: paths.iter().map(|path| path.to_path_buf()).collect(),
            position: PhysicalPosition::new(0.0, 0.0),
        }
    }

    #[test]
    fn only_a_drag_of_paths_is_over_the_window() {
        assert_eq!(dragging_after(&entering(&[Path::new("/a")])), Some(true));
        assert_eq!(dragging_after(&entering(&[])), Some(false));
        assert_eq!(dragging_after(&DragDropEvent::Leave), Some(false));
        let drop = DragDropEvent::Drop {
            paths: vec![PathBuf::from("/a")],
            position: PhysicalPosition::new(0.0, 0.0),
        };
        assert_eq!(dragging_after(&drop), Some(false));
        let over = DragDropEvent::Over {
            position: PhysicalPosition::new(0.0, 0.0),
        };
        assert_eq!(dragging_after(&over), None);
    }

    struct Answers(Vec<(&'static str, Answer)>);

    #[derive(Clone, Copy)]
    enum Answer {
        Folder,
        File,
        Gone,
        Stalled,
    }

    impl ChosenFiles for Answers {
        fn look(&self, path: &Path) -> std::io::Result<OnDisk> {
            let answer = self
                .0
                .iter()
                .find(|(named, _)| Path::new(named) == path)
                .map(|(_, answer)| *answer)
                .expect("a path the test named");
            let on_disk = |kind| OnDisk {
                kind,
                size: 0,
                stored: Stored::Locally,
            };
            match answer {
                Answer::Folder => Ok(on_disk(Kind::Directory)),
                Answer::File => Ok(on_disk(Kind::Regular)),
                Answer::Gone => Err(std::io::ErrorKind::NotFound.into()),
                Answer::Stalled => {
                    std::thread::sleep(Duration::from_secs(5));
                    Ok(on_disk(Kind::Directory))
                }
            }
        }

        fn entries(&self, _: &Path, _: usize) -> std::io::Result<DirectoryEntries> {
            unreachable!("a drop on the desktop window never walks a folder")
        }

        fn bytes(&self, _: &Path, _: u64) -> std::io::Result<Vec<u8>> {
            unreachable!("a drop on the desktop window never reads a file")
        }
    }

    #[test]
    fn dropped_paths_say_file_or_folder_in_order_and_leave_out_what_is_gone() {
        let files = Arc::new(Answers(vec![
            ("/work/brief.md", Answer::File),
            ("/work/gone", Answer::Gone),
            ("/work/docs", Answer::Folder),
        ]));
        let said = tauri::async_runtime::block_on(described(
            vec![
                "/work/brief.md".into(),
                "/work/gone".into(),
                "/work/docs".into(),
            ],
            files,
            Duration::from_secs(5),
        ));
        assert_eq!(
            said,
            vec![
                DroppedPath {
                    path: "/work/brief.md".to_owned(),
                    kind: DroppedKind::File,
                },
                DroppedPath {
                    path: "/work/docs".to_owned(),
                    kind: DroppedKind::Folder,
                },
            ]
        );
        let shape = serde_json::to_value(&said[1]).unwrap();
        assert_eq!(shape["kind"], "folder");
    }

    #[test]
    fn a_drop_looks_at_no_more_paths_than_a_channel_holds() {
        let most = most_dropped();
        assert!(most > 0);
        let many: Vec<PathBuf> = (0..most + 5)
            .map(|n| PathBuf::from(format!("/p/{n}")))
            .collect();
        let (looked, unread) = within_bound(many);
        assert_eq!(looked.len(), most);
        assert_eq!(looked[0], PathBuf::from("/p/0"));
        assert_eq!(unread, 5);
        assert_eq!(within_bound(vec!["/a".into()]), (vec!["/a".into()], 0));
    }

    #[test]
    fn stalled_paths_hold_the_drop_for_one_wait_and_count_as_files() {
        let files = Arc::new(Answers(vec![
            ("/share/a", Answer::Stalled),
            ("/share/b", Answer::Stalled),
            ("/share/c", Answer::Stalled),
            ("/work/docs", Answer::Folder),
        ]));
        let started = std::time::Instant::now();
        let said = tauri::async_runtime::block_on(described(
            vec![
                "/share/a".into(),
                "/share/b".into(),
                "/share/c".into(),
                "/work/docs".into(),
            ],
            files,
            Duration::from_millis(200),
        ));
        assert!(
            started.elapsed() < Duration::from_millis(550),
            "the drop waited {:?}",
            started.elapsed()
        );
        let kinds: Vec<_> = said.iter().map(|each| each.kind).collect();
        assert_eq!(
            kinds,
            vec![
                DroppedKind::File,
                DroppedKind::File,
                DroppedKind::File,
                DroppedKind::Folder,
            ]
        );
    }
}
