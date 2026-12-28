pub mod infrastructure;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/conversation/support.rs"]
pub mod conversation_test_support;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/conversation/app_call_support.rs"]
pub mod app_call_test_support;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/conversation/owner_phone_support.rs"]
pub mod owner_phone_test_support;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/conversation/catalogue_receiver/store.rs"]
pub mod catalogue_receiver_store;
