pub fn artifact_change(newest_version: u32, comment_changes: u64) -> u64 {
    u64::from(newest_version).saturating_add(comment_changes)
}

pub fn artifact_removal_change(last_change: u64) -> u64 {
    last_change.saturating_add(1)
}
