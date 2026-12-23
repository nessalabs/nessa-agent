mod devices;
mod failure;
mod person;
mod phone_name;
mod record;
mod sign_in;

pub(crate) use devices::{listed, SeenComputer};
pub use devices::{CloudDevice, ReachableComputer};
pub use failure::CloudFailure;
pub use person::CloudPerson;
pub(crate) use phone_name::phone_name;
pub use record::CloudAccount;
pub(crate) use record::{Doubt, PhoneIdentity, PhoneRecord, Replaced, Standing};
pub(crate) use sign_in::page_answer;
pub use sign_in::sign_in_page;
