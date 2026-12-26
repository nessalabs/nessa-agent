//! Provider, encrypted settings, cloud choice and Cloud Box adapters, for
//! Boat (`boat`, `settings`) and Agent37 (`agent37`, `agent37_settings`).
//! They implement the application ports; composition alone creates them.
mod agent37;
mod agent37_settings;
mod boat;
mod boat_oauth;
mod box_audit;
mod box_release;
mod box_setup;
mod box_store;
mod cloud_choice;
mod local_box_host;
mod loopback_callback;
mod settings;
pub use agent37::{Agent37Provider, SdkAgent37Enrollment};
pub use agent37_settings::Agent37VaultSettings;
pub use boat::BoatProvider;
pub use boat_oauth::{BoatApp, BoatAppProblem, BoatOAuthHttps};
pub use box_audit::FileCloudBoxAudit;
pub use box_release::{BoxRelease, BoxReleases, GitHubBoxReleases, TestBoxes};
pub use box_setup::{renew_helper, HelperBoxSetup, HELPER_IN_HOME};
pub use box_store::FileCloudBoxStore;
pub use cloud_choice::FileCloudChoice;
pub use local_box_host::{LocalBoxCloud, LocalBoxHost, LocalBoxSettings};
pub use loopback_callback::{LoopbackCallbacks, SignInSite, AWS, BOAT};
pub use settings::VaultSettings;

mod release;
pub use release::{agent37_template, boat_image};
