use crate::{
    decide_link, decide_release, LinkDecision, LinkFacts, Refusal, Release, ReleaseFacts,
    MAX_CHAT_LINKS,
};

#[kani::proof]
fn proof_artstore_008() {
    let facts: ReleaseFacts = kani::any();
    let release = decide_release(facts);
    let deletes = release == Release::Delete;
    assert_eq!(
        deletes,
        facts.delete_asked && facts.same_owner && facts.other_chats == 0
    );
    kani::cover!(deletes);
    kani::cover!(!deletes && facts.delete_asked);
    kani::cover!(!deletes && !facts.delete_asked);
}

#[kani::proof]
fn proof_artstore_006() {
    let facts: LinkFacts = kani::any();
    let decision = decide_link(facts);
    if let LinkDecision::Link { named } = decision {
        assert!(!facts.chat_gone && facts.artifact_there && !facts.linked);
        assert!(facts.chat_links < MAX_CHAT_LINKS);
        assert_eq!(named, !facts.name_taken);
    }
    if decision == LinkDecision::Unchanged {
        assert!(facts.linked && facts.artifact_there && !facts.chat_gone);
    }
    kani::cover!(decision == LinkDecision::Unchanged);
    kani::cover!(decision == LinkDecision::Link { named: true });
    kani::cover!(decision == LinkDecision::Link { named: false });
    kani::cover!(decision == LinkDecision::Refused(Refusal::ChatGone));
    kani::cover!(decision == LinkDecision::Refused(Refusal::NotFound));
    kani::cover!(decision == LinkDecision::Refused(Refusal::LinksFull));
}
