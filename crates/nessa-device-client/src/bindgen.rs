//! Generates native declarations from this crate's compiled exports.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
fn main() {
    uniffi::uniffi_bindgen_main();
}
