//! A hook double that returns the decision a test programmed.
//!
//! It records that each hook was called. It does not close a window, trust a
//! certificate, or evaluate script.

use super::{
    AuthChallenge, AuthDecision, FrameDecision, FrameNavigation, IsolatedEval, IsolatedWorld,
    WindowCloseDecision, WryHooks,
};
use crate::identity::TabId;

/// In-memory hooks. Unset decisions stay [`Unsupported`](WindowCloseDecision::Unsupported).
#[derive(Clone, Debug, Default)]
pub struct ScriptedWryHooks {
    close: WindowCloseDecision,
    auth: Option<AuthDecision>,
    frame: FrameDecision,
    eval: Option<IsolatedEval>,
    closes: u32,
    auths: u32,
    frames: u32,
    evals: u32,
    last_script: String,
}

impl ScriptedWryHooks {
    /// Hooks that still answer `Unsupported`.
    pub fn new() -> Self {
        Self {
            close: WindowCloseDecision::Unsupported,
            frame: FrameDecision::Unsupported,
            ..Self::default()
        }
    }

    /// The close decision returned from now on.
    pub fn set_close(&mut self, decision: WindowCloseDecision) {
        self.close = decision;
    }

    /// The auth decision returned from now on.
    pub fn set_auth(&mut self, decision: AuthDecision) {
        self.auth = Some(decision);
    }

    /// The frame decision returned from now on.
    pub fn set_frame(&mut self, decision: FrameDecision) {
        self.frame = decision;
    }

    /// The evaluation result returned from now on.
    ///
    /// The script text is stored and not executed.
    pub fn set_eval(&mut self, result: IsolatedEval) {
        self.eval = Some(result);
    }

    /// How many times the close hook was called.
    pub fn closes(&self) -> u32 {
        self.closes
    }

    /// How many times the auth hook was called.
    pub fn auths(&self) -> u32 {
        self.auths
    }

    /// How many times the frame hook was called.
    pub fn frames(&self) -> u32 {
        self.frames
    }

    /// How many times the eval hook was called.
    pub fn evals(&self) -> u32 {
        self.evals
    }

    /// The last script string passed to the eval hook.
    pub fn last_script(&self) -> &str {
        &self.last_script
    }
}

impl WryHooks for ScriptedWryHooks {
    fn on_window_close(&mut self, tab: &TabId) -> WindowCloseDecision {
        let _ = tab;
        self.closes += 1;
        self.close
    }

    fn on_auth_challenge(&mut self, challenge: &AuthChallenge) -> AuthDecision {
        let _ = challenge;
        self.auths += 1;
        self.auth.clone().unwrap_or(AuthDecision::Unsupported)
    }

    fn on_frame_navigation(&mut self, navigation: &FrameNavigation) -> FrameDecision {
        let _ = navigation;
        self.frames += 1;
        self.frame
    }

    fn eval_in_isolated_world(&mut self, world: &IsolatedWorld, script: &str) -> IsolatedEval {
        let _ = world;
        self.evals += 1;
        self.last_script = script.to_string();
        self.eval.clone().unwrap_or(IsolatedEval::Unsupported)
    }
}
