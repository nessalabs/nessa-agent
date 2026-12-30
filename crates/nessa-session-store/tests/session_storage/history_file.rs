use super::history_copy::{chat, new_context, shown, with_a_chat};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::{SessionSnapshot, SessionStorage};
use nessa_session_store::{
    pack_history, unpack_history, unpack_history_as, HistoryCopyError, HistoryFileError,
    HistoryMark, RecordStorage,
};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

struct Two {
    folder: TempDir,
    giver: RecordStorage,
    receiver: RecordStorage,
}

fn received() -> SessionId {
    SessionId::new("received").unwrap()
}

async fn renamed(storage: &RecordStorage, from: SessionId, to: SessionId) -> SessionSnapshot {
    let mut snapshot = shown(storage, from).await.unwrap();
    snapshot.id = to;
    snapshot
}

impl Two {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let giver = with_a_chat(&folder.path().join("giver"));
        let receiver = RecordStorage::new(folder.path().join("receiver")).unwrap();
        Self {
            folder,
            giver,
            receiver,
        }
    }

    async fn packed(&self, storage: &RecordStorage, session: SessionId, name: &str) -> PathBuf {
        let at = self.folder.path().join(name);
        pack_history(storage, session, &at).await.unwrap();
        at
    }

    async fn takes(&self, at: &Path) -> Result<(), HistoryFileError> {
        unpack_history_as(&self.receiver, received(), at).await
    }

    async fn has_nothing(&self) -> bool {
        let kept = self.receiver.read_committed(received()).await.unwrap();
        kept.is_none_or(|kept| kept.snapshot().is_none())
    }
}

#[tokio::test]
async fn spec_handover_014_the_same_history_under_an_id_of_its_own() {
    let two = Two::new();
    let at = two.packed(&two.giver, chat(), "first").await;
    assert!(unpack_history(&two.receiver, received(), &at)
        .await
        .is_err());
    assert!(two.has_nothing().await);

    two.takes(&at).await.unwrap();
    let given = renamed(&two.giver, chat(), received()).await;
    assert!(!given.invocations.is_empty());
    assert_eq!(shown(&two.receiver, received()).await, Some(given));
    assert!(shown(&two.receiver, chat()).await.is_none());
}

#[tokio::test]
async fn spec_handover_014_taking_it_in_again_adds_only_what_is_new() {
    let two = Two::new();
    let first = two.packed(&two.giver, chat(), "first").await;
    two.takes(&first).await.unwrap();
    let once = two.packed(&two.receiver, received(), "once").await;
    two.takes(&first).await.unwrap();
    let twice = two.packed(&two.receiver, received(), "twice").await;
    let bytes = |at: PathBuf| std::fs::read(at.join("history")).unwrap();
    assert_eq!(bytes(once), bytes(twice));

    new_context(&two.giver, chat(), "said later").await;
    let longer = two.packed(&two.giver, chat(), "longer").await;
    two.takes(&longer).await.unwrap();
    let given = renamed(&two.giver, chat(), received()).await;
    assert_eq!(shown(&two.receiver, received()).await, Some(given));
}

#[tokio::test]
async fn spec_handover_014_a_history_comes_back_under_its_first_id() {
    let two = Two::new();
    let first = two.packed(&two.giver, chat(), "first").await;
    two.takes(&first).await.unwrap();
    new_context(&two.receiver, received(), "of the receiver").await;
    let back = two.packed(&two.receiver, received(), "back").await;
    unpack_history_as(&two.giver, chat(), &back).await.unwrap();
    let returned = renamed(&two.receiver, received(), chat()).await;
    assert_eq!(shown(&two.giver, chat()).await, Some(returned));
}

#[tokio::test]
async fn spec_handover_014_a_chat_with_its_own_history_is_refused() {
    let two = Two::new();
    let first = two.packed(&two.giver, chat(), "first").await;
    two.takes(&first).await.unwrap();
    new_context(&two.receiver, received(), "said here").await;
    new_context(&two.giver, chat(), "said there").await;
    let before = shown(&two.receiver, received()).await;
    for (name, session) in [("shorter", None), ("other", Some("said there"))] {
        let at = match session {
            None => first.clone(),
            Some(_) => two.packed(&two.giver, chat(), name).await,
        };
        assert!(matches!(
            two.takes(&at).await,
            Err(HistoryFileError::History(HistoryCopyError::DoesNotFollow))
        ));
        assert_eq!(shown(&two.receiver, received()).await, before);
    }
}

#[tokio::test]
async fn spec_handover_014_a_damaged_file_adds_nothing() {
    let two = Two::new();
    let at = two.packed(&two.giver, chat(), "first").await;
    let file = at.join("history");
    let whole = std::fs::read(&file).unwrap();
    let mut changed = whole.clone();
    let middle = changed.len() / 2;
    changed[middle] ^= 1;
    for damaged in [&changed[..], &whole[..whole.len() - 1], &[]] {
        std::fs::write(&file, damaged).unwrap();
        assert!(matches!(
            two.takes(&at).await,
            Err(HistoryFileError::Damaged(_))
        ));
        assert!(two.has_nothing().await);
    }
    std::fs::write(&file, whole).unwrap();
    two.takes(&at).await.unwrap();
}

#[tokio::test]
async fn spec_handover_014_another_record_version_is_refused() {
    let two = Two::new();
    let at = two.packed(&two.giver, chat(), "first").await;
    let file = at.join("history");
    let whole = std::fs::read(&file).unwrap();
    let len = u32::from_be_bytes(whole[..4].try_into().unwrap()) as usize;
    let opening = String::from_utf8(whole[4..4 + len].to_vec()).unwrap();
    let older = opening.replace("\"schemaVersion\":6", "\"schemaVersion\":5");
    assert_ne!(older, opening);
    for (unit, is_taken) in [(older, false), (opening, true)] {
        let mark = HistoryMark::default().and(unit.as_bytes());
        let mut packed = u32::try_from(unit.len()).unwrap().to_be_bytes().to_vec();
        packed.extend(unit.as_bytes());
        packed.extend(0_u32.to_be_bytes());
        packed.extend(mark.units.to_be_bytes());
        packed.extend(mark.digest);
        std::fs::write(&file, packed).unwrap();
        assert_eq!(two.takes(&at).await.is_ok(), is_taken);
        assert_eq!(two.has_nothing().await, !is_taken);
    }
}

#[tokio::test]
async fn trailing_bytes_after_end_mark_are_rejected_as_damaged() {
    let two = Two::new();
    let at = two.packed(&two.giver, chat(), "trailing").await;
    let file = at.join("history");
    let mut with_trailing = std::fs::read(&file).unwrap();
    with_trailing.push(0x42);
    std::fs::write(&file, &with_trailing).unwrap();

    assert!(matches!(
        two.takes(&at).await,
        Err(HistoryFileError::Damaged(_))
    ));
    assert!(two.has_nothing().await);
    assert!(matches!(
        pack_history(&two.giver, chat(), &at).await,
        Err(HistoryFileError::Damaged(_))
    ));
}

#[tokio::test]
async fn pack_history_rejects_corrupt_existing_file_and_keeps_valid_existing_file() {
    let two = Two::new();
    let at = two.packed(&two.giver, chat(), "existing").await;
    // Valid existing file returns Ok(())
    pack_history(&two.giver, chat(), &at).await.unwrap();

    // Corrupt existing file must not silently return Ok(())
    std::fs::write(at.join("history"), b"corrupt").unwrap();
    assert!(matches!(
        pack_history(&two.giver, chat(), &at).await,
        Err(HistoryFileError::Damaged(_))
    ));
}
