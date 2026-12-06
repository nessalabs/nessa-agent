mod cloudformation;
#[cfg(feature = "fake")]
pub mod fake;
mod memory;

pub use cloudformation::{
    Capability, CloudFormationStacks, Template, API_VERSION, CELL_TAG, DEPLOYMENT_TAG,
    MAX_TEMPLATE_BYTES, STACK_NAME,
};
pub use memory::{MemoryCloud, Outcome};
