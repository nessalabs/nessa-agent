pub(super) struct ParsedToken {
    pub(super) access: Option<String>,
    pub(super) refresh: Option<String>,
    pub(super) expires_in: Option<u64>,
    pub(super) error: Option<String>,
}

pub(super) fn parse_token(body: &str) -> ParsedToken {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return ParsedToken {
            access: None,
            refresh: None,
            expires_in: None,
            error: None,
        };
    };
    ParsedToken {
        access: value
            .get("access_token")
            .and_then(|token| token.as_str())
            .map(str::to_owned),
        refresh: value
            .get("refresh_token")
            .and_then(|token| token.as_str())
            .map(str::to_owned),
        expires_in: value.get("expires_in").and_then(|seconds| seconds.as_u64()),
        error: value
            .get("error")
            .and_then(|error| error.as_str())
            .map(str::to_owned),
    }
}
