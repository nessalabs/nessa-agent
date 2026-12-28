pub const MAX_COST_LIMITS: usize = 1024;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CostMicros(i64);

impl CostMicros {
    pub const ZERO: Self = Self(0);

    pub fn new(value: i64) -> Option<Self> {
        (value >= 0).then_some(Self(value))
    }

    pub fn get(self) -> i64 {
        self.0
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    pub fn over(self, other: Self) -> Self {
        Self((self.0 - other.0).max(0))
    }

    pub fn from_decimal(text: &str, micros_per_unit_power: u32) -> Option<Self> {
        let (mantissa, exponent) = match text.split_once(['e', 'E']) {
            Some((mantissa, exponent)) => {
                let digits = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
                if digits.is_empty()
                    || digits.len() > 3
                    || !digits.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return None;
                }
                (mantissa, exponent.parse::<i64>().ok()?)
            }
            None => (text, 0),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let plain = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty()
            || !plain(whole)
            || !plain(fraction)
            || (mantissa.contains('.') && fraction.is_empty())
            || whole.len() + fraction.len() > 64
        {
            return None;
        }
        let shift = exponent + i64::from(micros_per_unit_power) - fraction.len() as i64;
        let digits: Vec<u8> = whole.bytes().chain(fraction.bytes()).collect();
        let kept = (digits.len() as i64 + shift).clamp(0, digits.len() as i64) as usize;
        let mut value: i64 = 0;
        for digit in &digits[..kept] {
            value = value
                .checked_mul(10)?
                .checked_add(i64::from(digit - b'0'))?;
        }
        if value != 0 {
            for _ in 0..shift.max(0) {
                value = value.checked_mul(10)?;
            }
        }
        if digits[kept..].iter().any(|digit| *digit != b'0') {
            value = value.checked_add(1)?;
        }
        Some(Self(value))
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum BudgetScope {
    Organization,
    Team(String),
    Person(String),
}

impl BudgetScope {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Organization => "organization",
            Self::Team(_) => "team",
            Self::Person(_) => "person",
        }
    }

    pub fn id<'a>(&'a self, organization: &'a str) -> &'a str {
        match self {
            Self::Organization => organization,
            Self::Team(id) | Self::Person(id) => id,
        }
    }

    pub fn from_parts(kind: &str, id: String) -> Option<Self> {
        match kind {
            "organization" => Some(Self::Organization),
            "team" => Some(Self::Team(id)),
            "person" => Some(Self::Person(id)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum LimitPeriod {
    Day,
    Month,
}

impl LimitPeriod {
    pub const ALL: [Self; 2] = [Self::Day, Self::Month];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Month => "month",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|each| each.as_str() == text)
    }

    pub fn key(self, at_ms: u64) -> PeriodKey {
        let day = at_ms / DAY_MS;
        let start_ms = match self {
            Self::Day => day * DAY_MS,
            Self::Month => {
                let (year, month, _) = civil_from_days(day as i64);
                days_from_civil(year, month, 1) as u64 * DAY_MS
            }
        };
        PeriodKey {
            period: self,
            start_ms,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PeriodKey {
    pub period: LimitPeriod,
    pub start_ms: u64,
}

impl PeriodKey {
    pub fn end_ms(self) -> u64 {
        match self.period {
            LimitPeriod::Day => self.start_ms.saturating_add(DAY_MS),
            LimitPeriod::Month => {
                let (year, month, _) = civil_from_days((self.start_ms / DAY_MS) as i64);
                let (year, month) = if month == 12 {
                    (year + 1, 1)
                } else {
                    (year, month + 1)
                };
                (days_from_civil(year, month, 1) as u64).saturating_mul(DAY_MS)
            }
        }
    }
}

pub(crate) const DAY_MS: u64 = 86_400_000;

pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub(crate) fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let month = i64::from(month);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct UtcDay(u64);

impl UtcDay {
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let number = |part: &str| -> Option<u32> {
            part.bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| part.parse().ok())?
        };
        let (year, month, day) = (
            i64::from(number(text.get(0..4)?)?),
            number(text.get(5..7)?)?,
            number(text.get(8..10)?)?,
        );
        let days = days_from_civil(year, month, day);
        (civil_from_days(days) == (year, month, day)).then(|| u64::try_from(days).ok().map(Self))?
    }

    pub fn start_ms(self) -> u64 {
        self.0.saturating_mul(DAY_MS)
    }

    pub fn days_until(self, later: Self) -> Option<u64> {
        later.0.checked_sub(self.0)
    }

    pub fn containing(at_ms: u64) -> Self {
        Self(at_ms / DAY_MS)
    }

    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    pub fn earlier(self, days: u64) -> Self {
        Self(self.0.saturating_sub(days))
    }

    pub fn end_ms(self) -> u64 {
        self.next().start_ms()
    }
}

impl std::fmt::Display for UtcDay {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (year, month, day) = civil_from_days(self.0 as i64);
        write!(formatter, "{year:04}-{month:02}-{day:02}")
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LimitActor {
    pub by: String,
    pub acting_for: Option<String>,
}

impl LimitActor {
    pub fn direct(by: impl Into<String>) -> Self {
        Self {
            by: by.into(),
            acting_for: None,
        }
    }

    pub fn plugin(by: impl Into<String>, acting_for: impl Into<String>) -> Self {
        Self {
            by: by.into(),
            acting_for: Some(acting_for.into()),
        }
    }

    pub fn is_valid(&self) -> bool {
        !self.by.is_empty()
            && self
                .acting_for
                .as_deref()
                .is_none_or(|person| !person.is_empty())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CostLimit {
    pub scope: BudgetScope,
    pub period: LimitPeriod,
    pub limit: CostMicros,
    pub set_by: String,
    pub set_at_ms: u64,
    pub revision: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriorCostLimit {
    pub limit: CostMicros,
    pub set_by: String,
    pub set_at_ms: u64,
    pub revision: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CostLimitChange {
    pub revision: u64,
    pub request_id: String,
    pub scope: BudgetScope,
    pub period: LimitPeriod,
    pub before: Option<PriorCostLimit>,
    pub after: Option<CostMicros>,
    pub actor: LimitActor,
    pub changed_at_ms: u64,
}

pub fn set_fingerprint(
    scope: &BudgetScope,
    period: LimitPeriod,
    limit: CostMicros,
    actor: &LimitActor,
) -> String {
    match &actor.acting_for {
        Some(person) => format!(
            "set\n{}\n{}\n{}\n{}\n{}\n{person}",
            scope.kind(),
            scope.id(""),
            period.as_str(),
            limit.get(),
            actor.by
        ),
        None => format!(
            "set\n{}\n{}\n{}\n{}\n{}",
            scope.kind(),
            scope.id(""),
            period.as_str(),
            limit.get(),
            actor.by
        ),
    }
}

pub fn removal_fingerprint(scope: &BudgetScope, period: LimitPeriod, actor: &LimitActor) -> String {
    match &actor.acting_for {
        Some(person) => format!(
            "remove\n{}\n{}\n{}\n{}\n{person}",
            scope.kind(),
            scope.id(""),
            period.as_str(),
            actor.by
        ),
        None => format!(
            "remove\n{}\n{}\n{}\n{}",
            scope.kind(),
            scope.id(""),
            period.as_str(),
            actor.by
        ),
    }
}

pub fn legacy_app_fingerprint_matches(stored: &str, current: &str) -> bool {
    let Some((prefix, _)) = current.rsplit_once('\n') else {
        return false;
    };
    let expected_lines = match current.split('\n').next() {
        Some("set") => 7,
        Some("remove") => 6,
        _ => return false,
    };
    current.split('\n').count() == expected_lines && stored == prefix
}

pub fn validate_limit_changes(changes: &[CostLimitChange]) -> Result<(), &'static str> {
    let mut last_revision = 0u64;
    let mut requests = std::collections::BTreeSet::new();
    let mut states: std::collections::BTreeMap<
        (&BudgetScope, LimitPeriod),
        Option<PriorCostLimit>,
    > = std::collections::BTreeMap::new();
    for change in changes {
        if change.revision == 0 || change.revision <= last_revision {
            return Err("a cost limit change revision is out of order");
        }
        last_revision = change.revision;
        if change.request_id.is_empty() || !requests.insert(change.request_id.as_str()) {
            return Err("a cost limit change request id is missing or duplicated");
        }
        if !change.actor.is_valid() {
            return Err("a cost limit change actor is empty");
        }
        if change.before.is_none() && change.after.is_none() {
            return Err("a cost limit change has neither a prior nor a new limit");
        }
        if let Some(prior) = &change.before {
            if prior.set_by.is_empty() || prior.revision == 0 || prior.revision >= change.revision {
                return Err("a cost limit change prior record is invalid");
            }
        }
        let target = (&change.scope, change.period);
        if let Some(expected_before) = states.get(&target) {
            if change.before.as_ref() != expected_before.as_ref() {
                return Err("a cost limit change does not match the prior limit state");
            }
        }
        let next_state = change.after.map(|limit| PriorCostLimit {
            limit,
            set_by: change.actor.by.clone(),
            set_at_ms: change.changed_at_ms,
            revision: change.revision,
        });
        states.insert(target, next_state);
    }
    Ok(())
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LimitsAt {
    pub revision: u64,
    pub limits: Vec<CostLimit>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Admission {
    Admitted {
        periods: Vec<(BudgetScope, PeriodKey)>,
    },
    Refused {
        scope: BudgetScope,
        period: LimitPeriod,
        period_end_ms: u64,
    },
    Revoked,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_utc_day_reads_back_as_written() {
        for days in 0..60_000u64 {
            let day = UtcDay(days);
            let text = day.to_string();
            assert_eq!(UtcDay::parse(&text), Some(day), "{text}");
            assert_eq!(day.start_ms(), days * DAY_MS);
        }
        assert_eq!(
            UtcDay::parse("2026-12-06").unwrap().start_ms(),
            1_796_515_200_000
        );
        for bad in [
            "2026-02-30",
            "2026-13-01",
            "2026-00-10",
            "2026-01-00",
            "1969-12-31",
            "2026-1-01",
            "2026-01-1",
            "20260101",
            "2026-01-01 ",
            "+026-01-01",
            "2026-0١-01",
            "",
        ] {
            assert_eq!(UtcDay::parse(bad), None, "{bad}");
        }
        let (from, to) = (
            UtcDay::parse("2026-01-01").unwrap(),
            UtcDay::parse("2027-01-01").unwrap(),
        );
        assert_eq!(from.days_until(to), Some(365));
        assert_eq!(to.days_until(from), None);
    }

    #[test]
    fn a_decimal_amount_becomes_micros_rounded_up() {
        for (text, power, micros) in [
            ("0", 6, 0),
            ("0e999", 6, 0),
            ("0.06", 6, 60_000),
            ("1", 6, 1_000_000),
            ("123.45", 4, 1_234_500),
            ("123.78912", 4, 1_237_892),
            ("0.00000049", 6, 1),
            ("0.0000000", 6, 0),
            ("6e-2", 6, 60_000),
            ("6E-8", 6, 1),
            ("1.5e3", 6, 1_500_000_000),
            ("12e0", 4, 120_000),
            ("0.5", 0, 1),
            ("2", 0, 2),
        ] {
            assert_eq!(
                CostMicros::from_decimal(text, power).map(CostMicros::get),
                Some(micros),
                "{text}"
            );
        }
        for bad in [
            "",
            "-1",
            "+1",
            ".5",
            "5.",
            "1e",
            "1e+",
            "1e1000",
            "1,5",
            " 1",
            "1 ",
            "0x10",
            "NaN",
            "1.2.3",
            "99999999999999999999",
            "1e30",
        ] {
            assert_eq!(CostMicros::from_decimal(bad, 6), None, "{bad}");
        }
        for cents in 0..2_000_i64 {
            let text = format!("{}.{:02}", cents / 100, cents % 100);
            assert_eq!(
                CostMicros::from_decimal(&text, 6).map(CostMicros::get),
                Some(cents * 10_000)
            );
        }
    }

    #[test]
    fn days_step_and_hold_instants() {
        let day = UtcDay::parse("2025-12-31").unwrap();
        assert_eq!(day.next().to_string(), "2026-01-01");
        assert_eq!(day.earlier(31).to_string(), "2025-11-30");
        assert_eq!(UtcDay::containing(day.start_ms()), day);
        assert_eq!(UtcDay::containing(day.end_ms() - 1), day);
        assert_eq!(UtcDay::containing(day.end_ms()), day.next());
    }

    #[test]
    fn max_timestamp_periods_and_days_do_not_panic() {
        assert_eq!(LimitPeriod::Day.key(u64::MAX).end_ms(), u64::MAX);
        assert_eq!(LimitPeriod::Month.key(u64::MAX).end_ms(), u64::MAX);
        assert_eq!(UtcDay::containing(u64::MAX).end_ms(), u64::MAX);
    }

    #[test]
    fn periods_start_and_end_on_utc_boundaries() {
        let at = 1_764_979_200_000 + 12 * 3_600_000;
        assert_eq!(LimitPeriod::Day.key(at).start_ms, 1_764_979_200_000);
        assert_eq!(LimitPeriod::Day.key(at).end_ms(), 1_765_065_600_000);
        let month = LimitPeriod::Month.key(at);
        assert_eq!(month.start_ms, 1_764_547_200_000);
        assert_eq!(month.end_ms(), 1_767_225_600_000);
        let february = LimitPeriod::Month.key(1_709_164_800_000);
        assert_eq!(february.start_ms, 1_706_745_600_000);
        assert_eq!(february.end_ms(), 1_709_251_200_000);
    }

    #[test]
    fn every_day_of_four_centuries_round_trips() {
        for day in -146_097_i64..146_097 * 2 {
            let (year, month, date) = civil_from_days(day);
            assert_eq!(days_from_civil(year, month, date), day);
        }
    }

    #[test]
    fn limit_fingerprints_distinguish_acting_for() {
        let scope = BudgetScope::Organization;
        let amount = CostMicros::new(500).unwrap();
        let direct = LimitActor::direct("app:budgeter");
        let for_ada = LimitActor::plugin("app:budgeter", "user_ada");
        let for_bob = LimitActor::plugin("app:budgeter", "user_bob");
        assert_eq!(
            set_fingerprint(&scope, LimitPeriod::Day, amount, &direct),
            "set\norganization\n\nday\n500\napp:budgeter"
        );
        assert_ne!(
            set_fingerprint(&scope, LimitPeriod::Day, amount, &direct),
            set_fingerprint(&scope, LimitPeriod::Day, amount, &for_ada)
        );
        assert_ne!(
            set_fingerprint(&scope, LimitPeriod::Day, amount, &for_ada),
            set_fingerprint(&scope, LimitPeriod::Day, amount, &for_bob)
        );
        assert_eq!(
            removal_fingerprint(&scope, LimitPeriod::Day, &direct),
            "remove\norganization\n\nday\napp:budgeter"
        );
        assert_ne!(
            removal_fingerprint(&scope, LimitPeriod::Day, &for_ada),
            removal_fingerprint(&scope, LimitPeriod::Day, &for_bob)
        );
    }

    #[test]
    fn validate_limit_changes_accepts_legal_histories_and_rejects_corrupt_ones() {
        let scope = BudgetScope::Team("grp_red".into());
        let created = CostLimitChange {
            revision: 1,
            request_id: "r1".into(),
            scope: scope.clone(),
            period: LimitPeriod::Day,
            before: None,
            after: Some(CostMicros::new(100).unwrap()),
            actor: LimitActor::direct("user_ada"),
            changed_at_ms: 1000,
        };
        let updated = CostLimitChange {
            revision: 2,
            request_id: "r2".into(),
            scope: scope.clone(),
            period: LimitPeriod::Day,
            before: Some(PriorCostLimit {
                limit: CostMicros::new(100).unwrap(),
                set_by: "user_ada".into(),
                set_at_ms: 1000,
                revision: 1,
            }),
            after: Some(CostMicros::new(200).unwrap()),
            actor: LimitActor::plugin("app:ops", "user_bob"),
            changed_at_ms: 2000,
        };
        let removed = CostLimitChange {
            revision: 3,
            request_id: "r3".into(),
            scope: scope.clone(),
            period: LimitPeriod::Day,
            before: Some(PriorCostLimit {
                limit: CostMicros::new(200).unwrap(),
                set_by: "app:ops".into(),
                set_at_ms: 2000,
                revision: 2,
            }),
            after: None,
            actor: LimitActor::direct("user_ada"),
            changed_at_ms: 3000,
        };
        let recreated = CostLimitChange {
            revision: 4,
            request_id: "r4".into(),
            scope: scope.clone(),
            period: LimitPeriod::Day,
            before: None,
            after: Some(CostMicros::new(50).unwrap()),
            actor: LimitActor::direct("user_ada"),
            changed_at_ms: 4000,
        };
        assert!(validate_limit_changes(&[
            created.clone(),
            updated.clone(),
            removed.clone(),
            recreated.clone(),
        ])
        .is_ok());
        assert!(validate_limit_changes(&[updated.clone(), removed.clone()]).is_ok());

        let mut wrong_prior = updated.clone();
        wrong_prior.before.as_mut().unwrap().limit = CostMicros::new(999).unwrap();
        assert!(validate_limit_changes(&[created.clone(), wrong_prior]).is_err());

        let mut missing_prior = updated.clone();
        missing_prior.before = None;
        assert!(validate_limit_changes(&[created.clone(), missing_prior]).is_err());

        let mut double_remove = removed.clone();
        double_remove.revision = 4;
        double_remove.request_id = "r4".into();
        assert!(validate_limit_changes(&[
            created.clone(),
            updated.clone(),
            removed,
            double_remove
        ])
        .is_err());

        let mut duplicate_request = updated.clone();
        duplicate_request.request_id = "r1".into();
        assert!(validate_limit_changes(&[created.clone(), duplicate_request]).is_err());

        let mut empty_actor = created.clone();
        empty_actor.actor = LimitActor::plugin("app:ops", "");
        assert!(validate_limit_changes(&[empty_actor]).is_err());

        let mut neither = created;
        neither.after = None;
        assert!(validate_limit_changes(&[neither]).is_err());
    }
}
