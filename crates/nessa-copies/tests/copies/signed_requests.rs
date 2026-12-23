use crate::served::{refusal, router};
use crate::world::{by, content, settle, signed_in, World, DESK, LAPTOP, ME, PERSON};
use axum::Router;
use nessa_cloud_client::stand_in::{Fault, StandInCloud};
use nessa_cloud_client::ServiceAddress;
use nessa_copies::application::{Copies, CopyReader, CopyService, SignedIn};
use nessa_copies::domain::{CloudProblem, Place};
use nessa_copies::infrastructure::CloudCopies;
use nessa_copies::stand_ins::StandInSignIns;
use std::sync::Arc;

fn serve(router: Router) -> StandInCloud {
    let address = ServiceAddress::read("https://cloud.example").unwrap();
    StandInCloud::routed(address, router)
}

fn signed_in_at(served: &StandInCloud, gateway: &str) -> SignedIn {
    SignedIn {
        calls: Arc::new(served.client_of(ME, gateway)),
        ..signed_in(ME, gateway)
    }
}

fn through(world: &mut World, served: &StandInCloud, gateway: &str) {
    let signed_in = signed_in_at(served, gateway);
    world.ports.sign_ins = Arc::new(StandInSignIns::new(Some(signed_in)));
    world.ports.service = Arc::new(CloudCopies);
}

#[tokio::test]
async fn the_whole_story_works_with_signed_requests() {
    let mut desk = World::new();
    let served = serve(router(desk.cloud.clone()));
    through(&mut desk, &served, DESK);
    let long = vec![5; 9 * 1024 * 1024];
    desk.source.write(PERSON, "a", long.clone());
    for name in ["b", "c", "d"] {
        desk.source.write(PERSON, name, vec![1]);
    }
    let copies = Copies::new(desk.ports.clone());
    copies.set(by(), "on", true).await.unwrap();
    settle(&copies).await;
    let mut laptop = World::beside(desk.cloud.clone(), desk.keys.clone(), LAPTOP);
    through(&mut laptop, &served, LAPTOP);
    let reader = CopyReader::new(laptop.ports.clone());
    assert_eq!(reader.computers(None).await.unwrap().0[0].copies, 4);
    let first = reader.list(DESK, None).await.unwrap();
    let second = reader.list(DESK, first.next.as_deref()).await.unwrap();
    assert_eq!((first.rows.len(), second.rows.len()), (2, 2));
    assert!(content(&reader, DESK, "a", 1).await == long);
    desk.source.delete("b");
    settle(&copies).await;
    assert_eq!(desk.cloud.copies_held(), 3);
    desk.clock.advance(7 * 60 * 60 * 1000);
    settle(&copies).await;
    copies.set(by(), "off", false).await.unwrap();
    settle(&copies).await;
    assert_eq!(desk.cloud.copies_held(), 0);
}

#[tokio::test]
async fn each_refusal_keeps_its_meaning() {
    for problem in [
        CloudProblem::Unavailable,
        CloudProblem::SlowDown { seconds: 7 },
        CloudProblem::SignInRequired,
        CloudProblem::Paused,
        CloudProblem::CopiesStopped,
        CloudProblem::AttemptReplaced,
        CloudProblem::Changed,
        CloudProblem::KeyReplaced,
        CloudProblem::AccountKeyReplaced,
        CloudProblem::PartsMissing,
        CloudProblem::LimitReached,
        CloudProblem::NotFound,
        CloudProblem::CursorExpired,
        CloudProblem::Malformed,
        CloudProblem::Refused {
            code: "proof_refused",
        },
    ] {
        let served = serve(Router::new().fallback(move || async move { refusal(problem) }));
        let answer = CloudCopies
            .start_copies(&signed_in_at(&served, DESK), "r")
            .await;
        assert_eq!(answer.unwrap_err(), problem);
    }
}

#[tokio::test]
async fn a_cloud_that_is_away_or_says_too_much_is_never_trusted() {
    let served = serve(Router::new());
    let desk = signed_in_at(&served, DESK);
    for (fault, problem) in [
        (Fault::AnswerTooLarge, CloudProblem::Malformed),
        (Fault::NeverLeaves, CloudProblem::Unavailable),
        (Fault::LosesTheAnswer, CloudProblem::Unavailable),
    ] {
        served.next([fault]);
        let answer = CloudCopies.shelves(&desk, None).await;
        assert_eq!(answer.unwrap_err(), problem);
    }
}

#[tokio::test]
async fn ids_stay_inside_their_part_of_the_address() {
    let echo = |uri: axum::http::Uri| async move { uri.path().to_owned() };
    let served = serve(Router::new().fallback(echo));
    let part = |artifact: &str| {
        let place = Place {
            owner: ME.into(),
            gateway: DESK.into(),
            artifact: artifact.into(),
        };
        let signed_in = signed_in_at(&served, DESK);
        async move { CloudCopies.part(&signed_in, &place, "sha256:1").await }
    };
    let path = part("a/../b?c#d").await.unwrap();
    let expected = "/_api/v1/copies/account_me/device_desk/a%2F..%2Fb%3Fc%23d/parts/sha256:1";
    assert_eq!(String::from_utf8(path).unwrap(), expected);
    assert!(part("..").await.is_err());
    assert!(part("").await.is_err());
}
