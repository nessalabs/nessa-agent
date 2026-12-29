use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::application::Holding;
use nessa_cloud_client::{
    stand_in::{refusal, Fault},
    Arrival,
};
use nessa_cloud_contract::{Account, Refusal};

use super::seat::{account_record, Seat};
use crate::nessa_cloud::usage::{
    infrastructure::CloudAccountRecord, CloudUsageReader, UsageRefusal, UsageService,
};

pub const ACCOUNT: &str = "maya";

pub fn example() -> Account {
    account_record(ACCOUNT)
}

#[derive(Clone, Copy, Debug)]
enum Meanwhile {
    Nothing,
    Leaves,
    LeavesAndComesBack,
    SomebodyElse,
    Locks,
}

struct Answers {
    answer: Result<Account, UsageRefusal>,
    meanwhile: Meanwhile,
    seat: Arc<Seat>,
}

impl Answers {
    async fn happens(&self) {
        match self.meanwhile {
            Meanwhile::Nothing => {}
            Meanwhile::Leaves => {
                let signed_in = self.seat.signed_in.clone();
                tokio::spawn(async move { signed_in.ends().await });
                while !self.seat.signed_in.is_ending() {
                    tokio::task::yield_now().await;
                }
            }
            Meanwhile::LeavesAndComesBack => {
                self.seat.signs_in(ACCOUNT).await;
            }
            Meanwhile::SomebodyElse => {
                self.seat.signs_in("ravi").await;
            }
            Meanwhile::Locks => self.seat.access.locks(),
        }
    }
}

#[async_trait]
impl UsageService for Answers {
    async fn account(&self, _: &Arc<Holding>) -> Result<Account, UsageRefusal> {
        self.happens().await;
        self.answer.clone()
    }
}

fn reads(
    seat: Seat,
    answer: Result<Account, UsageRefusal>,
    meanwhile: Meanwhile,
) -> Arc<CloudUsageReader> {
    let connections = seat.held();
    let service = Answers {
        answer,
        meanwhile,
        seat: Arc::new(seat),
    };
    Arc::new(CloudUsageReader::new(connections, Arc::new(service)))
}

pub async fn reader(answer: Result<Account, UsageRefusal>) -> Arc<CloudUsageReader> {
    reads(Seat::of(ACCOUNT).await, answer, Meanwhile::Nothing)
}

#[tokio::test]
async fn usage_is_answered_only_for_the_sign_in_it_was_asked_for() {
    use Meanwhile::{Leaves, LeavesAndComesBack, Locks, Nothing, SomebodyElse};
    use UsageRefusal::{NotConnected, Unavailable, VaultLocked};
    let read = reader(Ok(example())).await.read().await;
    assert_eq!(read.unwrap().account, ACCOUNT);
    for (meanwhile, refusal) in [
        (Leaves, NotConnected),
        (LeavesAndComesBack, NotConnected),
        (SomebodyElse, NotConnected),
        (Locks, VaultLocked),
    ] {
        for answer in [Ok(example()), Err(Unavailable)] {
            let read = reads(Seat::of(ACCOUNT).await, answer, meanwhile);
            assert_eq!(read.read().await.unwrap_err(), refusal, "{meanwhile:?}");
        }
    }
    let read = reader(Err(Unavailable)).await.read().await;
    assert_eq!(read.unwrap_err(), Unavailable);
    let read = reads(Seat::of("ravi").await, Ok(example()), Nothing);
    assert_eq!(read.read().await.unwrap_err(), Unavailable);
}

#[tokio::test]
async fn usage_is_not_asked_without_a_sign_in() {
    let refused = |seat: Seat| async move {
        let read = reads(seat, Ok(example()), Meanwhile::Nothing).read().await;
        read.unwrap_err()
    };
    assert_eq!(refused(Seat::new()).await, UsageRefusal::NotConnected);
    let locked = Seat::of(ACCOUNT).await;
    locked.access.locks();
    assert_eq!(refused(locked).await, UsageRefusal::VaultLocked);
}

#[tokio::test]
async fn usage_is_the_services_record_of_the_account_or_a_reason() {
    let seat = Seat::of(ACCOUNT).await;
    let service = Arc::new(CloudAccountRecord(seat.calls.clone()));
    let reader = CloudUsageReader::new(seat.held(), service);
    assert_eq!(reader.read().await.unwrap(), example());
    let asked = seat.service.sent().pop().unwrap();
    assert_eq!(asked.target, "/_api/v1/accounts/me");

    let message = String::new;
    let html = Arrival {
        status: 200,
        body: b"<html>".to_vec(),
    };
    for fault in [
        Fault::NeverLeaves,
        Fault::AnswerTooLarge,
        Fault::Says(html),
        Fault::Says(refusal(403, Refusal::Forbidden { message: message() })),
        Fault::Says(refusal(400, Refusal::Unknown)),
    ] {
        seat.service.next([fault]);
        let read = reader.read().await;
        assert_eq!(read.unwrap_err(), UsageRefusal::Unavailable);
    }
    let sign_in = seat.token().unwrap().sign_in().to_owned();
    seat.service.remove(&sign_in);
    let read = reader.read().await;
    assert_eq!(read.unwrap_err(), UsageRefusal::NotConnected);
}
