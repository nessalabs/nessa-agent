use super::arguments::ReceiptNonce;
use crate::host_install::domain::Refusal;
use serde_json::{json, Value};
use std::io::Write;

const SECRET_FIELDS: [&str; 2] = ["credential", "code"];

#[derive(Debug, Clone, PartialEq)]
pub struct Receipt(Value);

impl Receipt {
    pub fn ok(fields: Value) -> Self {
        let mut body = json!({"ok": true});
        if let (Some(body), Value::Object(fields)) = (body.as_object_mut(), fields) {
            body.extend(fields);
        }
        Self(body)
    }

    pub fn refused(refusal: Refusal, detail: impl Into<String>) -> Self {
        Self(json!({"ok": false, "refusal": refusal, "detail": detail.into()}))
    }

    pub fn is_ok(&self) -> bool {
        self.0["ok"] == Value::Bool(true)
    }

    pub fn kept_or_flagged(mut self, kept: Result<(), String>) -> Self {
        if let (Err(detail), Some(body)) = (kept, self.0.as_object_mut()) {
            body.insert("receiptNotKept".into(), Value::String(detail));
        }
        self
    }

    pub fn failure(&self) -> Option<&str> {
        if !self.is_ok() {
            return Some(self.0["refusal"].as_str().unwrap_or("io_failed"));
        }
        self.0.get("receiptNotKept").map(|_| "receipt_not_kept")
    }

    pub fn body(&self) -> &Value {
        &self.0
    }

    pub fn kept(&self) -> Value {
        let mut kept = self.0.clone();
        if let Some(fields) = kept.as_object_mut() {
            for field in SECRET_FIELDS {
                fields.remove(field);
            }
        }
        kept
    }

    pub fn line(&self, nonce: &ReceiptNonce) -> String {
        format!("NESSA-RECEIPT {} {}\n", nonce.as_str(), self.0)
    }

    pub fn print(&self, nonce: &ReceiptNonce) -> std::io::Result<()> {
        let mut out = std::io::stdout().lock();
        out.write_all(self.line(nonce).as_bytes())?;
        out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_receipt_is_one_framed_json_line() {
        let nonce = ReceiptNonce::parse("abcdefgh").unwrap();
        let ok = Receipt::ok(json!({"drained": true}));
        assert_eq!(
            ok.line(&nonce),
            "NESSA-RECEIPT abcdefgh {\"ok\":true,\"drained\":true}\n"
        );
        let refused = Receipt::refused(Refusal::NamespaceInUse, "held");
        assert!(!refused.is_ok());
        assert_eq!(
            refused.line(&nonce),
            "NESSA-RECEIPT abcdefgh {\"ok\":false,\"refusal\":\"namespace_in_use\",\"detail\":\"held\"}\n"
        );
        assert_eq!(
            serde_json::to_value(Refusal::WrongGateway).unwrap(),
            json!("wrongGateway")
        );
    }

    #[test]
    fn a_receipt_that_could_not_be_kept_says_so_and_fails_the_call() {
        let done = Receipt::ok(json!({"activated": "1.0.0-0123abcd"}));
        assert_eq!(done.clone().kept_or_flagged(Ok(())).failure(), None);
        let unkept = done.kept_or_flagged(Err("disk full".into()));
        assert!(unkept.is_ok());
        assert_eq!(unkept.body()["activated"], "1.0.0-0123abcd");
        assert_eq!(unkept.body()["receiptNotKept"], "disk full");
        assert_eq!(unkept.failure(), Some("receipt_not_kept"));
        let refused = Receipt::refused(Refusal::Busy, "work").kept_or_flagged(Ok(()));
        assert_eq!(refused.failure(), Some("busy"));
    }

    #[test]
    fn a_kept_receipt_holds_no_secret() {
        let issued = Receipt::ok(json!({"credentialId": "c1", "credential": "s", "code": "x"}));
        assert_eq!(issued.kept(), json!({"ok": true, "credentialId": "c1"}));
        assert_eq!(issued.body()["credential"], json!("s"));
    }
}
