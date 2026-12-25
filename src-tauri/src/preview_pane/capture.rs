use std::cell::RefCell;
use std::rc::Rc;

use nessa_browser_contracts::everyday::{PermissionAnswer, SiteOrigin, SitePrompt};
use wry::{MediaCaptureKind, MediaCaptureRequest, WebViewBuilder};

use super::everyday::EverydayStores;

pub(super) fn rules<'a>(
    builder: WebViewBuilder<'a>,
    stores: &Rc<RefCell<EverydayStores>>,
    private: bool,
) -> WebViewBuilder<'a> {
    let stores = Rc::clone(stores);
    builder.with_media_capture_handler(move |request| {
        stores.try_borrow().is_ok_and(|stores| {
            may_record(&request, |origin, prompt| {
                stores.remembered(origin, prompt, private)
            })
        })
    })
}

fn may_record(
    request: &MediaCaptureRequest,
    answer: impl Fn(&SiteOrigin, SitePrompt) -> Option<PermissionAnswer>,
) -> bool {
    let Ok(origin) = SiteOrigin::parse(&request.origin) else {
        return false;
    };
    let wanted: &[SitePrompt] = match request.kind {
        MediaCaptureKind::Microphone => &[SitePrompt::Microphone],
        MediaCaptureKind::Camera => &[SitePrompt::Camera],
        MediaCaptureKind::CameraAndMicrophone => &[SitePrompt::Camera, SitePrompt::Microphone],
    };
    wanted
        .iter()
        .all(|prompt| answer(&origin, *prompt) == Some(PermissionAnswer::Allow))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "https://meet.example";

    fn asks(origin: &str, kind: MediaCaptureKind) -> MediaCaptureRequest {
        MediaCaptureRequest {
            origin: origin.to_owned(),
            is_main_frame: true,
            kind,
        }
    }

    fn answered(stores: &mut EverydayStores, prompt: SitePrompt, answer: &str, private: bool) {
        let origin = SiteOrigin::parse(SITE).expect("origin");
        stores.decide("tab", "1".into(), origin, prompt, private);
        assert!(stores.resolve("tab", "1", answer, Some(SITE)).is_some());
    }

    fn records(
        stores: &EverydayStores,
        origin: &str,
        kind: MediaCaptureKind,
        private: bool,
    ) -> bool {
        may_record(&asks(origin, kind), |origin, prompt| {
            stores.remembered(origin, prompt, private)
        })
    }

    #[test]
    fn spec_browser_040_a_site_records_only_what_the_person_allowed_it() {
        use MediaCaptureKind::{Camera, CameraAndMicrophone, Microphone};
        let mut stores = EverydayStores::new();
        assert!(!records(&stores, SITE, Microphone, false));
        answered(&mut stores, SitePrompt::Microphone, "allow", false);
        assert!(records(&stores, SITE, Microphone, false));
        assert!(!records(&stores, SITE, Camera, false));
        assert!(!records(&stores, SITE, CameraAndMicrophone, false));
        answered(&mut stores, SitePrompt::Camera, "allow", false);
        assert!(records(&stores, SITE, CameraAndMicrophone, false));
        assert!(!records(&stores, SITE, Microphone, true));
        stores.reset(SITE, false);
        assert!(!records(&stores, SITE, Microphone, false));
        answered(&mut stores, SitePrompt::Microphone, "deny", false);
        assert!(!records(&stores, SITE, Microphone, false));
    }

    #[test]
    fn spec_browser_040_a_frame_answers_for_its_own_site() {
        use MediaCaptureKind::Microphone;
        let mut stores = EverydayStores::new();
        answered(&mut stores, SitePrompt::Microphone, "allow", false);
        for origin in [
            "https://ads.example",
            "http://meet.example",
            "https://meet.example:8443",
            "https://sub.meet.example",
            "null",
            "",
        ] {
            assert!(!records(&stores, origin, Microphone, false), "{origin}");
        }
        let frame = MediaCaptureRequest {
            is_main_frame: false,
            ..asks(SITE, Microphone)
        };
        assert!(may_record(&frame, |origin, prompt| {
            stores.remembered(origin, prompt, false)
        }));
    }

    #[test]
    fn spec_browser_040_tabs_and_popups_are_built_with_the_rule() {
        let popup = include_str!("popup.rs");
        assert!(popup.contains("super::capture::rules(builder, &self.stores, self.private)"));
        assert!(popup.contains("popups.secure(builder)"));
        assert!(include_str!("../preview_pane.rs").contains("rules.popups.secure_page(builder"));
    }
}
