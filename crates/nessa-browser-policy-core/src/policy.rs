use crate::access::BrowserAccess;
use crate::revision::PolicyRevision;

/// How many enforcement records the gate keeps.
pub const AUDIT_CAP: usize = 4096;

/// Sentence shown when a page or a frame is refused.
pub const BLOCKED_SITE: &str = "This site is blocked.";

/// Sentence shown when the page itself was refused another address and stays open.
pub const BLOCKED_LINK: &str = "This page tried to open a blocked address.";

/// Sentence shown when a pop-up is refused.
pub const BLOCKED_WINDOW: &str = "This window is blocked.";

/// Sentence shown when a download is refused.
pub const BLOCKED_DOWNLOAD: &str = "This download is blocked.";

/// The document the webview loads after a navigation is refused.
pub const fn blocked_document() -> &'static str {
    "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Blocked</title></head><body><h1>Blocked</h1><p>This site is blocked.</p></body></html>"
}

/// What changed between two policies, for the webview that has to apply it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct PolicyDiff {
    allowlist_shrunk: bool,
    allowlist_grew: bool,
    proxy_changed: bool,
    ca_bundle_changed: bool,
    agent_access_changed: bool,
    browser_access_changed: bool,
    source_changed: bool,
    revision_advanced: bool,
}

impl PolicyDiff {
    /// Construct a policy diff from precomputed change flags.
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        allowlist_shrunk: bool,
        allowlist_grew: bool,
        proxy_changed: bool,
        ca_bundle_changed: bool,
        agent_access_changed: bool,
        browser_access_changed: bool,
        source_changed: bool,
        revision_advanced: bool,
    ) -> Self {
        Self {
            allowlist_shrunk,
            allowlist_grew,
            proxy_changed,
            ca_bundle_changed,
            agent_access_changed,
            browser_access_changed,
            source_changed,
            revision_advanced,
        }
    }

    /// The new allowlist covers less than the previous one.
    pub const fn allowlist_shrunk(self) -> bool {
        self.allowlist_shrunk
    }

    /// The new allowlist permits a host the previous one did not.
    pub const fn allowlist_grew(self) -> bool {
        self.allowlist_grew
    }

    /// The proxy endpoint differs.
    pub const fn proxy_changed(self) -> bool {
        self.proxy_changed
    }

    /// The CA fingerprint set differs.
    pub const fn ca_bundle_changed(self) -> bool {
        self.ca_bundle_changed
    }

    /// Agent access differs.
    pub const fn agent_access_changed(self) -> bool {
        self.agent_access_changed
    }

    /// Browser access differs.
    pub const fn browser_access_changed(self) -> bool {
        self.browser_access_changed
    }

    /// The source differs.
    pub const fn source_changed(self) -> bool {
        self.source_changed
    }

    /// Same source, and the revision is strictly greater.
    pub const fn revision_advanced(self) -> bool {
        self.revision_advanced
    }

    /// Close open pages and open them on the new allowlist.
    pub const fn close_and_reopen(self) -> bool {
        self.allowlist_shrunk
    }

    /// Close, apply the new proxy or CA bundle, and open again.
    pub const fn close_apply_reopen(self) -> bool {
        self.proxy_changed || self.ca_bundle_changed
    }
}

/// Which browser surface asked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Surface {
    /// Top-level navigation, including a redirect.
    Navigate,
    /// A frame that is not the top frame.
    Frame,
    /// A pop-up window.
    Popup,
    /// A download the page started.
    Download,
    /// Publishing a policy document.
    Publish,
}

/// Why the gate allowed or refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Cause {
    /// The surface may proceed.
    Allowed,
    /// The URL is not `http` or `https`.
    Scheme,
    /// The URL carries a username or a password.
    Userinfo,
    /// The host or port is not on the allowlist.
    Host,
    /// Browser access refuses this surface.
    Mode,
    /// No valid policy is published, and the gate is closed.
    Closed,
    /// The revision is not strictly later for this source.
    StaleRevision,
    /// The document did not decode.
    InvalidDocument,
    /// The file could not be read.
    Unreadable,
    /// The history could not take another record.
    AuditFull,
}

/// One enforcement record. It names the host and port, not the URL.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnforcementRecord {
    surface: Surface,
    host: String,
    port: u16,
    revision: u64,
    allowed: bool,
    cause: Cause,
}

impl EnforcementRecord {
    /// Assemble an enforcement record.
    pub fn new(
        surface: Surface,
        host: String,
        port: u16,
        revision: u64,
        allowed: bool,
        cause: Cause,
    ) -> Self {
        Self {
            surface,
            host,
            port,
            revision,
            allowed,
            cause,
        }
    }

    /// The surface that was judged.
    pub fn surface(&self) -> Surface {
        self.surface
    }

    /// The host, when the URL had one. Empty when it did not.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port, or zero when the URL had none.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The published revision, or zero when none is published.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether the surface was allowed.
    pub fn allowed(&self) -> bool {
        self.allowed
    }

    /// Why the gate decided as it did.
    pub fn cause(&self) -> Cause {
        self.cause
    }
}

/// The answer a surface applies. Dropping it drops the decision.
#[derive(Clone, Debug, Eq, PartialEq)]
#[must_use = "apply the decision; the history already holds the record when recorded is true"]
pub struct Decision {
    allowed: bool,
    message: &'static str,
    recorded: bool,
}

impl Decision {
    /// Construct a decision.
    pub const fn new(allowed: bool, message: &'static str, recorded: bool) -> Self {
        Self {
            allowed,
            message,
            recorded,
        }
    }

    /// Whether the surface may proceed.
    pub const fn allowed(&self) -> bool {
        self.allowed
    }

    /// The blocked sentence, or empty when the surface may proceed.
    pub const fn message(&self) -> &'static str {
        self.message
    }

    /// Whether the history accepted the record.
    pub const fn recorded(&self) -> bool {
        self.recorded
    }
}

/// Why a document was not published.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum InstallFault {
    /// Same source, and the revision is not strictly later.
    StaleRevision {
        /// Whether the refusal was appended.
        recorded: bool,
    },
    /// The text is not a policy document.
    InvalidDocument {
        /// Whether the refusal was appended.
        recorded: bool,
    },
    /// The file could not be read.
    Unreadable {
        /// Whether the refusal was appended.
        recorded: bool,
    },
    /// The history is full, so the document was not published.
    AuditFull,
}

/// The posture of the enforcement gate, projected to pure values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum GatePosture {
    /// No enterprise policy is installed.
    Open,
    /// A policy document failed before any valid policy was installed.
    Closed,
    /// A valid policy is published with this browser access mode and revision.
    Published {
        /// Effective browser access mode.
        browser_access: BrowserAccess,
        /// Revision of the published policy.
        revision: PolicyRevision,
    },
}

impl GatePosture {
    /// The published revision, or zero when open or closed.
    pub const fn revision(self) -> u64 {
        match self {
            Self::Published { revision, .. } => revision.get(),
            Self::Open | Self::Closed => 0,
        }
    }
}

/// Pure policy verdict before audit-log recording.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SurfaceVerdict {
    /// Whether the policy permits the surface.
    pub allowed: bool,
    /// Why the gate decided as it did.
    pub cause: Cause,
    /// The published revision, or zero when none is published.
    pub revision: u64,
    /// Whether this verdict requires appending an audit record.
    pub needs_record: bool,
}

/// The blocked sentence shown for `surface`.
pub const fn surface_message(surface: Surface) -> &'static str {
    match surface {
        Surface::Navigate | Surface::Frame => BLOCKED_SITE,
        Surface::Popup => BLOCKED_WINDOW,
        Surface::Download => BLOCKED_DOWNLOAD,
        Surface::Publish => BLOCKED_SITE,
    }
}

/// Judge a surface request against `posture` and the pre-parsed target/allowlist result.
///
/// `target_match` is `Ok(allowlist_matches)` when the URL parsed cleanly (valid scheme,
/// no userinfo, valid host and port), or `Err(cause)` when URL validation refused it.
pub const fn judge_surface(
    posture: GatePosture,
    surface: Surface,
    target_match: Result<bool, Cause>,
) -> SurfaceVerdict {
    let revision = posture.revision();
    if matches!(posture, GatePosture::Closed) {
        return SurfaceVerdict {
            allowed: false,
            cause: Cause::Closed,
            revision,
            needs_record: true,
        };
    }
    let allowlist_matches = match target_match {
        Ok(matched) => matched,
        Err(cause) => {
            return SurfaceVerdict {
                allowed: false,
                cause,
                revision,
                needs_record: true,
            };
        }
    };
    let GatePosture::Published { browser_access, .. } = posture else {
        return SurfaceVerdict {
            allowed: true,
            cause: Cause::Allowed,
            revision: 0,
            needs_record: false,
        };
    };
    if !browser_access.allows_browsing() {
        return SurfaceVerdict {
            allowed: false,
            cause: Cause::Mode,
            revision,
            needs_record: true,
        };
    }
    if !allowlist_matches {
        return SurfaceVerdict {
            allowed: false,
            cause: Cause::Host,
            revision,
            needs_record: true,
        };
    }
    if matches!(surface, Surface::Download) && !browser_access.allows_downloads() {
        return SurfaceVerdict {
            allowed: false,
            cause: Cause::Mode,
            revision,
            needs_record: true,
        };
    }
    SurfaceVerdict {
        allowed: true,
        cause: Cause::Allowed,
        revision,
        needs_record: true,
    }
}

/// Finalize a [`SurfaceVerdict`] given whether the audit log has room for a record.
///
/// When `verdict.needs_record` is true and `audit_has_room` is false, the decision
/// fails closed (`allowed = false`, `recorded = false`).
pub const fn finalize_decision(
    surface: Surface,
    verdict: SurfaceVerdict,
    audit_has_room: bool,
) -> Decision {
    if !verdict.needs_record {
        return Decision::new(verdict.allowed, "", false);
    }
    let recorded = audit_has_room;
    let allowed = verdict.allowed && recorded;
    Decision::new(
        allowed,
        if allowed {
            ""
        } else {
            surface_message(surface)
        },
        recorded,
    )
}

#[cfg(test)]
mod tests {
    use super::{
        finalize_decision, judge_surface, Cause, GatePosture, PolicyDiff, Surface,
        BLOCKED_DOWNLOAD, BLOCKED_SITE, BLOCKED_WINDOW,
    };
    use crate::access::BrowserAccess;
    use crate::revision::PolicyRevision;

    #[test]
    fn policy_diff_reopen_flags() {
        let shrunk = PolicyDiff::new(true, false, false, false, false, false, false, true);
        assert!(shrunk.close_and_reopen());
        assert!(!shrunk.close_apply_reopen());

        let proxy = PolicyDiff::new(false, false, true, false, false, false, false, true);
        assert!(!proxy.close_and_reopen());
        assert!(proxy.close_apply_reopen());
    }

    #[test]
    fn enforcement_fails_closed_when_audit_full() {
        let posture = GatePosture::Published {
            browser_access: BrowserAccess::Full,
            revision: PolicyRevision::new(3),
        };
        let verdict = judge_surface(posture, Surface::Navigate, Ok(true));
        assert!(verdict.allowed);
        assert!(verdict.needs_record);
        let denied = finalize_decision(Surface::Navigate, verdict, false);
        assert!(!denied.allowed());
        assert!(!denied.recorded());
        assert_eq!(denied.message(), BLOCKED_SITE);
    }

    #[test]
    fn readonly_blocks_download_with_download_message() {
        let posture = GatePosture::Published {
            browser_access: BrowserAccess::ReadOnly,
            revision: PolicyRevision::new(1),
        };
        let verdict = judge_surface(posture, Surface::Download, Ok(true));
        assert!(!verdict.allowed);
        assert_eq!(verdict.cause, Cause::Mode);
        let decision = finalize_decision(Surface::Download, verdict, true);
        assert_eq!(decision.message(), BLOCKED_DOWNLOAD);

        let popup = judge_surface(posture, Surface::Popup, Ok(false));
        assert_eq!(
            finalize_decision(Surface::Popup, popup, true).message(),
            BLOCKED_WINDOW
        );
    }
}
