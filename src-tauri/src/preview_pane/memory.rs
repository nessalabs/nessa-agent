use serde::Serialize;
use wry::WebView;

const ROOM: u64 = 4 << 30;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PageMemory {
    process: i32,
    used: u64,
    room: u64,
}

impl PageMemory {
    fn of(process: i32, used: u64) -> Self {
        Self {
            process,
            used,
            room: ROOM,
        }
    }
}

pub(super) fn page_memory(view: &WebView) -> Option<PageMemory> {
    let (process, used) = measured(view)?;
    Some(PageMemory::of(process, used))
}

#[cfg(target_os = "macos")]
fn measured(view: &WebView) -> Option<(i32, u64)> {
    use objc2::{msg_send, runtime::NSObjectProtocol, sel};
    use wry::WebViewExtMacOS;
    let view = view.webview();
    if !view.respondsToSelector(sel!(_webProcessIdentifier)) {
        return None;
    }
    // SAFETY: WKWebView answers `_webProcessIdentifier` with a pid_t and no arguments.
    let process: libc::pid_t = unsafe { msg_send![&*view, _webProcessIdentifier] };
    if process <= 0 {
        return None;
    }
    Some((process, footprint(process)?))
}

#[cfg(target_os = "macos")]
fn footprint(process: libc::pid_t) -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v2>::zeroed();
    // SAFETY: the buffer is a `rusage_info_v2`, the layout RUSAGE_INFO_V2 fills.
    let answered =
        unsafe { libc::proc_pid_rusage(process, libc::RUSAGE_INFO_V2, usage.as_mut_ptr().cast()) };
    // SAFETY: every field is an integer, zeroed above and filled on success.
    (answered == 0).then(|| unsafe { usage.assume_init() }.ri_phys_footprint)
}

#[cfg(not(target_os = "macos"))]
fn measured(_: &WebView) -> Option<(i32, u64)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_told_four_gigabytes_of_room_by_the_names_it_reads() {
        assert_eq!(
            serde_json::to_value(PageMemory::of(7, 5)).unwrap(),
            serde_json::json!({"process": 7, "used": 5, "room": 4_294_967_296_u64})
        );
    }
}
