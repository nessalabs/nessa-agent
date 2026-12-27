use super::{invoke, CallFailure, Gateway};
use nessa_browser_sessions::domain::value_objects::LoginCode;
use serde_json::json;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

pub fn web_link(gateway: &mut dyn Gateway, address: SocketAddr) -> Result<String, CallFailure> {
    let payload = invoke(gateway, "credentials.createLoginCode", json!({}))?;
    let code = payload["code"]
        .as_str()
        .and_then(LoginCode::new)
        .ok_or_else(|| CallFailure {
            code: "invalid_response".into(),
            detail: "the gateway answered no login code".into(),
        })?;
    let page = match address.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => {
            SocketAddr::from((Ipv4Addr::LOCALHOST, address.port()))
        }
        IpAddr::V6(ip) if ip.is_unspecified() => {
            SocketAddr::from((Ipv6Addr::LOCALHOST, address.port()))
        }
        _ => address,
    };
    Ok(format!("http://{page}/#login={}", code.as_str()))
}
