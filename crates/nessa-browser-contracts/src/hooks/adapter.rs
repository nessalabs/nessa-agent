//! The hook trait and the stock implementation that answers `Unsupported`.

use super::{
    AuthChallenge, AuthDecision, FrameDecision, FrameNavigation, IsolatedEval, IsolatedWorld,
    WindowCloseDecision,
};
use crate::identity::TabId;

/// The four native hooks a later wry build can deliver.
///
/// Defaults return [`WindowCloseDecision::Unsupported`], [`AuthDecision::Unsupported`],
/// [`FrameDecision::Unsupported`], and [`IsolatedEval::Unsupported`].
pub trait WryHooks: Send {
    /// A pop-up asked to close. The default does not close it.
    fn on_window_close(&mut self, tab: &TabId) -> WindowCloseDecision {
        let _ = tab;
        WindowCloseDecision::Unsupported
    }

    /// The platform raised a client-certificate or server-trust challenge.
    /// The default does not choose a certificate or trust the server.
    fn on_auth_challenge(&mut self, challenge: &AuthChallenge) -> AuthDecision {
        let _ = challenge;
        AuthDecision::Unsupported
    }

    /// A frame, including a Windows iframe, is about to navigate.
    /// The default does not allow or cancel.
    fn on_frame_navigation(&mut self, navigation: &FrameNavigation) -> FrameDecision {
        let _ = navigation;
        FrameDecision::Unsupported
    }

    /// Evaluate `script` in `world`. The default does not run it.
    fn eval_in_isolated_world(&mut self, world: &IsolatedWorld, script: &str) -> IsolatedEval {
        let _ = (world, script);
        IsolatedEval::Unsupported
    }
}

/// Hooks for stock wry 0.55: every method stays on the trait default.
#[derive(Clone, Copy, Debug, Default)]
pub struct StockWryHooks;

impl WryHooks for StockWryHooks {}
