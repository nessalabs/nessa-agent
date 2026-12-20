use crate::usage::{CacheRequest, CacheTtl, InputBucket, Reported, TokenUsage, Usage, UsageReport};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ProviderUsageFormat {
    Anthropic,
    Openai,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UsageReportSlice<'a> {
    pub input_total: Reported,
    pub cache_read: Reported,
    pub cache_write_total: Reported,
    pub cache_write_by_ttl: Option<&'a [(CacheTtl, u64)]>,
    pub output: Reported,
    pub reasoning: Reported,
    pub server_tool_uses: Reported,
}

pub fn normalize(
    provider: ProviderUsageFormat,
    report: &UsageReport,
    request: &CacheRequest,
) -> Usage {
    normalize_slice(
        provider,
        UsageReportSlice {
            input_total: report.input_total,
            cache_read: report.cache_read,
            cache_write_total: report.cache_write_total,
            cache_write_by_ttl: report.cache_write_by_ttl.as_deref(),
            output: report.output,
            reasoning: report.reasoning,
            server_tool_uses: report.server_tool_uses,
        },
        &request.ttls,
    )
}

pub fn normalize_slice(
    provider: ProviderUsageFormat,
    report: UsageReportSlice<'_>,
    requested_ttls: &[CacheTtl],
) -> Usage {
    let (Some(input), Some(output)) = (report.input_total.count(), report.output.count()) else {
        return Usage::Missing;
    };
    let ceiling = requested_ttls
        .iter()
        .copied()
        .max()
        .map_or(InputBucket::Uncached, InputBucket::CacheWrite);
    let mut usage = TokenUsage {
        output,
        reasoning: report.reasoning.count().unwrap_or(0).min(output),
        server_tool_uses: report.server_tool_uses.count().unwrap_or(0),
        ..TokenUsage::default()
    };
    let split = match provider {
        ProviderUsageFormat::Anthropic => anthropic(input, report, requested_ttls, &mut usage),
        ProviderUsageFormat::Openai => openai(input, report, requested_ttls, &mut usage),
    };
    match split {
        Split::Known => {}
        Split::Unsplit(unsplit) => unsplit_at(&mut usage, unsplit, ceiling),
        Split::Unannounced(unsplit) => {
            unsplit_at(&mut usage, unsplit, InputBucket::CacheWrite(CacheTtl::H12))
        }
        Split::Missing => return Usage::Missing,
    }
    Usage::Known(usage)
}

enum Split {
    Known,
    Unsplit(u64),
    Unannounced(u64),
    Missing,
}

fn unsplit_at(usage: &mut TokenUsage, unsplit: u64, ceiling: InputBucket) {
    if unsplit > 0 {
        usage.unsplit_input += unsplit;
        usage.unsplit_ceiling = Some(ceiling);
    }
}

fn anthropic(
    input: u64,
    report: UsageReportSlice<'_>,
    requested_ttls: &[CacheTtl],
    usage: &mut TokenUsage,
) -> Split {
    usage.uncached_input = input;
    let caching = !requested_ttls.is_empty();
    match report.cache_read {
        Reported::Count(read) => usage.cache_read = read,
        Reported::Absent if caching => return Split::Missing,
        Reported::Absent => {}
    }
    let by_ttl = report.cache_write_by_ttl;
    let total = match (report.cache_write_total, by_ttl) {
        (Reported::Count(total), _) => total,
        (Reported::Absent, Some(parts)) => match parts
            .iter()
            .try_fold(0u64, |sum, (_, count)| sum.checked_add(*count))
        {
            Some(sum) => sum,
            None => return Split::Missing,
        },
        (Reported::Absent, None) if caching => return Split::Missing,
        (Reported::Absent, None) => 0,
    };
    written(total, by_ttl, requested_ttls, usage)
}

fn openai(
    input: u64,
    report: UsageReportSlice<'_>,
    requested_ttls: &[CacheTtl],
    usage: &mut TokenUsage,
) -> Split {
    let Reported::Count(read) = report.cache_read else {
        return Split::Unsplit(input);
    };
    let total = match report.cache_write_total {
        Reported::Count(total) => Some(total),
        Reported::Absent if requested_ttls.is_empty() => Some(0),
        Reported::Absent => None,
    };
    let Some(cached) = read
        .checked_add(total.unwrap_or(0))
        .filter(|sum| *sum <= input)
    else {
        return Split::Unsplit(input);
    };
    usage.cache_read = read;
    usage.uncached_input = input - cached;
    match total {
        None => {
            usage.uncached_input = 0;
            Split::Unsplit(input - read)
        }
        Some(total) => written(total, report.cache_write_by_ttl, requested_ttls, usage),
    }
}

fn written(
    total: u64,
    by_ttl: Option<&[(CacheTtl, u64)]>,
    requested_ttls: &[CacheTtl],
    usage: &mut TokenUsage,
) -> Split {
    if total == 0 {
        return Split::Known;
    }
    if let Some(parts) = by_ttl {
        let mut placed = [0u64; 4];
        let mut sum = 0u64;
        for (ttl, count) in parts {
            if !requested_ttls.contains(ttl) && *count > 0 {
                return Split::Unannounced(total);
            }
            let Some(next_sum) = sum.checked_add(*count) else {
                return Split::Unsplit(total);
            };
            sum = next_sum;
            placed[ttl.index()] += *count;
        }
        if sum > total {
            return Split::Unsplit(total);
        }
        for ttl in CacheTtl::ALL {
            usage.cache_write[ttl.index()] += placed[ttl.index()];
        }
        return Split::Unsplit(total - sum);
    }
    match requested_ttls {
        [] => Split::Unannounced(total),
        [only] => {
            usage.cache_write[only.index()] += total;
            Split::Known
        }
        _ => Split::Unsplit(total),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflowing_cache_write_by_ttl_falls_back_to_unsplit() {
        let report = UsageReport {
            input_total: Reported::Count(0),
            cache_read: Reported::Count(0),
            cache_write_total: Reported::Count(u64::MAX),
            cache_write_by_ttl: Some(vec![(CacheTtl::M5, u64::MAX), (CacheTtl::M5, 1)]),
            output: Reported::Count(10),
            reasoning: Reported::Absent,
            server_tool_uses: Reported::Absent,
        };
        let request = CacheRequest {
            ttls: vec![CacheTtl::M5],
        };
        let Usage::Known(usage) = normalize(ProviderUsageFormat::Anthropic, &report, &request)
        else {
            panic!("expected known usage");
        };
        assert_eq!(usage.cache_write, [0; 4]);
        assert_eq!(usage.unsplit_input, u64::MAX);
        assert_eq!(
            usage.unsplit_ceiling,
            Some(InputBucket::CacheWrite(CacheTtl::M5))
        );
    }
}
