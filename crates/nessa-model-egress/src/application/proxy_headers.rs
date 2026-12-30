const FORWARDED_HEADERS: [&str; 6] = [
    "content-type",
    "accept",
    "user-agent",
    "anthropic-version",
    "anthropic-beta",
    "openai-beta",
];

pub(super) fn forwarded(headers: &[(String, String)]) -> Vec<(String, String)> {
    headers
        .iter()
        .filter(|(name, _)| {
            let name = name.to_ascii_lowercase();
            FORWARDED_HEADERS.contains(&name.as_str()) || name.starts_with("x-stainless-")
        })
        .cloned()
        .collect()
}

const ANSWERED_HEADERS: [&str; 5] = [
    "content-type",
    "retry-after",
    "request-id",
    "x-request-id",
    "openai-processing-ms",
];

const ANSWERED_PREFIXES: [&str; 2] = ["anthropic-ratelimit-", "x-ratelimit-"];

pub(super) fn answered(headers: Vec<(String, String)>) -> Vec<(String, String)> {
    headers
        .into_iter()
        .filter(|(name, _)| {
            let name = name.to_ascii_lowercase();
            ANSWERED_HEADERS.contains(&name.as_str())
                || ANSWERED_PREFIXES
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
        })
        .collect()
}

pub(super) fn bearer(headers: &[(String, String)]) -> Option<String> {
    let find = |wanted: &str| {
        headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
            .map(|(_, value)| value.trim().to_owned())
    };
    find("x-api-key").filter(|key| !key.is_empty()).or_else(|| {
        find("authorization")
            .and_then(|value| {
                let (scheme, token) = value.split_once(' ')?;
                scheme
                    .eq_ignore_ascii_case("bearer")
                    .then(|| token.trim().to_owned())
            })
            .filter(|token| !token.is_empty())
    })
}
