use crate::normalize::{normalize_slice, ProviderUsageFormat, UsageReportSlice};
use crate::usage::{CacheTtl, Reported, Usage};

fn any_ttl() -> CacheTtl {
    match kani::any::<u8>() & 3 {
        0 => CacheTtl::M5,
        1 => CacheTtl::M30,
        2 => CacheTtl::H1,
        _ => CacheTtl::H12,
    }
}

fn any_reported_u8() -> Reported {
    if kani::any::<bool>() {
        Reported::Count(u64::from(kani::any::<u8>() & 0x0f))
    } else {
        Reported::Absent
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_normalize_openai_well_formed_and_conserves_input() {
    let t0 = any_ttl();
    let t1 = any_ttl();
    let requested = [t0, t1];
    let p0 = (any_ttl(), u64::from(kani::any::<u8>()));
    let parts = [p0];
    let has_parts: bool = kani::any();

    let report = UsageReportSlice {
        input_total: any_reported_u8(),
        cache_read: any_reported_u8(),
        cache_write_total: any_reported_u8(),
        cache_write_by_ttl: has_parts.then_some(&parts[..]),
        output: any_reported_u8(),
        reasoning: any_reported_u8(),
        server_tool_uses: any_reported_u8(),
    };

    match normalize_slice(ProviderUsageFormat::Openai, report, &requested) {
        Usage::Missing => {
            kani::cover!(true);
        }
        Usage::Known(usage) => {
            kani::cover!(usage.unsplit_input > 0);
            kani::cover!(usage.unsplit_input == 0);
            assert!(usage.is_well_formed());
            assert!(usage.reasoning <= usage.output);
            assert_eq!(usage.input(), report.input_total.count());
        }
    }
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_normalize_anthropic_well_formed_and_conserves_input() {
    let t0 = any_ttl();
    let requested = [t0];
    let p0 = (any_ttl(), u64::from(kani::any::<u8>()));
    let parts = [p0];
    let has_parts: bool = kani::any();

    let report = UsageReportSlice {
        input_total: any_reported_u8(),
        cache_read: any_reported_u8(),
        cache_write_total: any_reported_u8(),
        cache_write_by_ttl: has_parts.then_some(&parts[..]),
        output: any_reported_u8(),
        reasoning: any_reported_u8(),
        server_tool_uses: any_reported_u8(),
    };

    match normalize_slice(ProviderUsageFormat::Anthropic, report, &requested) {
        Usage::Missing => {
            kani::cover!(true);
        }
        Usage::Known(usage) => {
            kani::cover!(usage.unsplit_input > 0);
            kani::cover!(usage.unsplit_input == 0);
            assert!(usage.is_well_formed());
            assert!(usage.reasoning <= usage.output);
            if let Some(input) = report.input_total.count() {
                let read = report.cache_read.count().unwrap_or(0);
                let write = match (report.cache_write_total, has_parts) {
                    (Reported::Count(total), _) => total,
                    (Reported::Absent, true) => p0.1,
                    (Reported::Absent, false) => 0,
                };
                assert_eq!(usage.input(), Some(input + read + write));
            }
        }
    }
}
