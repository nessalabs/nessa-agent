use crate::chat_state::{ChatFacts, ChatState};

#[kani::proof]
fn proof_pview_002() {
    let chat = ChatFacts {
        question_open: kani::any(),
        review_open: kani::any(),
        running: kani::any(),
        archived: kani::any(),
    };
    let state = chat.state();
    let waits = chat.question_open || chat.review_open;
    assert_eq!(state == ChatState::Waiting, waits);
    assert_eq!(state == ChatState::Working, !waits && chat.running);
    assert_eq!(
        state == ChatState::Archived,
        !waits && !chat.running && chat.archived
    );
    assert_eq!(
        state == ChatState::Idle,
        !waits && !chat.running && !chat.archived
    );
    kani::cover!(
        state == ChatState::Waiting && chat.running,
        "asks while it works"
    );
    kani::cover!(
        state == ChatState::Waiting && chat.archived,
        "asks while archived"
    );
    kani::cover!(state == ChatState::Working, "working");
    kani::cover!(state == ChatState::Idle, "idle");
    kani::cover!(state == ChatState::Archived, "archived");
}
