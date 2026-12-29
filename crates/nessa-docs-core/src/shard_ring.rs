use std::collections::BTreeMap;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn jump_consistent_hash(mut key: u64, num_buckets: u32) -> Option<u32> {
    if num_buckets == 0 {
        return None;
    }
    let mut b: i64 = -1;
    let mut j: i64 = 0;
    let limit = i64::from(num_buckets);
    while j < limit {
        b = j;
        key = key.wrapping_mul(2_862_933_555_777_941_757).wrapping_add(1);
        let denom = ((key >> 33) + 1) as f64;
        j = (((b + 1) as f64) * ((1u64 << 31) as f64) / denom) as i64;
    }
    u32::try_from(b).ok()
}

pub fn doc_worker_for(doc_id: &str, shard_count: u32) -> Option<u32> {
    jump_consistent_hash(fnv1a_64(doc_id.as_bytes()), shard_count)
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CellRouter {
    shared_cells: Vec<String>,
    dedicated: BTreeMap<String, String>,
}

impl CellRouter {
    pub fn new(shared_cells: Vec<String>) -> Self {
        Self {
            shared_cells,
            dedicated: BTreeMap::new(),
        }
    }

    pub fn with_dedicated(
        mut self,
        organization_id: impl Into<String>,
        cell: impl Into<String>,
    ) -> Self {
        self.dedicated.insert(organization_id.into(), cell.into());
        self
    }

    pub fn cell_for_org(&self, organization_id: &str) -> Option<&str> {
        if let Some(cell) = self.dedicated.get(organization_id) {
            return Some(cell.as_str());
        }
        let count = u32::try_from(self.shared_cells.len()).ok()?;
        let index = jump_consistent_hash(fnv1a_64(organization_id.as_bytes()), count)? as usize;
        self.shared_cells.get(index).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_worker_distributes_evenly_and_minimizes_remapping() {
        let total = 10_000usize;
        let mut counts = [0usize; 8];
        let mut moved = 0usize;
        for i in 0..total {
            let doc = format!("doc-{i:06}");
            let shard8 = doc_worker_for(&doc, 8).unwrap();
            let shard9 = doc_worker_for(&doc, 9).unwrap();
            counts[shard8 as usize] += 1;
            if shard8 != shard9 {
                moved += 1;
            }
        }
        for count in counts {
            assert!(
                (1_100..=1_400).contains(&count),
                "unexpected shard skew: {counts:?}"
            );
        }
        assert!(
            (950..=1_300).contains(&moved),
            "unexpected remap count when scaling 8 -> 9: {moved}"
        );
    }

    #[test]
    fn cell_router_honors_dedicated_enterprise_override() {
        let router = CellRouter::new(vec![
            "cell-us-1".into(),
            "cell-us-2".into(),
            "cell-eu-1".into(),
        ])
        .with_dedicated("org_enterprise_acme", "cell-dedicated-acme");

        assert_eq!(
            router.cell_for_org("org_enterprise_acme"),
            Some("cell-dedicated-acme")
        );
        let shared = router.cell_for_org("org_team_42").unwrap();
        assert!(["cell-us-1", "cell-us-2", "cell-eu-1"].contains(&shared));
        assert_eq!(router.cell_for_org("org_team_42"), Some(shared));
    }

    #[test]
    fn golden_vectors_match_cloudflare_edge_worker() {
        assert_eq!(doc_worker_for("doc-1", 4), Some(3));
        assert_eq!(doc_worker_for("doc-1", 8), Some(6));
        assert_eq!(doc_worker_for("doc-42", 4), Some(2));
        assert_eq!(doc_worker_for("doc-42", 8), Some(4));
        assert_eq!(doc_worker_for("org-ent-acme", 2), Some(1));
    }
}
