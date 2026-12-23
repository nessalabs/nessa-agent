use nessa_agent_domain::mcp_apps::{UiCsp, UiPermissions};
use nessa_protocol::product::generated::{McpRemoteErrorDetails, McpUiCsp, McpUiPermissions};

const MAX_REMOTE_MESSAGE_CHARS: usize = 512;
const MAX_REMOTE_CODE: i64 = 9_007_199_254_740_991;

pub fn ui_csp(csp: &UiCsp) -> McpUiCsp {
    let list = |values: &[Box<str>]| values.iter().map(|value| value.to_string()).collect();
    McpUiCsp {
        connect_domains: list(csp.connect_domains()),
        resource_domains: list(csp.resource_domains()),
        frame_domains: list(csp.frame_domains()),
        base_uri_domains: list(csp.base_uri_domains()),
    }
}

pub fn ui_permissions(permissions: UiPermissions) -> McpUiPermissions {
    McpUiPermissions {
        camera: permissions.camera,
        microphone: permissions.microphone,
        geolocation: permissions.geolocation,
        clipboard_write: permissions.clipboard_write,
    }
}

pub fn remote_details(code: i64, message: &str) -> Option<McpRemoteErrorDetails> {
    (-MAX_REMOTE_CODE..=MAX_REMOTE_CODE)
        .contains(&code)
        .then(|| McpRemoteErrorDetails {
            code,
            message: remote_message(message),
        })
}

fn remote_message(message: &str) -> String {
    message
        .chars()
        .take(MAX_REMOTE_MESSAGE_CHARS)
        .map(|character| {
            if character.is_control() || reorders_text(character) {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn reorders_text(character: char) -> bool {
    matches!(
        character,
        '\u{200E}' | '\u{200F}' | '\u{061C}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_servers_message_is_bounded_in_characters_with_control_characters_as_spaces() {
        assert_eq!(remote_message("bad\nparams\t!"), "bad params !");
        let long = "é".repeat(600);
        let bounded = remote_message(&long);
        assert_eq!(bounded.chars().count(), 512);
        assert!(bounded.chars().all(|character| character == 'é'));
        assert_eq!(remote_message(&"a".repeat(512)), "a".repeat(512));
    }

    #[test]
    fn a_reordering_character_is_shown_as_a_space() {
        assert_eq!(
            remote_message("a\u{202E}b\u{2066}c\u{2028}d\u{200F}e"),
            "a b c d e"
        );
    }

    #[test]
    fn the_schema_states_the_bounds_of_a_remote_error() {
        let schema: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../protocol/product/v1.json"
        )))
        .unwrap();
        let remote = &schema["$defs"]["McpRemoteErrorDetails"]["properties"];
        assert_eq!(
            remote["message"]["maxLength"].as_u64(),
            Some(MAX_REMOTE_MESSAGE_CHARS as u64)
        );
        assert_eq!(remote["code"]["maximum"].as_i64(), Some(MAX_REMOTE_CODE));
        assert_eq!(remote["code"]["minimum"].as_i64(), Some(-MAX_REMOTE_CODE));
    }

    #[test]
    fn a_code_past_what_a_number_keeps_exactly_has_no_details() {
        for code in [MAX_REMOTE_CODE, -MAX_REMOTE_CODE] {
            assert!(remote_details(code, "gone").is_some());
            assert!(remote_details(code + code.signum(), "gone").is_none());
        }
    }
}
