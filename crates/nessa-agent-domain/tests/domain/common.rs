use nessa_agent_domain::common::value_objects::{
    Date, ImageMediaType, ImageMediaTypeError, MediaType, MediaTypeError, Sha256Digest,
    Sha256DigestError, TokenLimits, TokenLimitsError, Url,
};

#[test]
fn dates_preserve_precision_and_delegate_calendar_validation() {
    let month = Date::new("2026-06".into()).unwrap();
    assert_eq!(month.as_str(), "2026-06");
    assert!(!month.is_day());
    assert!(Date::new("2000-02-29".into()).unwrap().is_day());
    for invalid in [
        "1900-02-29",
        "2026-04-31",
        "2026-13",
        "2026-6",
        "2026-06-1",
        "0000-01",
        "2026-06-01T00:00:00Z",
        "ééééé",
    ] {
        assert!(Date::new(invalid.into()).is_err(), "{invalid}");
    }
}

#[test]
fn url_validation_rejects_malformed_absolute_urls_without_silently_trimming() {
    for invalid in [
        "",
        "/relative",
        "https://",
        "https://[invalid]",
        "https://example.com:99999",
        "https://exa mple.com",
        " https://example.com",
        "https://example.com\n",
    ] {
        assert!(Url::new(invalid).is_err(), "{invalid}");
        assert!(Url::validate(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn urls_are_reusable_across_schemes_and_have_canonical_value_equality() {
    assert_eq!(
        Url::new("HTTPS://EXAMPLE.COM:443/a").unwrap(),
        Url::new("https://example.com/a").unwrap()
    );
    for valid in [
        "http://example.com",
        "mailto:someone@example.com",
        "https://[::1]/",
        "https://example.com/a?q=1#part",
    ] {
        assert!(Url::validate(valid).is_ok(), "{valid}");
    }
    assert_eq!(Url::new("https://example.com").unwrap().scheme(), "https");
}

#[test]
fn date_and_url_diagnostics_preserve_actionable_parse_errors() {
    let date = Date::new("2026-02-30".into()).unwrap_err();
    assert_eq!(
        date.to_string(),
        "expected a valid calendar date in YYYY-MM or YYYY-MM-DD format"
    );
    assert!(std::error::Error::source(&date).is_none());
    let whitespace = Url::new("https://example.com/has space").unwrap_err();
    assert_eq!(
        whitespace.to_string(),
        "URL must not contain whitespace or control characters"
    );
    assert!(std::error::Error::source(&whitespace).is_none());
    let invalid = Url::new("relative/path").unwrap_err();
    let source =
        std::error::Error::source(&invalid).expect("URL parser errors preserve their source");
    assert_eq!(source.to_string(), "relative URL without a base");
    assert_eq!(
        invalid.to_string(),
        "invalid absolute URL: relative URL without a base"
    );
}

#[test]
fn token_limits_cannot_be_zero_or_exceed_the_context_window() {
    for (context, output, expected) in [
        (0, 0, TokenLimitsError::ZeroContextWindow),
        (0, 1, TokenLimitsError::ZeroContextWindow),
        (100, 0, TokenLimitsError::ZeroOutput),
        (
            100,
            101,
            TokenLimitsError::OutputExceedsContext {
                context_window: 100,
                output: 101,
            },
        ),
    ] {
        assert_eq!(TokenLimits::new(context, output), Err(expected));
    }
    for (context, output) in [(1, 1), (100, 100), (u32::MAX, u32::MAX)] {
        let limits = TokenLimits::new(context, output).unwrap();
        assert_eq!(limits.max_context_window(), context);
        assert_eq!(limits.max_output(), output);
    }
}

#[test]
fn context_usage_uses_the_instances_window() {
    let limits = TokenLimits::new(200_000, 128_000).unwrap();
    for (reserved, input) in [(128_000, Some(72_000)), (1, Some(199_999)), (128_001, None)] {
        assert_eq!(limits.input_beside(reserved), input);
    }
    let all_output = TokenLimits::new(10, 10).unwrap();
    assert_eq!(all_output.input_beside(10), None);
    assert_eq!(all_output.input_beside(9), Some(1));
    for (used, percentage) in [(0, 0.0), (50_000, 25.0), (200_000, 100.0), (250_000, 125.0)] {
        assert_eq!(limits.context_usage_percent(used), percentage);
    }
}

#[test]
fn token_limit_diagnostics_describe_the_invalid_shared_value() {
    for (context, output, message) in [
        (0, 1, "maximum context window: must be positive"),
        (100, 0, "maximum output: must be positive"),
        (
            100,
            101,
            "maximum output 101 exceeds maximum context window 100",
        ),
    ] {
        let error = TokenLimits::new(context, output).unwrap_err();
        assert_eq!(error.to_string(), message);
        assert!(std::error::Error::source(&error).is_none());
    }
}

#[test]
fn sha256_digests_have_one_text_form() {
    let hex = "00ff".repeat(16);
    let text = format!("sha256:{hex}");
    let digest = Sha256Digest::parse(&text).unwrap();
    assert_eq!(digest.to_string(), text);
    assert_eq!(digest.to_hex(), hex);
    assert_eq!(digest, Sha256Digest::from_bytes(*digest.as_bytes()));
    assert_eq!(format!("{digest:?}"), format!("Sha256Digest({text})"));

    for invalid in [
        String::new(),
        hex.clone(),
        format!("sha256:{}", hex.to_uppercase()),
        format!("SHA256:{hex}"),
        format!("sha256:{}", &hex[..62]),
        format!("sha256:{hex}00"),
        format!("sha256:{}g", &hex[..63]),
        format!("sha256:{}é", &hex[..62]),
        format!(" sha256:{hex}"),
        format!("sha512:{hex}"),
    ] {
        assert_eq!(
            Sha256Digest::parse(&invalid),
            Err(Sha256DigestError),
            "{invalid:?}"
        );
    }
}

#[test]
fn image_media_types_are_a_closed_exact_set() {
    for (text, kind) in [
        ("image/png", ImageMediaType::Png),
        ("image/jpeg", ImageMediaType::Jpeg),
        ("image/gif", ImageMediaType::Gif),
        ("image/webp", ImageMediaType::Webp),
    ] {
        assert_eq!(ImageMediaType::parse(text), Ok(kind));
        assert_eq!(kind.as_str(), text);
    }
    for rejected in [
        "",
        "image/PNG",
        "image/png; charset=binary",
        " image/png",
        "image/svg+xml",
        "image/heic",
        "application/pdf",
        "text/plain",
    ] {
        assert_eq!(
            ImageMediaType::parse(rejected),
            Err(ImageMediaTypeError),
            "{rejected:?}"
        );
    }
}

#[test]
fn media_types_are_accepted_exactly_as_declared() {
    let longest = format!("application/{}", "x".repeat(MediaType::MAX_BYTES - 12));
    for accepted in [
        "text/plain",
        "application/vnd.api+json",
        "image/svg+xml",
        "3d/x-model_v1.2!#$&^",
        longest.as_str(),
    ] {
        let parsed = MediaType::parse(accepted).unwrap();
        assert_eq!(parsed.as_str(), accepted);
        assert_eq!(parsed.to_string(), accepted);
    }
    assert_eq!(
        MediaType::of_image(ImageMediaType::Webp),
        MediaType::parse("image/webp").unwrap()
    );
    let too_long = format!("{longest}x");
    for rejected in [
        "",
        "text",
        "text/",
        "/plain",
        "Text/plain",
        "text/Plain",
        "text/plain; charset=utf-8",
        " text/plain",
        "text/plain/x",
        "-text/plain",
        "text/.plain",
        "text/pl\u{e9}in",
        too_long.as_str(),
    ] {
        assert_eq!(
            MediaType::parse(rejected),
            Err(MediaTypeError),
            "{rejected:?}"
        );
    }
    assert_eq!(
        MediaTypeError.to_string(),
        "media type must be a lowercase `type/subtype` of at most 127 bytes"
    );
    assert!(std::error::Error::source(&MediaTypeError).is_none());
}
