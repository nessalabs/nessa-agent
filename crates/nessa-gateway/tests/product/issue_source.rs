use super::*;

#[test]
fn each_source_refusal_has_its_code_on_channel_create() {
    for (refusal, channel) in [
        (SourceRefused::NotExternal, "channel_storage_unavailable"),
        (SourceRefused::Pending, "channel_storage_unavailable"),
        (SourceRefused::Stale, "channel_storage_unavailable"),
        (
            SourceRefused::Source(SourceError::NotConnected),
            "channel_issues_source_not_connected",
        ),
        (
            SourceRefused::Source(SourceError::NotFound),
            "channel_issues_source_not_found",
        ),
        (
            SourceRefused::Source(SourceError::Unauthorized),
            "channel_issues_source_unauthorized",
        ),
        (
            SourceRefused::Source(SourceError::Unreachable),
            "channel_issues_source_unreachable",
        ),
        (
            SourceRefused::Source(SourceError::RateLimited),
            "channel_issues_source_unreachable",
        ),
        (SourceRefused::Unavailable, "channel_storage_unavailable"),
    ] {
        assert_eq!(channel_code(refusal).as_str(), channel, "{refusal:?}");
    }
}
