use crate::served::{refusal, router, serve, Served};
use crate::world::{by, content, settle, World, DESK, LAPTOP, ME, PERSON};
use axum::Router;
use nessa_copies::application::{Copies, CopyReader, CopyService, NewPart};
use nessa_copies::domain::{CloudProblem, Place, SignedIn, Span};
use nessa_copies::infrastructure::HttpCopyService;
use nessa_copies::stand_ins::StandInSignIns;
use std::sync::Arc;
use std::time::Duration;

fn over_http(served: &Served, gateway: &str) -> SignedIn {
    SignedIn {
        account: ME.into(),
        gateway: gateway.into(),
        base: served.base.clone(),
        token: ME.to_owned().into(),
        span: Span::default(),
    }
}

fn through(world: &mut World, served: &Served, gateway: &str) {
    let signed_in = over_http(served, gateway);
    world.ports.sign_ins = Arc::new(StandInSignIns::new(Some(signed_in)));
    world.ports.service = Arc::new(HttpCopyService::new().unwrap());
}

#[tokio::test]
async fn the_whole_story_works_over_http() {
    let mut desk = World::new();
    let served = serve(router(desk.cloud.clone())).await;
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
    let service = HttpCopyService::new().unwrap();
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
        let served = serve(Router::new().fallback(move || async move { refusal(problem) })).await;
        let answer = service.start_copies(&over_http(&served, DESK), "r").await;
        assert_eq!(answer.unwrap_err(), problem);
    }
}

#[tokio::test]
async fn a_cloud_that_is_away_too_long_or_redirects_is_never_trusted() {
    let service = HttpCopyService::new().unwrap();
    let huge = Router::new().fallback(|| async { vec![b' '; 8 * 1024 * 1024 + 1] });
    let served = serve(huge).await;
    let answer = service.shelves(&over_http(&served, DESK), None).await;
    assert_eq!(answer.unwrap_err(), CloudProblem::Malformed);
    let elsewhere = || async { axum::response::Redirect::temporary("http://127.0.0.1:1/") };
    let served = serve(Router::new().fallback(elsewhere)).await;
    let answer = service.shelves(&over_http(&served, DESK), None).await;
    assert_eq!(answer.unwrap_err(), CloudProblem::Malformed);
    let gone = over_http(&served, DESK);
    drop(served);
    let away = SignedIn {
        base: "http://127.0.0.1:1".parse().unwrap(),
        ..gone
    };
    let answer = service.shelves(&away, None).await;
    assert_eq!(answer.unwrap_err(), CloudProblem::Unavailable);
}

#[tokio::test]
async fn ids_stay_inside_their_part_of_the_address() {
    let service = HttpCopyService::new().unwrap();
    let echo = |uri: axum::http::Uri| async move { uri.path().to_owned() };
    let served = serve(Router::new().fallback(echo)).await;
    let part = |artifact: &str| {
        let place = Place {
            owner: ME.into(),
            gateway: DESK.into(),
            artifact: artifact.into(),
        };
        let signed_in = over_http(&served, DESK);
        let service = &service;
        async move { service.part(&signed_in, &place, "sha256:1").await }
    };
    let path = part("a/../b?c#d").await.unwrap();
    let expected = "/_api/v1/copies/account_me/device_desk/a%2F..%2Fb%3Fc%23d/parts/sha256:1";
    assert_eq!(String::from_utf8(path).unwrap(), expected);
    assert!(part("..").await.is_err());
    assert!(part("").await.is_err());
}

#[tokio::test]
async fn a_part_may_take_longer_than_an_answer() {
    let slowly = || async {
        tokio::time::sleep(Duration::from_millis(600)).await;
        "{\"items\":[]}"
    };
    let router = Router::new().fallback(slowly);
    let served = serve(router).await;
    let service = HttpCopyService::answering_within(Duration::from_millis(200)).unwrap();
    let desk = over_http(&served, DESK);
    let answer = service.shelves(&desk, None).await;
    assert_eq!(answer.unwrap_err(), CloudProblem::Unavailable);
    let there = Place {
        owner: ME.into(),
        gateway: DESK.into(),
        artifact: "a".into(),
    };
    let part = NewPart {
        run: 1,
        attempt: 1,
        key_version: 1,
        digest: "sha256:0",
        sealed: b"sealed",
    };
    service.put_part(&desk, &there, part).await.unwrap();
}
