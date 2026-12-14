pub const MAX_CLIENT_KEY_LEN: usize = 64;

const KEY_PREFIX: &str = "nessa-";

pub fn valid_client_key(client: &str) -> bool {
    !client.is_empty()
        && client.len() <= MAX_CLIENT_KEY_LEN
        && client
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub fn client_key_for_gateway(gateway_id: &str) -> String {
    let body_limit = MAX_CLIENT_KEY_LEN - KEY_PREFIX.len();
    let key: String = gateway_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .take(body_limit)
        .collect();
    format!("{KEY_PREFIX}{key}")
        .chars()
        .take(MAX_CLIENT_KEY_LEN)
        .collect()
}

pub fn host_client_credential_prefix(client: &str) -> String {
    format!("host-client:{client}:")
}

pub fn legacy_client_principal(client: &str) -> String {
    format!("host-client:{client}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_client_keys_are_valid_and_bounded() {
        let key = client_key_for_gateway("gw_01HXYZ.abc/def");
        assert_eq!(key, "nessa-gw-01HXYZ-abc-def");
        assert!(valid_client_key(&key));

        let long = client_key_for_gateway(&"g".repeat(200));
        assert_eq!(long.len(), MAX_CLIENT_KEY_LEN);
        assert!(valid_client_key(&long));

        assert!(!valid_client_key(""));
        assert!(!valid_client_key("bad:key"));
        assert!(!valid_client_key(&"a".repeat(MAX_CLIENT_KEY_LEN + 1)));
    }
}
