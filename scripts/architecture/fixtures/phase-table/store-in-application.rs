pub struct Cache {
    seen: std::sync::Mutex<std::collections::HashMap<String, u64>>,
}
