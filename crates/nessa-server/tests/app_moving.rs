use nessa_shared_docs::application::{AppMoving, MovingProblem};
use nessa_shared_docs::infrastructure::{MovingLimits, ProcessAppMoving};

#[tokio::test]
async fn spec_shareddoc_015_the_gateway_program_moves_an_app() {
    let program = env!("CARGO_BIN_EXE_nessa");
    let moving = ProcessAppMoving::new(program.into(), MovingLimits::default());
    let empty = moving.moved(None, Vec::new(), true).await.unwrap();
    assert!(empty[8..].starts_with(b"nessa-live-copy/v1"));
    let damaged = b"damaged".to_vec().into();
    let answer = moving.moved(Some(damaged), Vec::new(), true).await;
    assert_eq!(answer.err(), Some(MovingProblem::SavedCopyUnreadable));
}
