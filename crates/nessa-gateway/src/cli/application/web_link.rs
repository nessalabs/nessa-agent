use super::{invoke, CallFailure, Gateway};
use crate::browser_session::domain::value_objects::LoginCode;
use serde_json::json;
use std::net::SocketAddr;

pub fn web_link(gateway: &mut dyn Gateway, address: SocketAddr) -> Result<String, CallFailure> {
    let payload = invoke(gateway, "browser.loginCode", json!({}))?;
    let code = payload["code"]
        .as_str()
        .and_then(LoginCode::new)
        .ok_or_else(|| CallFailure {
            code: "invalid_response".into(),
            detail: "the gateway answered no login code".into(),
        })?;
    let port = address.port();
    Ok(format!("http://127.0.0.1:{port}/#login={}", code.as_str()))
}
