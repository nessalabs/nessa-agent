pub mod gateway;
pub mod key_models;
pub mod keys;
pub mod limits;
pub mod prices;
pub mod proxy;
pub mod reconcile;
pub mod request;
pub mod store;
pub mod term;
pub mod token;
pub mod usage_query;
pub mod work;

#[cfg(feature = "contract-tests")]
pub mod contract_tests;

pub use gateway::{
    KeyModels, KeyProbe, ModelGateway, UpstreamExchange, UpstreamFailure, UpstreamRequest,
    UpstreamUsage,
};
pub use key_models::{same_model, KeyModelLists};
pub use keys::{ModelKeyWriter, ModelKeys, ProviderKey};
pub use limits::{CostLimitStore, LimitApplied};
pub use prices::{PriceSource, PricesPending};
pub use proxy::{Answer, Egress, EgressParts, Incoming, Route};
pub use reconcile::{
    days_due, drift_alerts, first_open, DayRecord, DayRecorded, PayerDays, ProviderDay,
    ProviderDays, ProviderUsageReport, Reconciled, Reconciler, ReportAccess, ReportAccount,
    ReportAccounts, ReportError,
};
pub use request::{read_request, RequestShape, ShapeError};
pub use store::{
    AccountSpend, AccountsAt, AdmitRequest, Attribution, BudgetRefusal, BudgetRefusalWatch,
    EgressStore, EgressStoreError, Held, NoRefusalWatch, RowEnd, RowPage, RowQuery,
    TurnRevocations, UsageRead, MAX_PROVIDER_REQUEST_ID_BYTES,
};
pub use term::{EpochError, EpochView};
pub use token::{
    claims_term, local_workload, MintError, SignatureCheck, TokenMint, TokenSigner, TokenVerifier,
    TurnTokenMint, TurnTokenVerifier,
};
pub use usage_query::{UsageGrouping, UsageQuery, UsageTotal, UsageTotals, UsageWindow};
pub use work::{Work, Working};

pub(super) mod proxy_headers {
    const FORWARDED_HEADERS: [&str; 6] = [
        "content-type",
        "accept",
        "user-agent",
        "anthropic-version",
        "anthropic-beta",
        "openai-beta",
    ];

    pub(super) fn forwarded(headers: &[(String, String)]) -> Vec<(String, String)> {
        headers
            .iter()
            .filter(|(name, _)| {
                let name = name.to_ascii_lowercase();
                FORWARDED_HEADERS.contains(&name.as_str()) || name.starts_with("x-stainless-")
            })
            .cloned()
            .collect()
    }

    const ANSWERED_HEADERS: [&str; 5] = [
        "content-type",
        "retry-after",
        "request-id",
        "x-request-id",
        "openai-processing-ms",
    ];

    const ANSWERED_PREFIXES: [&str; 2] = ["anthropic-ratelimit-", "x-ratelimit-"];

    pub(super) fn answered(headers: Vec<(String, String)>) -> Vec<(String, String)> {
        headers
            .into_iter()
            .filter(|(name, _)| {
                let name = name.to_ascii_lowercase();
                ANSWERED_HEADERS.contains(&name.as_str())
                    || ANSWERED_PREFIXES
                        .iter()
                        .any(|prefix| name.starts_with(prefix))
            })
            .collect()
    }

    pub(super) fn bearer(headers: &[(String, String)]) -> Option<String> {
        let find = |wanted: &str| {
            headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
                .map(|(_, value)| value.trim().to_owned())
        };
        find("x-api-key").filter(|key| !key.is_empty()).or_else(|| {
            find("authorization")
                .and_then(|value| {
                    let (scheme, token) = value.split_once(' ')?;
                    scheme
                        .eq_ignore_ascii_case("bearer")
                        .then(|| token.trim().to_owned())
                })
                .filter(|token| !token.is_empty())
        })
    }
}
