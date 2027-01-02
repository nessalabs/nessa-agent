use tauri::{
    plugin::{Builder, TauriPlugin},
    Emitter, Runtime, Url, Webview,
};

use crate::host::{LinkNotOpened, LINK_NOT_OPENED};
use crate::platform::{self, Host};

mod policy;
use policy::serving;
pub use policy::{decide, Navigation, Serving};

#[derive(Debug, PartialEq, Eq)]
pub enum Applied {
    Navigate,
    Handed,
    NotOpened(LinkNotOpened),
}

pub fn apply(host: &dyn Host, url: &Url, serving: Serving) -> Applied {
    match decide(url, serving) {
        Navigation::Allow => Applied::Navigate,
        Navigation::HandToBrowser => match host.open_externally(url.as_str()) {
            Ok(()) => Applied::Handed,
            Err(error) => Applied::NotOpened(LinkNotOpened::failed(url.as_str(), &error)),
        },
        Navigation::Refuse => Applied::NotOpened(LinkNotOpened::refused(url.as_str())),
    }
}

fn report<R: Runtime>(webview: &Webview<R>, notice: LinkNotOpened) {
    let scheme = notice.url.split(':').next().unwrap_or_default();
    crate::host_log::warn(format!(
        "{} (a link starting with {scheme:?})",
        notice.reason.as_sentence()
    ));
    if let Err(error) = webview.emit(LINK_NOT_OPENED, notice) {
        crate::host_log::warn(format!("could not tell the panel about that link: {error}"));
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("nessa-links")
        .on_navigation(
            |webview, url| match apply(platform::current(), url, serving()) {
                Applied::Navigate => true,
                Applied::Handed => false,
                Applied::NotOpened(notice) => {
                    report(webview, notice);
                    false
                }
            },
        )
        .build()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use tauri::{Url, WebviewWindow};

    use super::{apply, decide, Applied, Navigation, Serving};
    use crate::host::{LinkNotOpened, NotOpened, PanelSize};
    use crate::platform::Host;

    fn decision(url: &str) -> Navigation {
        packaged(url)
    }

    fn packaged(url: &str) -> Navigation {
        decide(&parse(url), Serving::Packaged)
    }

    fn in_dev(url: &str) -> Navigation {
        decide(&parse(url), Serving::DevServer)
    }

    fn parse(url: &str) -> Url {
        Url::parse(url).expect("a URL the webview could navigate to")
    }

    #[derive(Default)]
    struct Opened {
        urls: Mutex<Vec<String>>,
        refuse: Option<String>,
    }

    impl Opened {
        fn refusing(reason: &str) -> Self {
            Self {
                refuse: Some(reason.into()),
                ..Self::default()
            }
        }

        fn urls(&self) -> Vec<String> {
            self.urls
                .lock()
                .expect("no test panicked holding it")
                .clone()
        }
    }

    impl Host for Opened {
        fn panel_size(&self, _window: &WebviewWindow) -> Result<PanelSize, String> {
            unreachable!("a link decision never measures the panel")
        }

        fn fit_viewport(&self, _window: &WebviewWindow) -> Result<(), String> {
            unreachable!("a link decision never fits the viewport")
        }

        fn watch_viewport(&self, _window: &WebviewWindow) -> Result<(), String> {
            unreachable!("a link decision never watches the viewport")
        }

        fn open_externally(&self, url: &str) -> Result<(), String> {
            self.urls
                .lock()
                .expect("no test panicked holding it")
                .push(url.into());
            match &self.refuse {
                Some(reason) => Err(reason.clone()),
                None => Ok(()),
            }
        }
    }

    fn applied(host: &Opened, url: &str) -> Applied {
        apply(host, &parse(url), Serving::Packaged)
    }

    #[test]
    fn the_app_s_own_pages_are_kept_in_the_window() {
        for url in [
            "tauri://localhost/index.html",
            "tauri://localhost/index.html?surface=setup",
            "http://tauri.localhost/index.html",
            "http://tauri.localhost/index.html?surface=setup",
        ] {
            assert_eq!(decision(url), Navigation::Allow, "{url}");
        }
    }

    #[test]
    fn the_dev_server_is_the_app_only_in_a_dev_build() {
        for url in [
            "http://localhost:1420/index.html",
            "http://127.0.0.1:1420/",
            "http://[::1]:1420/",
        ] {
            assert_eq!(in_dev(url), Navigation::Allow, "{url}");
            assert_eq!(packaged(url), Navigation::HandToBrowser, "{url}");
        }
    }

    #[test]
    fn the_rest_of_loopback_is_not_this_app_even_in_dev() {
        for url in [
            "http://127.0.0.1:7420/session",
            "http://localhost:7420/health",
            "http://localhost:8888/",
            "http://localhost:22/",
            "http://127.1/",
            "http://0x7f000001/",
        ] {
            assert_eq!(in_dev(url), Navigation::HandToBrowser, "{url}");
            assert_eq!(packaged(url), Navigation::HandToBrowser, "{url}");
        }
    }

    #[test]
    fn only_the_protocol_host_itself_is_the_app_under_localhost() {
        for url in [
            "http://evil.localhost:7420/anything",
            "http://evil.localhost/",
            "http://.localhost/",
            "http://ipc.localhost/",
            "http://asset.localhost/Users/someone/Pictures/shot.png",
            "http://tauri.localhost:7420/",
            "https://tauri.localhost/",
        ] {
            assert_eq!(in_dev(url), Navigation::HandToBrowser, "{url}");
        }
    }

    #[test]
    fn the_web_is_handed_to_the_browser_rather_than_shown_in_the_bar() {
        for url in [
            "https://anthropic.com/",
            "http://example.com/page?q=1#x",
            "mailto:someone@example.com",
            "mailto:someone@example.com?subject=Nessa",
        ] {
            assert_eq!(decision(url), Navigation::HandToBrowser, "{url}");
        }
    }

    #[test]
    fn nothing_else_is_opened_at_all() {
        for url in [
            "file:///etc/passwd",
            "file:///Applications/Calculator.app",
            "data:text/html,<script>fetch('http://evil')</script>",
            "javascript:fetch('http://evil')",
            "vscode://file/Users/someone/.ssh/id_rsa",
            "smb://192.168.1.1/share",
            "ftp://example.com/",
            "ssh://tauri.localhost/",
            "asset://localhost/icon.png",
            "ipc://localhost/",
        ] {
            assert_eq!(decision(url), Navigation::Refuse, "{url}");
        }
    }

    #[test]
    fn a_dev_build_may_show_why_its_page_did_not_load() {
        for url in [
            "nessa-status://localhost/load-failure",
            "nessa-status://localhost/load-failure?page=http%3A%2F%2Flocalhost%3A1420%2F",
        ] {
            assert_eq!(in_dev(url), Navigation::Allow, "{url}");
            assert_eq!(packaged(url), Navigation::Refuse, "{url}");
        }
        assert_eq!(
            in_dev("http://nessa-status.localhost/load-failure"),
            Navigation::Allow
        );
        assert_eq!(
            packaged("http://nessa-status.localhost/load-failure"),
            Navigation::HandToBrowser
        );
        for url in [
            "nessa-status://localhost/other",
            "nessa-status://localhost:9/load-failure",
            "nessa-status://evil/load-failure",
        ] {
            assert_eq!(in_dev(url), Navigation::Refuse, "{url}");
        }
    }

    #[test]
    fn an_app_s_sandbox_frame_loads() {
        for url in [
            "nessa-sandbox://localhost/proxy.html",
            "http://nessa-sandbox.localhost/proxy.html",
            "about:srcdoc",
        ] {
            assert_eq!(decision(url), Navigation::Allow, "{url}");
        }
        for url in [
            "nessa-sandbox://localhost:8080/proxy.html",
            "nessa-sandbox://evil/proxy.html",
            "about:blank",
            "nessa-status://localhost/load-failure",
        ] {
            assert_eq!(decision(url), Navigation::Refuse, "{url}");
        }
        for url in [
            "http://nessa-sandbox.localhost:7420/",
            "http://nessa-sandbox.localhost.evil.com/",
        ] {
            assert_eq!(decision(url), Navigation::HandToBrowser, "{url}");
        }
    }

    #[test]
    fn a_lookalike_host_is_not_this_app() {
        for url in [
            "http://evil-localhost/",
            "https://localhost.evil.com/",
            "http://tauri.localhost.evil.com/",
            "http://127.0.0.1.evil.com/",
            "https://notlocalhost/",
            "http://127.0.0.10/",
        ] {
            assert_eq!(decision(url), Navigation::HandToBrowser, "{url}");
        }
    }

    #[test]
    fn a_web_link_reaches_the_opener_byte_for_byte() {
        let host = Opened::default();
        assert_eq!(
            applied(&host, "https://anthropic.com/a%20b?q=1#x"),
            Applied::Handed
        );
        assert_eq!(host.urls(), ["https://anthropic.com/a%20b?q=1#x"]);
    }

    #[test]
    fn a_refused_link_never_reaches_the_opener() {
        let host = Opened::default();
        for url in [
            "file:///etc/passwd",
            "javascript:fetch('http://evil')",
            "vscode://x",
        ] {
            assert_eq!(
                applied(&host, url),
                Applied::NotOpened(LinkNotOpened::refused(url)),
                "{url}"
            );
        }
        assert_eq!(host.urls(), Vec::<String>::new());
    }

    #[test]
    fn our_own_page_is_navigated_to_and_opens_nothing() {
        let host = Opened::default();
        assert_eq!(
            applied(&host, "tauri://localhost/index.html"),
            Applied::Navigate
        );
        assert_eq!(host.urls(), Vec::<String>::new());
    }

    #[test]
    fn an_opener_that_fails_is_reported_rather_than_swallowed() {
        let host = Opened::refusing("no xdg-open on PATH");
        let applied = applied(&host, "https://anthropic.com/");
        assert_eq!(host.urls(), ["https://anthropic.com/"]);
        match applied {
            Applied::NotOpened(notice) => {
                assert_eq!(notice.reason, NotOpened::OpenerFailed);
                assert_eq!(notice.url, "https://anthropic.com/");
                assert_eq!(notice.detail.as_deref(), Some("no xdg-open on PATH"));
            }
            other => panic!("a failed opener should be reported, got {other:?}"),
        }
    }
}
