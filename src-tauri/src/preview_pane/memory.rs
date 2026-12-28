use serde::Serialize;
use wry::WebView;

const ROOM_LIMIT: u64 = 4 << 30;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PageMemory {
    process: i32,
    used: u64,
    room: u64,
}

impl PageMemory {
    fn of(process: i32, used: u64, computer: u64) -> Self {
        Self {
            process,
            used,
            room: (computer / 4).min(ROOM_LIMIT),
        }
    }
}

pub(super) fn page_memory(view: &WebView) -> Option<PageMemory> {
    let (process, used, computer) = measured(view)?;
    Some(PageMemory::of(process, used, computer))
}

#[cfg(target_os = "macos")]
fn measured(view: &WebView) -> Option<(i32, u64, u64)> {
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
    Some((process, footprint(process)?, computer()?))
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

#[cfg(target_os = "macos")]
fn computer() -> Option<u64> {
    let mut bytes = 0_u64;
    let mut size = std::mem::size_of::<u64>();
    // SAFETY: `hw.memsize` is a 64-bit integer, and `size` says how much room it has.
    let answered = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut bytes).cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (answered == 0 && bytes > 0).then_some(bytes)
}

#[cfg(not(target_os = "macos"))]
fn measured(_: &WebView) -> Option<(i32, u64, u64)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_kept_out_of_sight_get_a_quarter_of_the_computer_up_to_four_gigabytes() {
        let room = |gigabytes: u64| PageMemory::of(1, 0, gigabytes << 30).room >> 30;
        assert_eq!([8, 16, 64].map(room), [2, 4, 4]);
    }

    #[test]
    fn the_window_reads_the_names_it_expects() {
        assert_eq!(
            serde_json::to_value(PageMemory::of(7, 5, 8)).unwrap(),
            serde_json::json!({"process": 7, "used": 5, "room": 2})
        );
    }
}
