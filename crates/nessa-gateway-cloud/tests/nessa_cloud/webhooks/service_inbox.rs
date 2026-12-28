use std::sync::{Arc, Mutex};

use nessa_cloud_client::{
    stand_in::{success, Asked, Fault, StandInCloud, StandInSignIn},
    Arrival, Clock, CloudClient, DeviceCard, LineEnd, SeedKey, ServiceAddress, SystemClock,
    SystemEntropy,
};
use nessa_cloud_contract::DeviceKind;
use nessa_cloud_sealing::{
    lock_webhook, public_half, signing_half, to_text, SealingSecret, SigningSecret, WebhookLock,
};
use serde_json::{json, Value};
use zeroize::Zeroizing;

use crate::nessa_cloud::webhooks::{
    application::{BellSilent, CloudInbox, InboxProblem, NotOpened, RingAbout, WaitingWebhook},
    domain::{HookId, InboxOwner, UnfinishedHook},
    infrastructure::ServiceInbox,
};

const ACCOUNT: &str = "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const DEVICE: &str = "device_02020202020202020202020202020202";
const INBOX: &str = "inbox_00000000000000000000000000000001";
const HOOK: &str = "hook_00000000000000000000000000000002";
const WEBHOOK: &str = "webhook_00000000000000000000000000000003";
const URL: &str = "https://cloud.example/_api/v1/webhooks/in/address";
const RECEIVED_AT_MS: u64 = 1_798_016_400_000;

type Answers = Arc<Mutex<Box<dyn Fn(&Asked) -> Arrival + Send>>>;

struct Service {
    cloud: StandInCloud,
    sign_in: StandInSignIn,
    inbox: ServiceInbox,
    answers: Answers,
}

fn sealing() -> SealingSecret {
    SealingSecret::from_bytes(Zeroizing::new([7; 32]))
}

fn locked(content: &[u8]) -> String {
    let lock = WebhookLock {
        account: ACCOUNT,
        device: DEVICE,
        hook: HOOK,
        webhook: WEBHOOK,
        received_at_ms: RECEIVED_AT_MS,
    };
    let half = public_half(&sealing()).unwrap();
    lock_webhook(&SystemEntropy, content, lock, &half).unwrap()
}

fn waiting(locked: String) -> WaitingWebhook {
    WaitingWebhook {
        webhook: WEBHOOK.to_owned(),
        order: 5,
        hook: HOOK.to_owned(),
        received_at_ms: RECEIVED_AT_MS,
        locked,
    }
}

fn no(status: u16, error: Value) -> Arrival {
    let body = serde_json::to_vec(&json!({ "error": error })).unwrap();
    Arrival { status, body }
}

fn unfinished() -> UnfinishedHook {
    UnfinishedHook {
        request: "11111111-1111-4111-8111-111111111111".to_owned(),
        name: "github".to_owned(),
    }
}

impl Service {
    fn new() -> Self {
        let answers: Answers = Arc::new(Mutex::new(Box::new(|_| success(&json!({})))));
        let address = ServiceAddress::read("https://cloud.example").unwrap();
        let answering = answers.clone();
        let cloud = StandInCloud::new(
            address.clone(),
            || SystemClock::default().wall_ms(),
            move |asked| answering.lock().unwrap()(asked),
        );
        let client = CloudClient::builder(address, cloud.clone());
        let client = client.entropy(SystemEntropy).build().unwrap();
        let signing = || SigningSecret::from_bytes(Zeroizing::new([2; 32]));
        let card = DeviceCard {
            device: DEVICE.to_owned(),
            kind: DeviceKind::Computer,
            name: "Ann's laptop".to_owned(),
            signing: signing_half(&signing()),
            sealing: public_half(&sealing()).unwrap(),
        };
        let token = cloud.sign_in(ACCOUNT, &card);
        let sign_in = StandInSignIn::new(token, SeedKey::new(signing()));
        let owner = InboxOwner {
            account: ACCOUNT.to_owned(),
            device: DEVICE.to_owned(),
        };
        let signed_in = client.signed_in(sign_in.clone());
        Self {
            cloud,
            sign_in,
            inbox: ServiceInbox::new(signed_in, owner, Arc::new(sealing())),
            answers,
        }
    }

    fn answers(&self, answer: impl Fn(&Asked) -> Arrival + Send + 'static) {
        *self.answers.lock().unwrap() = Box::new(answer);
    }

    fn last(&self) -> (String, Value) {
        let asked = self.cloud.done().pop().unwrap();
        let body = serde_json::from_slice(&asked.body).unwrap_or(Value::Null);
        (format!("{} {}", asked.method.as_str(), asked.target), body)
    }
}

#[tokio::test(start_paused = true)]
async fn spec_nchook_004_the_gateway_asks_the_way_the_contract_says() {
    let service = Service::new();
    let text = locked(b"content");
    let said = text.clone();
    service.answers(move |_| {
        success(&json!({
            "inbox": INBOX,
            "webhooks": [{
                "webhook": WEBHOOK, "order": 5, "hook": HOOK,
                "receivedAtMs": RECEIVED_AT_MS, "locked": said,
            }],
            "last": 9, "lostThrough": 4,
        }))
    });
    let taken = service.inbox.take(4).await.unwrap();
    assert_eq!(taken.webhooks, [waiting(text)]);
    assert_eq!((taken.inbox.as_str(), taken.last), (INBOX, 9));
    assert_eq!(taken.lost_through, 4);
    let asked = "GET /_api/v1/webhooks/waiting?after=4&limit=50";
    assert_eq!(service.last().0, asked);

    service.answers(|_| success(&json!({})));
    service.inbox.confirm(INBOX, 5).await.unwrap();
    let confirmed = (
        "POST /_api/v1/webhooks/confirm".to_owned(),
        json!({ "inbox": INBOX, "through": 5 }),
    );
    assert_eq!(service.last(), confirmed);

    service.answers(|_| {
        success(&json!({ "hook": HOOK, "name": "github", "url": URL, "madeAtMs": 1 }))
    });
    let made = service.inbox.make_hook(&unfinished()).await.unwrap();
    assert_eq!((made.hook_id.as_str(), made.url.as_str()), (HOOK, URL));
    let asked = (
        "POST /_api/v1/webhooks/addresses".to_owned(),
        json!({ "requestId": unfinished().request, "name": "github" }),
    );
    assert_eq!(service.last(), asked);

    service.answers(|_| success(&json!({})));
    let hook = HookId::new(HOOK.to_owned()).unwrap();
    service.inbox.remove_hook(&hook).await.unwrap();
    let asked = format!("POST /_api/v1/webhooks/addresses/{HOOK}/remove");
    assert_eq!(service.last().0, asked);
}

#[tokio::test(start_paused = true)]
async fn spec_nchook_008_the_list_of_addresses_is_read_to_its_end_or_not_at_all() {
    let service = Service::new();
    let id = |number: usize| format!("hook_{number:032x}");
    let page = move |number: usize, next: Option<&str>| {
        let one = json!({ "hook": id(number), "name": "github", "url": URL, "madeAtMs": 1 });
        success(&json!({ "items": [one], "next": next }))
    };
    service.answers(move |asked| match asked.target.as_str() {
        "/_api/v1/webhooks/addresses" => page(1, Some("next-one")),
        "/_api/v1/webhooks/addresses?after=next-one" => page(2, None),
        other => panic!("{other}"),
    });
    let found = service.inbox.addresses().await.unwrap();
    let found: Vec<_> = found.iter().map(HookId::as_str).collect();
    assert_eq!(found, [id(1), id(2)]);

    service.answers(move |asked| {
        if asked.target.contains("after=") {
            return no(404, json!({ "code": "not_found", "message": "gone" }));
        }
        page(1, Some("next-one"))
    });
    assert!(service.inbox.addresses().await.is_err());

    service.answers(move |_| page(1, Some("next-one")));
    let endless = service.inbox.addresses().await;
    assert_eq!(endless.unwrap_err(), InboxProblem::Unconfirmed);
}

#[tokio::test(start_paused = true)]
async fn spec_nchook_008_only_a_plain_no_means_that_nothing_was_made() {
    let service = Service::new();
    let limit = json!({
        "code": "over_limit", "message": "full", "limit": "webhook_addresses",
        "allowed": 100, "used": 100, "asked": 1, "tierHelps": false, "whileNew": false,
    });
    for (answer, problem) in [
        (no(429, limit.clone()), InboxProblem::LimitReached),
        (
            no(404, json!({ "code": "not_found", "message": "gone" })),
            InboxProblem::Gone,
        ),
        (
            no(400, json!({ "code": "invalid_request", "message": "no" })),
            InboxProblem::Refused,
        ),
    ] {
        service.answers(move |_| answer.clone());
        let made = service.inbox.make_hook(&unfinished()).await;
        assert_eq!(made.unwrap_err(), problem);
    }
    service
        .cloud
        .next(std::iter::repeat_n(Fault::LosesTheAnswer, 50));
    let made = service.inbox.make_hook(&unfinished()).await.unwrap_err();
    assert_eq!(made, InboxProblem::Unconfirmed);
    assert!(!made.changed_nothing());

    let service = Service::new();
    service.cloud.next([Fault::LosesTheAnswer]);
    service.answers(move |_| no(429, limit.clone()));
    let refused = service.inbox.make_hook(&unfinished()).await.unwrap_err();
    assert_eq!(refused, InboxProblem::Unconfirmed);
}

#[tokio::test(start_paused = true)]
async fn an_address_that_is_not_there_is_gone_also_after_a_lost_answer() {
    let service = Service::new();
    service.cloud.next([Fault::LosesTheAnswer]);
    service.answers(|_| no(404, json!({ "code": "not_found", "message": "gone" })));
    let hook = HookId::new("hook_00000000000000000000000000000001".into()).unwrap();
    let removed = service.inbox.remove_hook(&hook).await;
    assert_eq!(removed, Err(InboxProblem::Gone));
}

#[tokio::test(start_paused = true)]
async fn spec_nchook_005_the_bell_rings_and_says_when_it_no_longer_can() {
    let service = Service::new();
    let socket = "/_api/v1/webhooks/socket";
    let ring = json!({ "kind": "ring", "last": 4 }).to_string();
    let mut bell = service.inbox.bell().await.unwrap();
    service.cloud.say(socket, &ring);
    assert_eq!(bell.rings().await, Ok(RingAbout::Anything));
    for (about, heard) in [
        ("webhooks", RingAbout::Webhooks),
        ("invitations", RingAbout::Invitations),
        ("a later word", RingAbout::Unknown),
    ] {
        let ring = json!({ "kind": "ring", "last": 4, "about": about }).to_string();
        service.cloud.say(socket, &ring);
        assert_eq!(bell.rings().await, Ok(heard));
    }
    service.cloud.end_sockets(LineEnd::Lost);
    assert_eq!(bell.rings().await, Err(BellSilent::Lost));

    let mut bell = service.inbox.bell().await.unwrap();
    service.cloud.say(socket, "something else");
    assert_eq!(bell.rings().await, Err(BellSilent::Lost));

    let mut bell = service.inbox.bell().await.unwrap();
    service.sign_in.end();
    assert_eq!(bell.rings().await, Err(BellSilent::SignedOut));
}

#[test]
fn spec_nchook_006_a_webhook_opens_only_as_the_one_it_is() {
    let service = Service::new();
    let content = json!({
        "query": "",
        "headers": [{ "name": "x-github-event", "value": to_text(b"issues") }],
        "body": to_text(b"{}"),
    });
    let good = waiting(locked(content.to_string().as_bytes()));
    let opened = service.inbox.open(&good).unwrap();
    assert_eq!(opened.body, b"{}");
    let header = ("x-github-event".to_owned(), b"issues".to_vec());
    assert_eq!(opened.headers, [header]);
    for another in [
        WaitingWebhook {
            hook: format!("hook_{:032x}", 9),
            ..good.clone()
        },
        WaitingWebhook {
            webhook: format!("webhook_{:032x}", 9),
            ..good.clone()
        },
        WaitingWebhook {
            received_at_ms: RECEIVED_AT_MS + 1,
            ..good.clone()
        },
        WaitingWebhook {
            locked: "damaged".to_owned(),
            ..good.clone()
        },
    ] {
        assert_eq!(service.inbox.open(&another), Err(NotOpened::Locked));
    }
    let nonsense = waiting(locked(b"not a webhook"));
    let opened = service.inbox.open(&nonsense);
    assert_eq!(opened, Err(NotOpened::Unreadable));
}
