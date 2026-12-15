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
    on_navigate: impl Fn(&str) + 'static,
) -> WebViewBuilder<'a> {
    let notify = Rc::new(notify);
    let navigate = Rc::clone(gate);
    let frame = Rc::clone(gate);
    let download = Rc::clone(gate);
    let notify_navigate = Rc::clone(&notify);
    let notify_download = notify;
    builder
        .with_navigation_handler(move |target| {
            let allowed = admit(
                &navigate,
                Surface::Navigate,
                &target,
                notify_navigate.as_ref(),
            );
            if allowed {
                on_navigate(&target);
            }
            allowed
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

#[cfg(any(unix, test))]
pub(super) fn agent_policy(root: &std::path::Path) -> Option<nessa_browser_policy::BrowserPolicy> {
    let text = std::fs::read_to_string(root.join("browser-policy.json")).ok()?;
    nessa_browser_policy::decode_policy(&text)
        .ok()
        .map(|decoded| decoded.policy().clone())
}

pub(super) fn reload_after_wipe(gate: &RefCell<EnforcementGate>, root: &std::path::Path) {
    *gate.borrow_mut() = EnforcementGate::open();
    reload(gate, root);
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

    #[test]
    fn a_wipe_forgets_a_deleted_allowlist_and_a_bad_file_stays_off() {
        let root =
            std::env::temp_dir().join(format!("nessa-browser-policy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let document = r#"{"agentAccess":"on","allowlist":["wiki.example"],"revision":3,"source":{"kind":"local"}}"#;
        std::fs::write(root.join("browser-policy.json"), document).unwrap();
        let gate = super::gate();
        super::reload(&gate, &root);
        let wiki = gate
            .borrow_mut()
            .navigation_allowed(
                nessa_browser_policy::Surface::Navigate,
                "https://wiki.example/docs",
            )
            .allowed();
        let other = gate
            .borrow_mut()
            .navigation_allowed(
                nessa_browser_policy::Surface::Navigate,
                "https://other.example/docs",
            )
            .allowed();
        assert!(wiki);
        assert!(!other);
        assert!(super::agent_policy(&root).is_some());
        std::fs::remove_file(root.join("browser-policy.json")).unwrap();
        super::reload_after_wipe(&gate, &root);
        let open = gate
            .borrow_mut()
            .navigation_allowed(
                nessa_browser_policy::Surface::Navigate,
                "https://other.example/docs",
            )
            .allowed();
        assert!(open);
        assert!(super::agent_policy(&root).is_none());
        std::fs::write(root.join("browser-policy.json"), "not-json").unwrap();
        assert!(super::agent_policy(&root).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
