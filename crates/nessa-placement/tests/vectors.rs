use nessa_placement::infrastructure::wire::{WireDecision, WireKey, WireSnapshot, WireUpdate};
use nessa_placement::{
    apply, key_for_host, route, HostName, PlacementSnapshot, PlacementUpdate, RouteKey,
};
use serde::Deserialize;

const VECTORS: &str = include_str!("../../../protocol/router/vectors.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    version: u8,
    hosts: Vec<HostCase>,
    apply: Vec<ApplyCase>,
    route: Vec<RouteCase>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HostCase {
    name: String,
    raw: String,
    domain: String,
    key: Option<WireKey>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplyCase {
    name: String,
    updates: Vec<WireUpdate>,
    moved: Vec<bool>,
    snapshot: WireSnapshot,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteCase {
    name: String,
    updates: Vec<WireUpdate>,
    key: WireKey,
    pick: String,
    decision: WireDecision,
}

fn applied(updates: &[WireUpdate]) -> (PlacementSnapshot, Vec<bool>) {
    let mut cache = PlacementSnapshot::default();
    let moved = updates
        .iter()
        .map(|update| {
            let update: PlacementUpdate = update.try_into().unwrap();
            assert_eq!(
                &WireUpdate::from(&update),
                &WireUpdate::from(&update.clone())
            );
            apply(&mut cache, update)
        })
        .collect();
    (cache, moved)
}

#[test]
fn the_shared_vectors_hold() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    assert_eq!(vectors.version, 1);
    for case in &vectors.hosts {
        let domain = HostName::new(case.domain.as_str()).unwrap();
        let key = key_for_host(&case.raw, &domain);
        assert_eq!(key.as_ref().map(WireKey::from), case.key, "{}", case.name);
    }
    for case in &vectors.apply {
        let (cache, moved) = applied(&case.updates);
        assert_eq!(moved, case.moved, "{}", case.name);
        assert_eq!(WireSnapshot::from(&cache), case.snapshot, "{}", case.name);
        let read: PlacementSnapshot = (&case.snapshot).try_into().unwrap();
        assert_eq!(read, cache, "{}", case.name);
    }
    for case in &vectors.route {
        let (cache, _) = applied(&case.updates);
        let key: RouteKey = (&case.key).try_into().unwrap();
        let pick: u64 = case.pick.parse().unwrap();
        assert_eq!(
            WireDecision::from(&route(&cache, &key, pick)),
            case.decision,
            "{}",
            case.name
        );
    }
}

#[test]
fn the_wire_refuses_what_the_types_refuse() {
    let update = |text: &str| -> Result<PlacementUpdate, String> {
        let wire: WireUpdate = serde_json::from_str(text).map_err(|error| error.to_string())?;
        (&wire)
            .try_into()
            .map_err(|error: nessa_placement::infrastructure::wire::WireError| error.to_string())
    };
    for bad in [
        r#"{"kind":"deployment","deployment":"acme","cell":"eu1","epoch":"0"}"#,
        r#"{"kind":"deployment","deployment":"acme","cell":"eu1","epoch":7}"#,
        r#"{"kind":"deployment","deployment":"Acme","cell":"eu1","epoch":"7"}"#,
        r#"{"kind":"deployment","deployment":"acme","cell":"eu1","epoch":"7","extra":1}"#,
        r#"{"kind":"removed","deployment":"acme","epoch":"07"}"#,
        r#"{"kind":"cell","cell":"eu1","epoch":"1","replicas":[{"replica":"a","address":"10.0.0.1:1","weight":1},{"replica":"a","address":"10.0.0.2:1","weight":1}]}"#,
        r#"{"kind":"cell","cell":"eu1","epoch":"1","replicas":[{"replica":"a","address":"nowhere","weight":1}]}"#,
        r#"{"kind":"cell","cell":"eu1","epoch":"1","replicas":[{"replica":"a","address":"10.0.0.1:1","weight":65536}]}"#,
        r#"{"kind":"key","key":{"kind":"deployment","deployment":"acme"},"deployment":"acme"}"#,
        r#"{"kind":"key","key":{"kind":"native","key":"0A"},"deployment":"acme"}"#,
        r#"{"kind":"key","key":{"kind":"host","host":"Chat.acme.com"},"deployment":"acme"}"#,
        r#"{"kind":"moved","deployment":"acme"}"#,
    ] {
        assert!(update(bad).is_err(), "{bad}");
    }
    let both: WireSnapshot = serde_json::from_str(
        r#"{"deployments":[{"deployment":"acme","cell":"eu1","epoch":"3"}],"removed":[{"deployment":"acme","epoch":"5"}],"cells":[],"keys":[]}"#,
    )
    .unwrap();
    assert!(PlacementSnapshot::try_from(&both).is_err());
}
