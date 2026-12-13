use std::cell::RefCell;
use std::rc::Rc;

use nessa_browser_policy::{blocked_page_url, EnforcementGate, Surface};
use wry::WebViewBuilder;

pub(super) fn gate() -> Rc<RefCell<EnforcementGate>> {
    Rc::new(RefCell::new(EnforcementGate::open()))
}

pub(super) fn navigation_rules<'a>(
    builder: WebViewBuilder<'a>,
    gate: &Rc<RefCell<EnforcementGate>>,
    notify: impl Fn(&'static str) + 'static,
    on_close: impl Fn() + 'static,
) -> WebViewBuilder<'a> {
    let notify = Rc::new(notify);
    let navigate = Rc::clone(gate);
    let frame = Rc::clone(gate);
    let download = Rc::clone(gate);
    let notify_navigate = Rc::clone(&notify);
    let notify_download = notify;
    builder
        .with_navigation_handler(move |target| {
            admit(
                &navigate,
                Surface::Navigate,
                &target,
                notify_navigate.as_ref(),
            )
        })
        .with_frame_navigation_handler(move |target| {
            admit(&frame, Surface::Frame, &target, &silent)
        })
        .with_on_window_close_handler(on_close)
        .with_download_started_handler(move |url, destination| {
            if !admit(&download, Surface::Download, &url, notify_download.as_ref()) {
                return false;
            }
            super::decide_started(url, destination)
        })
}

pub(super) fn show_blocked(view: &super::Browser) -> Result<(), String> {
    view.load_url(blocked_page_url())
        .map_err(|error| error.to_string())
}

pub(super) fn reload(gate: &RefCell<EnforcementGate>, root: &std::path::Path) {
    let read = std::fs::read_to_string(root.join("browser-policy.json"));
    if let Err(fault) = nessa_browser_policy::apply_file(&mut gate.borrow_mut(), read) {
        tracing::warn!(?fault, "browser policy was not published");
    }
}

pub(super) fn download_allowed(
    gate: &Rc<RefCell<EnforcementGate>>,
    url: &str,
    notify: &dyn Fn(&'static str),
) -> bool {
    admit(gate, Surface::Download, url, notify)
}

fn silent(_: &'static str) {}

fn admit(
    gate: &Rc<RefCell<EnforcementGate>>,
    surface: Surface,
    url: &str,
    notify: &dyn Fn(&'static str),
) -> bool {
    let decision = gate.borrow_mut().navigation_allowed(surface, url);
    if decision.allowed() {
        return true;
    }
    if surface != Surface::Frame && !decision.message().is_empty() {
        notify(decision.message());
    }
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn fork_hooks_are_installed() {
        let source = include_str!("enforce.rs");
        assert!(source.contains("with_navigation_handler"));
        assert!(source.contains("with_frame_navigation_handler"));
        assert!(source.contains("with_on_window_close_handler"));
        assert!(source.contains("with_download_started_handler"));
    }
}
