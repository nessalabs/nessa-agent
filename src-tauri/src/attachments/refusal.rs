use std::path::Path;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotAttached {
    PickerUnavailable,
    PathNotText,
    PathNamesNoFile,
    SizeUnreadable,
    NotARegularFile,
    FilesystemStalled,
    FileUnreadable,
    FileTooLarge,
    FileNotReadable,
    TicketUnavailable,
    TicketUnknown,
    TicketAlreadyUsed,
    TicketExpired,
    #[cfg(target_os = "macos")]
    FileNotReadyYet,
    FolderEmpty,
    FolderTooLarge,
    FolderUnreadable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileNotAttached {
    pub reason: NotAttached,
    pub shown: Option<String>,
    pub detail: Option<String>,
}

impl FileNotAttached {
    pub(super) fn picker_unavailable(detail: &str) -> Self {
        Self {
            reason: NotAttached::PickerUnavailable,
            shown: None,
            detail: Some(detail.to_string()),
        }
    }

    pub(super) fn path_not_text(path: &Path) -> Self {
        Self {
            reason: NotAttached::PathNotText,
            shown: Some(path.to_string_lossy().into_owned()),
            detail: None,
        }
    }

    pub(super) fn path_names_no_file(path: &str) -> Self {
        Self {
            reason: NotAttached::PathNamesNoFile,
            shown: Some(path.to_string()),
            detail: None,
        }
    }

    pub(super) fn size_unreadable(name: &str, error: &std::io::Error) -> Self {
        Self {
            reason: NotAttached::SizeUnreadable,
            shown: Some(name.to_string()),
            detail: Some(error.to_string()),
        }
    }

    pub(super) fn not_a_regular_file(name: &str, what: &str) -> Self {
        Self {
            reason: NotAttached::NotARegularFile,
            shown: Some(name.to_string()),
            detail: Some(what.to_string()),
        }
    }

    pub(super) fn file_not_readable(name: &str, what: &str) -> Self {
        Self {
            reason: NotAttached::FileNotReadable,
            shown: Some(name.to_string()),
            detail: Some(what.to_string()),
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn file_not_ready_yet(name: &str, waited: std::time::Duration) -> Self {
        Self {
            reason: NotAttached::FileNotReadyYet,
            shown: Some(name.to_string()),
            detail: Some(format!("still downloading after {} s", waited.as_secs())),
        }
    }

    pub(super) fn folder_empty() -> Self {
        Self {
            reason: NotAttached::FolderEmpty,
            shown: None,
            detail: None,
        }
    }

    pub(super) fn folder_too_large(name: &str) -> Self {
        Self {
            reason: NotAttached::FolderTooLarge,
            shown: Some(name.to_string()),
            detail: None,
        }
    }

    pub(super) fn folder_unreadable(name: &str, error: &std::io::Error) -> Self {
        Self {
            reason: NotAttached::FolderUnreadable,
            shown: Some(name.to_string()),
            detail: Some(error.to_string()),
        }
    }

    pub(super) fn no_filesystem_answer(name: &str, detail: &str) -> Self {
        Self {
            reason: NotAttached::FilesystemStalled,
            shown: Some(name.to_string()),
            detail: Some(detail.to_string()),
        }
    }

    pub(super) fn file_unreadable(name: &str, error: &std::io::Error) -> Self {
        Self {
            reason: NotAttached::FileUnreadable,
            shown: Some(name.to_string()),
            detail: Some(error.to_string()),
        }
    }

    pub(super) fn file_too_large(name: &str, length: u64, most: u64) -> Self {
        Self {
            reason: NotAttached::FileTooLarge,
            shown: Some(name.to_string()),
            detail: Some(format!(
                "{length} bytes, over the {most} the panel will hold"
            )),
        }
    }

    pub(super) fn ticket_unavailable(name: &str, detail: &str) -> Self {
        Self {
            reason: NotAttached::TicketUnavailable,
            shown: Some(name.to_string()),
            detail: Some(detail.to_string()),
        }
    }

    pub(super) fn ticket_unknown() -> Self {
        Self {
            reason: NotAttached::TicketUnknown,
            shown: None,
            detail: None,
        }
    }

    pub(super) fn ticket_already_used() -> Self {
        Self {
            reason: NotAttached::TicketAlreadyUsed,
            shown: None,
            detail: None,
        }
    }

    pub(super) fn ticket_expired() -> Self {
        Self {
            reason: NotAttached::TicketExpired,
            shown: None,
            detail: None,
        }
    }
}

pub(super) fn named(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_NAME: [&str; 17] = [
        "picker-unavailable",
        "path-not-text",
        "path-names-no-file",
        "size-unreadable",
        "not-a-regular-file",
        "filesystem-stalled",
        "file-unreadable",
        "file-too-large",
        "ticket-unavailable",
        "ticket-unknown",
        "ticket-already-used",
        "ticket-expired",
        "file-not-readable",
        "file-not-ready-yet",
        "folder-empty",
        "folder-too-large",
        "folder-unreadable",
    ];

    #[cfg(target_os = "macos")]
    const EVERY_REASON: [(&NotAttached, &str); 17] = [
        (&NotAttached::PickerUnavailable, "picker-unavailable"),
        (&NotAttached::PathNotText, "path-not-text"),
        (&NotAttached::PathNamesNoFile, "path-names-no-file"),
        (&NotAttached::SizeUnreadable, "size-unreadable"),
        (&NotAttached::NotARegularFile, "not-a-regular-file"),
        (&NotAttached::FilesystemStalled, "filesystem-stalled"),
        (&NotAttached::FileUnreadable, "file-unreadable"),
        (&NotAttached::FileTooLarge, "file-too-large"),
        (&NotAttached::TicketUnavailable, "ticket-unavailable"),
        (&NotAttached::TicketUnknown, "ticket-unknown"),
        (&NotAttached::TicketAlreadyUsed, "ticket-already-used"),
        (&NotAttached::TicketExpired, "ticket-expired"),
        (&NotAttached::FileNotReadable, "file-not-readable"),
        (&NotAttached::FileNotReadyYet, "file-not-ready-yet"),
        (&NotAttached::FolderEmpty, "folder-empty"),
        (&NotAttached::FolderTooLarge, "folder-too-large"),
        (&NotAttached::FolderUnreadable, "folder-unreadable"),
    ];

    #[cfg(not(target_os = "macos"))]
    const EVERY_REASON: [(&NotAttached, &str); 16] = [
        (&NotAttached::PickerUnavailable, "picker-unavailable"),
        (&NotAttached::PathNotText, "path-not-text"),
        (&NotAttached::PathNamesNoFile, "path-names-no-file"),
        (&NotAttached::SizeUnreadable, "size-unreadable"),
        (&NotAttached::NotARegularFile, "not-a-regular-file"),
        (&NotAttached::FilesystemStalled, "filesystem-stalled"),
        (&NotAttached::FileUnreadable, "file-unreadable"),
        (&NotAttached::FileTooLarge, "file-too-large"),
        (&NotAttached::TicketUnavailable, "ticket-unavailable"),
        (&NotAttached::TicketUnknown, "ticket-unknown"),
        (&NotAttached::TicketAlreadyUsed, "ticket-already-used"),
        (&NotAttached::TicketExpired, "ticket-expired"),
        (&NotAttached::FileNotReadable, "file-not-readable"),
        (&NotAttached::FolderEmpty, "folder-empty"),
        (&NotAttached::FolderTooLarge, "folder-too-large"),
        (&NotAttached::FolderUnreadable, "folder-unreadable"),
    ];

    #[test]
    fn every_reason_this_build_sends_is_in_the_vocabulary() {
        for (_, name) in EVERY_REASON {
            assert!(
                EVERY_NAME.contains(&name),
                "{name} is not in the vocabulary"
            );
        }
        let missing: Vec<&str> = EVERY_NAME
            .iter()
            .filter(|name| !EVERY_REASON.iter().any(|(_, sent)| sent == *name))
            .copied()
            .collect();
        #[cfg(target_os = "macos")]
        assert!(missing.is_empty(), "{missing:?}");
        #[cfg(not(target_os = "macos"))]
        assert_eq!(missing, ["file-not-ready-yet"]);
    }

    #[test]
    fn each_reason_crosses_the_seam_as_its_own_name() {
        for (reason, name) in EVERY_REASON {
            let name = format!("\"{name}\"");
            assert_eq!(
                serde_json::to_string(&reason).expect("a reason serializes"),
                name
            );
        }
    }

    #[test]
    fn the_panel_has_a_word_for_every_reason_this_can_send() {
        let panel = include_str!("../../../src/panel/application/attachment-notice.ts");
        let listed = panel
            .split_once("export const hostRefusals = [")
            .expect("the panel lists the names it answers")
            .1
            .split_once(']')
            .expect("that list closes")
            .0;
        for name in EVERY_NAME {
            assert!(
                listed.contains(&format!("\"{name}\"")),
                "the panel does not answer {name}, so it would be told as something else"
            );
        }
        for (reason, name) in EVERY_REASON {
            assert_eq!(
                serde_json::to_string(reason).expect("a reason serializes"),
                format!("\"{name}\"")
            );
        }
        let answered = listed.matches('"').count() / 2;
        assert_eq!(answered, EVERY_NAME.len(), "{listed}");
    }

    #[test]
    fn no_two_reasons_cross_the_seam_as_the_same_name() {
        let names = [
            NotAttached::PickerUnavailable,
            NotAttached::PathNotText,
            NotAttached::PathNamesNoFile,
            NotAttached::SizeUnreadable,
            NotAttached::NotARegularFile,
            NotAttached::FilesystemStalled,
            NotAttached::FileUnreadable,
            NotAttached::FileTooLarge,
            NotAttached::TicketUnavailable,
            NotAttached::TicketUnknown,
            NotAttached::TicketAlreadyUsed,
            NotAttached::TicketExpired,
        ]
        .map(|reason| serde_json::to_string(&reason).expect("a reason serializes"));
        let mut sorted = names.to_vec();
        sorted.sort();
        sorted.dedup();

        assert_eq!(sorted.len(), names.len(), "{names:?}");
    }

    #[test]
    fn a_ticket_refusal_names_no_file_and_no_path() {
        for refused in [
            FileNotAttached::ticket_unknown(),
            FileNotAttached::ticket_already_used(),
            FileNotAttached::ticket_expired(),
        ] {
            assert_eq!(refused.shown, None, "{refused:?}");
            assert_eq!(refused.detail, None, "{refused:?}");
        }
    }

    #[test]
    fn a_path_with_no_final_component_is_named_by_the_path_itself() {
        assert_eq!(named(Path::new("/")), "/");
        assert_eq!(named(Path::new("/Users/dev/notes.md")), "notes.md");
    }
}
