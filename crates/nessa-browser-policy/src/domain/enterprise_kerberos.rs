use super::{HostPattern, WINDOWS_ARGUMENT_CAP, WINDOWS_AUTH_PREFIX, WINDOWS_AUTH_RESTRICTED};

pub(super) fn windows_argument(hosts: &[HostPattern]) -> Option<String> {
    if hosts.is_empty() {
        return None;
    }
    let mut body = String::new();
    for (index, host) in hosts.iter().enumerate() {
        if index > 0 {
            body.push(',');
        }
        let text = host.to_string();
        if text.is_empty()
            || text == "*"
            || text
                .chars()
                .any(|character| character.is_whitespace() || matches!(character, '"' | '\'' | ';'))
        {
            return Some(WINDOWS_AUTH_RESTRICTED.to_string());
        }
        body.push_str(&text);
    }
    let argument = format!("{WINDOWS_AUTH_PREFIX}{body}");
    if argument.len() > WINDOWS_ARGUMENT_CAP || argument.contains("--disable") {
        return Some(WINDOWS_AUTH_RESTRICTED.to_string());
    }
    Some(argument)
}
