//! Organization directory and sharing rules.

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum DirectoryListing {
    Listed,
    Hidden,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct OrganizationRule {
    pub directory: DirectoryListing,
    pub sharing_out: bool,
    pub sharing_in: bool,
}
