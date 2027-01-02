use super::*;
use nessa_changes::application::{BaseFacts, ReadyChange};
use nessa_changes::domain::{Listing, NewSide, RepoPath};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn a_page_fits_the_frame_and_the_next_page_follows_on() {
    let files = (0..500)
        .map(|at| ChangedFile {
            path: RepoPath::parse(&format!("{}/{at:04}.txt", "p".repeat(200))).unwrap(),
            old_path: None,
            status: ChangedStatus::Added,
            additions: 1,
            deletions: 0,
            binary: false,
            new_side: NewSide::TooLarge {
                size: 2,
                modified: 1,
            },
            old_blob: None,
            old_mode: 0,
            new_mode: 0o100_644,
        })
        .collect();
    let listing = Listing::new(&[Some("/repo")], None, files, false);
    let rows = listing.files().len();
    let read = ChangesRead::Ready(Arc::new(ReadyChange {
        turn: None,
        root: PathBuf::from("/repo"),
        repository: BaseFacts {
            name: "repo".into(),
            branch: None,
            base_ref: None,
            base_commit: None,
            github: Some("nessalabs/nessa-agent".into()),
        },
        listing,
    }));
    let (mut offset, mut seen, mut pages) = (0, 0, 0);
    loop {
        let page = read_result(Some(&read), offset).unwrap();
        let taken = page.items.as_ref().unwrap().len();
        assert!((1..=MAX_PAGE_ROWS).contains(&taken));
        assert!(serde_json::to_vec(&page).unwrap().len() <= MAX_PAGE_BYTES);
        seen += taken;
        pages += 1;
        match page.next {
            Some(next) => offset = next,
            None => break,
        }
    }
    assert_eq!(seen, rows);
    assert!(pages > 1);
    assert!(read_result(Some(&read), seen as u64).is_none());
}
