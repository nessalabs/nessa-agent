use nessa_cloud_contract::{WebhookContent, VECTORS};
use nessa_cloud_sealing::{
    bound, from_text, from_text_32, lock_sign_in, lock_webhook, open_sign_in, open_webhook,
    padded_length, public_half, sign_as_device, signed_by, signing_half, to_text, Entropy, Field,
    SealingProblem, SealingSecret, SignInLock, SigningSecret, WebhookLock,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use zeroize::Zeroizing;

struct System;

impl Entropy for System {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        getrandom::fill(bytes).map_err(|_| SealingProblem::NoRandomness)
    }
}

struct Dry;

impl Entropy for Dry {
    fn fill(&self, _: &mut [u8]) -> Result<(), SealingProblem> {
        Err(SealingProblem::NoRandomness)
    }
}

const CHECKED: [(&str, &str); 6] = [
    ("makes", "bound"),
    ("makes", "device_from_seed"),
    ("makes", "lock_sign_in"),
    ("opens", "check_sealing_half"),
    ("opens", "check_signature"),
    ("opens", "open_sign_in"),
];

#[test]
fn every_kind_in_the_contract_is_checked() {
    for list in ["makes", "opens"] {
        for one in vectors()[list].as_array().unwrap() {
            let kind = (list, text(&one["kind"]));
            assert!(CHECKED.contains(&kind), "{kind:?}");
        }
    }
}

fn vectors() -> Value {
    serde_json::from_str::<Value>(VECTORS).unwrap()["keys"].clone()
}

fn cases(list: &str, kind: &str) -> Vec<(String, Value, Value)> {
    let found: Vec<_> = vectors()[list]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["kind"] == kind)
        .map(|one| {
            (
                one["name"].as_str().unwrap().to_owned(),
                one["input"].clone(),
                one["output"].clone(),
            )
        })
        .collect();
    assert!(!found.is_empty(), "no {kind} in {list}");
    assert!(
        CHECKED.contains(&(list, kind)),
        "{kind} in {list} isn't listed"
    );
    found
}

fn read<Shape: DeserializeOwned>(value: &Value) -> Shape {
    serde_json::from_value(value.clone()).unwrap()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn bytes(value: &Value) -> [u8; 32] {
    from_text_32(text(value)).unwrap()
}

fn sealing_secret(value: &Value) -> SealingSecret {
    SealingSecret::from_bytes(Zeroizing::new(bytes(value)))
}

fn fields(value: &Value) -> Vec<Field<'_>> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|one| match one {
            Value::String(text) => Field::Text(text),
            other => Field::Number(other.as_u64().unwrap()),
        })
        .collect()
}

#[test]
fn bound_values_carry_their_lengths() {
    for (name, input, output) in cases("makes", "bound") {
        assert_eq!(to_text(&bound(&fields(&input["fields"]))), output, "{name}");
    }
}

const ASKED: SignInLock<'_> = SignInLock {
    device: "device_1",
    state: "state",
};

#[test]
fn what_this_locks_opens_again_and_never_looks_the_same() {
    let mine = SealingSecret::random(&System).unwrap();
    let half = public_half(&mine).unwrap();
    for (name, input, _) in cases("makes", "lock_sign_in") {
        let answer = text(&input["answer"]).as_bytes();
        let lock = || lock_sign_in(&System, answer, sign_in_lock(&input), &half).unwrap();
        let locked = lock();
        let opened = open_sign_in(&mine, sign_in_lock(&input), &locked).unwrap();
        assert_eq!(opened.as_slice(), answer, "{name}");
        assert_ne!(lock(), locked, "{name}");
    }
}

fn sign_in_lock(input: &Value) -> SignInLock<'_> {
    SignInLock {
        device: text(&input["device"]),
        state: text(&input["state"]),
    }
}

#[test]
fn the_answer_to_a_sign_in_opens_only_for_the_one_that_asked() {
    for (name, input, output) in cases("opens", "open_sign_in") {
        let result = open_sign_in(
            &sealing_secret(&input["sealingSecret"]),
            sign_in_lock(&input),
            text(&input["locked"]),
        );
        let opened = match result {
            Ok(opened) => Value::String(String::from_utf8(opened.to_vec()).unwrap()),
            Err(problem) => {
                assert_eq!(problem, SealingProblem::CannotOpen);
                Value::Null
            }
        };
        assert_eq!(opened, output, "{name}");
    }
}

#[test]
fn a_webhook_opens_only_for_its_computer_as_the_one_that_came() {
    let inbox = serde_json::from_str::<Value>(VECTORS).unwrap()["inbox"].clone();
    let given = &inbox["webhook"];
    let place = &given["place"];
    let lock = WebhookLock {
        account: text(&place["account"]),
        device: text(&place["device"]),
        hook: text(&place["hook"]),
        webhook: text(&place["webhook"]),
        received_at_ms: place["receivedAtMs"].as_u64().unwrap(),
    };
    let secret = sealing_secret(&given["sealingSecret"]);
    let opened = open_webhook(&secret, lock, text(&given["locked"])).unwrap();
    assert_eq!(
        serde_json::from_slice::<WebhookContent>(&opened).unwrap(),
        read(&given["content"])
    );

    let sealing = from_text_32(text(&given["sealing"])).unwrap();
    let content = vec![7; 100_000];
    let made = lock_webhook(&System, &content, lock, &sealing).unwrap();
    assert_eq!(
        *open_webhook(&secret, lock, &made).unwrap(),
        content,
        "one made here"
    );

    let other = |name, lock| {
        let refused = open_webhook(&secret, lock, &made).unwrap_err();
        assert_eq!(refused, SealingProblem::CannotOpen, "{name}");
    };
    other(
        "account",
        WebhookLock {
            account: "x",
            ..lock
        },
    );
    other(
        "device",
        WebhookLock {
            device: "x",
            ..lock
        },
    );
    other("hook", WebhookLock { hook: "x", ..lock });
    other(
        "webhook",
        WebhookLock {
            webhook: "x",
            ..lock
        },
    );
    other(
        "time",
        WebhookLock {
            received_at_ms: 0,
            ..lock
        },
    );
    assert_eq!(
        open_webhook(&SealingSecret::random(&System).unwrap(), lock, &made).unwrap_err(),
        SealingProblem::CannotOpen,
        "another computer's key"
    );
    assert_eq!(
        lock_webhook(&Dry, &content, lock, &sealing).unwrap_err(),
        SealingProblem::NoRandomness
    );
    for pair in inbox["padded"].as_array().unwrap() {
        let [length, padded] = [&pair[0], &pair[1]].map(|one| one.as_u64().unwrap() as usize);
        assert_eq!(padded_length(length), padded);
    }
}

#[test]
fn a_device_has_the_contracts_key_pair() {
    for (name, input, output) in cases("makes", "device_from_seed") {
        let seed = SigningSecret::from_bytes(Zeroizing::new(bytes(&input["seed"])));
        assert_eq!(to_text(&signing_half(&seed)), output, "{name}");
    }
}

#[test]
fn a_half_nobody_can_lock_for_is_refused() {
    for (name, input, output) in cases("opens", "check_sealing_half") {
        let locked = lock_sign_in(&System, b"answer", ASKED, &bytes(&input["sealing"]));
        let refused = (output != "usable").then_some(SealingProblem::UnusableKey);
        assert_eq!(locked.err(), refused, "{name}");
    }
}

#[test]
fn a_second_spelling_and_a_secret_in_a_log_are_refused() {
    assert_eq!(from_text("QUJ"), Err(SealingProblem::Malformed));
    assert_eq!(from_text("QQ=="), Err(SealingProblem::Malformed));
    assert_eq!(from_text_32("QUJD"), Err(SealingProblem::Malformed));
    let secret = SealingSecret::random(&System).unwrap();
    assert_eq!(format!("{secret:?}"), "SealingSecret(..)");
}

#[test]
fn every_secret_is_new() {
    macro_rules! differs {
        ($($secret:ident),+) => {$({
            let (one, other) = ($secret::random(&System).unwrap(), $secret::random(&System).unwrap());
            assert_ne!(one.expose(), other.expose());
            assert_ne!(one.expose(), &[0; 32]);
        })+};
    }
    differs!(SealingSecret, SigningSecret);
}

#[test]
fn a_cut_or_swapped_answer_is_refused_and_never_crashes() {
    let mine = SealingSecret::random(&System).unwrap();
    let half = public_half(&mine).unwrap();
    let whole = from_text(&lock_sign_in(&System, b"answer", ASKED, &half).unwrap()).unwrap();
    for length in 0..whole.len() {
        let problem = open_sign_in(&mine, ASKED, &to_text(&whole[..length])).unwrap_err();
        let expected = if length < 32 {
            SealingProblem::Malformed
        } else {
            SealingProblem::CannotOpen
        };
        assert_eq!(problem, expected, "{length}");
    }
    for length in [0, 31, 33] {
        assert_eq!(
            SealingSecret::read(&vec![1; length]).unwrap_err(),
            SealingProblem::Malformed
        );
    }
}

#[test]
fn a_key_that_signs_everything_signs_nothing() {
    let mut key = [0u8; 32];
    key[0] = 1;
    let mut signature = [0u8; 64];
    signature[0] = 1;
    assert!(!signed_by(&key, b"anything", &signature));
    let secret = SigningSecret::random(&System).unwrap();
    let signature = sign_as_device(&secret, b"x");
    assert!(signed_by(&signing_half(&secret), b"x", &signature));
    assert!(!signed_by(&signing_half(&secret), b"x", &signature[..63]));
}

#[test]
fn only_a_signature_every_check_takes_counts() {
    for (name, input, output) in cases("opens", "check_signature") {
        let key = nessa_cloud_sealing::from_text_32(text(&input["by"])).unwrap();
        let signature = from_text(text(&input["signature"])).unwrap();
        let taken = signed_by(&key, text(&input["statement"]).as_bytes(), &signature);
        assert_eq!(taken, output == "signed", "{name}");
    }
}

#[test]
fn nothing_is_made_without_randomness() {
    let half = public_half(&SealingSecret::random(&System).unwrap()).unwrap();
    let refused = Some(SealingProblem::NoRandomness);
    assert_eq!(SealingSecret::random(&Dry).err(), refused);
    assert_eq!(lock_sign_in(&Dry, b"x", ASKED, &half).err(), refused);
}
