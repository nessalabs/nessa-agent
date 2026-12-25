use super::*;
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::Mutex};

#[derive(Default)]
struct Keychain(Mutex<BTreeMap<String, Vec<u8>>>);
impl DocKeyStore for Keychain {
    fn read(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, DocKeyFailure> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .get(item)
            .cloned()
            .map(Zeroizing::new))
    }
    fn keep(&self, item: &str, key: &[u8]) -> Result<bool, DocKeyFailure> {
        self.0.lock().unwrap().insert(item.into(), key.into());
        Ok(true)
    }
    fn forget(&self, item: &str) -> Result<(), DocKeyFailure> {
        self.0.lock().unwrap().remove(item);
        Ok(())
    }
}

fn asks(store: &Arc<Keychain>, request: Value) -> Result<Value, DocKeyFailure> {
    let request = serde_json::from_value(request).map_err(|_| DocKeyFailure::Invalid)?;
    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(execute(store.clone(), request))
}

fn key(byte: u8) -> String {
    STANDARD.encode([byte; KEY_BYTES])
}

#[test]
fn spec_docaway_004_a_key_per_gateway() {
    let store = Arc::new(Keychain::default());
    let read = |gateway: &str| asks(&store, json!({"operation": "read", "gateway": gateway}));
    let keep = |gateway: &str, key: String| {
        asks(
            &store,
            json!({"operation": "keep", "gateway": gateway, "key": key}),
        )
    };
    assert_eq!(read("local"), Ok(Value::Null));
    assert_eq!(keep("local", key(1)), Ok(json!(true)));
    assert_eq!(keep("guest:wss://a.example/x", key(2)), Ok(json!(true)));
    assert_eq!(read("local"), Ok(json!(key(1))));
    assert_eq!(keep("local", key(3)), Ok(json!(true)));
    assert_eq!(read("local"), Ok(json!(key(3))));
    assert_eq!(
        asks(&store, json!({"operation": "forget", "gateway": "local"})),
        Ok(Value::Null)
    );
    assert_eq!(read("local"), Ok(Value::Null));
    assert_eq!(read("guest:wss://a.example/x"), Ok(json!(key(2))));
}

#[test]
fn spec_docaway_004_only_a_whole_key_is_kept_or_read() {
    let store = Arc::new(Keychain::default());
    for (gateway, key) in [
        ("local", STANDARD.encode([1; 31])),
        ("local", "not base64!".into()),
        ("", key(1)),
        (&"g".repeat(LONGEST_GATEWAY_NAME + 1), key(1)),
    ] {
        assert_eq!(
            asks(
                &store,
                json!({"operation": "keep", "gateway": gateway, "key": key})
            ),
            Err(DocKeyFailure::Invalid)
        );
    }
    assert!(store.0.lock().unwrap().is_empty());
    store.keep(&item("local").unwrap(), b"cut").unwrap();
    assert_eq!(
        asks(&store, json!({"operation": "read", "gateway": "local"})),
        Ok(Value::Null)
    );
}

#[test]
fn spec_docaway_004_the_item_never_shows_the_gateway() {
    let name = item("wss://home.example").unwrap();
    assert!(!name.contains("example"));
    assert!(name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'));
}

#[test]
fn spec_docaway_004_without_a_keychain_nothing_is_kept() {
    let request = |value| serde_json::from_value(value).unwrap();
    let kept = answer(
        &NoDocKeys,
        request(json!({"operation": "keep", "gateway": "local", "key": key(1)})),
    );
    assert_eq!(kept, Ok(json!(false)));
    let read = answer(
        &NoDocKeys,
        request(json!({"operation": "read", "gateway": "local"})),
    );
    assert_eq!(read, Ok(Value::Null));
}
