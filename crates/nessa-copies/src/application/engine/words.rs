use nessa_sync::publishing::application::{Ask, Cause, Why};

pub fn why_text(why: Why) -> &'static str {
    match why {
        Why::Shelf => "cloud_unavailable",
        Why::SignIn => "sign_in_required",
        Why::Storage => "storage_unavailable",
        Why::Host(why) | Why::Item(why) => why,
        Why::Full => "limit_reached",
        Why::Changed => "try_again",
        Why::RequestReused => "request_conflict",
        Why::OtherAccount => "forbidden",
        Why::Untrusted => "copy_unreadable",
    }
}

pub fn cause_text(cause: Cause) -> &'static str {
    match cause {
        Cause::Asked => "asked",
        Cause::SignedOut => "signed_out",
        Cause::OtherAccount => "other_account",
        Cause::NobodySignedIn => "not_signed_in",
        Cause::NotWanted => "artifact_gone",
        Cause::ShelfAnswered => "cloud_answered",
        Cause::StoppedElsewhere => "stopped_elsewhere",
        Cause::StartedElsewhere => "started_elsewhere",
        Cause::Refused(why) => why_text(why),
    }
}

pub fn asked_text(ask: Ask) -> &'static str {
    match ask {
        Ask::TurnOn => "on",
        Ask::TurnOff => "off",
    }
}

pub fn storage_failed(detail: &str) {
    tracing::warn!(%detail, "cloud copies: storage failed");
}

pub fn artifacts_failed(detail: &str) {
    tracing::warn!(%detail, "cloud copies: an artifact could not be read");
}
