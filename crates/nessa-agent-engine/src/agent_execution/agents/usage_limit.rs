//! A provider usage limit, kept as one typed failure.
//!
//! Timed exhaustion, an unknown reset, and an action the person must take do
//! not leave work owed. The resumption scan is what withholds the turns the
//! runner stopped behind this error. A temporary in-harness retry (`willRetry`)
//! is not this failure.

use super::error::ProviderDiagnostic;

/// Which harness reported the limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageLimitProvider(nessa_types::agents::AgentId);

impl UsageLimitProvider {
    /// The limit `agent` reported.
    pub fn of(agent: nessa_types::agents::AgentId) -> Self {
        Self(agent)
    }

    /// The agent that reported it.
    pub fn agent(self) -> nessa_types::agents::AgentId {
        self.0
    }
}

/// Which window the harness named, when it named one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageLimitKind {
    /// Claude `five_hour`.
    FiveHour,
    /// Claude seven-day windows that are not model-specific.
    SevenDay,
    /// Claude `seven_day_opus` or `seven_day_sonnet`.
    ModelSpecific,
    /// Claude overage window.
    Overage,
    /// The harness did not name a window.
    Unspecified,
}

/// How the limit can end. The variant is the only place a reset instant lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageLimitRecovery {
    /// `resets_at_ms` is an absolute Unix instant in milliseconds.
    TimedReset,
    /// The account needs a person (billing, credits, an admin). No reset.
    UserAction,
    /// A usage limit with no trustworthy reset instant.
    Unknown,
}

/// The plan of the account that hit the limit, as the agent reported it, and
/// where the person can upgrade it. The limit row shows it; nothing decides on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountPlan {
    name: String,
    upgrade_url: Option<String>,
}

impl AccountPlan {
    /// The longest plan name kept, in characters.
    pub const MAX_NAME_CHARS: usize = 80;
    /// The longest upgrade link kept, in bytes.
    pub const MAX_URL_BYTES: usize = 512;

    /// A plan from what the agent reported. A blank or overlong name is no
    /// plan; an upgrade link that is not a plain `https` URL is dropped.
    pub fn new(name: &str, upgrade_url: Option<&str>) -> Option<Self> {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > Self::MAX_NAME_CHARS
            || name.chars().any(char::is_control)
        {
            return None;
        }
        Some(Self {
            name: name.to_owned(),
            upgrade_url: upgrade_url
                .filter(|url| Self::upgrade_url_kept(url))
                .map(str::to_owned),
        })
    }

    /// Whether `url` is a link the limit row may open. The wire's
    /// `ConversationUsageLimit.upgradeUrl` pattern is the rule: `https`, an
    /// ASCII host, an optional port, then printable ASCII only, at most
    /// [`Self::MAX_URL_BYTES`]; `protocol/product/samples/upgrade-urls.json`
    /// holds the cases both sides are tested on.
    pub fn upgrade_url_kept(url: &str) -> bool {
        let Some(rest) = url.strip_prefix("https://") else {
            return false;
        };
        let host_end = rest.find([':', '/', '?', '#']).unwrap_or(rest.len());
        let (host, rest) = rest.split_at(host_end);
        let rest = match rest.strip_prefix(':') {
            Some(port) => {
                let digits = port.find(['/', '?', '#']).unwrap_or(port.len());
                if !(1..=5).contains(&digits) || !port[..digits].bytes().all(|b| b.is_ascii_digit())
                {
                    return false;
                }
                &port[digits..]
            }
            None => rest,
        };
        url.len() <= Self::MAX_URL_BYTES
            && !host.is_empty()
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            && rest.bytes().all(|b| (b'!'..=b'~').contains(&b))
    }

    /// The plan's name, such as "Google AI Pro".
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where the person can upgrade the plan.
    pub fn upgrade_url(&self) -> Option<&str> {
        self.upgrade_url.as_deref()
    }
}

/// One usage-limit failure. `resets_at_ms` is set only for [`UsageLimitRecovery::TimedReset`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageLimit {
    provider: Box<UsageLimitProvider>,
    kind: UsageLimitKind,
    recovery: UsageLimitRecovery,
    resets_at_ms: Option<u64>,
    diagnostic: Option<ProviderDiagnostic>,
    /// Boxed so the plan does not grow every [`AgentError`](super::AgentError).
    plan: Option<Box<AccountPlan>>,
}

impl UsageLimit {
    /// A rejected window with a parsed absolute reset.
    pub fn timed_reset(
        provider: UsageLimitProvider,
        kind: UsageLimitKind,
        resets_at_ms: u64,
        diagnostic: Option<ProviderDiagnostic>,
    ) -> Self {
        Self {
            provider: Box::new(provider),
            kind,
            recovery: UsageLimitRecovery::TimedReset,
            resets_at_ms: Some(resets_at_ms),
            diagnostic,
            plan: None,
        }
    }

    /// Billing, credits, or an admin hold. A reset on the wire is not kept.
    pub fn user_action(
        provider: UsageLimitProvider,
        kind: UsageLimitKind,
        diagnostic: Option<ProviderDiagnostic>,
    ) -> Self {
        Self {
            provider: Box::new(provider),
            kind,
            recovery: UsageLimitRecovery::UserAction,
            resets_at_ms: None,
            diagnostic,
            plan: None,
        }
    }

    /// The harness named a usage limit and no trustworthy reset.
    pub fn unknown(
        provider: UsageLimitProvider,
        kind: UsageLimitKind,
        diagnostic: Option<ProviderDiagnostic>,
    ) -> Self {
        Self {
            provider: Box::new(provider),
            kind,
            recovery: UsageLimitRecovery::Unknown,
            resets_at_ms: None,
            diagnostic,
            plan: None,
        }
    }

    /// Restore a value the snapshot already checked.
    #[doc(hidden)]
    pub fn restore(
        provider: UsageLimitProvider,
        kind: UsageLimitKind,
        recovery: UsageLimitRecovery,
        resets_at_ms: Option<u64>,
        diagnostic: Option<ProviderDiagnostic>,
    ) -> Result<Self, &'static str> {
        let limit = match recovery {
            UsageLimitRecovery::TimedReset => {
                let Some(resets_at_ms) = resets_at_ms else {
                    return Err("a timed usage limit has no reset");
                };
                Self::timed_reset(provider, kind, resets_at_ms, diagnostic)
            }
            UsageLimitRecovery::UserAction => {
                if resets_at_ms.is_some() {
                    return Err("a usage limit that needs the person carries a reset");
                }
                Self::user_action(provider, kind, diagnostic)
            }
            UsageLimitRecovery::Unknown => {
                if resets_at_ms.is_some() {
                    return Err("an unknown usage limit carries a reset");
                }
                Self::unknown(provider, kind, diagnostic)
            }
        };
        Ok(limit)
    }

    /// Which harness reported it.
    pub fn provider(&self) -> UsageLimitProvider {
        *self.provider
    }

    /// Which window the harness named.
    pub fn kind(&self) -> UsageLimitKind {
        self.kind
    }

    /// How the limit can end.
    pub fn recovery(&self) -> UsageLimitRecovery {
        self.recovery
    }

    /// Absolute Unix milliseconds, only when [`Self::recovery`] is a timed reset.
    pub fn resets_at_ms(&self) -> Option<u64> {
        self.resets_at_ms
    }

    /// Bounded provider prose. It does not choose the recovery.
    pub fn diagnostic(&self) -> Option<&ProviderDiagnostic> {
        self.diagnostic.as_ref()
    }

    /// The plan of the account that hit the limit, when the agent reports one.
    pub fn plan(&self) -> Option<&AccountPlan> {
        self.plan.as_deref()
    }

    /// This limit naming the account's plan.
    pub fn with_plan(mut self, plan: Option<AccountPlan>) -> Self {
        self.plan = plan.map(Box::new);
        self
    }
}
