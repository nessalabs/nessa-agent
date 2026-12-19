use nessa_agent_launch::spec::EgressProvider;
use nessa_egress_core::normalize::{normalize as core_normalize, ProviderUsageFormat};

use super::ledger::{CacheRequest, Usage, UsageReport};

pub fn normalize(provider: EgressProvider, report: &UsageReport, request: &CacheRequest) -> Usage {
    let format = match provider {
        EgressProvider::Anthropic => ProviderUsageFormat::Anthropic,
        EgressProvider::Openai => ProviderUsageFormat::Openai,
    };
    core_normalize(format, report, request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ledger::{CacheTtl, Reported};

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
