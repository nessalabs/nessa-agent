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
pub use phone_name::{phone_name, DEFAULT_PHONE_NAME};
pub use record::CloudAccount;
pub(crate) use record::{PhoneIdentity, PhoneRecord, Standing};
pub(crate) use sign_in::page_answer;
pub use sign_in::sign_in_page;
