use super::*;

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_002_a_person_signs_the_phone_in() {
    let world = World::new();
    assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
    let service = world.service.clone();
    let sheet = Sheet(move |page: &Url| {
        assert_eq!(page.host_str(), Some("web.example"));
        assert_eq!(page.path(), "/device");
        assert_eq!(asked(page, "kind"), "phone");
        assert_eq!(asked(page, "name"), "Ann’s iPhone");
        assert_eq!(asked(page, "returnTo"), CALLBACK);
        assert!(asked(page, "device").starts_with("device_"));
        Some(approved(&service, ANN, page))
    });
    let account = world.phone.sign_in(&sheet, " Ann’s iPhone ").await.unwrap();
    assert_eq!(account, signed_in(ANN));
    assert_eq!(world.phone.account().unwrap(), signed_in(ANN));
    let rows = world.service.devices_of(ANN);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].kind, DeviceKind::Phone);
    assert_eq!(rows[0].name, "Ann’s iPhone");
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_002_every_way_the_page_ends_is_told_apart() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    let service = world.service.clone();
    type Answers = Box<dyn Fn(&Url) -> Option<String> + Send + Sync>;
    let state = |page: &Url| asked(page, "state");
    let ends: Vec<(Answers, CloudFailure)> = vec![
        (Box::new(|_| None), CloudFailure::NotFinished),
        (
            Box::new(move |page| {
                Some(back(&[("state", &state(page)), ("error", "access_denied")]))
            }),
            CloudFailure::Refused,
        ),
        (
            Box::new(move |page| Some(back(&[("state", &state(page)), ("error", "other")]))),
            CloudFailure::InvalidAnswer,
        ),
        (
            Box::new(move |page| Some(back(&[("state", &state(page))]))),
            CloudFailure::InvalidAnswer,
        ),
        (
            Box::new({
                let service = service.clone();
                move |page| {
                    let (_, answer) = service.answer_page(BEN, page, &SystemEntropy);
                    Some(back(&[("state", "another"), ("answer", &answer)]))
                }
            }),
            CloudFailure::InvalidAnswer,
        ),
        (
            Box::new(move |page| Some(back(&[("state", &state(page)), ("answer", "AAAA")]))),
            CloudFailure::InvalidAnswer,
        ),
        (
            Box::new({
                let service = service.clone();
                move |page| Some(approved(&service, BEN, page).replace("cloud/callback", "other"))
            }),
            CloudFailure::InvalidAnswer,
        ),
    ];
    let sent = world.sent();
    for (answers, failure) in ends {
        let ended = world.phone.sign_in(&Sheet(answers), "iPhone").await;
        assert_eq!(ended, Err(failure));
        assert_eq!(world.phone.account().unwrap(), signed_in(ANN));
    }
    assert_eq!(world.sent(), sent);
    world.service.next([Fault::Says(refusal(404, not_found()))]);
    assert_eq!(world.sign_in(BEN).await, Err(CloudFailure::TooLate));
    assert_eq!(world.phone.devices().await.unwrap().len(), 1);
}

#[test]
fn spec_phonecloud_002_a_name_the_page_would_refuse_is_iphone() {
    for (raw, name) in [
        ("  Ann’s iPhone \n", "Ann’s iPhone"),
        ("📱", "📱"),
        ("", "iPhone"),
        ("\u{200b}\u{2060}", "iPhone"),
        ("\u{2800} \u{3164}", "iPhone"),
        ("a\u{202e}b", "iPhone"),
        ("a\nb", "iPhone"),
    ] {
        assert_eq!(phone_name(raw), name, "{raw:?}");
    }
    let long = "é".repeat(60);
    assert_eq!(phone_name(&long), "é".repeat(32));
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_003_signing_out_ends_a_sign_in_that_waits() {
    for was_signed_in in [false, true] {
        let world = World::new();
        if was_signed_in {
            world.sign_in(ANN).await.unwrap();
        }
        let (service, phone) = (world.service.clone(), world.phone.clone());
        let sheet = Sheet(move |page: &Url| {
            phone.sign_out().unwrap();
            Some(approved(&service, ANN, page))
        });
        assert_eq!(
            world.phone.sign_in(&sheet, "iPhone").await,
            Err(CloudFailure::Superseded)
        );
        assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
        world.phone.finish_signing_out().await.unwrap();
        assert_eq!(world.rows(ANN), Vec::<String>::new());
    }
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_003_signing_out_while_finishing_ends_that_sign_in_too() {
    let world = World::new();
    world.service.next([Fault::LosesTheAnswer]);
    let sheet = world.says_yes(ANN);
    let signing_in = world.phone.sign_in(&sheet, "iPhone");
    tokio::pin!(signing_in);
    while world.rows(ANN).is_empty() {
        tokio::select! {
            biased;
            _ = &mut signing_in => panic!("the first answer is lost"),
            () = tokio::task::yield_now() => {}
        }
    }
    world.phone.sign_out().unwrap();
    assert_eq!(signing_in.await, Err(CloudFailure::Superseded));
    assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
    assert_eq!(world.rows(ANN).len(), 1);
    world.phone.finish_signing_out().await.unwrap();
    assert_eq!(world.rows(ANN), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_003_a_later_sign_in_takes_over() {
    let world = World::new();
    let (service, phone) = (world.service.clone(), world.phone.clone());
    let earlier = Sheet(move |page: &Url| {
        let later = Sheet({
            let service = service.clone();
            move |page: &Url| Some(approved(&service, BEN, page))
        });
        let signed_in_later = futures_now(phone.sign_in(&later, "iPhone"));
        assert_eq!(signed_in_later, Ok(signed_in(BEN)));
        Some(approved(&service, ANN, page))
    });
    assert_eq!(
        world.phone.sign_in(&earlier, "iPhone").await,
        Err(CloudFailure::Superseded)
    );
    assert_eq!(world.phone.account().unwrap(), signed_in(BEN));
    assert_eq!(world.rows(ANN), Vec::<String>::new());
    assert_eq!(world.rows(BEN).len(), 1);
}

fn futures_now<Work: std::future::Future>(work: Work) -> Work::Output {
    let mut work = std::pin::pin!(work);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    for _ in 0..1_000 {
        if let std::task::Poll::Ready(done) = work.as_mut().poll(&mut context) {
            return done;
        }
    }
    panic!("the work waits for something")
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_003_a_finished_sign_in_is_kept_although_another_began() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.service.next([Fault::LosesTheAnswer]);
    let sheet = world.says_yes(ANN);
    let finishing = world.phone.sign_in(&sheet, "iPhone");
    tokio::pin!(finishing);
    let sent = world.sent();
    while world.sent() == sent {
        tokio::select! {
            biased;
            _ = &mut finishing => panic!("the first answer is lost"),
            () = tokio::task::yield_now() => {}
        }
    }
    let closed = Sheet(|_: &Url| None);
    assert_eq!(
        world.phone.sign_in(&closed, "iPhone").await,
        Err(CloudFailure::NotFinished)
    );
    assert_eq!(finishing.await, Ok(signed_in(ANN)));
    assert_eq!(world.phone.devices().await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_003_a_step_that_is_not_saved_did_not_happen() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.keychain.is_full.store(true, Ordering::SeqCst);
    assert_eq!(world.phone.sign_out(), Err(CloudFailure::Store));
    assert_eq!(world.phone.account().unwrap(), signed_in(ANN));
    assert_eq!(world.phone.devices().await.unwrap().len(), 1);
    let sent = world.sent();
    assert_eq!(world.sign_in(BEN).await, Err(CloudFailure::Store));
    assert_eq!(world.sent(), sent);
    assert_eq!(world.phone.account().unwrap(), signed_in(ANN));
    world.keychain.is_full.store(false, Ordering::SeqCst);
    world.restart();
    assert_eq!(world.phone.account().unwrap(), signed_in(ANN));
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_003_a_sign_out_that_is_not_saved_stops_no_sign_in() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    let (service, phone, keychain) = (
        world.service.clone(),
        world.phone.clone(),
        world.keychain.clone(),
    );
    let sheet = Sheet(move |page: &Url| {
        keychain.is_full.store(true, Ordering::SeqCst);
        assert_eq!(phone.sign_out(), Err(CloudFailure::Store));
        keychain.is_full.store(false, Ordering::SeqCst);
        Some(approved(&service, ANN, page))
    });
    assert_eq!(
        world.phone.sign_in(&sheet, "iPhone").await,
        Ok(signed_in(ANN))
    );
    assert_eq!(world.phone.devices().await.unwrap().len(), 1);
}
