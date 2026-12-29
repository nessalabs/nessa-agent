#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod enablement;
pub mod members;
pub mod runtimes;
pub mod snapshot;

#[cfg(kani)]
mod enablement_proofs;
#[cfg(kani)]
mod runtimes_proofs;
#[cfg(kani)]
mod snapshot_proofs;

pub use enablement::{
    classify_model_offer, decide_enablement, decide_model_offer, enablement_view,
    EnablementDecision, EnablementDecisionRefusal, EnablementRequestCore, EnablementViewCore,
    ModelOfferStatus, OfferRefusal,
};
pub use members::{format_sha256_hex, parse_sha256_hex, OverrideState};
pub use runtimes::{
    evaluate_band, tighten_band, tighten_min_version, update_target, validate_band_bounds,
    BandAdapterCore, BandCore, BandFit, BandTightenError, Display, Platform, PlatformPaths,
    PlatformText, RuntimeTighteningCore, SelfUpdate, SemverCore, UpdateTarget,
    MAX_BLOCKED_VERSIONS,
};
pub use snapshot::{
    decide_publish, CatalogOutcome, CatalogRevisionNumber, CatalogSource, PublishRefusal,
    SnapshotNumber,
};
