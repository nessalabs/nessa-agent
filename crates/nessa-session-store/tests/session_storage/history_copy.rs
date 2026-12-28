use super::{fixtures::sql, opened};
use nessa_agent_domain::agent_execution::sessions::{ExecutionSessionId, SessionId};
use nessa_agent_ports::agent_execution::sessions::{
    ProviderContext, SessionChange, SessionSaveUnit, SessionSnapshot, SessionStorage, StorageError,
};
use nessa_session_store::{
    HistoryCopyError, HistoryMark, HistoryPiece, HistoryReader, HistoryWriter, RecordStorage,
};
use std::path::Path;

const SAVED: &str = include_str!("fixtures/saved_at_record_version_5.sql");

pub(super) fn chat() -> SessionId {
    SessionId::new("saved-earlier").unwrap()
}

pub(super) fn with_a_chat(root: &Path) -> RecordStorage {
    drop(RecordStorage::new(root).unwrap());
    sql(root, &format!("PRAGMA foreign_keys=OFF;{SAVED}"));
    RecordStorage::new(root).unwrap()
}

pub(super) async fn shown(storage: &RecordStorage, id: SessionId) -> Option<SessionSnapshot> {
    let read = storage.read_committed(id).await.unwrap()?;
    read.snapshot().cloned()
}

async fn pieces(storage: &RecordStorage, from: HistoryMark, most: usize) -> Vec<HistoryPiece> {
    let mut reader = HistoryReader::open(storage, chat()).await.unwrap();
    reader.skip_to(from).await.unwrap();
    let mut pieces = Vec::new();
    loop {
        let piece = reader.next_piece(most).await.unwrap();
        let last = piece.last;
        pieces.push(piece);
        if last {
            return pieces;
        }
    }
}

async fn carry(from: &RecordStorage, to: &RecordStorage, most: usize) -> HistoryMark {
    let mut writer = HistoryWriter::open(to, chat()).await.unwrap();
    for piece in pieces(from, writer.mark(), most).await {
        writer.add(&piece).await.unwrap();
    }
    writer.mark()
}

pub(super) async fn new_context(storage: &RecordStorage, id: SessionId, name: &str) {
    let lease = storage.open(id).await.unwrap();
    let loaded = lease.load().await.unwrap();
    let before = loaded.snapshot().unwrap().provider_context.clone();
    let after = ProviderContext::recorded_after(ExecutionSessionId::new(name).unwrap(), 1);
    let change = SessionChange::ProviderContext { before, after };
    let unit = SessionSaveUnit::new(vec![change]).unwrap();
    lease
        .save_changes(loaded.binding().clone(), vec![unit])
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_chatmove_008_the_history_there_is_the_history_here() {
    let folder = tempfile::tempdir().unwrap();
    let here = with_a_chat(&folder.path().join("here"));
    for (name, most) in [("small", 1), ("whole", 1 << 20)] {
        let there = RecordStorage::new(folder.path().join(name)).unwrap();
        let mark = carry(&here, &there, most).await;
        assert!(mark.units > 1);
        assert_eq!(shown(&there, chat()).await, shown(&here, chat()).await);
        assert!(shown(&there, chat()).await.is_some());
        assert_eq!(carry(&here, &there, most).await, mark);
        assert_eq!(pieces(&here, mark, most).await[0].units.len(), 0);

        new_context(&there, chat(), "of the other machine").await;
        let back = pieces(&there, mark, most).await;
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].units.len(), 1);
    }
    let there = RecordStorage::new(folder.path().join("small")).unwrap();
    assert_ne!(shown(&here, chat()).await, shown(&there, chat()).await);
    carry(&there, &here, 1).await;
    assert_eq!(shown(&here, chat()).await, shown(&there, chat()).await);
}

#[tokio::test]
async fn spec_chatmove_008_a_history_that_does_not_follow_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let here = with_a_chat(&folder.path().join("here"));
    let there = RecordStorage::new(folder.path().join("there")).unwrap();
    let mark = carry(&here, &there, 1).await;
    let all = pieces(&here, HistoryMark::default(), 1).await;
    let before = shown(&there, chat()).await;
    {
        let mut writer = HistoryWriter::open(&there, chat()).await.unwrap();
        for piece in &all {
            assert!(matches!(
                writer.add(piece).await,
                Err(HistoryCopyError::DoesNotFollow)
            ));
        }
        let mut wrong = all[0].clone();
        wrong.after = mark;
        assert!(writer.add(&wrong).await.is_err());
        assert_eq!(writer.mark(), mark);
        assert!(matches!(
            HistoryWriter::open(&there, chat()).await,
            Err(HistoryCopyError::Storage(StorageError::Busy))
        ));
        assert!(matches!(
            HistoryReader::open(&there, chat()).await,
            Err(HistoryCopyError::Storage(StorageError::Busy))
        ));
    }
    assert_eq!(shown(&there, chat()).await, before);

    new_context(&here, chat(), "said here").await;
    new_context(&there, chat(), "said there").await;
    let ahead = HistoryWriter::open(&there, chat()).await.unwrap().mark();
    let mut reader = HistoryReader::open(&here, chat()).await.unwrap();
    assert!(matches!(
        reader.skip_to(ahead).await,
        Err(HistoryCopyError::DoesNotFollow)
    ));
}

#[tokio::test]
async fn spec_chatmove_008_a_history_of_another_chat_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let here = with_a_chat(&folder.path().join("here"));
    let there = RecordStorage::new(folder.path().join("there")).unwrap();
    let other = SessionId::new("other").unwrap();
    assert_ne!(opened(&other).1.id, chat());
    let mut writer = HistoryWriter::open(&there, other.clone()).await.unwrap();
    let piece = &pieces(&here, HistoryMark::default(), 1).await[0];
    assert!(writer.add(piece).await.is_err());
    drop(writer);
    let kept = there.read_committed(other).await.unwrap();
    assert!(kept.is_none_or(|kept| kept.snapshot().is_none()));
}
