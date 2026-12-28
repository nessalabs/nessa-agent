use serde::{de::DeserializeOwned, Serialize};

use crate::{ErrorCode, ProductLane, TimeLimit};

/// One method of the gateway, as a type. The contract generates one per method.
pub trait Method: 'static {
    /// The method's wire name.
    const NAME: &'static str;
    /// Whether the method may change something.
    const CHANGES: bool;
    /// The capacity the method waits in.
    const LANE: ProductLane;
    /// The grant Cedar is asked for. `None` means another owner admits the method.
    const GRANT: Option<&'static str>;
    /// How long the gateway may work on a call.
    const ANSWERED_WITHIN: TimeLimit;
    /// What the method takes.
    type Params: DeserializeOwned + Send;
    /// What the method answers.
    type Answer: Serialize + Send;
    /// The refusals this method adds to [`SharedRefusal`](crate::SharedRefusal).
    type Error: ErrorCode + Send;
}
