use std::collections::BTreeMap;
use std::sync::RwLock;

pub struct Index {
    rows: RwLock<BTreeMap<String, u64>>,
}
