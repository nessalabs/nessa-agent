use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use nessa_protocol::protocol::RequestFrame;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct AppMountKey {
    pub(super) conversation_id: String,
    pub(super) execution_id: String,
    pub(super) tool_id: String,
    pub(super) instance_id: String,
}

pub(super) struct AppMountGuard {
    pub(super) key: AppMountKey,
    pub(super) mounts: Arc<Mutex<HashMap<AppMountKey, usize>>>,
}

impl Drop for AppMountGuard {
    fn drop(&mut self) {
        let mut counts = self
            .mounts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(count) = counts.get_mut(&self.key) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            counts.remove(&self.key);
        }
    }
}

pub(super) struct MountCap;

pub(super) fn reserve_app_mount(
    mounts: &Arc<Mutex<HashMap<AppMountKey, usize>>>,
    frame: &RequestFrame,
    cap: usize,
) -> Result<Option<AppMountGuard>, MountCap> {
    let Some(key) = app_mount_key(&frame.params) else {
        return Ok(None);
    };
    let mut counts = mounts
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let count = counts.get(&key).copied().unwrap_or(0);
    if count >= cap {
        return Err(MountCap);
    }
    counts.insert(key.clone(), count + 1);
    drop(counts);
    Ok(Some(AppMountGuard {
        key,
        mounts: Arc::clone(mounts),
    }))
}

pub(super) fn app_mount_key(params: &serde_json::Value) -> Option<AppMountKey> {
    let mount = crate::product::mcp_apps::counted_mount(params)?;
    Some(AppMountKey {
        conversation_id: mount.conversation_id,
        execution_id: mount.execution_id,
        tool_id: mount.tool_id,
        instance_id: mount.instance_id,
    })
}
