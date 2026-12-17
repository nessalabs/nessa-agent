#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum DirectoryListing {
    Listed,
    Hidden,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct OrganizationRule {
    pub directory: DirectoryListing,
    pub sharing_out: bool,
    pub sharing_in: bool,
}
