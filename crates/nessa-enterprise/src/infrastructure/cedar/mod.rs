//! Who may make each enterprise change, decided by the checked-in Cedar
//! policies (`enterprise.manage`, `enterprise.recover_admin`, the
//! organization's own link, binding from a joined organization, and the
//! authority finishing a leave). The adapter builds entities from the record
//! the store read: the enterprise's admins, each person's standing, each
//! organization's state here. The policies draw the conclusion.

mod evaluator;

pub use evaluator::CedarEnterprisePolicy;
