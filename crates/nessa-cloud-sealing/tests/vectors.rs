use nessa_cloud_contract::{
    AccountKey, AccountKeyLock, AccountPublicKey, ArtifactKey, EarlierSecret, KeyRef, LockedKey,
    ServerAccess, VECTORS,
};
use nessa_cloud_sealing::{
    account_key_statement, approval_number, approval_promise, artifact_key_statement, bound,
    from_text, from_text_32, lock_account_secret, lock_artifact_key, next_account_key_statement,
    open_account_secret, open_artifact_key, open_content, public_half, seal_content, signed_by,
    to_text, AccountKeys, AccountSecret, AccountSecretFor, AccountSecretLock, Answering,
    ArtifactKeyLock, ArtifactSecret, Asking, Field, Halves, SealingProblem, SealingSecret,
    CONTENT_OVERHEAD,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use zeroize::Zeroizing;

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
    let mine = SealingSecret::random().unwrap();
    let half = public_half(&mine).unwrap();
    for (name, input, _) in cases("makes", "lock_account_secret") {
        let secret = account_secret(&input["secret"]);
        let locked = lock_account_secret(&secret, account_lock(&input), &half).unwrap();
        assert_eq!(
            open_account_secret(&mine, account_lock(&input), &locked)
                .unwrap()
                .expose(),
            secret.expose(),
            "{name}"
        );
        assert_ne!(
            lock_account_secret(&secret, account_lock(&input), &half).unwrap(),
            locked
        );
    }
    for (name, input, _) in cases("makes", "lock_artifact_key") {
        let key: KeyRef = read(&input["key"]);
        let secret = artifact_secret(&input["secret"]);
        let locked = lock_artifact_key(&secret, artifact_lock(&input, &key), &half).unwrap();
        assert_eq!(
            open_artifact_key(&mine, artifact_lock(&input, &key), &locked)
                .unwrap()
                .expose(),
            secret.expose(),
            "{name}"
        );
    }
}

#[test]
fn a_public_key_everybody_knows_the_secret_of_is_refused() {
    let secret = AccountSecret::random().unwrap();
    let lock = AccountSecretLock {
        account: "user_ana",
        version: 1,
        holder: AccountSecretFor::Recovery,
    };
    assert_eq!(
        lock_account_secret(&secret, lock, &[0; 32]).unwrap_err(),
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
        let sealed = seal_content(&secret, &key_ref(&input), &fields, plain).unwrap();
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
        input["revision"].as_u64().unwrap(),
        &read::<Vec<LockedKey>>(&input["holders"]),
    )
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
        let statement = next_account_key_statement(&read(&input["publicKey"])).unwrap();
        assert_eq!(sign(&input["previousSecret"], &statement), output, "{name}");
    }
    for (name, input, output) in cases("makes", "sign_artifact_key") {
        assert_eq!(
            sign(&input["secret"], &artifact_statement(&input)),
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
    for (name, input, output) in cases("opens", "check_artifact_key") {
        assert_eq!(
            signed(&input, &artifact_statement(&input)),
            !output.is_null(),
            "{name}"
        );
    }
}

#[test]
fn both_devices_get_the_promise_and_the_number() {
    fn asking<'a>(input: &'a Value, sealing: &'a [u8; 32], nonce: &'a [u8; 32]) -> Asking<'a> {
        Asking {
            account: text(&input["account"]),
            device: text(&input["device"]),
            sealing,
            nonce,
        }
    }
    for (name, input, output) in cases("makes", "approval_promise") {
        let (sealing, nonce) = (bytes(&input["sealing"]), bytes(&input["nonce"]));
        assert_eq!(
            approval_promise(asking(&input, &sealing, &nonce)),
            output,
            "{name}"
        );
    }
    for (name, input, output) in cases("makes", "approval_number") {
        let (asker, approver) = (&input["asker"], &input["approver"]);
        let (sealing, nonce) = (bytes(&asker["sealing"]), bytes(&asker["nonce"]));
        let halves = Halves {
            sealing: bytes(&approver["publicKey"]["sealing"]),
            signing: bytes(&approver["publicKey"]["signing"]),
        };
        let number = approval_number(
            asking(asker, &sealing, &nonce),
            Answering {
                by: text(&approver["by"]),
                nonce: &bytes(&approver["nonce"]),
                version: number(&approver["publicKey"]["version"]),
                halves: &halves,
            },
        );
        assert_eq!(number, output, "{name}");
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
    let secret = AccountSecret::random().unwrap();
    assert_eq!(format!("{secret:?}"), "AccountSecret(..)");
}
