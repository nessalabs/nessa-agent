use nessa_host_pattern::{HostPattern, PatternSet, MAX_PATTERNS};

use super::{
    AgentAccess, AllowlistError, BrowserAccess, CaBundle, PolicyRevision, PolicySource, ProxyConfig,
};

/// Allowlist of host patterns. A single-label wildcard is refused.
///
/// The refusal asks [`HostPattern::is_single_label_wildcard`]. An empty list
/// allows no host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Allowlist(PatternSet);

impl Allowlist {
    /// Build an allowlist from patterns that already parsed.
    pub fn try_from_patterns(
        patterns: impl IntoIterator<Item = HostPattern>,
    ) -> Result<Self, AllowlistError> {
        let mut collected = Vec::new();
        for pattern in patterns {
            if pattern.is_single_label_wildcard() {
                return Err(AllowlistError::TooBroad);
            }
            if collected.len() == MAX_PATTERNS {
                return Err(AllowlistError::TooMany);
            }
            collected.push(pattern);
        }
        PatternSet::new(collected)
            .map(Self)
            .map_err(|_| AllowlistError::TooMany)
    }

    /// Patterns in canonical text order.
    pub fn iter(&self) -> impl Iterator<Item = &HostPattern> {
        self.0.iter()
    }

    /// How many distinct patterns the list holds.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether [`Self::len`] is zero.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether any pattern matches `host` at `port`.
    pub fn matches(&self, host: &str, port: u16) -> bool {
        self.0.matches(host, port)
    }

    /// Whether this list covers less than `previous`.
    pub fn is_shrink_of(&self, previous: &Self) -> bool {
        self.0.is_shrink_of(&previous.0)
    }

    /// Whether this list covers something `previous` does not.
    pub fn is_growth_of(&self, previous: &Self) -> bool {
        self.0.is_growth_of(&previous.0)
    }
}

/// What changed between two policies, for the webview that has to apply it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
    /// The new allowlist covers less than the previous one.
    pub fn allowlist_shrunk(self) -> bool {
        self.allowlist_shrunk
    }

    /// The new allowlist permits a host the previous one did not.
    pub fn allowlist_grew(self) -> bool {
        self.allowlist_grew
    }

    /// The proxy endpoint differs.
    pub fn proxy_changed(self) -> bool {
        self.proxy_changed
    }

    /// The CA fingerprint set differs.
    pub fn ca_bundle_changed(self) -> bool {
        self.ca_bundle_changed
    }

    /// Agent access differs.
    pub fn agent_access_changed(self) -> bool {
        self.agent_access_changed
    }

    /// Browser access differs.
    pub fn browser_access_changed(self) -> bool {
        self.browser_access_changed
    }

    /// The source differs.
    pub fn source_changed(self) -> bool {
        self.source_changed
    }

    /// Same source, and the revision is strictly greater.
    pub fn revision_advanced(self) -> bool {
        self.revision_advanced
    }

    /// Close open pages and open them on the new allowlist.
    pub fn close_and_reopen(self) -> bool {
        self.allowlist_shrunk
    }

    /// Close, apply the new proxy or CA bundle, and open again.
    pub fn close_apply_reopen(self) -> bool {
        self.proxy_changed || self.ca_bundle_changed
    }
}

/// One browser policy.
///
/// Agent access and the proxy do not add hosts to the allowlist. An empty
/// allowlist allows no host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BrowserPolicy {
    revision: PolicyRevision,
    source: PolicySource,
    allowlist: Allowlist,
    proxy: Option<ProxyConfig>,
    ca_bundle: CaBundle,
    agent_access: AgentAccess,
    browser_access: BrowserAccess,
}

impl BrowserPolicy {
    /// Assemble a policy from parts that already validate.
    pub fn new(
        revision: PolicyRevision,
        source: PolicySource,
        allowlist: Allowlist,
        proxy: Option<ProxyConfig>,
        ca_bundle: CaBundle,
        agent_access: AgentAccess,
        browser_access: BrowserAccess,
    ) -> Self {
        Self {
            revision,
            source,
            allowlist,
            proxy,
            ca_bundle,
            agent_access,
            browser_access,
        }
    }

    /// The revision number.
    pub fn revision(&self) -> PolicyRevision {
        self.revision
    }

    /// Who published the policy.
    pub fn source(&self) -> &PolicySource {
        &self.source
    }

    /// The allowlist.
    pub fn allowlist(&self) -> &Allowlist {
        &self.allowlist
    }

    /// The proxy, when one is set.
    pub fn proxy(&self) -> Option<&ProxyConfig> {
        self.proxy.as_ref()
    }

    /// Extra CA certificates.
    pub fn ca_bundle(&self) -> &CaBundle {
        &self.ca_bundle
    }

    /// How far an agent may drive the browser.
    pub fn agent_access(&self) -> AgentAccess {
        self.agent_access
    }

    /// How far the in-app browser itself may go.
    pub fn browser_access(&self) -> BrowserAccess {
        self.browser_access
    }

    /// Whether `host` at `port` is on the allowlist.
    pub fn allows(&self, host: &str, port: u16) -> bool {
        self.allowlist.matches(host, port)
    }

    /// Whether this allowlist covers less than `previous`.
    pub fn is_shrink(&self, previous: &Self) -> bool {
        self.allowlist.is_shrink_of(&previous.allowlist)
    }

    /// Same source, and [`Self::revision`] is strictly later than `previous`.
    pub fn revision_follows(&self, previous: &Self) -> bool {
        self.source == previous.source && self.revision.is_later_than(previous.revision)
    }

    /// The diff of applying `self` where `previous` was in effect.
    pub fn diff_from(&self, previous: &Self) -> PolicyDiff {
        PolicyDiff {
            allowlist_shrunk: self.is_shrink(previous),
            allowlist_grew: self.allowlist.is_growth_of(&previous.allowlist),
            proxy_changed: self.proxy != previous.proxy,
            ca_bundle_changed: self.ca_bundle != previous.ca_bundle,
            agent_access_changed: self.agent_access != previous.agent_access,
            browser_access_changed: self.browser_access != previous.browser_access,
            source_changed: self.source != previous.source,
            revision_advanced: self.revision_follows(previous),
        }
    }
}
