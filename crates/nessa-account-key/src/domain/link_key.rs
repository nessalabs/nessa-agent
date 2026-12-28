use nessa_cloud_contract::KeyUse;

pub const LINK_KEY_START: &str = "key_ffff";

#[must_use]
pub fn is_for_a_link(key: &str, made_for: KeyUse) -> bool {
    made_for == KeyUse::Page && key.starts_with(LINK_KEY_START)
}
