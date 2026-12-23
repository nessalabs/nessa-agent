use crate::application::McpAppRef;
use nessa_agent_domain::mcp_apps::{UiCsp, UiPermissions};
use nessa_protocol::product::generated::{
    McpAppReference, McpRemoteErrorDetails, McpUiCsp, McpUiPermissions,
};
use uuid::Uuid;

const MAX_IDENTITY_BYTES: usize = 256;
const MAX_REMOTE_MESSAGE_CHARS: usize = 512;
const MAX_REMOTE_CODE: i64 = 9_007_199_254_740_991;

pub fn named_app(app: McpAppReference) -> Option<McpAppRef> {
    let is_identity = |value: &str| !value.is_empty() && value.len() <= MAX_IDENTITY_BYTES;
    let is_mount = Uuid::try_parse(&app.instance_id)
        .is_ok_and(|mount| mount.hyphenated().to_string() == app.instance_id);
    (is_identity(&app.execution_id) && is_identity(&app.tool_id) && is_mount).then_some(McpAppRef {
        execution_id: app.execution_id,
        tool_id: app.tool_id,
        instance_id: app.instance_id,
    })
}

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
    fn an_app_is_named_by_bounded_identities_and_the_hosts_lowercase_uuid() {
        const MOUNT: &str = "6f1d6c0e-8f8c-4a52-9b8e-1f6c3d2a4b5c";
        let app = |execution: &str, tool: &str, mount: &str| {
            named_app(McpAppReference {
                execution_id: execution.into(),
                tool_id: tool.into(),
                instance_id: mount.into(),
            })
        };
        assert_eq!(app("e", "t", MOUNT).unwrap().instance_id, MOUNT);
        assert!(app(&"x".repeat(256), &"y".repeat(256), MOUNT).is_some());
        let long = "x".repeat(257);
        for (execution, tool, mount) in [
            ("", "t", MOUNT),
            ("e", "", MOUNT),
            (&long, "t", MOUNT),
            ("e", &long, MOUNT),
            ("e", "t", &MOUNT.to_uppercase()),
            ("e", "t", &MOUNT.replace('-', "")),
            ("e", "t", &format!("{{{MOUNT}}}")),
            ("e", "t", "not-a-mount"),
            ("e", "t", ""),
        ] {
            assert_eq!(app(execution, tool, mount), None);
        }
        let schema: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../protocol/product/v1.json"
        )))
        .unwrap();
        let app = &schema["$defs"]["McpAppReference"]["properties"];
        for identity in ["executionId", "toolId"] {
            assert_eq!(
                app[identity]["x-utf8MaxBytes"].as_u64(),
                Some(MAX_IDENTITY_BYTES as u64)
            );
        }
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
