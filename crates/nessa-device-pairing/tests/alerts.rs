use super::*;
use serde_json::{json, Value};

struct Now;

impl Clock for Now {
    fn unix_milliseconds(&self) -> u64 {
        7
    }
}

struct World {
    folder: tempfile::TempDir,
    alerts: FilePhoneAlerts,
}

const OWNER: &str = "owner";

fn token(digit: char) -> DeviceToken {
    DeviceToken::new(&digit.to_string().repeat(64)).unwrap()
}

fn wanted(token: DeviceToken, kinds: &[AlertKind]) -> WantedAlerts {
    WantedAlerts {
        token,
        service: PushService::Production,
        kinds: kinds.iter().copied().collect(),
    }
}

fn change<'a>(credential: &'a str, request: &'a str) -> AlertChange<'a> {
    AlertChange {
        credential,
        request,
        by: OWNER,
    }
}

impl World {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let alerts = FilePhoneAlerts::open(&folder.path().join("data"), Arc::new(Now));
        nessa_local_storage::create_directory(&folder.path().join("data")).unwrap();
        Self { folder, alerts }
    }

    fn kept(&self) -> Value {
        serde_json::to_value(self.alerts.read().unwrap()).unwrap()
    }

    fn events(&self) -> Vec<Value> {
        let text = std::fs::read_to_string(self.alerts.audit.join(EVENTS)).unwrap_or_default();
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn causes(&self) -> Vec<(String, String)> {
        let said = |event: &Value, name: &str| event[name].as_str().unwrap().to_owned();
        self.events()
            .iter()
            .filter(|event| event["phase"] == "done")
            .map(|event| (said(event, "credentialId"), said(event, "cause")))
            .collect()
    }
}

fn causes(said: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(credential, cause): &(&str, &str)| ((*credential).into(), (*cause).into());
    said.iter().map(owned).collect()
}

#[test]
fn spec_phonealerts_012_a_phone_apple_does_not_know_is_forgotten() {
    let world = World::new();
    let first = wanted(token('a'), &[AlertKind::NeedsYou]);
    world
        .alerts
        .set(change("phone", "one"), first.clone())
        .unwrap();
    assert_eq!(world.alerts.kept(), Ok(vec![("phone".to_owned(), first)]));
    let gone = |digit| {
        let change = change("phone", "phone_gone");
        world.alerts.forget_gone(change, &token(digit))
    };
    assert_eq!(gone('b'), Ok(()));
    assert_eq!(world.causes(), causes(&[("phone", "set")]));
    assert_eq!(gone('a'), Ok(()));
    assert_eq!(world.alerts.kept(), Ok(vec![]));
    let both = causes(&[("phone", "set"), ("phone", "gone_at_apple")]);
    assert_eq!(world.causes(), both);
}

#[test]
fn spec_phonealerts_012_a_new_token_is_not_forgotten_for_an_old_one() {
    let world = World::new();
    let set = |digit| {
        let wanted = wanted(token(digit), &[AlertKind::Failed]);
        world.alerts.set(change("phone", "set"), wanted).unwrap();
    };
    set('a');
    set('b');
    let gone = change("phone", "phone_gone");
    assert_eq!(world.alerts.forget_gone(gone, &token('a')), Ok(()));
    let kept = world.alerts.kept().unwrap();
    assert_eq!(kept[0].1.token, token('b'));
}

#[test]
fn spec_phonealerts_002_set_replaces_and_the_same_again_does_nothing() {
    let world = World::new();
    let first = wanted(token('a'), &[AlertKind::NeedsYou, AlertKind::Failed]);
    let set = |request, wanted| world.alerts.set(change("phone", request), wanted);
    assert_eq!(set("one", first.clone()), Ok(()));
    assert_eq!(set("two", first), Ok(()));
    assert_eq!(world.causes(), causes(&[("phone", "set")]));
    assert_eq!(set("three", wanted(token('a'), &[])), Ok(()));
    let kept = json!({"phone": {
        "token": "a".repeat(64), "service": "production", "kinds": [],
    }});
    assert_eq!(world.kept(), kept);
    let reopened = FilePhoneAlerts::open(&world.folder.path().join("data"), Arc::new(Now));
    assert_eq!(
        serde_json::to_value(reopened.read().unwrap()).unwrap(),
        kept
    );
}

#[test]
fn spec_phonealerts_003_one_phone_is_kept_once() {
    let world = World::new();
    let set = |credential, token| {
        let wanted = wanted(token, &[AlertKind::Finished]);
        world.alerts.set(change(credential, "set"), wanted).unwrap();
    };
    set("before", token('a'));
    set("another", token('b'));
    set("now", token('a'));
    let kept = world.kept();
    let phones: Vec<_> = kept.as_object().unwrap().keys().collect();
    assert_eq!(phones, ["another", "now"]);
    let last = causes(&[("now", "set"), ("before", "set_under_another_credential")]);
    assert_eq!(world.causes()[2..], last);
}

#[test]
fn spec_phonealerts_004_forgotten_when_asked_or_revoked() {
    let world = World::new();
    let asks = [
        (Forgotten::Asked, "removed"),
        (Forgotten::CredentialRevoked, "credential_revoked"),
    ];
    for (cause, said) in asks {
        let wants = wanted(token('a'), &[AlertKind::Handoff]);
        world.alerts.set(change("phone", "set"), wants).unwrap();
        for _ in 0..2 {
            world.alerts.forget(change("phone", "end"), cause).unwrap();
            assert_eq!(world.kept(), json!({}));
        }
        let causes = world.causes();
        assert_eq!(causes.last().unwrap().1, said);
    }
    assert_eq!(world.events().len(), 8);
}

#[test]
fn spec_phonealerts_005_a_change_is_recorded_without_the_token() {
    let world = World::new();
    let wants = |digit| wanted(token(digit), &[AlertKind::NeedsYou]);
    world
        .alerts
        .set(change("phone", "one"), wants('a'))
        .unwrap();
    world
        .alerts
        .set(change("phone", "two"), wants('b'))
        .unwrap();
    let standing = |digit| {
        json!({
            "tokenFingerprint": token(digit).fingerprint(),
            "service": "production",
            "kinds": ["needsYou"],
        })
    };
    assert_eq!(
        world.events()[2],
        json!({
            "observedAtMs": 7, "phase": "asked", "credentialId": "phone",
            "before": standing('a'), "after": standing('b'),
            "cause": "set", "initiator": OWNER, "requestId": "two",
        })
    );
    let text = std::fs::read_to_string(world.alerts.audit.join(EVENTS)).unwrap();
    assert!(!text.contains(&"a".repeat(64)) && !text.contains(&"b".repeat(64)));
    assert!(!format!("{:?}", wants('a')).contains(&"a".repeat(64)));
}

#[test]
fn spec_phonealerts_005_what_can_not_be_recorded_or_kept_is_not_changed() {
    let world = World::new();
    let set = |digit| {
        let wants = wanted(token(digit), &[AlertKind::NeedsYou]);
        world.alerts.set(change("phone", "set"), wants)
    };
    set('a').unwrap();
    let kept = world.kept();
    let events = world.alerts.audit.join(EVENTS);
    let aside = world.folder.path().join("aside");
    std::fs::rename(&events, &aside).unwrap();
    std::fs::create_dir(&events).unwrap();
    assert_eq!(set('b'), Err(AlertsRefused::NotRecorded));
    assert_eq!(world.kept(), kept);
    std::fs::remove_dir(&events).unwrap();
    std::fs::rename(&aside, &events).unwrap();
    let phones = world.alerts.root.join(PHONES);
    std::fs::write(&phones, "{").unwrap();
    assert_eq!(set('b'), Err(AlertsRefused::NotKept));
    assert_eq!(std::fs::read_to_string(&phones).unwrap(), "{");
    assert_eq!(world.events().len(), 2);
}

#[test]
fn spec_phonealerts_004_a_withdrawn_phone_goes_when_nothing_can_be_recorded() {
    let world = World::new();
    let events = world.alerts.audit.join(EVENTS);
    let aside = world.folder.path().join("aside");
    let forget = |cause| world.alerts.forget(change("phone", "end"), cause);
    for cause in [Forgotten::CredentialRevoked, Forgotten::Unpaired] {
        let wants = wanted(token('a'), &[AlertKind::NeedsYou]);
        world.alerts.set(change("phone", "set"), wants).unwrap();
        let before = world.events().len();
        std::fs::rename(&events, &aside).unwrap();
        std::fs::create_dir(&events).unwrap();
        assert_eq!(forget(Forgotten::Asked), Err(AlertsRefused::NotRecorded));
        assert_ne!(world.kept(), json!({}));
        for _ in 0..2 {
            assert_eq!(forget(cause), Err(AlertsRefused::NotConfirmed));
            assert_eq!(world.kept(), json!({}));
        }
        std::fs::remove_dir(&events).unwrap();
        std::fs::rename(&aside, &events).unwrap();
        for _ in 0..2 {
            assert_eq!(forget(cause), Ok(()));
        }
        let said = world.events().split_off(before);
        let phases: Vec<_> = said.iter().map(|event| &event["phase"]).collect();
        assert_eq!(phases, ["asked", "done"]);
    }
}

#[test]
fn spec_phonealerts_005_a_change_that_was_not_written_is_recorded_so() {
    let world = World::new();
    let set = |credential: &str, digit| {
        let wants = wanted(token(digit), &[AlertKind::NeedsYou]);
        world.alerts.set(change(credential, "set"), wants)
    };
    set("phone", 'a').unwrap();
    let mut phones = world.alerts.read().unwrap();
    let mut other = phones["phone"].clone();
    other.token = token('c').expose().to_owned();
    phones.insert(String::new(), other.clone());
    let room = MAX_BYTES as usize - serde_json::to_vec_pretty(&phones).unwrap().len();
    phones.remove("");
    phones.insert("c".repeat(room), other);
    world.alerts.write(&phones).unwrap();
    assert_eq!(set("another", 'b'), Err(AlertsRefused::NotConfirmed));
    assert!(world.alerts.read().unwrap() == phones);
    let phases: Vec<_> = world
        .events()
        .iter()
        .map(|event| event["phase"].clone())
        .collect();
    assert_eq!(phases, ["asked", "done", "asked", "not_confirmed"]);
    phones.retain(|credential, _| credential == "phone");
    world.alerts.write(&phones).unwrap();
    assert_eq!(set("another", 'b'), Ok(()));
}

#[test]
fn spec_phonealerts_006_only_a_whole_token_is_taken() {
    let long = "a".repeat(514);
    for wrong in ["", "ab", &"g".repeat(64), &"a".repeat(65), &long] {
        assert_eq!(DeviceToken::new(wrong), None, "{wrong}");
    }
    assert_eq!(
        DeviceToken::new(&"AB".repeat(32)).unwrap().expose(),
        "ab".repeat(32)
    );
}
