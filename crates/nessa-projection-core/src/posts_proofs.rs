use crate::posts::{PostedTurn, TurnShows};

#[kani::proof]
fn proof_post_002() {
    let turn = PostedTurn {
        ended: kani::any(),
        by_person: kani::any(),
        wrote_at: kani::any(),
        posted_at: kani::any(),
    };
    let shows = turn.shows();
    let owed = turn.by_person || turn.wrote_at.is_some();
    let answered = match (turn.posted_at, turn.wrote_at) {
        (Some(posted), Some(wrote)) => posted > wrote,
        (posted, None) => posted.is_some(),
        (None, Some(_)) => false,
    };
    assert_eq!(shows == TurnShows::Working, !turn.ended);
    if turn.ended {
        assert_eq!(shows == TurnShows::Reply, owed && !answered);
        assert_eq!(shows == TurnShows::Posts, !owed || answered);
    }
    kani::cover!(shows == TurnShows::Working, "still working");
    kani::cover!(
        shows == TurnShows::Reply && turn.posted_at.is_some(),
        "posted too early"
    );
    kani::cover!(
        shows == TurnShows::Posts && turn.wrote_at.is_some(),
        "answered after"
    );
    kani::cover!(
        shows == TurnShows::Posts && turn.posted_at.is_none(),
        "ended silently"
    );
}
