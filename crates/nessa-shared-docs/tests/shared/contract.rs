use crate::served::{over_http, people_served};
use crate::world::{OWNER, PAGE};
use nessa_cloud_contract::{
    ChangePart, EndReason, Held, KeyRef, LiveContent, LiveMessage, LiveMessageRequest, LiveRefusal,
    Member, MemberPage, MemberState, Mode, PageRole, Refusal, RoomKeyRequest,
};
use nessa_shared_docs::application::{
    digest_of, JoinedPeople, LiveService, NewContent, NotKnown, PagePeople, RoomLine,
    ServiceProblem,
};
use nessa_shared_docs::stand_ins::{Fault, StandInLive};
use std::collections::BTreeSet;
use std::sync::Arc;

struct Case {
    control: StandInLive,
    room: String,
    owner: Arc<dyn LiveService>,
    zoe: Arc<dyn LiveService>,
}

async fn cases(mode: Mode) -> Vec<Case> {
    let mut cases = Vec::new();
    for is_real in [false, true] {
        let control = StandInLive::new(OWNER);
        let room = control.publish(PAGE, mode);
        control.invite(PAGE, "zoe", PageRole::Edit);
        let mut services: Vec<Arc<dyn LiveService>> = if is_real {
            over_http(&control, &[OWNER, "zoe"]).await
        } else {
            vec![
                Arc::new(control.clone()),
                Arc::new(control.as_account("zoe")),
            ]
        };
        let zoe = services.pop().unwrap();
        let owner = services.pop().unwrap();
        cases.push(Case {
            control,
            room,
            owner,
            zoe,
        });
    }
    cases
}

fn refused<T>(answer: Result<T, ServiceProblem>) -> Refusal {
    match answer {
        Err(ServiceProblem::Refused(refusal)) => *refusal,
        _ => panic!("not refused"),
    }
}

async fn joined(service: &dyn LiveService, room: &str, held: Option<Held>) -> RoomLine {
    let mut line = service.connect(room).await.unwrap();
    let join = LiveMessageRequest::Join {
        held,
        release: None,
        guest_name: None,
        agent: None,
    };
    line.send.send(join).await.unwrap();
    let first = line.receive.recv().await;
    assert!(
        matches!(first, Some(LiveMessage::Joined { .. })),
        "{first:?}"
    );
    line
}

fn change(request: &str) -> LiveMessageRequest {
    LiveMessageRequest::Change {
        request_id: request.into(),
        part: ChangePart::Content,
        content: LiveContent::Open {
            data: "AAEC".into(),
        },
        as_host: None,
    }
}

#[tokio::test]
async fn spec_shareddoc_011_port_contract_page() {
    for case in cases(Mode::Private).await {
        let page = case.owner.page(PAGE).await.unwrap();
        assert_eq!((page.room, page.role), (case.room, Some(PageRole::Owner)));
        assert_eq!(case.zoe.page(PAGE).await.unwrap().waits_for_content, None);
        let missing = refused(case.owner.page("page_2").await);
        assert!(matches!(missing, Refusal::NotFound { .. }));
        case.control.remove(PAGE, "zoe");
        let removed = refused(case.zoe.page(PAGE).await);
        assert!(matches!(removed, Refusal::NotFound { .. }));
    }
}

#[tokio::test]
async fn spec_shareddoc_011_port_contract_key() {
    for case in cases(Mode::Private).await {
        let request = RoomKeyRequest {
            request_id: "request_1".into(),
            revision: 1,
            key: KeyRef {
                key: "key_1".into(),
                version: 1,
            },
        };
        let theirs = refused(case.zoe.set_key(&case.room, &request).await);
        assert!(matches!(theirs, Refusal::NotFound { .. }));
        let page = case.owner.set_key(&case.room, &request).await.unwrap();
        assert_eq!(page.key, Some(request.key.clone()));
        let late = refused(case.owner.set_key(&case.room, &request).await);
        assert!(matches!(late, Refusal::Changed { current: 2, .. }));
    }
}

#[tokio::test]
async fn spec_shareddoc_011_port_contract_content() {
    for case in cases(Mode::Public).await {
        let bytes = vec![7; 300_000];
        let digest = digest_of(&bytes);
        let wrong = case.owner.upload(&case.room, &digest, vec![1]).await;
        assert!(matches!(refused(wrong), Refusal::WrongDigest { .. }));
        let content = case.owner.upload(&case.room, &digest, bytes.clone()).await;
        let content = content.unwrap();
        assert_eq!(content.bytes, 300_000);
        let read = case.zoe.read(&case.room, &content).await;
        assert_eq!(read, Ok(bytes));
        let mut line = joined(&*case.zoe, &case.room, None).await;
        let new = NewContent {
            request: "request_1".into(),
            revision: 1,
            through: 0,
            content: content.clone(),
            key: None,
        };
        let page = case.owner.replace(&case.room, &new).await.unwrap();
        assert_eq!((page.generation, page.revision), (2, 2));
        let reason = EndReason::Replaced;
        assert_eq!(
            line.receive.recv().await,
            Some(LiveMessage::Ended { reason })
        );
        assert_eq!(line.receive.recv().await, None);
        let mut other = content;
        other.digest = digest_of(b"other");
        let gone = refused(case.owner.read(&case.room, &other).await);
        assert!(matches!(gone, Refusal::NotFound { .. }));
    }
}

#[tokio::test]
async fn spec_shareddoc_011_port_contract_connection() {
    for case in cases(Mode::Public).await {
        let mut owner = joined(&*case.owner, &case.room, None).await;
        let mut zoe = joined(&*case.zoe, &case.room, None).await;
        let here = owner.receive.recv().await;
        assert!(matches!(here, Some(LiveMessage::PersonHere { .. })));
        zoe.send.send(change("request_1")).await.unwrap();
        let placed = zoe.receive.recv().await;
        assert!(matches!(placed, Some(LiveMessage::Placed { order: 1, .. })));
        let heard = owner.receive.recv().await;
        assert!(matches!(heard, Some(LiveMessage::Change { order: 1, .. })));
        zoe.send.send(change("request_1")).await.unwrap();
        let again = zoe.receive.recv().await;
        assert!(matches!(again, Some(LiveMessage::Placed { order: 1, .. })));

        let held = Held {
            room: case.room.clone(),
            generation: 1,
            order: 0,
        };
        let mut late = joined(&*case.zoe, &case.room, Some(held)).await;
        let heard = late.receive.recv().await;
        assert!(matches!(heard, Some(LiveMessage::Change { order: 1, .. })));

        let here = zoe.receive.recv().await;
        assert!(matches!(here, Some(LiveMessage::PersonHere { .. })));
        case.control.remove(PAGE, "zoe");
        let reason = EndReason::Removed;
        assert_eq!(
            zoe.receive.recv().await,
            Some(LiveMessage::Ended { reason })
        );
        case.control.cut(&case.room);
        while owner.receive.recv().await.is_some() {}
    }
}

#[tokio::test]
async fn spec_shareddoc_011_port_contract_refused_join() {
    for case in cases(Mode::Public).await {
        let error = LiveRefusal::SlowDown {
            message: "Too fast.".into(),
            retry_after_seconds: 3,
        };
        case.control.refuse_next_join(error.clone());
        let mut line = case.owner.connect(&case.room).await.unwrap();
        let join = LiveMessageRequest::Join {
            held: None,
            release: None,
            guest_name: None,
            agent: None,
        };
        line.send.send(join).await.unwrap();
        let refused = LiveMessage::Refused {
            request_id: None,
            error,
        };
        assert_eq!(line.receive.recv().await, Some(refused));
    }
}

#[tokio::test]
async fn spec_shareddoc_011_port_contract_failures() {
    for case in cases(Mode::Public).await {
        for (fault, wanted) in [
            (Fault::Offline, ServiceProblem::Unavailable),
            (Fault::AnswerLost, ServiceProblem::Unavailable),
            (Fault::Malformed, ServiceProblem::Malformed),
            (Fault::SignedOut, ServiceProblem::SignInRequired),
        ] {
            case.control.fail_next(fault.clone());
            assert_eq!(case.owner.page(PAGE).await, Err(wanted.clone()));
            if matches!(fault, Fault::Offline | Fault::SignedOut) {
                case.control.fail_next(fault);
                let answer = case.owner.connect(&case.room).await;
                assert_eq!(answer.map(|_| ()), Err(wanted));
            }
        }
    }
}

#[tokio::test]
async fn spec_shareddoc_011_nobody_is_there() {
    let live = StandInLive::new(OWNER);
    let signed_out = over_http(&live, &[""]).await;
    let wanted = Err(ServiceProblem::SignInRequired);
    assert_eq!(signed_out[0].page(PAGE).await, wanted);
    let dots = over_http(&live, &[OWNER]).await;
    assert_eq!(dots[0].page("..").await, Err(ServiceProblem::Malformed));
}

fn member(account: Option<&str>, role: PageRole) -> Member {
    Member {
        member: "member_1".into(),
        revision: 1,
        role,
        state: account.map_or(MemberState::Invited, |_| MemberState::Joined),
        account: account.map(Into::into),
        name: String::new(),
        email: None,
        here: false,
    }
}

#[tokio::test]
async fn spec_shareddoc_010_people_are_read_to_the_end() {
    let list = |next: Option<&str>| {
        let first = MemberPage {
            items: vec![
                member(Some(OWNER), PageRole::Owner),
                member(Some("max"), PageRole::View),
                member(None, PageRole::Edit),
            ],
            next: Some("1".into()),
        };
        let second = MemberPage {
            items: vec![member(Some("zoe"), PageRole::Edit)],
            next: next.map(Into::into),
        };
        vec![first, second]
    };
    let whole = JoinedPeople {
        owner: Some(OWNER.into()),
        accounts: BTreeSet::from(["max".into(), "zoe".into()]),
        still_invited: 1,
    };
    assert_eq!(
        people_served(list(None)).await.joined(PAGE).await,
        Ok(whole)
    );
    for endless_or_cut_short in [Some("1"), Some("2")] {
        let people = people_served(list(endless_or_cut_short)).await;
        assert_eq!(people.joined(PAGE).await, Err(NotKnown));
    }
}
