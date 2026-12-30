use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tauri::ipc::Response;
use tauri::State;

use super::files::{answered_within, ChosenFiles, Kind, OnDisk, LONGEST_READ_WAIT};
use super::refusal::{named, FileNotAttached};
use super::tickets::{AttachmentTickets, Redeemed};
use crate::composition::AttachmentDeps;

pub const LARGEST_ATTACHMENT_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn attachment_bytes(
    path: &Path,
    looked: std::io::Result<OnDisk>,
    most: u64,
    read: impl FnOnce(u64) -> std::io::Result<Vec<u8>>,
) -> Result<Vec<u8>, FileNotAttached> {
    let shown = named(path);
    let on_disk = match looked {
        Ok(on_disk) => on_disk,
        Err(error) => return Err(FileNotAttached::size_unreadable(&shown, &error)),
    };
    if on_disk.kind != Kind::Regular {
        return Err(FileNotAttached::not_a_regular_file(
            &shown,
            on_disk.kind.described(),
        ));
    }
    if on_disk.size > most {
        return Err(FileNotAttached::file_too_large(&shown, on_disk.size, most));
    }

    let bytes = match read(most.saturating_add(1)) {
        Ok(bytes) => bytes,
        Err(error) => return Err(FileNotAttached::file_unreadable(&shown, &error)),
    };
    if bytes.len() as u64 > most {
        return Err(FileNotAttached::file_too_large(
            &shown,
            bytes.len() as u64,
            most,
        ));
    }
    Ok(bytes)
}

pub(super) async fn redeemed_bytes(
    tickets: &dyn AttachmentTickets,
    files: Arc<dyn ChosenFiles>,
    ticket: &str,
    most: u64,
    wait: Duration,
) -> Result<Vec<u8>, FileNotAttached> {
    let path = match tickets.redeem(ticket) {
        Redeemed::Path(path) => path,
        Redeemed::AlreadyUsed => return Err(FileNotAttached::ticket_already_used()),
        Redeemed::Expired => return Err(FileNotAttached::ticket_expired()),
        Redeemed::Unknown => return Err(FileNotAttached::ticket_unknown()),
    };

    let shown = named(&path);
    let read = answered_within(wait, move || {
        attachment_bytes(&path, files.look(&path), most, |most| {
            files.bytes(&path, most)
        })
    })
    .await;
    match read {
        Ok(read) => read,
        Err(no_answer) => Err(FileNotAttached::no_filesystem_answer(
            &shown,
            &no_answer.detail,
        )),
    }
}

#[tauri::command]
pub async fn read_attachment_bytes(
    window: tauri::WebviewWindow,
    deps: State<'_, AttachmentDeps>,
    ticket: String,
) -> Result<Response, FileNotAttached> {
    crate::window_policy::require_window_label(
        &window,
        crate::window_policy::CONVERSATION_WINDOWS,
    )
    .map_err(|error| FileNotAttached::picker_unavailable(&error))?;
    let tickets = deps.tickets.clone();
    redeemed_bytes(
        &*tickets,
        deps.files.clone(),
        &ticket,
        LARGEST_ATTACHMENT_BYTES,
        LONGEST_READ_WAIT,
    )
    .await
    .map(Response::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attachments::doubles::{FakeFiles, FakeTickets};
    use crate::attachments::refusal::NotAttached;
    use std::io::{Error, ErrorKind};
    use std::path::PathBuf;

    const SMALL: u64 = 8;

    const PATIENT: Duration = Duration::from_secs(30);

    fn path(name: &str) -> PathBuf {
        ["/Users/dev/Pictures", name].iter().collect()
    }

    fn ordinary(size: u64) -> std::io::Result<OnDisk> {
        Ok(OnDisk {
            kind: Kind::Regular,
            size,
            stored: crate::attachments::files::Stored::Locally,
        })
    }

    fn read(named: &str, files: Arc<FakeFiles>) -> Result<Vec<u8>, FileNotAttached> {
        redeem(
            files,
            Arc::new(FakeTickets::for_path("a-ticket", &path(named))),
            PATIENT,
        )
    }

    fn redeem(
        files: Arc<FakeFiles>,
        tickets: Arc<FakeTickets>,
        wait: Duration,
    ) -> Result<Vec<u8>, FileNotAttached> {
        tauri::async_runtime::block_on(redeemed_bytes(&*tickets, files, "a-ticket", SMALL, wait))
    }

    #[test]
    fn a_file_within_the_bound_is_handed_over_byte_for_byte() {
        let files = Arc::new(FakeFiles::lying(3, vec![0x89, 0x50, 0x4e]));

        assert_eq!(read("small.png", files), Ok(vec![0x89, 0x50, 0x4e]));
    }

    #[test]
    fn the_ticket_is_what_names_the_file_and_the_panel_never_does() {
        let files = Arc::new(FakeFiles::holding(4));
        let tickets = Arc::new(FakeTickets::for_path("a-ticket", &path("holiday.heic")));

        redeem(files.clone(), tickets.clone(), PATIENT).expect("a small file is readable");

        assert_eq!(tickets.presented(), vec!["a-ticket".to_string()]);
        assert_eq!(files.asked(), vec![path("holiday.heic")]);
        assert_eq!(
            files.opened(),
            vec![(path("holiday.heic"), SMALL + 1)],
            "the path read is the one the desk resolved, not one the caller named"
        );
    }

    #[test]
    fn a_ticket_the_host_never_minted_reads_nothing_and_names_nothing() {
        let files = Arc::new(FakeFiles::holding(4));

        let refused = redeem(
            files.clone(),
            Arc::new(FakeTickets::refusing(Redeemed::Unknown)),
            PATIENT,
        )
        .expect_err("an unknown ticket buys no read");

        assert_eq!(refused.reason, NotAttached::TicketUnknown);
        assert_eq!(refused.shown, None);
        assert_eq!(refused.detail, None);
        assert!(
            files.asked().is_empty() && files.opened().is_empty(),
            "nothing on this machine was touched"
        );
    }

    #[test]
    fn a_spent_or_expired_ticket_is_refused_as_itself_and_still_names_nothing() {
        for (redeems, reason) in [
            (Redeemed::AlreadyUsed, NotAttached::TicketAlreadyUsed),
            (Redeemed::Expired, NotAttached::TicketExpired),
        ] {
            let files = Arc::new(FakeFiles::holding(4));

            let refused = redeem(
                files.clone(),
                Arc::new(FakeTickets::refusing(redeems.clone())),
                PATIENT,
            )
            .expect_err("a ticket that is not good buys no read");

            assert_eq!(refused.reason, reason, "{redeems:?}");
            assert_eq!(refused.shown, None, "{redeems:?}");
            assert!(files.opened().is_empty(), "{redeems:?}");
        }
    }

    #[test]
    fn the_read_is_allowed_one_byte_past_the_bound() {
        let files = Arc::new(FakeFiles::holding(4));

        read("photo.jpg", files.clone()).expect("a small file is readable");

        assert_eq!(files.opened(), vec![(path("photo.jpg"), SMALL + 1)]);
    }

    #[test]
    fn a_file_exactly_at_the_bound_is_kept() {
        let files = Arc::new(FakeFiles::holding(SMALL));

        let bytes = read("exact.png", files).expect("the bound is inclusive");

        assert_eq!(bytes.len() as u64, SMALL);
    }

    #[test]
    fn a_file_whose_length_cannot_be_read_is_refused_and_never_opened() {
        let files = Arc::new(FakeFiles::refusing(ErrorKind::NotFound));

        let refused =
            read("gone.png", files.clone()).expect_err("a file that is not there has no bytes");

        assert_eq!(refused.reason, NotAttached::SizeUnreadable);
        assert_eq!(refused.shown.as_deref(), Some("gone.png"));
        assert!(refused.detail.is_some(), "{refused:?}");
        assert!(
            files.opened().is_empty(),
            "there was no length to bound a read by, so no read was made"
        );
    }

    #[test]
    fn a_pipe_is_refused_on_its_stat_and_never_opened() {
        let files = Arc::new(FakeFiles::being(Kind::Other));

        let refused =
            read("a-pipe", files.clone()).expect_err("a pipe has no bytes worth waiting for");

        assert_eq!(refused.reason, NotAttached::NotARegularFile);
        assert_eq!(refused.shown.as_deref(), Some("a-pipe"));
        assert!(
            files.opened().is_empty(),
            "the open that never returns was never made"
        );
    }

    #[test]
    fn a_directory_is_refused_on_its_stat_and_never_opened() {
        let files = Arc::new(FakeFiles::being(Kind::Directory));

        let refused = read("Documents", files.clone()).expect_err("a directory has no bytes");

        assert_eq!(refused.reason, NotAttached::NotARegularFile);
        assert!(files.opened().is_empty());
    }

    #[test]
    fn a_filesystem_that_never_answers_is_abandoned_at_the_deadline() {
        let files = Arc::new(FakeFiles::stalling(Duration::from_secs(5)));

        let refused = redeem(
            files,
            Arc::new(FakeTickets::for_path("a-ticket", &path("holiday.heic"))),
            Duration::from_millis(50),
        )
        .expect_err("a mount that is not answering has no bytes");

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
    fn a_file_that_stats_and_will_not_open_is_refused_as_unreadable() {
        let files = Arc::new(FakeFiles::unreadable(4, ErrorKind::PermissionDenied));

        let refused =
            read("locked.png", files).expect_err("a file that will not open has no bytes");

        assert_eq!(refused.reason, NotAttached::FileUnreadable);
        assert_eq!(refused.shown.as_deref(), Some("locked.png"));
        assert!(refused.detail.is_some(), "{refused:?}");
    }

    #[test]
    fn a_file_larger_than_the_bound_is_refused_before_anything_is_read() {
        let files = Arc::new(FakeFiles::lying(SMALL + 1, vec![b'n'; 64]));

        let refused =
            read("huge.tiff", files.clone()).expect_err("a file over the bound is not carried");

        assert_eq!(refused.reason, NotAttached::FileTooLarge);
        assert_eq!(refused.shown.as_deref(), Some("huge.tiff"));
        assert!(
            files.opened().is_empty(),
            "refused on its declared length, before a byte was allocated"
        );
    }

    #[test]
    fn a_file_that_reads_longer_than_it_claimed_is_refused_as_too_large() {
        let files = Arc::new(FakeFiles::lying(4, vec![b'n'; 64]));

        let refused = read("growing.png", files.clone())
            .expect_err("a file that outgrew its own length is not carried");

        assert_eq!(refused.reason, NotAttached::FileTooLarge);
        assert_eq!(files.opened(), vec![(path("growing.png"), SMALL + 1)]);
        assert_eq!(
            refused.detail.as_deref(),
            Some("9 bytes, over the 8 the panel will hold"),
            "the diagnostic says what was read, not what was claimed"
        );
    }

    #[test]
    fn a_declared_size_and_a_discovered_one_are_reported_differently() {
        let declared = read("big.png", Arc::new(FakeFiles::lying(20, vec![b'n'; 20])))
            .expect_err("over the bound");
        let discovered = read("big.png", Arc::new(FakeFiles::lying(1, vec![b'n'; 20])))
            .expect_err("over the bound once read");

        assert_eq!(declared.reason, discovered.reason);
        assert_ne!(declared.detail, discovered.detail);
    }

    #[test]
    fn a_path_with_no_final_component_is_still_pointed_at() {
        let refused = attachment_bytes(
            Path::new("/"),
            Err(Error::from(ErrorKind::NotFound)),
            SMALL,
            |_| unreachable!("there was no length to bound a read by"),
        )
        .expect_err("a root is not a file");

        assert_eq!(refused.shown.as_deref(), Some("/"));
    }

    #[test]
    fn an_empty_file_reads_as_no_bytes_rather_than_a_refusal() {
        let files = Arc::new(FakeFiles::holding(0));

        assert_eq!(read("empty.png", files), Ok(Vec::new()));
    }

    #[test]
    fn the_shipped_bound_is_the_same_rule_at_a_different_number() {
        let refused = attachment_bytes(
            &path("enormous.tiff"),
            ordinary(LARGEST_ATTACHMENT_BYTES + 1),
            LARGEST_ATTACHMENT_BYTES,
            |_| unreachable!("a file over the bound is never read"),
        )
        .expect_err("over the shipped bound");

        assert_eq!(refused.reason, NotAttached::FileTooLarge);
    }
}
