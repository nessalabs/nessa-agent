pub trait Clock: Send + Sync {
    fn elapsed_ms(&self) -> u64;
}
