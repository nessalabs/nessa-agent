use crate::world::{agent, merges, person, sqlite_log};
use nessa_conversation::domain::{ArtifactEdit, ArtifactEdits};
use nessa_docs::application::{
    DocLog, DocLogError, DocMerge, LogEntry, LoggedDoc, MergeRefusal, OwedRecord, Receipt,
    SavedChange,
};
use nessa_docs::domain::{Author, AuthorKind, DocId, PersonId, RequestId, WriterId};
use nessa_docs::infrastructure::{SqlDocLog, YrsMerge, SCHEMA};
use nessa_docs::stand_ins::MemoryDocLog;
use nessa_docs_core::edits::{locate, Splice, TextEdit, MAX_EDITS};
use nessa_docs_core::saved_log::{OwedVersion, VersionBy};
use nessa_sql::{BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlStore};

fn change(head: u64, author: Author) -> LogEntry {
    LogEntry {
        head,
        change: Some(vec![u8::try_from(head).unwrap()]),
        author: Some(author),
        request: None,
        at_ms: head * 10,
        owes: Vec::new(),
        version: None,
    }
}

fn owes(seq: u64, by: VersionBy) -> OwedVersion {
    OwedVersion { seq, by }
}

async fn log_contract(log: &dyn DocLog) {
    let doc = DocId::new("d1");
    let first = log.claim(&doc).await.unwrap();
    assert_eq!(
        (first.head, first.versioned, first.copied, first.version),
        (0, 0, 0, 0)
    );
    let seed = LogEntry {
        author: None,
        version: Some(4),
        ..change(1, person("ana"))
    };
    log.write(&doc, first.session, seed).await.unwrap();

    let now = log.claim(&doc).await.unwrap();
    assert_eq!((now.head, now.versioned, now.version), (1, 1, 4));
    assert_ne!(now.writer, first.writer);
    let late = log
        .write(&doc, first.session, change(2, person("ana")))
        .await;
    assert_eq!(late, Err(DocLogError::Superseded));
    let gap = log.write(&doc, now.session, change(3, person("ana"))).await;
    assert!(matches!(gap, Err(DocLogError::Corrupt(_))));

    let ana = PersonId::new("ana");
    let writer = log.new_writer(&doc, now.session, &ana).await.unwrap();
    assert!(writer.get() > now.writer.get());
    assert_eq!(log.holder(&doc, writer).await, Ok(Some(ana.clone())));
    assert_eq!(log.holder(&doc, now.writer).await, Ok(None));
    assert_eq!(log.holder(&doc, WriterId::new(0)).await, Ok(None));
    assert_eq!(log.holder(&doc, WriterId::new(900)).await, Ok(None));
    let theirs = WriterId::new(u32::MAX);
    let mia = PersonId::new("mia");
    for person in [&mia, &mia, &ana] {
        let held = log.hold_outside_writer(&doc, now.session, theirs, person);
        assert_eq!(held.await, Ok(mia.clone()));
    }
    assert_eq!(log.holder(&doc, theirs).await, Ok(Some(mia.clone())));
    let late = log.hold_outside_writer(&doc, first.session, theirs, &mia);
    assert_eq!(late.await, Err(DocLogError::Superseded));

    log.write(&doc, now.session, change(2, person("ana")))
        .await
        .unwrap();
    let request = RequestId::new("r1");
    let edit = LogEntry {
        request: Some(request.clone()),
        owes: vec![owes(2, VersionBy::People), owes(3, VersionBy::Agent)],
        ..change(3, agent("ana"))
    };
    log.write(&doc, now.session, edit).await.unwrap();
    let receipt = |version| Ok(Some(Receipt { seq: 3, version }));
    assert_eq!(log.receipt(&doc, &ana, &request).await, receipt(None));
    assert_eq!(
        log.receipt(&doc, &PersonId::new("ben"), &request).await,
        Ok(None)
    );
    let unsettled = |unsettled| {
        Ok(vec![LoggedDoc {
            doc: DocId::new("d1"),
            unsettled,
        }])
    };
    assert_eq!(log.docs(None, 10).await, unsettled(true));
    assert_eq!(log.docs(Some(&doc), 10).await, Ok(Vec::new()));
    let kept = || {
        vec![SavedChange {
            seq: 3,
            change: vec![9],
            author: Some(agent("ana")),
            at_ms: 7,
        }]
    };
    let early = log.copy(&doc, now.session, 3, kept()).await;
    assert!(matches!(early, Err(DocLogError::Corrupt(_))));

    let now = log.claim(&doc).await.unwrap();
    let owed = |after, owed| OwedRecord {
        after,
        owed,
        at_ms: 30,
    };
    assert_eq!(
        now.owed,
        [
            owed(1, owes(2, VersionBy::People)),
            owed(2, owes(3, VersionBy::Agent))
        ]
    );
    let authors: Vec<_> = now.changes.iter().map(|one| one.author.clone()).collect();
    assert_eq!(authors, [None, Some(person("ana")), Some(agent("ana"))]);
    let saved: Vec<_> = now
        .changes
        .iter()
        .map(|one| (one.seq, one.change[0], one.at_ms))
        .collect();
    assert_eq!(saved, [(1, 1, 10), (2, 2, 20), (3, 3, 30)]);

    log.version_made(&doc, now.session, 2, 5).await.unwrap();
    log.version_made(&doc, now.session, 3, 6).await.unwrap();
    log.version_made(&doc, now.session, 2, 5).await.unwrap();
    assert_eq!(log.receipt(&doc, &ana, &request).await, receipt(Some(6)));
    assert_eq!(log.docs(None, 10).await, unsettled(false));
    let before = log.claim(&doc).await.unwrap();
    log.capped(&doc, before.session).await.unwrap();
    let now = log.claim(&doc).await.unwrap();
    assert_eq!((now.versioned, now.version), (3, 6));
    log.copy(&doc, now.session, 3, kept()).await.unwrap();
    let copied = log.claim(&doc).await.unwrap();
    assert_eq!((copied.head, copied.copied, copied.version), (3, 3, 6));
    assert_eq!(copied.changes, kept());
    let from_outside = Author {
        kind: AuthorKind::Outside,
        ..person("mia")
    };
    log.write(&doc, copied.session, change(4, from_outside.clone()))
        .await
        .unwrap();
    assert_eq!(log.docs(None, 10).await, unsettled(true));
    let copied = log.claim(&doc).await.unwrap();
    assert_eq!(copied.changes[1].author, Some(from_outside));
    assert_eq!(log.holder(&doc, theirs).await, Ok(Some(mia)));

    let owing = |head, owes| LogEntry {
        owes,
        ..change(head, person("ana"))
    };
    let first = LogEntry {
        request: Some(RequestId::new("late")),
        ..owing(5, vec![owes(5, VersionBy::People)])
    };
    log.write(&doc, copied.session, first).await.unwrap();
    let second = owing(6, vec![owes(6, VersionBy::People)]);
    log.write(&doc, copied.session, second).await.unwrap();
    log.capped(&doc, copied.session).await.unwrap();
    log.capped(&doc, copied.session).await.unwrap();
    let copied = log.claim(&doc).await.unwrap();
    assert_eq!((copied.head, copied.versioned, copied.version), (6, 3, 6));
    assert_eq!(copied.owed, []);
    let again = owing(7, vec![owes(7, VersionBy::People)]);
    log.write(&doc, copied.session, again).await.unwrap();
    log.version_made(&doc, copied.session, 7, 8).await.unwrap();
    let late = RequestId::new("late");
    let covered = Receipt {
        seq: 5,
        version: Some(8),
    };
    assert_eq!(log.receipt(&doc, &ana, &late).await, Ok(Some(covered)));
    assert_eq!(log.receipt(&doc, &ana, &request).await, receipt(Some(6)));

    log.drop_doc(&doc).await.unwrap();
    log.drop_doc(&doc).await.unwrap();
    log.drop_doc(&DocId::new("never")).await.unwrap();
    let late = log
        .write(&doc, copied.session, change(8, person("ana")))
        .await;
    assert_eq!(late, Err(DocLogError::Gone));
    assert_eq!(log.claim(&doc).await, Err(DocLogError::Gone));
    assert_eq!(log.docs(None, 10).await, Ok(Vec::new()));
    assert_eq!(log.receipt(&doc, &ana, &request).await, Ok(None));

    for name in ["b", "a", "C", "é"] {
        log.claim(&DocId::new(name)).await.unwrap();
    }
    let mut listed = Vec::new();
    while let Some(next) = log.docs(listed.last(), 1).await.unwrap().pop() {
        listed.push(next.doc);
    }
    assert_eq!(listed, ["C", "a", "b", "é"].map(DocId::new));
}

#[tokio::test]
async fn spec_livedoc_012_log_contract() {
    log_contract(&MemoryDocLog::default()).await;
    let (_dir, log) = sqlite_log();
    log_contract(&log).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_livedoc_012_log_contract_postgres() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres contract did not run");
        return;
    };
    let store = tokio::task::spawn_blocking(move || {
        let target = PostgresTarget {
            database: BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
            schema: format!("live_docs_{}", std::process::id()),
        };
        SqlStore::postgres(&target, SCHEMA, Epoch::new(1).unwrap()).unwrap()
    });
    log_contract(&SqlDocLog::new(store.await.unwrap())).await;
}

fn splice(at: usize, delete: usize, insert: &str) -> [Splice; 1] {
    [Splice {
        at,
        delete,
        insert: insert.into(),
    }]
}

#[test]
fn spec_livedoc_012_merge_contract() {
    for merge in merges() {
        let mut a = merge.open(WriterId::new(1)).unwrap();
        let mut b = merge.open(WriterId::new(2)).unwrap();
        let first = a.splice(&splice(0, 0, "a😀c")).unwrap().unwrap();
        let seen = b.inspect(&first).unwrap();
        assert_eq!(
            (seen.writers, seen.added_bytes),
            (vec![WriterId::new(1)], 6)
        );
        assert!(b.merge(&first).unwrap().is_some());
        assert_eq!(b.merge(&first).unwrap(), None);
        assert_eq!(b.inspect(&first).unwrap().writers, []);
        assert_eq!(b.splice(&[]).unwrap(), None);
        assert_eq!(b.splice(&splice(1, 0, "")).unwrap(), None);

        let from_a = a.splice(&splice(5, 1, "")).unwrap().unwrap();
        let from_b = b.splice(&splice(1, 0, "é")).unwrap().unwrap();
        let more = b.splice(&splice(3, 0, "f")).unwrap().unwrap();
        assert_eq!(a.merge(&more), Err(MergeRefusal::MissingChanges));
        a.merge(&from_b).unwrap();
        a.merge(&more).unwrap();
        b.merge(&from_a).unwrap();
        assert_eq!(a.text(), "aéf😀");
        assert_eq!(b.text(), a.text());

        let mut late = merge.open(WriterId::new(3)).unwrap();
        late.merge(&first).unwrap();
        let missing = a.lacking(Some(&late.state())).unwrap();
        assert!(!late
            .inspect(&missing)
            .unwrap()
            .writers
            .contains(&WriterId::new(1)));
        late.merge(&missing).unwrap();
        assert_eq!(late.text(), a.text());
        assert_eq!(late.merge(&a.lacking(None).unwrap()).unwrap(), None);
        let many = [0x80, 0x80, 0x80, 0x80, 0x01];
        assert_eq!(a.lacking(Some(&many)), Err(MergeRefusal::Malformed));
        assert_eq!(a.lacking(Some(b"\xff")), Err(MergeRefusal::Malformed));
        assert_eq!(a.merge(b"\xff"), Err(MergeRefusal::Malformed));
        assert_eq!(a.text(), "aéf😀");
    }
}

#[test]
fn prop_agent_edits_land_as_the_artifact_rule_lands_them() {
    let texts = ["", "a", "aa", "aba", "a b a", "é😀é", "one two two"];
    let pieces = ["", "a", "aa", "ba", "é", "😀", "two", "one"];
    for text in texts {
        for first in pieces {
            for second in pieces {
                let both = [(first, "a"), (second, "x")];
                let mine: Vec<TextEdit> = both.iter().map(text_edit).collect();
                let theirs: Vec<ArtifactEdit> = both.iter().map(artifact_edit).collect();
                let mine = locate(text, &mine);
                let mine = mine.map(|located| located.text.into_bytes());
                let theirs = ArtifactEdits::apply(text.as_bytes(), &theirs);
                assert_eq!(format!("{mine:?}"), format!("{theirs:?}"));
            }
        }
    }
    assert_eq!(MAX_EDITS, ArtifactEdits::MAX_EDITS);
}

fn text_edit((old, new): &(&str, &str)) -> TextEdit {
    TextEdit {
        old: old.to_string(),
        new: new.to_string(),
    }
}

fn artifact_edit((old, new): &(&str, &str)) -> ArtifactEdit {
    ArtifactEdit {
        old: old.to_string(),
        new: new.to_string(),
    }
}

fn unhex(text: &str) -> Vec<u8> {
    let pairs = (0..text.len()).step_by(2);
    let byte = |at| u8::from_str_radix(&text[at..at + 2], 16).unwrap();
    pairs.map(byte).collect()
}

#[test]
fn spec_livedoc_012_edits_from_real_yjs() {
    for (run, line) in include_str!("../fixtures/yjs-edits.txt")
        .lines()
        .enumerate()
    {
        let mut one_by_one = YrsMerge.open(WriterId::new(1)).unwrap();
        let mut at_once = YrsMerge.open(WriterId::new(2)).unwrap();
        let mut text = String::new();
        for part in line.split(' ') {
            if let Some(expected) = part.strip_prefix('=') {
                text = String::from_utf8(unhex(expected)).unwrap();
            } else if let Some(whole) = part.strip_prefix('+') {
                at_once.merge(&unhex(whole)).unwrap();
            } else {
                one_by_one.merge(&unhex(part)).unwrap();
            }
        }
        assert_eq!(one_by_one.text(), text, "run {run}");
        assert_eq!(at_once.text(), text, "run {run}");
        let mut copy = YrsMerge.open(WriterId::new(3)).unwrap();
        copy.merge(&one_by_one.lacking(None).unwrap()).unwrap();
        assert_eq!(copy.text(), text, "run {run}");
    }
}

#[test]
fn spec_livedoc_012_deleted_words_are_not_in_a_saved_copy() {
    let mut doc = YrsMerge.open(WriterId::new(1)).unwrap();
    let typed = doc.splice(&splice(0, 0, "keep secret keep")).unwrap();
    doc.splice(&splice(4, 7, "")).unwrap();
    let holds = |bytes: &[u8]| bytes.windows(6).any(|part| part == b"secret");
    assert!(holds(&typed.unwrap()));
    let copy = doc.lacking(None).unwrap();
    assert!(!holds(&copy));
    let mut server = YrsMerge.open(WriterId::new(2)).unwrap();
    server.merge(&copy).unwrap();
    assert_eq!(server.text(), "keep keep");
}
