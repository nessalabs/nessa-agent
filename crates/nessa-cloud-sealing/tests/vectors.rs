use nessa_cloud_contract::{
    AccountKey, AccountKeyLock, AccountPublicKey, ArtifactKey, EarlierSecret, KeyRef, LockedKey,
    ServerAccess, WebhookContent, VECTORS,
};
use nessa_cloud_sealing::{
    account_key_statement, approval_number, approval_promise, artifact_key_statement, bound,
    can_be_locked_for, check_code, copy_statement, device_statement, from_text, from_text_32,
    lock_account_secret, lock_artifact_key, lock_sign_in, lock_webhook, next_account_key_statement,
    open_account_secret, open_artifact_key, open_content, open_sign_in, open_webhook,
    padded_length, public_half, seal_content, sign_as_device, signed_by, signing_half, to_text,
    AccountKeys, AccountSecret, AccountSecretFor, AccountSecretLock, Answering, ApprovalNonce,
    ArtifactKeyLock, ArtifactSecret, Asking, CopyStatement, DeviceStatement, Entropy, Field,
    Halves, SealingProblem, SealingSecret, SignInLock, SigningSecret, WebhookLock,
    CONTENT_OVERHEAD,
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

const CHECKED: [(&str, &str); 27] = [
    ("makes", "device_from_seed"),
    ("makes", "introduce_device"),
    ("makes", "check_code"),
    ("opens", "check_introduction"),
    ("opens", "check_sealing_half"),
    ("makes", "bound"),
    ("makes", "account_from_secret"),
    ("makes", "lock_account_secret"),
    ("makes", "lock_artifact_key"),
    ("makes", "lock_sign_in"),
    ("makes", "seal"),
    ("makes", "sign_account_key"),
    ("makes", "sign_next_account_key"),
    ("makes", "approve_next_account_key"),
    ("makes", "sign_artifact_key"),
    ("makes", "sign_copy"),
    ("makes", "approval_promise"),
    ("makes", "approval_number"),
    ("opens", "open_artifact_key"),
    ("opens", "open_account_secret"),
    ("opens", "open_sign_in"),
    ("opens", "open"),
    ("opens", "check_account_key"),
    ("opens", "check_next_account_key"),
    ("opens", "check_artifact_key"),
    ("opens", "check_copy"),
    ("opens", "check_signature"),
];

const LEFT_OUT: [(&str, &str); 4] = [
    ("makes", "lock_page_key"),
    ("opens", "open_page_key"),
    ("makes", "lock_with_password"),
    ("opens", "open_with_password"),
];

#[test]
fn every_kind_in_the_contract_is_checked_or_left_out_on_purpose() {
    for list in ["makes", "opens"] {
        for one in vectors()[list].as_array().unwrap() {
            let kind = (list, text(&one["kind"]));
            assert!(
                CHECKED.contains(&kind) || LEFT_OUT.contains(&kind),
                "{kind:?}"
            );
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

fn number(value: &Value) -> u32 {
    value.as_u64().unwrap().try_into().unwrap()
}

fn bytes(value: &Value) -> [u8; 32] {
    from_text_32(text(value)).unwrap()
}

fn account_secret(value: &Value) -> AccountSecret {
    AccountSecret::from_bytes(Zeroizing::new(bytes(value)))
}

fn sealing_secret(value: &Value) -> SealingSecret {
    SealingSecret::from_bytes(Zeroizing::new(bytes(value)))
}

fn artifact_secret(value: &Value) -> ArtifactSecret {
    ArtifactSecret::from_bytes(Zeroizing::new(bytes(value)))
}

fn nonce(value: &Value) -> ApprovalNonce {
    ApprovalNonce::from_bytes(Zeroizing::new(bytes(value)))
}

fn next_statement(input: &Value) -> Vec<u8> {
    let mut key = input["publicKey"].clone();
    key["follows"]["continues"] = Value::String(String::new());
    next_account_key_statement(&read(&key)).unwrap()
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

fn opened<Opened>(
    result: Result<Opened, SealingProblem>,
    plain: impl Fn(&Opened) -> String,
) -> Value {
    match result {
        Ok(opened) => Value::String(plain(&opened)),
        Err(problem) => {
            assert_eq!(problem, SealingProblem::CannotOpen);
            Value::Null
        }
    }
}

#[test]
fn bound_values_carry_their_lengths() {
    for (name, input, output) in cases("makes", "bound") {
        assert_eq!(to_text(&bound(&fields(&input["fields"]))), output, "{name}");
    }
}

#[test]
fn an_account_secret_gives_both_key_pairs() {
    for (name, input, output) in cases("makes", "account_from_secret") {
        let halves = AccountKeys::of(&account_secret(&input["secret"]))
            .unwrap()
            .halves();
        assert_eq!(to_text(&halves.sealing), output["sealing"], "{name}");
        assert_eq!(to_text(&halves.signing), output["signing"], "{name}");
    }
}

fn artifact_lock<'a>(input: &'a Value, key: &'a KeyRef) -> ArtifactKeyLock<'a> {
    ArtifactKeyLock {
        key,
        owner: text(&input["owner"]),
        account: text(&input["account"]),
        account_key_version: number(&input["accountKeyVersion"]),
    }
}

#[test]
fn artifact_keys_open_only_for_whom_they_were_locked() {
    for (name, input, output) in cases("opens", "open_artifact_key") {
        let key: KeyRef = read(&input["key"]);
        let account = AccountKeys::of(&account_secret(&input["accountSecret"])).unwrap();
        let result = open_artifact_key(
            account.sealing_secret(),
            artifact_lock(&input, &key),
            text(&input["locked"]),
        );
        assert_eq!(
            opened(result, |one| to_text(one.expose())),
            output,
            "{name}"
        );
    }
}

fn account_lock(input: &Value) -> AccountSecretLock<'_> {
    AccountSecretLock {
        account: text(&input["account"]),
        version: number(&input["version"]),
        holder: match text(&input["kind"]) {
            "device" => AccountSecretFor::Device(text(&input["device"])),
            "recovery" => AccountSecretFor::Recovery,
            "nessa" => AccountSecretFor::Nessa,
            "newest" => AccountSecretFor::Newest(number(&input["newest"])),
            other => panic!("{other}"),
        },
    }
}

#[test]
fn account_secrets_open_only_for_whom_they_were_locked() {
    for (name, input, output) in cases("opens", "open_account_secret") {
        let result = open_account_secret(
            &sealing_secret(&input["sealingSecret"]),
            account_lock(&input),
            text(&input["locked"]),
        );
        assert_eq!(
            opened(result, |one| to_text(one.expose())),
            output,
            "{name}"
        );
    }
}

#[test]
fn what_this_locks_opens_again_and_never_looks_the_same() {
    let mine = SealingSecret::random(&System).unwrap();
    let half = public_half(&mine).unwrap();
    for (name, input, _) in cases("makes", "lock_account_secret") {
        let secret = account_secret(&input["secret"]);
        let locked = lock_account_secret(&System, &secret, account_lock(&input), &half).unwrap();
        assert_eq!(
            open_account_secret(&mine, account_lock(&input), &locked)
                .unwrap()
                .expose(),
            secret.expose(),
            "{name}"
        );
        assert_ne!(
            lock_account_secret(&System, &secret, account_lock(&input), &half).unwrap(),
            locked
        );
    }
    for (name, input, _) in cases("makes", "lock_artifact_key") {
        let key: KeyRef = read(&input["key"]);
        let secret = artifact_secret(&input["secret"]);
        let locked =
            lock_artifact_key(&System, &secret, artifact_lock(&input, &key), &half).unwrap();
        assert_eq!(
            open_artifact_key(&mine, artifact_lock(&input, &key), &locked)
                .unwrap()
                .expose(),
            secret.expose(),
            "{name}"
        );
    }
    for (name, input, _) in cases("makes", "lock_sign_in") {
        let answer = text(&input["answer"]).as_bytes();
        let locked = lock_sign_in(&System, answer, sign_in_lock(&input), &half).unwrap();
        let opened = open_sign_in(&mine, sign_in_lock(&input), &locked).unwrap();
        assert_eq!(opened.as_slice(), answer, "{name}");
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
        assert_eq!(
            opened(result, |one| String::from_utf8(one.to_vec()).unwrap()),
            output,
            "{name}"
        );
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
fn a_public_key_everybody_knows_the_secret_of_is_refused() {
    let secret = AccountSecret::random(&System).unwrap();
    let lock = AccountSecretLock {
        account: "user_ana",
        version: 1,
        holder: AccountSecretFor::Recovery,
    };
    assert_eq!(
        lock_account_secret(&System, &secret, lock, &[0; 32]).unwrap_err(),
        SealingProblem::UnusableKey
    );
}

fn key_ref(input: &Value) -> KeyRef {
    KeyRef {
        key: text(&input["key"]).to_owned(),
        version: number(&input["version"]),
    }
}

#[test]
fn content_opens_only_as_what_it_was_sealed_as() {
    for (name, input, output) in cases("opens", "open") {
        let result = open_content(
            &artifact_secret(&input["secret"]),
            &key_ref(&input),
            &fields(&input["fields"]),
            &from_text(text(&input["sealed"])).unwrap(),
        );
        let plain = opened(result, |one| String::from_utf8(one.to_vec()).unwrap());
        assert_eq!(plain, output, "{name}");
    }
    for (name, input, _) in cases("makes", "seal") {
        let secret = artifact_secret(&input["secret"]);
        let plain = text(&input["plain"]).as_bytes();
        let fields = fields(&input["fields"]);
        let sealed = seal_content(&System, &secret, &key_ref(&input), &fields, plain).unwrap();
        assert_eq!(sealed.len(), plain.len() + CONTENT_OVERHEAD);
        assert_eq!(
            *open_content(&secret, &key_ref(&input), &fields, &sealed).unwrap(),
            plain,
            "{name}"
        );
    }
}

fn account_statement(input: &Value) -> Vec<u8> {
    account_key_statement(
        &read::<AccountPublicKey>(&input["publicKey"]),
        input["revision"].as_u64().unwrap(),
        read::<ServerAccess>(&input["serverAccess"]),
        &read::<Vec<EarlierSecret>>(&input["earlier"]),
        &read::<Vec<AccountKeyLock>>(&input["locks"]),
    )
    .unwrap()
}

fn artifact_statement(input: &Value) -> Vec<u8> {
    artifact_key_statement(
        text(&input["owner"]),
        &read(&input["key"]),
        read(&input["use"]),
        input["revision"].as_u64().unwrap(),
        &read::<Vec<LockedKey>>(&input["holders"]),
    )
    .unwrap()
}

fn copy_bytes(input: &Value) -> Vec<u8> {
    copy_statement(CopyStatement {
        owner: text(&input["owner"]),
        gateway: text(&input["gateway"]),
        artifact: text(&input["artifact"]),
        revision: input["revision"].as_u64().unwrap(),
        key: &read(&input["key"]),
        account_key_version: number(&input["accountKeyVersion"]),
        details: text(&input["details"]),
        contents: &read(&input["contents"]),
    })
    .unwrap()
}

#[test]
fn signatures_are_the_contracts() {
    let sign = |secret: &Value, statement: &[u8]| {
        to_text(
            &AccountKeys::of(&account_secret(secret))
                .unwrap()
                .sign(statement),
        )
    };
    for (name, input, output) in cases("makes", "sign_account_key") {
        assert_eq!(
            sign(&input["secret"], &account_statement(&input)),
            output,
            "{name}"
        );
    }
    for (name, input, output) in cases("makes", "sign_next_account_key") {
        assert_eq!(
            sign(&input["previousSecret"], &next_statement(&input)),
            output,
            "{name}"
        );
    }
    for (name, input, output) in cases("makes", "approve_next_account_key") {
        let code = SigningSecret::from_bytes(Zeroizing::new(bytes(&input["codeSeed"])));
        assert_eq!(
            to_text(&sign_as_device(&code, &next_statement(&input))),
            output,
            "{name}"
        );
    }
    for (name, input, output) in cases("makes", "sign_artifact_key") {
        assert_eq!(
            sign(&input["secret"], &artifact_statement(&input)),
            output,
            "{name}"
        );
    }
    for (name, input, output) in cases("makes", "sign_copy") {
        assert_eq!(
            sign(&input["secret"], &copy_bytes(&input)),
            output,
            "{name}"
        );
    }
}

#[test]
fn a_changed_record_is_no_longer_signed() {
    let signed = |input: &Value, statement: &[u8]| {
        signed_by(
            &bytes(&input["signing"]),
            statement,
            &from_text(text(&input["signature"])).unwrap(),
        )
    };
    for (name, input, output) in cases("opens", "check_account_key") {
        assert_eq!(
            signed(&input, &account_statement(&input)),
            !output.is_null(),
            "{name}"
        );
    }
    for (name, input, output) in cases("opens", "check_next_account_key") {
        let signature = from_text(text(&input["signature"])).unwrap();
        assert_eq!(
            signed_by(&bytes(&input["by"]), &next_statement(&input), &signature),
            !output.is_null(),
            "{name}"
        );
    }
    for (name, input, output) in cases("opens", "check_artifact_key") {
        assert_eq!(
            signed(&input, &artifact_statement(&input)),
            !output.is_null(),
            "{name}"
        );
    }
    for (name, input, output) in cases("opens", "check_copy") {
        assert_eq!(
            signed(&input, &copy_bytes(&input)),
            !output.is_null(),
            "{name}"
        );
    }
}

#[test]
fn both_devices_get_the_promise_and_the_number() {
    struct Asker<'a> {
        input: &'a Value,
        sealing: [u8; 32],
        signing: [u8; 32],
        nonce: ApprovalNonce,
    }
    impl<'a> Asker<'a> {
        fn read(input: &'a Value) -> Self {
            Self {
                input,
                sealing: bytes(&input["sealing"]),
                signing: bytes(&input["signing"]),
                nonce: nonce(&input["nonce"]),
            }
        }
        fn asking(&self) -> Asking<'_> {
            Asking {
                account: text(&self.input["account"]),
                device: text(&self.input["device"]),
                sealing: &self.sealing,
                signing: &self.signing,
                nonce: &self.nonce,
            }
        }
    }
    for (name, input, output) in cases("makes", "approval_promise") {
        assert_eq!(
            approval_promise(Asker::read(&input).asking()),
            output,
            "{name}"
        );
    }
    for (name, input, output) in cases("makes", "approval_number") {
        let approver = &input["approver"];
        let number = approval_number(
            Asker::read(&input["asker"]).asking(),
            Answering {
                by: text(&approver["by"]),
                signing: &bytes(&approver["signing"]),
                nonce: &nonce(&approver["nonce"]),
                version: number(&approver["publicKey"]["version"]),
                halves: &halves(&approver["publicKey"]),
            },
        );
        assert_eq!(number, output, "{name}");
    }
}

fn halves(value: &Value) -> Halves {
    Halves {
        sealing: bytes(&value["sealing"]),
        signing: bytes(&value["signing"]),
    }
}

#[test]
fn a_device_signs_for_itself_and_for_others() {
    let seed = |input: &Value| SigningSecret::from_bytes(Zeroizing::new(bytes(&input["seed"])));
    let statement = |input: &Value| {
        device_statement(DeviceStatement {
            account: text(&input["account"]),
            device: text(&input["device"]),
            sealing: &bytes(&input["sealing"]),
            signing: &bytes(&input["signing"]),
        })
    };
    for (name, input, output) in cases("makes", "device_from_seed") {
        assert_eq!(to_text(&signing_half(&seed(&input))), output, "{name}");
    }
    for (name, input, output) in cases("makes", "introduce_device") {
        let signature = sign_as_device(&seed(&input), &statement(&input));
        assert_eq!(to_text(&signature), output, "{name}");
    }
    for (name, input, output) in cases("opens", "check_introduction") {
        let signature = from_text(text(&input["signature"])).unwrap();
        let signed = signed_by(&bytes(&input["by"]), &statement(&input), &signature);
        assert_eq!(signed, output == "signed", "{name}");
    }
}

#[test]
fn two_people_compare_the_same_code() {
    for (name, input, output) in cases("makes", "check_code") {
        assert_eq!(
            check_code(text(&input["account"]), &halves(&input)),
            output,
            "{name}"
        );
    }
}

#[test]
fn a_half_nobody_can_lock_for_is_known() {
    for (name, input, output) in cases("opens", "check_sealing_half") {
        assert_eq!(
            can_be_locked_for(&System, &bytes(&input["sealing"])).unwrap(),
            output == "usable",
            "{name}"
        );
    }
}

#[test]
fn records_read_as_the_contracts_types() {
    for one in vectors()["valid"].as_array().unwrap() {
        match text(&one["type"]) {
            "AccountKey" => assert!(read::<AccountKey>(&one["value"]).revision > 0),
            "ArtifactKey" => assert!(read::<ArtifactKey>(&one["value"]).revision > 0),
            _ => {}
        }
    }
}

#[test]
fn a_second_spelling_and_a_secret_in_a_log_are_refused() {
    assert_eq!(from_text("QUJ"), Err(SealingProblem::Malformed));
    assert_eq!(from_text("QQ=="), Err(SealingProblem::Malformed));
    assert_eq!(from_text_32("QUJD"), Err(SealingProblem::Malformed));
    let secret = AccountSecret::random(&System).unwrap();
    assert_eq!(format!("{secret:?}"), "AccountSecret(..)");
}

#[test]
fn every_secret_and_every_seal_is_new() {
    macro_rules! differs {
        ($($secret:ident),+) => {$({
            let (one, other) = ($secret::random(&System).unwrap(), $secret::random(&System).unwrap());
            assert_ne!(one.expose(), other.expose());
            assert_ne!(one.expose(), &[0; 32]);
        })+};
    }
    differs!(
        AccountSecret,
        ArtifactSecret,
        SealingSecret,
        SigningSecret,
        ApprovalNonce
    );
    let secret = ArtifactSecret::random(&System).unwrap();
    let key = KeyRef {
        key: "key_1".to_owned(),
        version: 1,
    };
    let seal = || seal_content(&System, &secret, &key, &[], b"same").unwrap();
    let (one, other) = (seal(), seal());
    assert_ne!(one[..12], other[..12]);
    assert_ne!(one[12..], other[12..]);
}

#[test]
fn a_cut_or_swapped_answer_is_refused_and_never_crashes() {
    let mine = SealingSecret::random(&System).unwrap();
    let lock = AccountSecretLock {
        account: "user_ana",
        version: 1,
        holder: AccountSecretFor::Recovery,
    };
    let half = public_half(&mine).unwrap();
    let whole = from_text(
        &lock_account_secret(
            &System,
            &AccountSecret::random(&System).unwrap(),
            lock,
            &half,
        )
        .unwrap(),
    )
    .unwrap();
    for length in 0..whole.len() {
        let problem = open_account_secret(&mine, lock, &to_text(&whole[..length])).unwrap_err();
        let expected = if length < 32 {
            SealingProblem::Malformed
        } else {
            SealingProblem::CannotOpen
        };
        assert_eq!(problem, expected, "{length}");
    }
    let secret = ArtifactSecret::random(&System).unwrap();
    let key = KeyRef {
        key: "key_1".to_owned(),
        version: 1,
    };
    let sealed = seal_content(&System, &secret, &key, &[], b"").unwrap();
    for length in 0..sealed.len() {
        assert!(open_content(&secret, &key, &[], &sealed[..length]).is_err());
    }
    for length in [0, 31, 33] {
        assert_eq!(
            AccountSecret::read(&vec![1; length]).unwrap_err(),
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
    let keys = AccountKeys::of(&AccountSecret::random(&System).unwrap()).unwrap();
    assert!(!signed_by(
        &keys.halves().signing,
        b"x",
        &keys.sign(b"x")[..63]
    ));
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
fn an_unshown_nonce_stays_out_of_logs() {
    let nonce = ApprovalNonce::from_bytes(Zeroizing::new([7; 32]));
    let asking = Asking {
        account: "user_ana",
        device: "device_1",
        sealing: &[1; 32],
        signing: &[2; 32],
        nonce: &nonce,
    };
    assert!(!format!("{asking:?}").contains("7, 7"));
}

#[test]
fn nothing_is_made_without_randomness() {
    let secret = AccountSecret::random(&System).unwrap();
    let half = public_half(&SealingSecret::random(&System).unwrap()).unwrap();
    let key = KeyRef {
        key: "key_1".to_owned(),
        version: 1,
    };
    let artifact = ArtifactSecret::random(&System).unwrap();
    let account_lock = AccountSecretLock {
        account: "user_ana",
        version: 1,
        holder: AccountSecretFor::Recovery,
    };
    let artifact_lock = ArtifactKeyLock {
        key: &key,
        owner: "user_ana",
        account: "user_ana",
        account_key_version: 1,
    };
    let refused = Some(SealingProblem::NoRandomness);
    assert_eq!(AccountSecret::random(&Dry).err(), refused);
    assert_eq!(
        lock_account_secret(&Dry, &secret, account_lock, &half).err(),
        refused
    );
    assert_eq!(
        lock_artifact_key(&Dry, &artifact, artifact_lock, &half).err(),
        refused
    );
    assert_eq!(
        seal_content(&Dry, &artifact, &key, &[], b"x").err(),
        refused
    );
}
