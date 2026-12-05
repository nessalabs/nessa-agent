use nessa_agent_launch::spec::EgressProvider;

use super::ledger::{
    CacheRequest, CacheTtl, InputBucket, Reported, TokenUsage, Usage, UsageReport,
};

pub fn normalize(provider: EgressProvider, report: &UsageReport, request: &CacheRequest) -> Usage {
    let (Some(input), Some(output)) = (report.input_total.count(), report.output.count()) else {
        return Usage::Missing;
    };
    let ceiling = request
        .longest()
        .map_or(InputBucket::Uncached, InputBucket::CacheWrite);
    let mut usage = TokenUsage {
        output,
        reasoning: report.reasoning.count().unwrap_or(0).min(output),
        server_tool_uses: report.server_tool_uses.count().unwrap_or(0),
        ..TokenUsage::default()
    };
    let split = match provider {
        EgressProvider::Anthropic => anthropic(input, report, request, &mut usage),
        EgressProvider::Openai => openai(input, report, request, &mut usage),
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
    report: &UsageReport,
    request: &CacheRequest,
    usage: &mut TokenUsage,
) -> Split {
    usage.uncached_input = input;
    let caching = !request.ttls.is_empty();
    match report.cache_read {
        Reported::Count(read) => usage.cache_read = read,
        Reported::Absent if caching => return Split::Missing,
        Reported::Absent => {}
    }
    let by_ttl = report.cache_write_by_ttl.as_deref();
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
    written(total, by_ttl, request, usage)
}

fn openai(
    input: u64,
    report: &UsageReport,
    request: &CacheRequest,
    usage: &mut TokenUsage,
) -> Split {
    let Reported::Count(read) = report.cache_read else {
        return Split::Unsplit(input);
    };
    let total = match report.cache_write_total {
        Reported::Count(total) => Some(total),
        Reported::Absent if request.ttls.is_empty() => Some(0),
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
        Some(total) => written(total, report.cache_write_by_ttl.as_deref(), request, usage),
    }
}

fn written(
    total: u64,
    by_ttl: Option<&[(CacheTtl, u64)]>,
    request: &CacheRequest,
    usage: &mut TokenUsage,
) -> Split {
    if total == 0 {
        return Split::Known;
    }
    if let Some(parts) = by_ttl {
        let mut placed = [0u64; 4];
        let mut sum = 0u64;
        for (ttl, count) in parts {
            if !request.ttls.contains(ttl) && *count > 0 {
                return Split::Unannounced(total);
            }
            placed[ttl.index()] = placed[ttl.index()].saturating_add(*count);
            sum = sum.saturating_add(*count);
        }
        if sum > total {
            return Split::Unsplit(total);
        }
        for ttl in CacheTtl::ALL {
            usage.cache_write[ttl.index()] += placed[ttl.index()];
        }
        return Split::Unsplit(total - sum);
    }
    match request.ttls.as_slice() {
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

    fn report(input: Option<u64>, read: Option<u64>, write: Option<u64>) -> UsageReport {
        let reported = |value: Option<u64>| value.map_or(Reported::Absent, Reported::Count);
        UsageReport {
            input_total: reported(input),
            cache_read: reported(read),
            cache_write_total: reported(write),
            cache_write_by_ttl: None,
            output: Reported::Count(10),
            reasoning: Reported::Absent,
            server_tool_uses: Reported::Absent,
        }
    }

    #[test]
    fn no_absent_count_is_read_as_zero_for_any_request() {
        let requests = [
            CacheRequest::default(),
            CacheRequest {
                ttls: vec![CacheTtl::M30],
            },
            CacheRequest {
                ttls: vec![CacheTtl::M5, CacheTtl::H1],
            },
        ];
        let counts = [None, Some(0), Some(3), Some(700), Some(1000), Some(2000)];
        for provider in [EgressProvider::Anthropic, EgressProvider::Openai] {
            for request in &requests {
                for input in counts {
                    for read in counts {
                        for write in counts {
                            let usage = normalize(provider, &report(input, read, write), request);
                            let Usage::Known(usage) = usage else { continue };
                            assert!(usage.is_well_formed());
                            let total = usage.input().unwrap();
                            let floor = match provider {
                                EgressProvider::Openai => input.unwrap(),
                                EgressProvider::Anthropic => {
                                    input.unwrap() + read.unwrap_or(0) + write.unwrap_or(0)
                                }
                            };
                            assert_eq!(
                                total, floor,
                                "{provider:?} {request:?} {input:?} {read:?} {write:?}"
                            );
                            let reported_writes = usage.cache_write.iter().sum::<u64>();
                            if write.is_none() && !request.ttls.is_empty() {
                                assert_eq!(reported_writes, 0);
                            }
                        }
                    }
                }
            }
        }
    }
}
