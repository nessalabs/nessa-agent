use super::{
    AuthChallenge, AuthChallengeKind, AuthDecision, CertificateName, EvalBody, FrameDecision,
    FrameNavigation, IsolatedEval, IsolatedWorld, ScriptedWryHooks, StockWryHooks,
    WindowCloseDecision, WryHooks,
};
use crate::identity::TabId;
use crate::page::{ConcreteHost, PageUrl};

fn tab() -> TabId {
    TabId::from_number(1)
}

fn challenge() -> AuthChallenge {
    AuthChallenge::new(
        AuthChallengeKind::ClientCertificate,
        ConcreteHost::new("example.com", 443).expect("host"),
    )
}

fn navigation() -> FrameNavigation {
    FrameNavigation::new(
        tab(),
        PageUrl::parse("https://example.com/frame").expect("page"),
        true,
    )
}

fn world() -> IsolatedWorld {
    IsolatedWorld::parse("nessa").expect("world")
}

struct OnlyClose;

impl WryHooks for OnlyClose {
    fn on_window_close(&mut self, _tab: &TabId) -> WindowCloseDecision {
        WindowCloseDecision::Close
    }
}

#[test]
fn spec_bcon_001_stock_hooks_are_unsupported() {
    let mut hooks = StockWryHooks;
    let as_trait: &mut dyn WryHooks = &mut hooks;
    assert_eq!(
        as_trait.on_window_close(&tab()),
        WindowCloseDecision::Unsupported
    );
    assert_eq!(
        as_trait.on_auth_challenge(&challenge()),
        AuthDecision::Unsupported
    );
    assert_eq!(
        as_trait.on_frame_navigation(&navigation()),
        FrameDecision::Unsupported
    );
    assert_eq!(
        as_trait.eval_in_isolated_world(&world(), "1+1"),
        IsolatedEval::Unsupported
    );
    assert_ne!(as_trait.on_window_close(&tab()), WindowCloseDecision::Close);
    assert_ne!(
        as_trait.on_frame_navigation(&navigation()),
        FrameDecision::Allow
    );
    assert_ne!(
        as_trait.on_frame_navigation(&navigation()),
        FrameDecision::Cancel
    );
}

#[test]
fn spec_bcon_001_unset_hooks_stay_unsupported() {
    let mut hooks = OnlyClose;
    assert_eq!(hooks.on_window_close(&tab()), WindowCloseDecision::Close);
    assert_eq!(
        hooks.on_auth_challenge(&challenge()),
        AuthDecision::Unsupported
    );
    assert_eq!(
        hooks.on_frame_navigation(&navigation()),
        FrameDecision::Unsupported
    );
    assert_eq!(
        hooks.eval_in_isolated_world(&world(), "1+1"),
        IsolatedEval::Unsupported
    );

    let mut scripted = ScriptedWryHooks::new();
    scripted.set_close(WindowCloseDecision::Close);
    scripted.set_auth(AuthDecision::TrustServer);
    scripted.set_frame(FrameDecision::Cancel);
    scripted.set_eval(IsolatedEval::Text(
        EvalBody::parse("programmed").expect("body"),
    ));
    assert_eq!(scripted.on_window_close(&tab()), WindowCloseDecision::Close);
    assert_eq!(
        scripted.on_auth_challenge(&challenge()),
        AuthDecision::TrustServer
    );
    assert_eq!(
        scripted.on_frame_navigation(&navigation()),
        FrameDecision::Cancel
    );
    assert_eq!(
        scripted.eval_in_isolated_world(&world(), "1+1"),
        IsolatedEval::Text(EvalBody::parse("programmed").expect("body"))
    );
    assert_eq!(scripted.last_script(), "1+1");
    assert_eq!(scripted.closes(), 1);
    assert_eq!(scripted.evals(), 1);
    assert!(CertificateName::parse("").is_err());
    assert!(IsolatedWorld::parse("").is_err());
}
