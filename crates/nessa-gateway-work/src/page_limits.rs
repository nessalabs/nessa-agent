use nessa_agent_domain::mcp_apps::{UiCsp, UiPermissions};
use nessa_contract_work::shapes::{McpUiCsp, McpUiPermissions};

pub(crate) fn ui_csp(csp: &UiCsp) -> McpUiCsp {
    let list = |values: &[Box<str>]| values.iter().map(|value| value.to_string()).collect();
    McpUiCsp {
        connect_domains: list(csp.connect_domains()),
        resource_domains: list(csp.resource_domains()),
        frame_domains: list(csp.frame_domains()),
        base_uri_domains: list(csp.base_uri_domains()),
    }
}

pub(crate) fn ui_permissions(permissions: UiPermissions) -> McpUiPermissions {
    McpUiPermissions {
        camera: permissions.camera,
        microphone: permissions.microphone,
        geolocation: permissions.geolocation,
        clipboard_write: permissions.clipboard_write,
    }
}
