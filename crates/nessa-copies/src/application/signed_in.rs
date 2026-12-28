use std::{fmt, sync::Arc};

use nessa_cloud_client::SignedCalls;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub vault: u64,
    pub sign_in: u64,
}

#[derive(Clone)]
pub struct SignedIn {
    pub account: String,
    pub gateway: String,
    pub calls: Arc<dyn SignedCalls>,
    pub span: Span,
}

impl fmt::Debug for SignedIn {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("SignedIn")
            .field("account", &self.account)
            .field("gateway", &self.gateway)
            .finish_non_exhaustive()
    }
}
