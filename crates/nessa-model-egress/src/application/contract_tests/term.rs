use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use nessa_deployment::application::Revision;
use nessa_deployment::{Epoch, LeaseTerm};

use super::incarnation;
use crate::application::{EpochError, EpochView};

pub struct TermUnderTest {
    pub view: Arc<dyn EpochView>,
    pub row: Arc<Mutex<Result<Option<LeaseTerm>, EpochError>>>,
    pub wake: Sender<Revision>,
}

fn term(store: u8, epoch: u64) -> Option<LeaseTerm> {
    Some(LeaseTerm {
        store: incarnation(store),
        epoch: Epoch::new(epoch).unwrap(),
    })
}

fn set(test: &TermUnderTest, value: Result<Option<LeaseTerm>, EpochError>) {
    *test.row.lock().unwrap() = value;
}

pub async fn epoch_view_suite(fresh: impl Fn() -> TermUnderTest) {
    let test = fresh();
    set(&test, Ok(term(1, 3)));
    assert_eq!(test.view.current().await.unwrap(), term(1, 3));
    set(&test, Ok(term(1, 2)));
    assert_eq!(
        test.view.refresh().await.unwrap(),
        term(1, 3),
        "never backwards within one incarnation"
    );
    set(&test, Ok(term(2, 1)));
    test.wake.send(Revision::new(1)).unwrap();
    assert_eq!(
        test.view.current().await.unwrap(),
        term(2, 1),
        "a wake on the lease scope makes the next read go to the row"
    );

    let test = fresh();
    set(&test, Err(EpochError::Unavailable("down".into())));
    assert!(
        test.view.current().await.is_err(),
        "unavailable is an error, never no leader"
    );
    set(&test, Ok(term(1, 1)));
    assert_eq!(test.view.current().await.unwrap(), term(1, 1));
    set(&test, Ok(term(1, 4)));
    assert_eq!(test.view.refresh().await.unwrap(), term(1, 4));
}
