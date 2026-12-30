use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GatewayStatus {
    Serving { socket: String },
    NotServing(String),
}

pub fn fresh_nonce() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system has randomness");
    hex::encode(bytes)
}

pub fn receipt_line<'a>(stdout: &'a str, nonce: &str) -> Option<&'a str> {
    let prefix = format!("NESSA-RECEIPT {nonce} ");
    stdout.lines().find_map(|line| line.strip_prefix(&prefix))
}

pub fn read_status(stdout: &[u8], nonce: &str) -> Option<GatewayStatus> {
    let text = String::from_utf8_lossy(stdout);
    let body: Value = serde_json::from_str(receipt_line(&text, nonce)?).ok()?;
    if body["ok"] != Value::Bool(true) {
        let said = body["detail"]
            .as_str()
            .or_else(|| body["refusal"].as_str())
            .unwrap_or("nessa service status refused");
        return Some(GatewayStatus::NotServing(said.to_owned()));
    }
    if body["serving"] != Value::Bool(true) {
        return Some(GatewayStatus::NotServing(
            "the host's gateway is not running".into(),
        ));
    }
    Some(match body["listening"]["socket"].as_str() {
        Some(socket) if crate::domain::valid_remote_socket_path(socket) => {
            GatewayStatus::Serving {
                socket: socket.to_owned(),
            }
        }
        _ => GatewayStatus::NotServing("the host's gateway published no unix socket".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_nonces_serving_receipt_names_the_socket() {
        let out = b"motd\nNESSA-RECEIPT other {\"ok\":true,\"serving\":true,\"listening\":{\"socket\":\"/x\"}}\nNESSA-RECEIPT mine {\"ok\":true,\"serving\":true,\"listening\":{\"socket\":\"/run/user/1/nessa/prod/gateway.sock\"}}\n";
        assert_eq!(
            read_status(out, "mine"),
            Some(GatewayStatus::Serving {
                socket: "/run/user/1/nessa/prod/gateway.sock".into()
            })
        );
        assert!(matches!(
            read_status(b"NESSA-RECEIPT n {\"ok\":true,\"serving\":false}\n", "n"),
            Some(GatewayStatus::NotServing(_))
        ));
        assert!(matches!(
            read_status(
                b"NESSA-RECEIPT n {\"ok\":true,\"serving\":true,\"listening\":{}}\n",
                "n"
            ),
            Some(GatewayStatus::NotServing(_))
        ));
        assert_eq!(read_status(b"nothing", "n"), None);
        assert_ne!(fresh_nonce(), fresh_nonce());
    }

    #[test]
    fn rejects_remote_socket_with_colon_whitespace_or_control_chars() {
        for bad in [
            "/x:127.0.0.1:22",
            "/run/has space.sock",
            "/run/has\ttab.sock",
            "/run/has\nnewline.sock",
            "/run/has\x00nul.sock",
            "relative/path.sock",
        ] {
            let line = format!(
                "NESSA-RECEIPT n {}\n",
                serde_json::json!({
                    "ok": true,
                    "serving": true,
                    "listening": { "socket": bad }
                })
            );
            assert!(
                matches!(
                    read_status(line.as_bytes(), "n"),
                    Some(GatewayStatus::NotServing(_))
                ),
                "expected NotServing for {bad:?}"
            );
        }
    }
}
