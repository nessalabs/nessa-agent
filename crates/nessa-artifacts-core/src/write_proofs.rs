use crate::{
    decide_write, room_left, Refusal, Standing, Target, WholeWriter, WriteAsk, WriteDecision,
    MAX_ARTIFACT_BYTES, MAX_CHAT_BYTES, MAX_CHAT_LINKS, MAX_OWNER_BYTES, MAX_VERSIONS,
};

#[kani::proof]
fn proof_artstore_005() {
    let ask: WriteAsk = kani::any();
    let standing: Standing<u8> = kani::any();
    let room = standing.room;
    let decision = decide_write(ask, standing);

    if standing.chat_gone {
        assert_eq!(decision, WriteDecision::Refused(Refusal::ChatGone));
    } else if let Some(kept) = standing.kept {
        assert_eq!(
            decision,
            if kept.same_ask {
                WriteDecision::Answered(kept.answer)
            } else {
                WriteDecision::Refused(Refusal::RequestConflict)
            }
        );
    }
    match decision {
        WriteDecision::Answered(answer) => {
            assert!(standing
                .kept
                .is_some_and(|kept| kept.answer == answer && kept.same_ask))
        }
        WriteDecision::Unchanged { newest } => match standing.target {
            Target::Listed {
                newest: listed,
                same_bytes,
                ..
            } => assert!(same_bytes && newest == listed && !standing.comment_gone),
            _ => unreachable!(),
        },
        WriteDecision::Create => {
            assert_eq!(standing.target, Target::New);
            assert_eq!(ask, WriteAsk::Publish);
            assert!(room.chat_links < MAX_CHAT_LINKS);
            assert!(room.size <= MAX_ARTIFACT_BYTES);
            assert!(room.held.chat + room.size <= MAX_CHAT_BYTES);
            assert!(room.held.owner + room.size <= MAX_OWNER_BYTES);
        }
        WriteDecision::Add { version } => {
            let Target::Listed {
                newest,
                document,
                same_bytes,
            } = standing.target
            else {
                unreachable!()
            };
            assert!(!same_bytes && !standing.comment_gone);
            assert_eq!(version, newest + 1);
            assert!(version <= MAX_VERSIONS);
            assert!(room.held.artifact + room.size <= MAX_ARTIFACT_BYTES);
            assert!(room.held.chat + room.size <= MAX_CHAT_BYTES);
            assert!(room.held.owner + room.size <= MAX_OWNER_BYTES);
            match ask {
                WriteAsk::Publish => assert!(!document),
                WriteAsk::Whole { base, by, replaces } => {
                    assert_eq!(base, newest);
                    assert!(by != WholeWriter::Agent || !document || replaces);
                    assert!(by != WholeWriter::Person || document);
                }
                WriteAsk::Patch { from } => {
                    assert_eq!(from, newest);
                    assert!(document);
                }
            }
        }
        WriteDecision::Refused(_) => {}
    }
    kani::cover!(matches!(decision, WriteDecision::Answered(_)));
    kani::cover!(matches!(decision, WriteDecision::Unchanged { .. }));
    kani::cover!(matches!(decision, WriteDecision::Create));
    kani::cover!(matches!(decision, WriteDecision::Add { .. }));
    kani::cover!(decision == WriteDecision::Refused(Refusal::ChatGone));
    kani::cover!(decision == WriteDecision::Refused(Refusal::RequestConflict));
    kani::cover!(decision == WriteDecision::Refused(Refusal::NotFound));
    kani::cover!(decision == WriteDecision::Refused(Refusal::CommentGone));
    kani::cover!(decision == WriteDecision::Refused(Refusal::Stale));
    kani::cover!(decision == WriteDecision::Refused(Refusal::Moved));
    kani::cover!(decision == WriteDecision::Refused(Refusal::ReplaceRequired));
    kani::cover!(decision == WriteDecision::Refused(Refusal::NotADocument));
    kani::cover!(decision == WriteDecision::Refused(Refusal::VersionCap));
    kani::cover!(decision == WriteDecision::Refused(Refusal::Quota));
    kani::cover!(decision == WriteDecision::Refused(Refusal::OwnerFull));
    kani::cover!(decision == WriteDecision::Refused(Refusal::LinksFull));
}

#[kani::proof]
fn proof_artstore_015() {
    let ask: WriteAsk = kani::any();
    let standing: Standing<u8> = kani::any();
    let Target::Listed { newest, .. } = standing.target else {
        return;
    };
    let left = room_left(newest, standing.room.held);
    let holds = left.versions > 0 && standing.room.size <= left.bytes;
    let decision = decide_write(ask, standing);
    match decision {
        WriteDecision::Add { .. } => assert!(holds),
        WriteDecision::Refused(Refusal::VersionCap) => assert_eq!(left.versions, 0),
        WriteDecision::Refused(Refusal::Quota | Refusal::OwnerFull) => {
            assert!(standing.room.size == 0 || standing.room.size > left.bytes)
        }
        _ => {}
    }
    kani::cover!(matches!(decision, WriteDecision::Add { .. }) && standing.room.size == left.bytes);
    kani::cover!(decision == WriteDecision::Refused(Refusal::VersionCap));
    kani::cover!(decision == WriteDecision::Refused(Refusal::Quota));
    kani::cover!(decision == WriteDecision::Refused(Refusal::OwnerFull));
}
