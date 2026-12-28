use super::*;

fn elsewhere(work: StoreWork) -> PortFuture<'static, (), StoreWorkLost> {
    Box::pin(async move { std::thread::spawn(work).join().map_err(|_| StoreWorkLost) })
}

fn never(_work: StoreWork) -> PortFuture<'static, (), StoreWorkLost> {
    Box::pin(async { Err(StoreWorkLost) })
}

fn forgets(_work: StoreWork) -> PortFuture<'static, (), StoreWorkLost> {
    Box::pin(async { Ok(()) })
}

#[tokio::test]
async fn work_changes_the_store_and_its_answer_comes_back() {
    let store = HeldStore::new(1, elsewhere);
    let before = store.away(|held| std::mem::replace(held, 2)).await;
    assert_eq!(before, Ok(1));
    assert_eq!(store.lock().map(|held| *held), Ok(2));
}

#[tokio::test]
async fn work_that_never_ran_is_lost() {
    for runner in [never as StoreRunner, forgets] {
        let store = HeldStore::new(1, runner);
        assert_eq!(store.away(|held| *held).await, Err(StoreWorkLost));
        assert_eq!(store.lock().map(|held| *held), Ok(1));
    }
}

#[tokio::test]
async fn work_that_broke_is_lost_and_so_is_all_after_it() {
    let store = HeldStore::new(1, elsewhere);
    let broken = store.away(|_| -> u8 { panic!("the store broke") });
    assert_eq!(broken.await, Err(StoreWorkLost));
    assert_eq!(store.away(|held| *held).await, Err(StoreWorkLost));
    assert_eq!(store.lock().map(|held| *held), Err(StoreWorkLost));
}
