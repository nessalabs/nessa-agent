pub fn decode(value: &str) -> Result<String, ()> {
    decode_bounded(value, usize::MAX)
}

pub fn decode_bounded(value: &str, max_bytes: usize) -> Result<String, ()> {
    crate::domain::decode_identity(value, max_bytes)
}
