use super::ports::HostFailure;
use super::wire::Wire;
use serde_json::{json, Map, Value};

const SECRET_FIELDS: [&str; 2] = ["credential", "code"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Initiator {
    pub user: String,
    pub uid: u32,
    pub from: Option<String>,
}

pub trait HostAudit {
    fn open(&self, nonce: &str, record: &Value) -> Result<(), HostFailure>;
    fn close(&self, nonce: &str, record: &Value) -> Result<(), HostFailure>;
    fn latest(&self) -> Result<Option<Value>, HostFailure>;
}

pub(super) struct Transition {
    record: Map<String, Value>,
}

impl Transition {
    pub(super) fn new(nonce: &str, operation: &str, arguments: Value, by: &Initiator) -> Self {
        let mut record = Map::new();
        record.insert("nonce".into(), json!(nonce));
        record.insert("operation".into(), json!(operation));
        record.insert("arguments".into(), arguments);
        record.insert(
            "initiator".into(),
            json!({"user": by.user, "uid": by.uid, "from": by.from}),
        );
        record.insert("before".into(), Value::Null);
        record.insert("outcome".into(), Value::Null);
        Self { record }
    }

    pub(super) fn before(&mut self, snapshot: Value) {
        self.record.insert("before".into(), snapshot);
    }

    pub(super) fn after(&mut self, snapshot: Value) {
        self.record.insert("after".into(), snapshot);
    }

    pub(super) fn outcome(
        &mut self,
        outcome: &Result<Value, (nessa_host_core::install::Refusal, String)>,
    ) {
        let recorded = match outcome {
            Ok(fields) => {
                let mut kept = json!({"ok": true});
                if let (Some(kept), Some(fields)) = (kept.as_object_mut(), fields.as_object()) {
                    for (name, value) in fields {
                        if !SECRET_FIELDS.contains(&name.as_str()) {
                            kept.insert(name.clone(), value.clone());
                        }
                    }
                }
                kept
            }
            Err((refusal, detail)) => {
                json!({"ok": false, "refusal": refusal.wire(), "detail": detail})
            }
        };
        self.record.insert("outcome".into(), recorded);
    }

    pub(super) fn record(&self) -> Value {
        Value::Object(self.record.clone())
    }
}
