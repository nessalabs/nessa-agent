use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use nessa_protocol::protocol::RequestFrame;

/// The mount a socket's app call belongs to: the conversation and the host's
/// `McpAppReference`. The lane's cap is per mount
/// (`one_mount_cannot_fill_the_app_lane`).
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct AppMountKey {
    pub(super) conversation_id: String,
    pub(super) execution_id: String,
    pub(super) tool_id: String,
    pub(super) instance_id: String,
}

/// One admitted app call's share of its mount's cap. Dropped with the slot it
/// reserved, including when that slot is refused after the reservation
/// (`a_lane_refusal_does_not_stick_to_the_mount`).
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

/// The mount is already at its cap. The call is refused before it takes a
/// lane slot.
pub(super) struct MountCap;

/// Reserve one of `app`'s mount's `cap` places, when the frame names a mount.
/// A frame that does not is not counted: an empty `mcp.callTool` still meets
/// the socket lane and is named `socket.app_calls`
/// (`a_full_socket_slot_set_names_that_limit`). `cap` is one less than that
/// lane, so a mount cannot take the last slot
/// (`one_mount_cannot_fill_the_app_lane`).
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

/// The mount `params` names, when it is one [`crate::product::mcp_apps::counted_mount`]
/// accepts: the same conversation and app dispatch would. Anything else is
/// left uncounted, so the method's own schema refuses it and a full lane
/// still names `socket.app_calls`.
pub(super) fn app_mount_key(params: &serde_json::Value) -> Option<AppMountKey> {
    let mount = crate::product::mcp_apps::counted_mount(params)?;
    Some(AppMountKey {
        conversation_id: mount.conversation_id,
        execution_id: mount.execution_id,
        tool_id: mount.tool_id,
        instance_id: mount.instance_id,
    })
}
