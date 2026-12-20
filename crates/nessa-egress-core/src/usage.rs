#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum LedgerOutcome {
    Settled,
    Forfeit,
    RefusedBudget,
    RefusedKeyRemoved,
    ProviderRefused,
}

impl LedgerOutcome {
    pub const ALL: [Self; 5] = [
        Self::Settled,
        Self::Forfeit,
        Self::RefusedBudget,
        Self::RefusedKeyRemoved,
        Self::ProviderRefused,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Settled => "settled",
            Self::Forfeit => "forfeit",
            Self::RefusedBudget => "refused_budget",
            Self::RefusedKeyRemoved => "refused_key_removed",
            Self::ProviderRefused => "provider_refused",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|each| each.as_str() == text)
    }

    pub fn charged(self) -> bool {
        match self {
            Self::Settled | Self::Forfeit => true,
            Self::RefusedBudget | Self::RefusedKeyRemoved | Self::ProviderRefused => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum CacheTtl {
    M5,
    M30,
    H1,
    H12,
}

impl CacheTtl {
    pub const ALL: [Self; 4] = [Self::M5, Self::M30, Self::H1, Self::H12];

    pub fn index(self) -> usize {
        match self {
            Self::M5 => 0,
            Self::M30 => 1,
            Self::H1 => 2,
            Self::H12 => 3,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::M5 => "5m",
            Self::M30 => "30m",
            Self::H1 => "1h",
            Self::H12 => "12h",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|each| each.as_str() == text)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum InputBucket {
    Uncached,
    CacheWrite(CacheTtl),
}

impl InputBucket {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uncached => "uncached",
            Self::CacheWrite(CacheTtl::M5) => "cache_write_5m",
            Self::CacheWrite(CacheTtl::M30) => "cache_write_30m",
            Self::CacheWrite(CacheTtl::H1) => "cache_write_1h",
            Self::CacheWrite(CacheTtl::H12) => "cache_write_12h",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        std::iter::once(Self::Uncached)
            .chain(CacheTtl::ALL.into_iter().map(Self::CacheWrite))
            .find(|each| each.as_str() == text)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TokenUsage {
    pub uncached_input: u64,
    pub cache_read: u64,
    pub cache_write: [u64; 4],
    pub unsplit_input: u64,
    pub unsplit_ceiling: Option<InputBucket>,
    pub output: u64,
    pub reasoning: u64,
    pub server_tool_uses: u64,
}

impl TokenUsage {
    pub fn is_well_formed(&self) -> bool {
        (self.unsplit_input > 0) == self.unsplit_ceiling.is_some() && self.reasoning <= self.output
    }

    pub fn input(&self) -> Option<u64> {
        self.cache_write
            .iter()
            .try_fold(self.uncached_input, |sum, each| sum.checked_add(*each))?
            .checked_add(self.cache_read)?
            .checked_add(self.unsplit_input)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reported {
    Count(u64),
    Absent,
}

impl Reported {
    pub fn count(self) -> Option<u64> {
        match self {
            Self::Count(count) => Some(count),
            Self::Absent => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsageReport {
    pub input_total: Reported,
    pub cache_read: Reported,
    pub cache_write_total: Reported,
    pub cache_write_by_ttl: Option<Vec<(CacheTtl, u64)>>,
    pub output: Reported,
    pub reasoning: Reported,
    pub server_tool_uses: Reported,
}

impl UsageReport {
    pub const ABSENT: Self = Self {
        input_total: Reported::Absent,
        cache_read: Reported::Absent,
        cache_write_total: Reported::Absent,
        cache_write_by_ttl: None,
        output: Reported::Absent,
        reasoning: Reported::Absent,
        server_tool_uses: Reported::Absent,
    };
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CacheRequest {
    pub ttls: Vec<CacheTtl>,
}

impl CacheRequest {
    pub fn longest(&self) -> Option<CacheTtl> {
        self.ttls.iter().copied().max()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Usage {
    Known(TokenUsage),
    Missing,
}
