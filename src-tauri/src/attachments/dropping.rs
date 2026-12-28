use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager};

use super::batch::Batch;
use super::choosing::{describe_each, ChosenFile};
use super::content_type::ContentTypes;
use super::dragged::{DragBoard, DraggedContent, DraggedText};
use super::files::{answered_within, ChosenFiles, DirectoryEntries, Kind, NoAnswer};
use super::readiness::{Announce, Gesture, Readiness, Telling, LONGEST_READY_WAIT};
use super::refusal::{named, FileNotAttached};
use super::tickets::AttachmentTickets;
use crate::composition::AttachmentDeps;

pub(super) const MOST_FOLDER_FILES: usize = 10;

pub(super) const MOST_FOLDER_ENTRIES: usize = 1_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dropped {
    pub batch: Batch,
    pub files: Vec<ChosenFile>,
    pub text: DraggedText,
    pub refused: Option<FileNotAttached>,
}

impl Dropped {
    fn carrying(batch: &Batch, text: DraggedText) -> Self {
        Self {
            batch: batch.clone(),
            files: Vec::new(),
            text,
            refused: None,
        }
    }
    fn attaching(batch: &Batch, files: Vec<ChosenFile>) -> Self {
        Self {
            batch: batch.clone(),
            files,
            text: DraggedText::default(),
            refused: None,
        }
    }
    fn refusing(batch: &Batch, refused: FileNotAttached) -> Self {
        Self {
            batch: batch.clone(),
            files: Vec::new(),
            text: DraggedText::default(),
            refused: Some(refused),
        }
    }
}

pub(super) fn expand(
    paths: Vec<PathBuf>,
    files: &dyn ChosenFiles,
) -> Result<Vec<PathBuf>, FileNotAttached> {
    let mut found = Vec::new();
    let mut examined = 0_usize;
    let mut walked = false;
    let mut from_folders = 0_usize;
    let mut queue: Vec<(PathBuf, bool)> = paths.into_iter().map(|path| (path, false)).collect();
    queue.reverse();
    while let Some((path, inside)) = queue.pop() {
        examined += 1;
        if examined > MOST_FOLDER_ENTRIES {
            return Err(FileNotAttached::folder_too_large(&named(&path)));
        }
        let directory = matches!(files.look(&path), Ok(on_disk) if on_disk.kind == Kind::Directory);
        if !directory {
            if inside {
                from_folders += 1;
                if from_folders > MOST_FOLDER_FILES {
                    return Err(FileNotAttached::folder_too_large(&named(&path)));
                }
            }
            found.push(path);
            continue;
        }
        walked = true;
        let mut held = match files.entries(
            &path,
            MOST_FOLDER_ENTRIES.saturating_sub(examined + queue.len()),
        ) {
            Ok(DirectoryEntries::Within(held)) => held,
            Ok(DirectoryEntries::TooMany) => {
                return Err(FileNotAttached::folder_too_large(&named(&path)));
            }
            Err(error) => return Err(FileNotAttached::folder_unreadable(&named(&path), &error)),
        };
        held.reverse();
        queue.extend(held.into_iter().map(|path| (path, true)));
    }
    if walked && found.is_empty() {
        return Err(FileNotAttached::folder_empty());
    }
    Ok(found)
}

pub(super) struct Describing {
    pub files: Arc<dyn ChosenFiles>,
    pub types: Arc<dyn ContentTypes>,
    pub tickets: Arc<dyn AttachmentTickets>,
    pub readiness: Arc<Readiness>,
    pub wait: Duration,
    pub ready_wait: Duration,
}

pub(super) async fn dropped(
    paths: Vec<PathBuf>,
    with: Describing,
    dragged: &dyn DraggedContent,
    announce: &dyn Announce,
    batch: &Batch,
) -> Dropped {
    let Describing {
        files,
        types,
        tickets,
        readiness,
        wait,
        ready_wait,
    } = with;
    if paths.is_empty() {
        return Dropped::carrying(batch, dragged.entered());
    }
    let expanded = {
        let files = files.clone();
        let walking = paths.clone();
        answered_within(wait, move || expand(walking, files.as_ref())).await
    };
    let expanded = match expanded {
        Ok(Ok(expanded)) => expanded,
        Ok(Err(refused)) => return Dropped::refusing(batch, refused),
        Err(NoAnswer { detail }) => {
            let first = paths.first().map(PathBuf::as_path).unwrap_or(Path::new(""));
            return Dropped::refusing(
                batch,
                FileNotAttached::no_filesystem_answer(&named(first), &detail),
            );
        }
    };
    match describe_each(
        expanded, files, types, tickets, readiness, announce, batch, wait, ready_wait,
    )
    .await
    {
        Ok(files) => Dropped::attaching(batch, files),
        Err(refused) => Dropped::refusing(batch, refused),
    }
}

pub(super) const DROPPED_EVENT: &str = "nessa://attachment-dropped";

pub(super) const DRAGGING_EVENT: &str = "nessa://attachment-dragging";

pub(super) fn board_after(event: &DragDropEvent, board: &DragBoard) {
    match event {
        DragDropEvent::Enter { .. } => board.entering(),
        DragDropEvent::Leave => board.left(),
        _ => {}
    }
}

pub(super) fn attach_begun_by(event: &DragDropEvent) -> Option<Gesture> {
    match event {
        DragDropEvent::Drop { paths, .. } if !paths.is_empty() => Some(Gesture::Dropped),
        _ => None,
    }
}

pub fn dropped_on_panel(app: &AppHandle, event: &DragDropEvent) {
    let Some(deps) = app
        .try_state::<AttachmentDeps>()
        .map(|state| state.inner().clone())
    else {
        return;
    };
    let over = |dragging: bool| {
        let _ = app.emit_to(
            crate::panel::MAIN_WINDOW,
            DRAGGING_EVENT,
            serde_json::json!({ "dragging": dragging }),
        );
    };
    board_after(event, deps.dragging.as_ref());
    match event {
        DragDropEvent::Enter { .. } => over(true),
        DragDropEvent::Leave => over(false),
        DragDropEvent::Drop { paths, .. } => {
            let batch = Batch::next();
            if let Some(gesture) = attach_begun_by(event) {
                Telling(app).began(&batch, gesture);
            }
            over(false);
            let app = app.clone();
            let paths = paths.clone();
            tauri::async_runtime::spawn(async move {
                let answer = dropped(
                    paths,
                    Describing {
                        files: deps.files.clone(),
                        types: deps.types.clone(),
                        tickets: deps.tickets.clone(),
                        readiness: deps.readiness.clone(),
                        wait: super::files::LONGEST_LOOK_WAIT,
                        ready_wait: LONGEST_READY_WAIT,
                    },
                    deps.dragging.as_ref(),
                    &Telling(&app),
                    &batch,
                )
                .await;
                if answer.files.is_empty() && answer.refused.is_none() && answer.text.is_empty() {
                    return;
                }
                let _ = app.emit_to(crate::panel::MAIN_WINDOW, DROPPED_EVENT, answer);
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attachments::doubles::{FakeFiles, FakeTickets, FakeTypes};
    use crate::attachments::readiness::{Readiness, Untold};

    fn nothing_to_ready() -> Arc<Readiness> {
        Arc::new(Readiness::new(Vec::new()))
    }

    fn describing(files: Arc<FakeFiles>, wait: Duration) -> Describing {
        Describing {
            files,
            types: Arc::new(FakeTypes("text/plain")),
            tickets: Arc::new(FakeTickets::for_path("a-ticket", Path::new("/unused"))),
            readiness: nothing_to_ready(),
            wait,
            ready_wait: Duration::from_millis(50),
        }
    }
    use crate::attachments::refusal::NotAttached;
    use std::io::ErrorKind;

    const PATIENT: Duration = Duration::from_secs(30);

    struct Carrying(DraggedText);
    impl DraggedContent for Carrying {
        fn entered(&self) -> DraggedText {
            self.0.clone()
        }
    }
    impl Carrying {
        fn nothing() -> Self {
            Self(DraggedText::default())
        }
    }

    fn paths(of: &[&str]) -> Vec<PathBuf> {
        of.iter().map(PathBuf::from).collect()
    }

    fn entering() -> DragDropEvent {
        DragDropEvent::Enter {
            paths: Vec::new(),
            position: tauri::PhysicalPosition::new(0.0, 0.0),
        }
    }
    fn dropping(of: &[&str]) -> DragDropEvent {
        DragDropEvent::Drop {
            paths: paths(of),
            position: tauri::PhysicalPosition::new(0.0, 0.0),
        }
    }

    fn drop_of(of: &[&str], files: Arc<FakeFiles>, dragged: &dyn DraggedContent) -> Dropped {
        named_drop_of(&Batch::next(), of, files, dragged)
    }

    fn named_drop_of(
        batch: &Batch,
        of: &[&str],
        files: Arc<FakeFiles>,
        dragged: &dyn DraggedContent,
    ) -> Dropped {
        tauri::async_runtime::block_on(dropped(
            paths(of),
            describing(files, PATIENT),
            dragged,
            &Untold,
            batch,
        ))
    }

    #[test]
    fn every_answer_a_drop_gives_names_the_drop_it_is() {
        let huge: Vec<String> = (0..=MOST_FOLDER_FILES)
            .map(|n| format!("/Users/dev/many/{n}.md"))
            .collect();
        let huge: Vec<&str> = huge.iter().map(String::as_str).collect();

        let batch = Batch::next();
        let answers = [
            (
                "files",
                named_drop_of(
                    &batch,
                    &["/Users/dev/a.swift"],
                    Arc::new(FakeFiles::holding(64)),
                    &Carrying::nothing(),
                ),
            ),
            (
                "text",
                named_drop_of(
                    &batch,
                    &[],
                    Arc::new(FakeFiles::holding(64)),
                    &Carrying(DraggedText {
                        plain: "some prose".to_string(),
                        ..DraggedText::default()
                    }),
                ),
            ),
            (
                "folder",
                named_drop_of(
                    &batch,
                    &["/Users/dev/many"],
                    Arc::new(FakeFiles::holding(8).tree(
                        &[("/Users/dev/many", &huge)],
                        &[("/Users/dev/many", Kind::Directory)],
                    )),
                    &Carrying::nothing(),
                ),
            ),
            (
                "stalled",
                tauri::async_runtime::block_on(dropped(
                    paths(&["/Users/dev/a.swift"]),
                    describing(
                        Arc::new(FakeFiles::stalling(Duration::from_secs(30))),
                        Duration::from_millis(20),
                    ),
                    &Carrying::nothing(),
                    &Untold,
                    &batch,
                )),
            ),
            (
                "described",
                named_drop_of(
                    &batch,
                    &["/Users/dev/gone.md"],
                    Arc::new(FakeFiles::refusing(ErrorKind::NotFound)),
                    &Carrying::nothing(),
                ),
            ),
        ];

        for (which, answer) in answers {
            assert_eq!(answer.batch, batch, "{which}: {answer:?}");
        }
    }

    #[test]
    fn dropped_files_are_described_exactly_as_chosen_ones_are() {
        let dropped = drop_of(
            &["/Users/dev/a.swift", "/Users/dev/b.pdf"],
            Arc::new(FakeFiles::holding(64)),
            &Carrying::nothing(),
        );

        assert_eq!(dropped.refused, None);
        assert_eq!(
            dropped
                .files
                .iter()
                .map(|file| file.name.as_str())
                .collect::<Vec<_>>(),
            ["a.swift", "b.pdf"]
        );
        assert!(dropped.files.iter().all(|file| !file.ticket.is_empty()));
        assert!(dropped.files.iter().all(|file| file.size == 64));
        assert!(dropped
            .files
            .iter()
            .all(|file| file.mime_type == "text/plain"));
    }

    #[test]
    fn a_drag_with_no_paths_answers_with_what_it_carried() {
        let carried = DraggedText {
            plain: "some prose".to_string(),
            uri_list: "https://example.com/a.png".to_string(),
            html: "<img src=\"https://example.com/a.png\">".to_string(),
        };

        let dropped = drop_of(
            &[],
            Arc::new(FakeFiles::holding(1)),
            &Carrying(carried.clone()),
        );

        assert_eq!(dropped.text, carried);
        assert!(dropped.files.is_empty());
        assert_eq!(dropped.refused, None);
    }

    #[test]
    fn a_dropped_folder_contributes_the_files_inside_it() {
        let files = Arc::new(FakeFiles::holding(8).tree(
            &[
                (
                    "/Users/dev/notes",
                    &["/Users/dev/notes/a.md", "/Users/dev/notes/deep"],
                ),
                ("/Users/dev/notes/deep", &["/Users/dev/notes/deep/b.md"]),
            ],
            &[
                ("/Users/dev/notes", Kind::Directory),
                ("/Users/dev/notes/deep", Kind::Directory),
            ],
        ));

        let dropped = drop_of(&["/Users/dev/notes"], files, &Carrying::nothing());

        assert_eq!(dropped.refused, None);
        assert_eq!(
            dropped
                .files
                .iter()
                .map(|file| file.path.as_str())
                .collect::<Vec<_>>(),
            ["/Users/dev/notes/a.md", "/Users/dev/notes/deep/b.md"]
        );
    }

    #[test]
    fn an_empty_folder_is_refused_as_empty() {
        let files = Arc::new(FakeFiles::holding(8).tree(
            &[("/Users/dev/empty", &[])],
            &[("/Users/dev/empty", Kind::Directory)],
        ));

        let dropped = drop_of(&["/Users/dev/empty"], files, &Carrying::nothing());

        assert_eq!(
            dropped.refused.map(|refused| refused.reason),
            Some(NotAttached::FolderEmpty)
        );
    }

    #[test]
    fn a_folder_with_more_files_than_a_draft_holds_is_refused_whole() {
        let held: Vec<String> = (0..=MOST_FOLDER_FILES)
            .map(|n| format!("/Users/dev/many/{n}.md"))
            .collect();
        let held: Vec<&str> = held.iter().map(String::as_str).collect();
        let files = Arc::new(FakeFiles::holding(8).tree(
            &[("/Users/dev/many", &held)],
            &[("/Users/dev/many", Kind::Directory)],
        ));

        let dropped = drop_of(&["/Users/dev/many"], files, &Carrying::nothing());

        assert_eq!(
            dropped.refused.map(|refused| refused.reason),
            Some(NotAttached::FolderTooLarge)
        );
    }

    #[test]
    fn a_deep_tree_of_empty_folders_stops_at_the_entry_bound() {
        let names: Vec<String> = (0..MOST_FOLDER_ENTRIES + 10)
            .map(|n| format!("/Users/dev/wide/{n}"))
            .collect();
        let inside: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut kinds: Vec<(&str, Kind)> = vec![("/Users/dev/wide", Kind::Directory)];
        kinds.extend(inside.iter().map(|at| (*at, Kind::Directory)));
        let mut tree: Vec<(&str, &[&str])> = vec![("/Users/dev/wide", inside.as_slice())];
        tree.extend(inside.iter().map(|at| (*at, [].as_slice())));
        let files = Arc::new(FakeFiles::holding(8).tree(&tree, &kinds));

        let dropped = drop_of(&["/Users/dev/wide"], files, &Carrying::nothing());

        assert_eq!(
            dropped.refused.map(|refused| refused.reason),
            Some(NotAttached::FolderTooLarge)
        );
    }

    #[test]
    fn queued_sibling_directories_reserve_the_remaining_budget() {
        let names: Vec<String> = (0..MOST_FOLDER_ENTRIES - 2)
            .map(|n| format!("/synthetic/root/{n:04}"))
            .collect();
        let inside: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut kinds = vec![("/synthetic/root", Kind::Directory)];
        kinds.extend(inside.iter().map(|at| (*at, Kind::Directory)));
        let leaves = ["/synthetic/root/0000/a", "/synthetic/root/0000/b"];
        let tree = [
            ("/synthetic/root", inside.as_slice()),
            (inside[0], leaves.as_slice()),
        ];
        let files = FakeFiles::holding(8).tree(&tree, &kinds);
        assert_eq!(
            expand(paths(&["/synthetic/root"]), &files)
                .unwrap_err()
                .reason,
            NotAttached::FolderTooLarge
        );
        assert_eq!(files.entry_budgets(), vec![MOST_FOLDER_ENTRIES - 1, 1]);
    }

    #[test]
    fn exact_entry_limit_with_empty_directories_and_one_file_is_admitted() {
        let names: Vec<String> = (0..MOST_FOLDER_ENTRIES - 2)
            .map(|n| format!("/synthetic/root/{n:04}"))
            .collect();
        let mut inside: Vec<&str> = names.iter().map(String::as_str).collect();
        inside.push("/synthetic/root/z.txt");
        let mut kinds = vec![("/synthetic/root", Kind::Directory)];
        kinds.extend(names.iter().map(|at| (at.as_str(), Kind::Directory)));
        let files = FakeFiles::holding(8).tree(&[("/synthetic/root", &inside)], &kinds);
        assert_eq!(
            expand(paths(&["/synthetic/root"]), &files).unwrap(),
            paths(&["/synthetic/root/z.txt"])
        );
        assert_eq!(files.entry_budgets()[0], MOST_FOLDER_ENTRIES - 1);
        assert!(files.entry_budgets()[1..].iter().all(|budget| *budget == 0));
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_refused_as_that() {
        let files = Arc::new(
            FakeFiles::refusing(ErrorKind::PermissionDenied)
                .tree(&[], &[("/Users/dev/locked", Kind::Directory)]),
        );

        let dropped = drop_of(&["/Users/dev/locked"], files, &Carrying::nothing());

        assert!(dropped.refused.is_some(), "{dropped:?}");
        assert!(dropped.files.is_empty());
    }

    #[test]
    fn a_filesystem_that_never_answers_refuses_the_drop_at_the_deadline() {
        let dropped = tauri::async_runtime::block_on(dropped(
            paths(&["/Volumes/gone/holiday.heic"]),
            describing(
                Arc::new(FakeFiles::stalling(Duration::from_secs(30))),
                Duration::from_millis(50),
            ),
            &Carrying::nothing(),
            &Untold,
            &Batch::next(),
        ));

        let refused = dropped.refused.expect("a mount that is not answering");
        assert_eq!(refused.reason, NotAttached::FilesystemStalled);
        assert_eq!(refused.shown.as_deref(), Some("holiday.heic"));
    }

    #[test]
    fn one_unusable_file_refuses_the_whole_drop() {
        let files =
            Arc::new(FakeFiles::holding(8).tree(&[], &[("/Users/dev/a-pipe", Kind::Other)]));

        let dropped = drop_of(
            &["/Users/dev/notes.md", "/Users/dev/a-pipe"],
            files,
            &Carrying::nothing(),
        );

        assert!(dropped.files.is_empty(), "{dropped:?}");
        assert_eq!(
            dropped.refused.map(|refused| refused.reason),
            Some(NotAttached::NotARegularFile)
        );
    }

    #[test]
    fn only_a_drop_that_names_files_begins_an_attach_and_it_is_a_drop() {
        assert_eq!(
            attach_begun_by(&dropping(&["/Users/dev/a.pdf"])),
            Some(Gesture::Dropped)
        );
        assert_eq!(attach_begun_by(&dropping(&[])), None);
        assert_eq!(attach_begun_by(&entering()), None);
        assert_eq!(attach_begun_by(&DragDropEvent::Leave), None);
    }

    #[test]
    fn a_drop_leaves_the_board_for_whatever_drag_comes_next() {
        let board = DragBoard::reading(|| DraggedText {
            plain: "some prose".to_string(),
            ..DraggedText::default()
        });

        board_after(&entering(), &board);
        assert_eq!(board.entered().plain, "some prose");

        board_after(&dropping(&["/Users/dev/a.pdf"]), &board);
        assert_eq!(board.entered().plain, "some prose");
    }

    #[test]
    fn a_drag_that_leaves_empties_the_board_and_a_new_one_replaces_it() {
        let board = DragBoard::reading(|| DraggedText {
            plain: "some prose".to_string(),
            ..DraggedText::default()
        });

        board_after(&entering(), &board);
        board_after(&DragDropEvent::Leave, &board);
        assert_eq!(board.entered(), DraggedText::default());

        board_after(&entering(), &board);
        assert_eq!(board.entered().plain, "some prose");
    }

    #[test]
    fn a_folder_may_not_fill_a_draft_past_what_a_message_carries() {
        assert_eq!(MOST_FOLDER_FILES, 10, "what one message carries");
        let held: Vec<String> = (0..=MOST_FOLDER_FILES)
            .map(|n| format!("/Users/dev/many/{n}.md"))
            .collect();
        let held: Vec<&str> = held.iter().map(String::as_str).collect();
        let files = Arc::new(FakeFiles::holding(8).tree(
            &[("/Users/dev/many", &held)],
            &[("/Users/dev/many", Kind::Directory)],
        ));

        let dropped = drop_of(&["/Users/dev/many"], files, &Carrying::nothing());

        assert_eq!(
            dropped.refused.map(|refused| refused.reason),
            Some(NotAttached::FolderTooLarge)
        );
    }

    #[test]
    fn loose_files_are_never_refused_as_a_folder() {
        let names: Vec<String> = (0..MOST_FOLDER_FILES * 2 + 1)
            .map(|n| format!("/Users/dev/{n}.md"))
            .collect();
        let loose: Vec<&str> = names.iter().map(String::as_str).collect();

        let dropped = drop_of(
            &loose,
            Arc::new(FakeFiles::holding(8)),
            &Carrying::nothing(),
        );

        assert_eq!(dropped.refused, None, "{dropped:?}");
        assert_eq!(dropped.files.len(), loose.len());
    }

    #[test]
    fn a_drop_crosses_the_seam_with_the_names_the_panel_reads() {
        let batch = Batch::next();
        let dropped = Dropped::carrying(
            &batch,
            DraggedText {
                plain: "prose".to_string(),
                uri_list: "https://example.com/".to_string(),
                html: "<p>prose</p>".to_string(),
            },
        );

        assert_eq!(
            serde_json::to_string(&dropped).expect("a drop serializes"),
            format!(
                r#"{{"batch":"{batch}","files":[],"text":{{"plain":"prose","uriList":"https://example.com/","html":"<p>prose</p>"}},"refused":null}}"#
            )
        );
    }
}
