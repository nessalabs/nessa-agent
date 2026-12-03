use super::arguments::ReceiptNonce;
use crate::host_install::domain::Refusal;
use serde_json::{json, Value};
use std::io::Write;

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

    pub fn failure(&self) -> Option<&str> {
        if self.is_ok() {
            return None;
        }
        Some(self.0["refusal"].as_str().unwrap_or("io_failed"))
    }

    pub fn body(&self) -> &Value {
        &self.0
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
    fn a_refused_receipt_fails_the_call_with_its_code() {
        assert_eq!(Receipt::ok(json!({"drained": true})).failure(), None);
        assert_eq!(
            Receipt::refused(Refusal::ReceiptNotKept, "disk full").failure(),
            Some("receipt_not_kept")
        );
    }
}
