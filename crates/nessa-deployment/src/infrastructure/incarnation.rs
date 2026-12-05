use crate::StoreIncarnation;

pub fn fresh_incarnation() -> std::io::Result<StoreIncarnation> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|error| std::io::Error::other(error.to_string()))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Ok(StoreIncarnation::from_bytes(bytes))
}
