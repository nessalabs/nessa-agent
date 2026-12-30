pub fn cut(length: u64, limit: u64) -> Option<u64> {
    (length > limit).then(|| length - limit / 2)
}
