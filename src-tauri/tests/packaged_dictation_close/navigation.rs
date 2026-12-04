use std::{ptr, rc::Rc};

use block2::DynBlock;
use objc2::{
    define_class, msg_send,
    rc::{Retained, Weak},
    runtime::{NSObject, NSObjectProtocol, ProtocolObject},
    sel, DefinedClass, MainThreadOnly,
};
use objc2_foundation::NSError;
use objc2_web_kit::{
    WKDownload, WKNavigation, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate,
    WKNavigationResponse, WKNavigationResponsePolicy, WKWebView,
};

#[derive(Clone, Copy, Debug)]
pub(super) enum NavigationEvent {
    Provisional {
        view: usize,
        navigation: Option<usize>,
    },
    Commit {
        view: usize,
        navigation: Option<usize>,
    },
    Failed {
        view: usize,
        navigation: Option<usize>,
    },
    Terminated {
        view: usize,
    },
}

type OriginalDelegate = ProtocolObject<dyn WKNavigationDelegate>;

struct NavigationDelegateState {
    original: Retained<OriginalDelegate>,
    observe: Rc<dyn Fn(NavigationEvent)>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "NessaPackagedDictationCloseNavigationDelegate"]
    #[thread_kind = MainThreadOnly]
    #[ivars = NavigationDelegateState]
    struct NavigationDelegate;

    unsafe impl NSObjectProtocol for NavigationDelegate {}

    unsafe impl WKNavigationDelegate for NavigationDelegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide_action(
            &self,
            view: &WKWebView,
            action: &WKNavigationAction,
            decision: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            let original = self.ivars().original.clone();
            unsafe {
                original
                    .webView_decidePolicyForNavigationAction_decisionHandler(view, action, decision)
            };
        }

        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn decide_response(
            &self,
            view: &WKWebView,
            response: &WKNavigationResponse,
            decision: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
        ) {
            let original = self.ivars().original.clone();
            unsafe {
                original.webView_decidePolicyForNavigationResponse_decisionHandler(
                    view, response, decision,
                )
            };
        }

        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        fn provisional(&self, view: &WKWebView, navigation: Option<&WKNavigation>) {
            self.notify(NavigationEvent::Provisional {
                view: ptr::from_ref(view) as usize,
                navigation: navigation.map(|value| ptr::from_ref(value) as usize),
            });
        }

        #[unsafe(method(webView:didCommitNavigation:))]
        fn commit(&self, view: &WKWebView, navigation: Option<&WKNavigation>) {
            let original = self.ivars().original.clone();
            self.notify(NavigationEvent::Commit {
                view: ptr::from_ref(view) as usize,
                navigation: navigation.map(|value| ptr::from_ref(value) as usize),
            });
            if let Some(navigation) = navigation {
                unsafe { original.webView_didCommitNavigation(view, Some(navigation)) };
            }
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn finish(&self, view: &WKWebView, navigation: Option<&WKNavigation>) {
            if let Some(navigation) = navigation {
                let original = self.ivars().original.clone();
                unsafe { original.webView_didFinishNavigation(view, Some(navigation)) };
            }
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn fail_provisional(
            &self,
            view: &WKWebView,
            navigation: Option<&WKNavigation>,
            _: &NSError,
        ) {
            self.fail(view, navigation);
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn fail_committed(&self, view: &WKWebView, navigation: Option<&WKNavigation>, _: &NSError) {
            self.fail(view, navigation);
        }

        #[unsafe(method(webView:didReceiveServerRedirectForProvisionalNavigation:))]
        fn redirect(&self, view: &WKWebView, navigation: Option<&WKNavigation>) {
            self.fail(view, navigation);
        }

        #[unsafe(method(webView:navigationAction:didBecomeDownload:))]
        fn download_action(
            &self,
            view: &WKWebView,
            action: &WKNavigationAction,
            download: &WKDownload,
        ) {
            let original = self.ivars().original.clone();
            unsafe { original.webView_navigationAction_didBecomeDownload(view, action, download) };
        }

        #[unsafe(method(webView:navigationResponse:didBecomeDownload:))]
        fn download_response(
            &self,
            view: &WKWebView,
            response: &WKNavigationResponse,
            download: &WKDownload,
        ) {
            let original = self.ivars().original.clone();
            unsafe {
                original.webView_navigationResponse_didBecomeDownload(view, response, download)
            };
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn terminate(&self, view: &WKWebView) {
            let original = self.ivars().original.clone();
            self.notify(NavigationEvent::Terminated {
                view: ptr::from_ref(view) as usize,
            });
            unsafe { original.webViewWebContentProcessDidTerminate(view) };
        }
    }
);

impl NavigationDelegate {
    fn notify(&self, event: NavigationEvent) {
        let observe = Rc::clone(&self.ivars().observe);
        observe(event);
    }

    fn fail(&self, view: &WKWebView, navigation: Option<&WKNavigation>) {
        self.notify(NavigationEvent::Failed {
            view: ptr::from_ref(view) as usize,
            navigation: navigation.map(|value| ptr::from_ref(value) as usize),
        });
    }
}

pub(super) struct NavigationObserver {
    view: Weak<WKWebView>,
    proxy: Retained<NavigationDelegate>,
}

impl NavigationObserver {
    pub(super) fn install(
        view: &WKWebView,
        observe: Rc<dyn Fn(NavigationEvent)>,
    ) -> Result<Self, &'static str> {
        let original = unsafe { view.navigationDelegate() }.ok_or("missing navigation delegate")?;
        let forwarded = [
            sel!(webView:decidePolicyForNavigationAction:decisionHandler:),
            sel!(webView:decidePolicyForNavigationResponse:decisionHandler:),
            sel!(webView:didCommitNavigation:),
            sel!(webView:didFinishNavigation:),
            sel!(webView:navigationAction:didBecomeDownload:),
            sel!(webView:navigationResponse:didBecomeDownload:),
            sel!(webViewWebContentProcessDidTerminate:),
        ];
        let not_forwarded = [
            sel!(webView:decidePolicyForNavigationAction:preferences:decisionHandler:),
            sel!(webView:didStartProvisionalNavigation:),
            sel!(webView:didFailProvisionalNavigation:withError:),
            sel!(webView:didFailNavigation:withError:),
            sel!(webView:didReceiveServerRedirectForProvisionalNavigation:),
        ];
        if !forwarded
            .into_iter()
            .all(|method| original.respondsToSelector(method))
            || not_forwarded
                .into_iter()
                .any(|method| original.respondsToSelector(method))
        {
            return Err("unexpected Wry navigation delegate callbacks");
        }
        let proxy = view
            .mtm()
            .alloc::<NavigationDelegate>()
            .set_ivars(NavigationDelegateState { original, observe });
        let proxy: Retained<NavigationDelegate> = unsafe { msg_send![super(proxy), init] };
        let observer = Self {
            view: Weak::new(view),
            proxy,
        };
        let delegate: &OriginalDelegate = ProtocolObject::from_ref(&*observer.proxy);
        unsafe { view.setNavigationDelegate(Some(delegate)) };
        if !unsafe { view.navigationDelegate() }
            .is_some_and(|installed| ptr::eq(&*installed, delegate))
        {
            return Err("navigation observer not installed");
        }
        Ok(observer)
    }

    pub(super) fn restore(self) -> Result<(), &'static str> {
        let view = self
            .view
            .load()
            .ok_or("fixture view disappeared before restoration")?;
        let proxy: &OriginalDelegate = ProtocolObject::from_ref(&*self.proxy);
        if !unsafe { view.navigationDelegate() }
            .is_some_and(|installed| ptr::eq(&*installed, proxy))
        {
            return Err("fixture proxy was displaced before restoration");
        }
        let original = &*self.proxy.ivars().original;
        unsafe { view.setNavigationDelegate(Some(original)) };
        if !unsafe { view.navigationDelegate() }.is_some_and(|current| ptr::eq(&*current, original))
        {
            return Err("Wry navigation delegate was not restored");
        }
        Ok(())
    }
}
