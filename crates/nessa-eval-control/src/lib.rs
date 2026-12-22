#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]
//! The one reader of an eval world's control folder in a Rust process
//! (docs/design/eval-suite.md, Eval binary). Without the `active` feature every
//! hook here is a no-op the compiler removes.

#[cfg(all(feature = "active", not(debug_assertions)))]
compile_error!("nessa-eval-control/active is for eval builds only, never a release");

#[cfg(feature = "active")]
mod control;
#[cfg(feature = "active")]
pub use control::{
    read_clock, read_faults, start, Ack, ClockLine, Faults, Running, StartError, FEATURES,
};

use std::ffi::OsString;

/// A guard an eval world can turn off, to show a check catches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Flag {
    /// A `nessa_sql` write at a deposed epoch goes through.
    StoreFenceOff,
    /// The Library listing's drain does not run, so a chat marked owed stays
    /// owed: a fault between a commit and its drain.
    ArtifactDrainHeld,
    /// The access registry that product admission reads answers that it
    /// cannot answer now: a session store outage.
    AccessUnavailable,
    /// Cedar, as product admission asks it, answers that it cannot evaluate
    /// now: a policy store outage.
    PolicyUnavailable,
    /// The enterprise SQL store answers `Unavailable` on `apply` and `found`.
    EnterpriseStoreUnavailable,
}

impl Flag {
    /// Every flag.
    pub const ALL: [Flag; 5] = [
        Flag::StoreFenceOff,
        Flag::ArtifactDrainHeld,
        Flag::AccessUnavailable,
        Flag::PolicyUnavailable,
        Flag::EnterpriseStoreUnavailable,
    ];

    /// The flag's name in `faults.json`.
    pub fn name(self) -> &'static str {
        match self {
            Flag::StoreFenceOff => "store-fence-off",
            Flag::ArtifactDrainHeld => "artifact-drain-held",
            Flag::AccessUnavailable => "access-unavailable",
            Flag::PolicyUnavailable => "policy-unavailable",
            Flag::EnterpriseStoreUnavailable => "enterprise-store-unavailable",
        }
    }

    /// The flag with this name.
    pub fn named(name: &str) -> Option<Flag> {
        Flag::ALL.into_iter().find(|flag| flag.name() == name)
    }
}

/// Whether the world has turned `flag`'s guard off. Always `false` outside an
/// eval build.
#[inline(always)]
pub fn flag(flag: Flag) -> bool {
    #[cfg(feature = "active")]
    {
        control::flag(flag)
    }
    #[cfg(not(feature = "active"))]
    {
        let _ = flag;
        false
    }
}

/// Waits the slow store's next delay before a store statement runs. Does
/// nothing outside an eval build or while the world has not set one.
#[inline(always)]
pub fn before_statement() {
    #[cfg(feature = "active")]
    control::before_statement();
}

/// The variables every agent this gateway launches gets, so mock agents read
/// the same control folder. Empty outside an eval build.
pub fn agent_environment() -> Vec<(OsString, OsString)> {
    #[cfg(feature = "active")]
    {
        control::agent_environment()
    }
    #[cfg(not(feature = "active"))]
    Vec::new()
}

/// The world's stand-in login shell (`login-shell` in the control folder),
/// when it placed one. Always `None` outside an eval build.
pub fn login_shell() -> Option<std::path::PathBuf> {
    #[cfg(feature = "active")]
    {
        control::login_shell()
    }
    #[cfg(not(feature = "active"))]
    None
}

/// Where the world keeps the catalog agent layer its gateway reads, standing
/// in for a published catalog. Always `None` outside an eval build.
pub fn catalog_agents() -> Option<std::path::PathBuf> {
    #[cfg(feature = "active")]
    {
        control::catalog_agents()
    }
    #[cfg(not(feature = "active"))]
    None
}

/// The folder standing in for the computer's key store, when the world placed
/// one. Always `None` outside an eval build, which never reads the real one.
pub fn key_store() -> Option<std::path::PathBuf> {
    #[cfg(feature = "active")]
    {
        control::key_store()
    }
    #[cfg(not(feature = "active"))]
    None
}

/// The world's stand-in for the program a catalog agent names by `basename`,
/// when it placed one. Always `None` outside an eval build.
pub fn program(basename: &str) -> Option<std::path::PathBuf> {
    #[cfg(feature = "active")]
    {
        control::program(basename)
    }
    #[cfg(not(feature = "active"))]
    {
        let _ = basename;
        None
    }
}

/// Whether this build carries the eval hooks.
pub const ACTIVE: bool = cfg!(feature = "active");

#[cfg(all(test, not(feature = "active")))]
mod tests {
    use super::*;

    #[test]
    fn spec_evalworld_010_no_flag_without_eval_build() {
        const { assert!(!ACTIVE) };
        assert!(Flag::ALL.into_iter().all(|guard| !flag(guard)));
        assert!(agent_environment().is_empty());
        assert!(catalog_agents().is_none());
        assert!(key_store().is_none());
        assert!(program("stand-in").is_none());
        before_statement();
    }
}
