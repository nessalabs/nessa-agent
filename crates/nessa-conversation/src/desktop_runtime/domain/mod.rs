mod retirement;
pub use retirement::RunningRuntime;
#[cfg(any(target_os = "macos", target_os = "linux", test))]
pub use retirement::{
    validate_retirement_evidence, RetirementCause, RetirementFence, RetirementRefusal,
    RetirementRequest,
};
