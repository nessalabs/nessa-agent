use std::{cell::Cell, rc::Rc};

#[derive(Default)]
pub(super) struct ContentProcess(Rc<Cell<bool>>);

impl ContentProcess {
    fn termination_handler(&self) -> impl Fn() + 'static {
        let terminated = Rc::clone(&self.0);
        move || terminated.set(true)
    }

    pub(super) fn check(&self) -> Result<(), String> {
        if self.0.get() {
            Err("The browser's page process stopped".into())
        } else {
            Ok(())
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn observe<'a>(&self, builder: wry::WebViewBuilder<'a>) -> wry::WebViewBuilder<'a> {
        use wry::WebViewBuilderExtDarwin;
        builder.with_on_web_content_process_terminate_handler(self.termination_handler())
    }

    #[cfg(target_os = "linux")]
    pub(super) fn observe(&self, view: &wry::WebView) -> Result<(), String> {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        let mark_terminated = self.termination_handler();
        view.webview()
            .connect_web_process_terminated(move |_, _| mark_terminated());
        Ok(())
    }

    #[cfg(windows)]
    pub(super) fn observe(&self, view: &wry::WebView) -> Result<(), String> {
        use webview2_com::{
            Microsoft::Web::WebView2::Win32::{
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
            },
            ProcessFailedEventHandler,
        };
        use wry::WebViewExtWindows;
        let mark_terminated = self.termination_handler();
        let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut kind = Default::default();
                unsafe { args.ProcessFailedKind(&mut kind)? };
                if matches!(
                    kind,
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                        | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                ) {
                    mark_terminated();
                }
            }
            Ok(())
        }));
        let mut token = 0;
        unsafe { view.webview().add_ProcessFailed(&handler, &mut token) }
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::ContentProcess;

    #[test]
    fn a_late_renderer_exit_cannot_fail_a_replacement_or_sibling() {
        let original = ContentProcess::default();
        let sibling = ContentProcess::default();
        let old_notice = original.termination_handler();
        original.termination_handler()();
        assert!(original.check().is_err());
        drop(original);
        let replacement = ContentProcess::default();
        old_notice();
        assert!(replacement.check().is_ok());
        assert!(sibling.check().is_ok());
    }
}
