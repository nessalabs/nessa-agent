use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_sign_in::application::{Over, Session, SignIn, SignIns, SignedIn, StoreProblem};
use nessa_account_sign_in::infrastructure::stand_in::{sign_in_of, StandInSignIns};
use nessa_cloud_client::DeviceToken;
use tokio::sync::Notify;
use tokio::time::{sleep, timeout, Instant};

fn account(number: u8) -> String {
    format!("user_{number}")
}

fn device(number: u8) -> String {
    format!("device_{number:032x}")
}

fn sign_in(session: Session) -> SignIn {
    sign_in_of(&session.account, &session.device)
}

#[derive(Default)]
struct Pause {
    reached: Notify,
    go_on: Notify,
}

fn session(person: u8) -> Session {
    Session {
        account: account(person),
        device: device(1),
    }
}

fn seat() -> (Arc<StandInSignIns>, Arc<SignedIn>) {
    let kept = Arc::new(StandInSignIns::of(Some(sign_in(session(1)))));
    (kept.clone(), Arc::new(SignedIn::new(kept)))
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_nothing_begins_once_signing_out_has() {
    let (kept, signed_in) = seat();
    let pass = signed_in.pass().await.unwrap().unwrap();
    signed_in.ends().await;
    assert_eq!(pass.still(), Err(Over::SignedOut));
    assert_eq!(pass.holds().err(), Some(Over::SignedOut));
    assert!(signed_in.pass().await.unwrap().is_none());
    assert!(signed_in.present().is_none());
    kept.now(None);
    signed_in.changes();
    assert!(signed_in.pass().await.unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_a_sign_out_that_failed_gives_a_new_pass() {
    let (_, signed_in) = seat();
    let earlier = signed_in.pass().await.unwrap().unwrap();
    signed_in.ends().await;
    signed_in.changes();
    let later = signed_in.pass().await.unwrap().unwrap();
    assert!(later.number() > earlier.number());
    assert_eq!(earlier.holds().err(), Some(Over::SignedOut));
    assert!(later.holds().is_ok());
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_signing_out_waits_for_work_that_had_begun() {
    let (_, signed_in) = seat();
    let holding = signed_in.pass().await.unwrap().unwrap().holds().unwrap();
    let began = Instant::now();
    let working = tokio::spawn(async move {
        let work = holding.while_it_lasts(sleep(Duration::from_secs(4))).await;
        (work, holding.still(), holding.may_go_on())
    });
    tokio::task::yield_now().await;
    signed_in.ends().await;
    assert_eq!(began.elapsed(), Duration::from_secs(4));
    let ended = working.await.unwrap();
    assert_eq!(ended, (Ok(()), Ok(()), Err(Over::SignedOut)));
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_work_that_takes_too_long_is_stopped() {
    let (_, signed_in) = seat();
    let holding = signed_in.pass().await.unwrap().unwrap().holds().unwrap();
    let began = Instant::now();
    let working =
        tokio::spawn(async move { holding.while_it_lasts(sleep(Duration::from_secs(60))).await });
    tokio::task::yield_now().await;
    signed_in.ends().await;
    assert_eq!(began.elapsed(), Duration::from_secs(10));
    assert_eq!(working.await.unwrap(), Err(Over::SignedOut));
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_work_that_never_stops_does_not_keep_anybody_signed_in() {
    let (_, signed_in) = seat();
    let holding = signed_in.pass().await.unwrap().unwrap().holds().unwrap();
    let began = Instant::now();
    signed_in.ends().await;
    assert_eq!(began.elapsed(), Duration::from_secs(12));
    assert_eq!(holding.still(), Err(Over::SignedOut));
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_who_lets_go_late_does_not_let_go_for_the_next_person() {
    let (kept, signed_in) = seat();
    let earlier = signed_in.pass().await.unwrap().unwrap().holds().unwrap();
    kept.now(Some(sign_in(session(2))));
    signed_in.changes();
    let pass = signed_in.pass().await.unwrap().unwrap();
    assert_eq!(pass.session().account, account(2));
    let theirs = pass.holds().unwrap();
    drop(earlier);
    let began = Instant::now();
    let out = tokio::spawn(async move { signed_in.ends().await });
    sleep(Duration::from_secs(3)).await;
    drop(theirs);
    out.await.unwrap();
    assert_eq!(began.elapsed(), Duration::from_secs(3));
}

struct SlowSignIns {
    pause: Pause,
    waits: AtomicBool,
}

#[async_trait]
impl SignIns for SlowSignIns {
    fn generation(&self) -> Option<u64> {
        Some(1)
    }

    async fn read(&self) -> Result<Option<(u64, SignIn)>, StoreProblem> {
        if self.waits.swap(false, Ordering::SeqCst) {
            self.pause.reached.notify_one();
            self.pause.go_on.notified().await;
            Ok(Some((1, sign_in(session(1)))))
        } else {
            Ok(Some((1, sign_in(session(2)))))
        }
    }

    async fn keeps(&self, _: u64, _: &DeviceToken) -> Result<(), StoreProblem> {
        Ok(())
    }

    fn refused(&self, _: u64, _: &DeviceToken) {}
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_a_sign_in_read_before_signing_out_gives_no_pass_during_it() {
    let slow = Arc::new(SlowSignIns {
        pause: Pause::default(),
        waits: AtomicBool::new(true),
    });
    let signed_in = SignedIn::new(slow.clone());
    let (pass, ()) = tokio::join!(signed_in.pass(), async {
        slow.pause.reached.notified().await;
        signed_in.ends().await;
        slow.pause.go_on.notify_one();
    });
    assert!(pass.unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_signing_out_frees_who_waits_to_read_the_sign_in() {
    let slow = Arc::new(SlowSignIns {
        pause: Pause::default(),
        waits: AtomicBool::new(true),
    });
    let signed_in = SignedIn::new(slow.clone());
    let (pass, ()) = tokio::join!(timeout(Duration::from_secs(1), signed_in.pass()), async {
        slow.pause.reached.notified().await;
        signed_in.ends().await;
    });
    assert!(pass.expect("still waits").unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_013_a_sign_in_read_before_signing_out_is_forgotten_after_it() {
    let slow = Arc::new(SlowSignIns {
        pause: Pause::default(),
        waits: AtomicBool::new(true),
    });
    let signed_in = SignedIn::new(slow.clone());
    let (pass, ()) = tokio::join!(signed_in.pass(), async {
        slow.pause.reached.notified().await;
        signed_in.ends().await;
        signed_in.changes();
        tokio::task::yield_now().await;
        slow.pause.go_on.notify_one();
    });
    assert!(pass.unwrap().is_none());
    let now = signed_in.pass().await.unwrap().unwrap();
    assert_eq!(now.session(), &session(2));
}
