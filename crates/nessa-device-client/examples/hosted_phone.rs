//! The phone's hosted sign-in path, run from a terminal against a test
//! gateway and its fake provider (stress step `hostedSignIn`): sign in
//! through [`NativeHostedGateway`] with a stand-in sign-in sheet and an
//! in-memory Keychain, open a product session with the ID token, refresh
//! it, sign out, and find no sign-in left.
//!
//! `hosted_phone <gateway origin> <provider user>` prints one JSON object.
//! The stand-in sheet only works with a provider that approves at once
//! (`login_hint`) and an http (loopback) provider.
use nessa_device_client::{
    NativeHostedBrowser, NativeHostedError, NativeHostedGateway, NativeHostedKeychain,
    NativeProductCompletionKind,
};
use serde_json::json;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Keychain(Mutex<HashMap<String, Vec<u8>>>);
impl NativeHostedKeychain for Keychain {
    fn load(&self, origin: String) -> Result<Option<Vec<u8>>, NativeHostedError> {
        Ok(self.0.lock().unwrap().get(&origin).cloned())
    }
    fn save(&self, origin: String, bytes: Vec<u8>) -> Result<(), NativeHostedError> {
        self.0.lock().unwrap().insert(origin, bytes);
        Ok(())
    }
}

/// Follows the provider's approval once, as the sheet would, and returns
/// where the provider sent it.
struct Sheet {
    user: String,
}
impl NativeHostedBrowser for Sheet {
    fn redirect_uri(&self) -> String {
        "nessa://hosted/callback".into()
    }
    fn authenticate(&self, url: String) -> Option<String> {
        let mut url = url::Url::parse(&url).ok()?;
        url.query_pairs_mut().append_pair("login_hint", &self.user);
        let host = url.host_str()?.to_owned();
        let port = url.port_or_known_default()?;
        let mut stream = TcpStream::connect((host.as_str(), port)).ok()?;
        let target = match url.query() {
            Some(query) => format!("{}?{query}", url.path()),
            None => url.path().to_owned(),
        };
        write!(
            stream,
            "GET {target} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n"
        )
        .ok()?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer).ok()?;
        answer.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("location")
                .then(|| value.trim().to_owned())
        })
    }
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let (Some(origin), Some(user)) = (arguments.next(), arguments.next()) else {
        eprintln!("usage: hosted_phone <gateway origin> <provider user>");
        std::process::exit(2);
    };
    let keychain = Arc::new(Keychain::default());
    let gateway = NativeHostedGateway::new(origin, keychain.clone()).unwrap_or_else(|error| {
        println!("{}", json!({ "error": format!("{error:?}") }));
        std::process::exit(1);
    });
    let before = gateway.signed_in();
    let signed = gateway.sign_in(Arc::new(Sheet { user }));
    let kept = gateway.signed_in();
    let mut outcome = json!({
        "signedInBefore": format!("{before:?}"),
        "signIn": format!("{signed:?}"),
        "signedInAfter": format!("{kept:?}"),
        "refreshDueInMs": gateway.refresh_due_in_ms().ok(),
        "keychainHoldsToken": keychain.0.lock().unwrap().values().any(|bytes| {
            String::from_utf8_lossy(bytes).contains("\"token\"")
        }),
    });
    if signed.is_ok() {
        match gateway.open_product("hosted-phone".into()) {
            Ok(session) => match session.wait_ready() {
                Ok(ready) => {
                    let ready: serde_json::Value =
                        serde_json::from_str(&ready.json().unwrap_or_default()).unwrap_or_default();
                    outcome["principalId"] = ready["principalId"].clone();
                    outcome["expiresAt"] = ready["expiresAtSeconds"].clone();
                    let refreshed = gateway
                        .session_refresh_params()
                        .map_err(|error| format!("{error:?}"))
                        .and_then(|params| {
                            session
                                .request("connection.refresh".into(), params)
                                .map_err(|error| format!("{error:?}"))
                        });
                    outcome["refresh"] = match refreshed {
                        Ok(ticket) => {
                            let settled = ticket.wait();
                            json!({
                                "kind": format!("{:?}", settled.kind()),
                                "ok": settled.kind() == NativeProductCompletionKind::Response
                                    && settled
                                        .response_json()
                                        .ok()
                                        .flatten()
                                        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                                        .is_some_and(|response| response["ok"] == true),
                            })
                        }
                        Err(error) => json!({ "error": error }),
                    };
                    session.request_close();
                    let _ = session.close();
                }
                Err(error) => outcome["ready"] = json!(format!("{error:?}")),
            },
            Err(error) => outcome["open"] = json!(format!("{error:?}")),
        }
    }
    outcome["signOut"] = json!(format!("{:?}", gateway.sign_out()));
    outcome["openAfterSignOut"] = json!(match gateway.open_product("hosted-phone".into()) {
        Ok(_) => "opened".to_owned(),
        Err(error) => format!("{error:?}"),
    });
    println!("{outcome}");
}
