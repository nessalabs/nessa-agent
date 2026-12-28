use super::Author;
use nessa_auth_ports::domain::{AppNamespace, OrganizationId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Caller {
    pub author: Author,
    pub organization: OrganizationId,
    pub app: AppNamespace,
}
