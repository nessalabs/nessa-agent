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
    crate::window_policy::require_window_label(
        &window,
        crate::window_policy::CONVERSATION_WINDOWS,
    )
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
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use crate::attachments::doubles::FakeReadiness;
    use crate::attachments::doubles::{FakeFiles, FakePicker, FakeTickets, FakeTypes};
    #[cfg(target_os = "macos")]
    use crate::attachments::readiness::Readied;
    use crate::attachments::readiness::{Announce, Readiness, Untold};
    use crate::attachments::refusal::NotAttached;
    use crate::attachments::tickets::Redeemed;
    #[cfg(unix)]
    use std::ffi::OsStr;
    use std::io::{Error, ErrorKind};
    #[cfg(unix)]
    use std::os::unix::ffi::OsStrExt;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recording(Mutex<Vec<(String, String)>>);

    impl Recording {
        fn said(&self) -> Vec<(String, String)> {
            self.0.lock().expect("what was said").clone()
        }
        fn push(&self, what: &str, name: &str) {
            self.0
                .lock()
                .expect("what was said")
                .push((what.to_string(), name.to_string()));
        }
    }

    impl Announce for Recording {
        fn began(&self, batch: &Batch, gesture: Gesture) {
            self.push("began", &format!("{batch} {gesture:?}"));
        }
        fn readying(&self, id: &str, name: &str) {
            self.push("readying", &format!("{id} {name}"));
        }
        fn settled(&self, id: &str) {
            self.push("settled", id);
        }
    }

    fn nothing_to_ready() -> Arc<Readiness> {
        Arc::new(Readiness::new(Vec::new()))
    }

    #[cfg(target_os = "macos")]
    fn staged(answer: Readied) -> Arc<Readiness> {
        staged_with(FakeReadiness::answering(answer))
    }
    #[cfg(target_os = "macos")]
    fn staged_with(handler: FakeReadiness) -> Arc<Readiness> {
        Arc::new(Readiness::new(vec![Arc::new(handler)]))
    }
    const PATIENT: Duration = Duration::from_secs(30);

    fn describe(
        path: &Path,
        looked: io::Result<OnDisk>,
        mime: &str,
    ) -> Result<ChosenFile, FileNotAttached> {
        attachment(
            path,
            looked,
            mime.to_string(),
            || Ok("a-ticket".to_string()),
        )
    }

    fn ordinary(size: u64) -> std::io::Result<OnDisk> {
        Ok(OnDisk {
            kind: Kind::Regular,
            size,
            stored: Stored::Locally,
        })
    }

    fn choose(
        picked: Picked,
        files: Arc<FakeFiles>,
        types: &'static str,
        tickets: Arc<FakeTickets>,
    ) -> Result<Vec<ChosenFile>, FileNotAttached> {
        tauri::async_runtime::block_on(chosen_attachments(
            &FakePicker(picked),
            files,
            Arc::new(FakeTypes(types)),
            tickets,
            nothing_to_ready(),
            &Untold,
            &Batch::next(),
            PATIENT,
            Duration::from_millis(50),
        ))
    }

    #[cfg(target_os = "macos")]
    fn readying(
        picked: Picked,
        files: Arc<FakeFiles>,
        types: &'static str,
        tickets: Arc<FakeTickets>,
        handler: FakeReadiness,
    ) -> Result<Vec<ChosenFile>, FileNotAttached> {
        tauri::async_runtime::block_on(chosen_attachments(
            &FakePicker(picked),
            files,
            Arc::new(FakeTypes(types)),
            tickets,
            staged_with(handler),
            &Untold,
            &Batch::next(),
            PATIENT,
            Duration::from_millis(50),
        ))
    }

    fn picking(picked: Picked, files: Arc<FakeFiles>) -> Result<Vec<ChosenFile>, FileNotAttached> {
        choose(
            picked,
            files,
            "text/markdown",
            Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused"))),
        )
    }

    #[cfg(unix)]
    fn unnameable() -> PathBuf {
        PathBuf::from(OsStr::from_bytes(b"/Users/dev/Pictures/\xff\xfe.png"))
    }

    #[test]
    fn an_ordinary_file_is_described_by_everything_the_host_was_able_to_learn() {
        let path: PathBuf = ["/Users/dev/Documents", "notes.md"].iter().collect();

        assert_eq!(
            describe(&path, ordinary(1_024), "text/markdown"),
            Ok(ChosenFile {
                path: path.to_str().expect("an ASCII path is text").to_string(),
                name: "notes.md".to_string(),
                size: 1_024,
                mime_type: "text/markdown".to_string(),
                ticket: "a-ticket".to_string(),
            })
        );
    }

    #[test]
    fn the_platforms_own_type_is_carried_through_unchanged() {
        for answer in ["image/vnd.microsoft.icon", "image/jp2", "image/x-targa"] {
            let described = describe(
                Path::new("/Users/dev/Pictures/icon.ico"),
                ordinary(9),
                answer,
            )
            .expect("an ordinary file is attachable");

            assert_eq!(described.mime_type, answer);
        }
    }

    #[test]
    fn a_platform_with_no_answer_yields_an_empty_type_rather_than_a_guess() {
        let described = describe(
            Path::new("/Users/dev/Pictures/holiday.heic"),
            ordinary(9),
            "",
        )
        .expect("an ordinary file is attachable");

        assert_eq!(described.mime_type, "");
    }

    #[test]
    fn a_unicode_name_is_carried_through_unchanged() {
        let path: PathBuf = ["/Users/dev/Documents", "résumé — 履歴書.pdf"]
            .iter()
            .collect();

        let described =
            describe(&path, ordinary(12), "application/pdf").expect("a unicode name is still text");

        assert_eq!(described.name, "résumé — 履歴書.pdf");
        assert!(
            described.path.ends_with("résumé — 履歴書.pdf"),
            "{described:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_text_is_refused_and_says_which_file_it_was() {
        let refused = describe(&unnameable(), ordinary(7), "image/png")
            .expect_err("bytes are not a path we can name");

        assert_eq!(refused.reason, NotAttached::PathNotText);
        let shown = refused.shown.expect("the person is told which file");
        assert!(shown.contains("Pictures"), "{shown}");
        assert!(shown.ends_with(".png"), "{shown}");
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_text_is_refused_as_that_even_when_its_size_is_unreadable() {
        let refused = describe(
            &unnameable(),
            Err(Error::from(ErrorKind::NotFound)),
            "image/png",
        )
        .expect_err("bytes are not a path we can name");

        assert_eq!(refused.reason, NotAttached::PathNotText);
        assert_eq!(
            refused.detail, None,
            "there is no size failure to report yet"
        );
    }

    #[test]
    fn a_path_with_no_final_component_names_no_file() {
        let refused = describe(Path::new("/"), ordinary(0), "inode/directory")
            .expect_err("a root is not a file");

        assert_eq!(refused.reason, NotAttached::PathNamesNoFile);
        assert_eq!(refused.shown.as_deref(), Some("/"));
    }

    #[test]
    fn a_file_whose_size_cannot_be_read_is_refused_by_name() {
        let path: PathBuf = ["/Users/dev/Documents", "gone.pdf"].iter().collect();

        let refused = describe(&path, Err(Error::from(ErrorKind::NotFound)), "")
            .expect_err("a file that is not there has no size");

        assert_eq!(refused.reason, NotAttached::SizeUnreadable);
        assert_eq!(refused.shown.as_deref(), Some("gone.pdf"));
        assert!(refused.detail.is_some(), "{refused:?}");
    }

    #[test]
    fn a_path_that_is_not_an_ordinary_file_is_refused_on_what_the_stat_said() {
        let path: PathBuf = ["/Users/dev", "a-pipe"].iter().collect();

        let refused = describe(
            &path,
            Ok(OnDisk {
                kind: Kind::Other,
                size: 0,
                stored: Stored::Locally,
            }),
            "",
        )
        .expect_err("a pipe is not an attachment");

        assert_eq!(refused.reason, NotAttached::NotARegularFile);
        assert_eq!(refused.shown.as_deref(), Some("a-pipe"));
        assert!(
            refused
                .detail
                .as_deref()
                .is_some_and(|said| said.contains("pipe")),
            "{refused:?}"
        );
    }

    #[test]
    fn a_directory_is_refused_as_a_directory() {
        let path: PathBuf = ["/Users/dev", "Documents"].iter().collect();

        let refused = describe(
            &path,
            Ok(OnDisk {
                kind: Kind::Directory,
                size: 96,
                stored: Stored::Locally,
            }),
            "inode/directory",
        )
        .expect_err("a directory is not an attachment");

        assert_eq!(refused.reason, NotAttached::NotARegularFile);
        assert!(
            refused
                .detail
                .as_deref()
                .is_some_and(|said| said.contains("directory")),
            "{refused:?}"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_placeholder_is_made_ready_and_then_attached_like_any_other_file() {
        let path: PathBuf = ["/Users/dev/iCloud", "amica-document 2.pdf"]
            .iter()
            .collect();
        let files = Arc::new(FakeFiles::arriving(34_890));

        let attached = readying(
            Picked::Files(vec![path.clone()]),
            files.clone(),
            "application/pdf",
            Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused"))),
            FakeReadiness::answering(Readied::Ready),
        )
        .expect("a placeholder that arrived is an ordinary file");

        assert_eq!(attached.len(), 1);
        assert_eq!(attached[0].name, "amica-document 2.pdf");
        assert_eq!(attached[0].size, 34_890);
        assert_eq!(attached[0].mime_type, "application/pdf");
        assert!(!attached[0].ticket.is_empty());
        assert_eq!(files.asked(), vec![path.clone(), path]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_panel_is_told_before_the_wait_and_again_when_it_ends() {
        for answer in [
            Readied::Ready,
            Readied::StillComing,
            Readied::Refused("not ours".to_string()),
        ] {
            let told = Recording::default();
            let batch = Batch::next();
            let _ = tauri::async_runtime::block_on(chosen_attachments(
                &FakePicker(Picked::Files(vec![PathBuf::from(
                    "/Users/dev/iCloud/amica-document 2.pdf",
                )])),
                Arc::new(FakeFiles::arriving(34_890)),
                Arc::new(FakeTypes("application/pdf")),
                Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused"))),
                staged(answer.clone()),
                &told,
                &batch,
                PATIENT,
                Duration::from_millis(50),
            ));

            assert_eq!(
                told.said(),
                vec![
                    ("began".to_string(), format!("{batch} Picked")),
                    (
                        "readying".to_string(),
                        format!("{batch}:0 amica-document 2.pdf")
                    ),
                    ("settled".to_string(), format!("{batch}:0")),
                ],
                "{answer:?}"
            );
        }
    }

    #[test]
    fn an_ordinary_file_names_its_batch_and_nothing_else() {
        let told = Recording::default();
        let batch = Batch::next();
        let attached = tauri::async_runtime::block_on(chosen_attachments(
            &FakePicker(Picked::Files(vec![PathBuf::from("/Users/dev/notes.md")])),
            Arc::new(FakeFiles::holding(12)),
            Arc::new(FakeTypes("text/markdown")),
            Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused"))),
            nothing_to_ready(),
            &told,
            &batch,
            PATIENT,
            Duration::from_millis(50),
        ))
        .expect("an ordinary file");

        assert_eq!(attached.len(), 1);
        assert_eq!(
            told.said(),
            vec![("began".to_string(), format!("{batch} Picked"))]
        );
    }

    #[test]
    fn a_cancelled_selection_names_no_batch() {
        for picked in [
            Picked::Cancelled,
            Picked::Unavailable("no window server".to_string()),
        ] {
            let told = Recording::default();
            let _ = tauri::async_runtime::block_on(chosen_attachments(
                &FakePicker(picked),
                Arc::new(FakeFiles::holding(12)),
                Arc::new(FakeTypes("text/markdown")),
                Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused"))),
                nothing_to_ready(),
                &told,
                &Batch::next(),
                PATIENT,
                Duration::from_millis(50),
            ));

            assert!(told.said().is_empty(), "{:?}", told.said());
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_ordinary_file_never_asks_anybody_to_make_it_ready() {
        let readiness = FakeReadiness::answering(Readied::Ready);
        let asked = std::sync::Arc::new(readiness);

        let attached = tauri::async_runtime::block_on(chosen_attachments(
            &FakePicker(Picked::Files(vec![PathBuf::from("/Users/dev/notes.md")])),
            Arc::new(FakeFiles::holding(12)),
            Arc::new(FakeTypes("text/markdown")),
            Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused"))),
            Arc::new(Readiness::new(vec![asked.clone()])),
            &Untold,
            &Batch::next(),
            PATIENT,
            Duration::from_millis(50),
        ))
        .expect("an ordinary file");

        assert_eq!(attached.len(), 1);
        assert!(
            asked.asked().is_empty(),
            "the seam was asked about a local file"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_file_still_on_its_way_at_the_deadline_is_refused_as_that() {
        let refused = readying(
            Picked::Files(vec![PathBuf::from("/Users/dev/iCloud/report.pdf")]),
            Arc::new(FakeFiles::dataless(34_890)),
            "application/pdf",
            Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused"))),
            FakeReadiness::answering(Readied::StillComing),
        )
        .expect_err("a file that has not arrived cannot be attached");

        assert_eq!(refused.reason, NotAttached::FileNotReadyYet);
        assert_eq!(refused.shown.as_deref(), Some("report.pdf"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_placeholder_nothing_can_fetch_is_refused_with_what_the_service_said() {
        let refused = readying(
            Picked::Files(vec![PathBuf::from("/Users/dev/Dropbox/report.pdf")]),
            Arc::new(FakeFiles::dataless(34_890)),
            "application/pdf",
            Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused"))),
            FakeReadiness::answering(Readied::Refused("not ours to fetch".to_string())),
        )
        .expect_err("a placeholder nobody can fetch");

        assert_eq!(refused.reason, NotAttached::FileNotReadable);
        assert_eq!(refused.shown.as_deref(), Some("report.pdf"));
        assert_eq!(refused.detail.as_deref(), Some("not ours to fetch"));
    }

    #[test]
    fn a_refused_file_leaves_no_ticket_behind() {
        let mut minted = 0;
        let refused = attachment(
            Path::new("/Users/dev/a-pipe"),
            Ok(OnDisk {
                kind: Kind::Other,
                size: 0,
                stored: Stored::Locally,
            }),
            String::new(),
            || {
                minted += 1;
                Ok("a-ticket".to_string())
            },
        );

        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(minted, 0, "a refused file was never worth a ticket");
    }

    #[test]
    fn a_selection_the_host_cannot_ticket_is_refused_rather_than_handed_over() {
        let path: PathBuf = ["/Users/dev/Pictures", "holiday.heic"].iter().collect();

        let refused = choose(
            Picked::Files(vec![path]),
            Arc::new(FakeFiles::holding(12)),
            "image/heic",
            Arc::new(FakeTickets::unavailable()),
        )
        .expect_err("a file with no ticket could never be read");

        assert_eq!(refused.reason, NotAttached::TicketUnavailable);
        assert_eq!(refused.shown.as_deref(), Some("holiday.heic"));
    }

    #[test]
    fn a_file_that_cannot_be_ticketed_is_refused_as_that() {
        let refused = attachment(
            Path::new("/Users/dev/Documents/notes.md"),
            ordinary(12),
            "text/markdown".to_string(),
            || {
                Err(NoTicket {
                    detail: "no randomness".to_string(),
                })
            },
        )
        .expect_err("a file with no ticket cannot be read later");

        assert_eq!(refused.reason, NotAttached::TicketUnavailable);
        assert_eq!(refused.shown.as_deref(), Some("notes.md"));
        assert_eq!(refused.detail.as_deref(), Some("no randomness"));
    }

    #[test]
    fn cancelling_the_picker_attaches_nothing_and_refuses_nothing() {
        let files = Arc::new(FakeFiles::holding(10));

        assert_eq!(picking(Picked::Cancelled, files.clone()), Ok(Vec::new()));
        assert!(
            files.asked().is_empty(),
            "nothing was chosen, so nothing was looked up"
        );
    }

    #[test]
    fn a_picker_that_never_opened_is_reported_rather_than_read_as_a_cancellation() {
        let files = Arc::new(FakeFiles::holding(10));

        let refused = picking(
            Picked::Unavailable("the file picker did not open".to_string()),
            files.clone(),
        )
        .expect_err("nothing was chosen and nothing was asked");

        assert_eq!(refused.reason, NotAttached::PickerUnavailable);
        assert_eq!(
            refused.detail.as_deref(),
            Some("the file picker did not open")
        );
        assert!(files.asked().is_empty());
    }

    #[test]
    fn chosen_files_are_answered_in_the_order_the_picker_gave_them() {
        let first: PathBuf = ["/Users/dev/Documents", "first.md"].iter().collect();
        let second: PathBuf = ["/Users/dev/Documents", "second.md"].iter().collect();
        let files = Arc::new(FakeFiles::holding(64));

        let attached = picking(
            Picked::Files(vec![first.clone(), second.clone()]),
            files.clone(),
        )
        .expect("both files are attachable");

        assert_eq!(
            attached.iter().map(|file| &file.name).collect::<Vec<_>>(),
            vec!["first.md", "second.md"]
        );
        assert!(attached.iter().all(|file| file.size == 64));
        assert_eq!(files.asked(), vec![first, second]);
    }

    #[test]
    fn every_chosen_file_gets_its_own_ticket_for_its_own_path() {
        let first: PathBuf = ["/Users/dev/Documents", "first.md"].iter().collect();
        let second: PathBuf = ["/Users/dev/Documents", "second.md"].iter().collect();
        let tickets = Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused")));

        let attached = choose(
            Picked::Files(vec![first.clone(), second.clone()]),
            Arc::new(FakeFiles::holding(64)),
            "text/markdown",
            tickets.clone(),
        )
        .expect("both files are attachable");

        assert_eq!(tickets.paths(), vec![first, second]);
        assert!(
            attached.iter().all(|file| !file.ticket.is_empty()),
            "{attached:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_selection_with_one_unnameable_file_is_refused_whole() {
        let usable: PathBuf = ["/Users/dev/Documents", "notes.md"].iter().collect();
        let files = Arc::new(FakeFiles::holding(64));

        let refused = picking(Picked::Files(vec![usable, unnameable()]), files)
            .expect_err("a file that cannot be named refuses the selection");

        assert_eq!(refused.reason, NotAttached::PathNotText);
    }

    #[test]
    fn a_chosen_file_the_filesystem_refuses_is_reported_as_that() {
        let path: PathBuf = ["/Users/dev/Documents", "locked.pdf"].iter().collect();
        let files = Arc::new(FakeFiles::refusing(ErrorKind::PermissionDenied));

        let refused = picking(Picked::Files(vec![path.clone()]), files.clone())
            .expect_err("a file that cannot be read cannot be attached");

        assert_eq!(refused.reason, NotAttached::SizeUnreadable);
        assert_eq!(refused.shown.as_deref(), Some("locked.pdf"));
        assert_eq!(files.asked(), vec![path]);
    }

    #[test]
    fn a_filesystem_that_never_answers_refuses_the_selection_at_the_deadline() {
        let path: PathBuf = ["/Volumes/gone", "holiday.heic"].iter().collect();

        let refused = tauri::async_runtime::block_on(chosen_attachments(
            &FakePicker(Picked::Files(vec![path])),
            Arc::new(FakeFiles::stalling(Duration::from_secs(30))),
            Arc::new(FakeTypes("image/heic")),
            Arc::new(FakeTickets::refusing(Redeemed::Unknown)),
            nothing_to_ready(),
            &Untold,
            &Batch::next(),
            Duration::from_millis(50),
            Duration::from_millis(50),
        ))
        .expect_err("a mount that is not answering has nothing to attach");

        assert_eq!(refused.reason, NotAttached::FilesystemStalled);
        assert_eq!(refused.shown.as_deref(), Some("holiday.heic"));
        assert!(
            refused
                .detail
                .as_deref()
                .is_some_and(|said| said.contains("50 ms")),
            "{refused:?}"
        );
    }

    #[test]
    fn a_picker_that_answered_with_nothing_attaches_nothing() {
        let files = Arc::new(FakeFiles::holding(10));

        assert_eq!(picking(Picked::Files(Vec::new()), files), Ok(Vec::new()));
    }

    #[test]
    fn a_chosen_file_crosses_the_seam_with_the_names_the_panel_reads() {
        let chosen = ChosenFile {
            path: "/Users/dev/Pictures/holiday.heic".to_string(),
            name: "holiday.heic".to_string(),
            size: 12,
            mime_type: "image/heic".to_string(),
            ticket: "a-ticket".to_string(),
        };

        assert_eq!(
            serde_json::to_string(&chosen).expect("a chosen file serializes"),
            r#"{"path":"/Users/dev/Pictures/holiday.heic","name":"holiday.heic","size":12,"mimeType":"image/heic","ticket":"a-ticket"}"#
        );
    }
}
