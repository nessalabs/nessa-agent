use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, State};

use super::batch::{Batch, PickerRequestId};
use super::content_type::ContentTypes;
use super::files::{answered_within, ChosenFiles, Kind, OnDisk, Stored, LONGEST_LOOK_WAIT};
use super::picker::{FilePicker, Picked};
use super::readiness::{
    Announce, Gesture, Readied, Readiness, Telling, LONGEST_READY_WAIT, READY_POLL,
};
use super::refusal::{named, FileNotAttached, NotAttached};
use super::tickets::{AttachmentTickets, NoTicket};
use crate::composition::AttachmentDeps;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChosenFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub mime_type: String,
    pub ticket: String,
}

pub(super) fn attachment(
    path: &Path,
    looked: io::Result<OnDisk>,
    mime: String,
    ticket: impl FnOnce() -> Result<String, NoTicket>,
) -> Result<ChosenFile, FileNotAttached> {
    let Some(text) = path.to_str() else {
        return Err(FileNotAttached::path_not_text(path));
    };
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return Err(FileNotAttached::path_names_no_file(text));
    };
    let on_disk = match looked {
        Ok(on_disk) => on_disk,
        Err(error) => return Err(FileNotAttached::size_unreadable(name, &error)),
    };
    if on_disk.kind != Kind::Regular {
        return Err(FileNotAttached::not_a_regular_file(
            name,
            on_disk.kind.described(),
        ));
    }
    if on_disk.stored != Stored::Locally {
        return Err(FileNotAttached::file_not_readable(
            name,
            on_disk.stored.described(),
        ));
    }
    let ticket = match ticket() {
        Ok(ticket) => ticket,
        Err(refused) => return Err(FileNotAttached::ticket_unavailable(name, &refused.detail)),
    };

    Ok(ChosenFile {
        path: text.to_string(),
        name: name.to_string(),
        size: on_disk.size,
        mime_type: mime,
        ticket,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn chosen_attachments(
    picker: &dyn FilePicker,
    files: Arc<dyn ChosenFiles>,
    types: Arc<dyn ContentTypes>,
    tickets: Arc<dyn AttachmentTickets>,
    readiness: Arc<Readiness>,
    announce: &dyn Announce,
    batch: &Batch,
    wait: Duration,
    ready_wait: Duration,
) -> Result<Vec<ChosenFile>, FileNotAttached> {
    let paths = match picker.choose().await {
        Picked::Cancelled => return Ok(Vec::new()),
        Picked::Unavailable(detail) => return Err(FileNotAttached::picker_unavailable(&detail)),
        Picked::Files(paths) => paths,
    };
    announce.began(batch, Gesture::Picked);

    describe_each(
        paths, files, types, tickets, readiness, announce, batch, wait, ready_wait,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn describe_each(
    paths: Vec<PathBuf>,
    files: Arc<dyn ChosenFiles>,
    types: Arc<dyn ContentTypes>,
    tickets: Arc<dyn AttachmentTickets>,
    readiness: Arc<Readiness>,
    announce: &dyn Announce,
    batch: &Batch,
    wait: Duration,
    ready_wait: Duration,
) -> Result<Vec<ChosenFile>, FileNotAttached> {
    let mut attached = Vec::with_capacity(paths.len());
    let spend_by = nessa_timer::clock::os::now() + ready_wait;
    for (index, path) in paths.into_iter().enumerate() {
        #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
        let mut described = describe_one(&path, &files, &types, &tickets, wait).await?;
        if matches!(&described, Err(refused) if refused.reason == NotAttached::FileNotReadable) {
            let waiting = format!("{batch}:{index}");
            announce.readying(&waiting, &named(&path));
            let left = spend_by.saturating_duration_since(nessa_timer::clock::os::now());
            let readied = readiness.make_ready(&path, left, READY_POLL).await;
            announce.settled(&waiting);
            match readied {
                #[cfg(target_os = "macos")]
                Readied::Ready => {
                    described = describe_one(&path, &files, &types, &tickets, wait).await?
                }
                #[cfg(target_os = "macos")]
                Readied::StillComing => {
                    return Err(FileNotAttached::file_not_ready_yet(
                        &named(&path),
                        ready_wait,
                    ))
                }
                Readied::Refused(detail) => {
                    return Err(FileNotAttached::file_not_readable(&named(&path), &detail))
                }
            }
        }
        attached.push(described?);
    }
    Ok(attached)
}

async fn describe_one(
    path: &Path,
    files: &Arc<dyn ChosenFiles>,
    types: &Arc<dyn ContentTypes>,
    tickets: &Arc<dyn AttachmentTickets>,
    wait: Duration,
) -> Result<Result<ChosenFile, FileNotAttached>, FileNotAttached> {
    let files = files.clone();
    let types = types.clone();
    let tickets = tickets.clone();
    let asked = path.to_path_buf();
    answered_within(wait, move || {
        attachment(&asked, files.look(&asked), types.of(&asked), || {
            tickets.mint(&asked)
        })
    })
    .await
    .map_err(|no_answer| FileNotAttached::no_filesystem_answer(&named(path), &no_answer.detail))
}

#[tauri::command]
pub async fn choose_attachment_files(
    window: tauri::WebviewWindow,
    request_id: PickerRequestId,
    app: AppHandle,
    deps: State<'_, AttachmentDeps>,
) -> Result<Vec<ChosenFile>, FileNotAttached> {
    crate::window_policy::require_window_label(&window, crate::window_policy::CONVERSATION_WINDOWS)
        .map_err(|error| FileNotAttached::picker_unavailable(&error))?;
    let picker = deps.picker.clone();
    chosen_attachments(
        &*picker,
        deps.files.clone(),
        deps.types.clone(),
        deps.tickets.clone(),
        deps.readiness.clone(),
        &Telling(&app),
        &Batch::picked(request_id),
        LONGEST_LOOK_WAIT,
        LONGEST_READY_WAIT,
    )
    .await
}

#[cfg(test)]
#[path = "../../tests/unit/attachments_choosing.rs"]
mod tests;
