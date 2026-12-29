# Onboarding setup window flow

## User intent

Opening the setup surface (`/index.html?surface=setup`) renders `.nessa-setup-window`
without opening any vault unlock dialog, displays the welcome step with no Back
button, advances to the agent picker listing Claude and Codex (never OpenCode)
with a working Back button, and closes cleanly while notifying the host with
`completed: false`.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Desktop verification](../../../docs/state/feature-verification.md)

## Requirements

- **ONBOARD-001**: The onboarding setup window mounts without a vault dialog, navigates forward and back between welcome and the Claude/Codex agent picker, and notifies the host with `completed: false` on Close.
  Required scenarios: onboarding-setup-welcome-picker-back-and-close
- **ONBOARD-002**: The agents are offered, and can be chosen, while Nessa is still starting, from the list built into the app and with no progress shown. The first answer that rules an early choice out, or the first failure to get one, returns to the picker, which says what that agent needs or that Nessa could not be reached.
  Required scenarios: agents-offered-while-starting
- **ONBOARD-003**: When the gateway cannot start, setup says "Nessa can’t start" with Try again and art on the right, and no icon or technical reason. Try again asks the host once, and the agents are offered again as soon as the host reports starting.
  Required scenarios: cannot-start-shows-art-and-try-again
- **ONBOARD-004**: A registration that fails is published as failed at once. Its runtime copy is neither planned nor started, and its label lock is free for the next try.
  Required scenarios: failed-registration-skips-the-copy
- **ONBOARD-005**: The opening light and its sound start when the setup window is on screen, not before.
  Required scenarios: opening-waits-for-the-window
- **ONBOARD-006**: A regular file named `.DS_Store`, which Finder writes into a folder it opens, is not part of the bundled runtime's fingerprint, and its permissions do not make a published copy unusable. A link or a folder of that name still is. The packaging script, the gateway and both hosts agree.
  Required scenarios: packaging-ignores-finder-files, gateway-ignores-finder-files, host-ignores-finder-files, published-copy-stays-usable
- **ONBOARD-007**: When a new build replaces a running gateway on macOS, the new service is started only once launchd no longer lists the old one. If launchd still lists it after 40 seconds, the start fails and says so, and the new service is not started over it.
  Check: `cargo test -p nessa-app -- the_new_service_starts_only_after_launchd_dropped_the_old_one a_label_launchd_never_drops_fails_the_unload an_unload_is_judged_by_the_label_and_not_by_the_command` on macOS.

## Plan

- [x] `spec-test` Eval story opening `/index.html?surface=setup` with the desktop host shim and verifying welcome, no vault prompt, picker navigation, Back, Close handoff, and zero errors.
- [x] The agent list starts from `protocol/defaults/agents-described.json`, and the
  gateway's own answer replaces it.
- [x] `publish_runtime_behind_ready` plans and runs the copy only behind a gateway
  that registered.
- [x] `platform/macos/overlay.rs` raises the setup window above other apps until it
  has been focused once, then returns it to the normal level.

## Verification

- `verification/eval/desktop/stories/onboarding-setup-window.ts`
- `verification/eval/desktop/stories/onboarding-agents-while-starting.ts`
- `verification/eval/desktop/stories/onboarding-cannot-start.ts`
- `docs/state/tla/services/host/startup/OnboardingChoice.tla` and `GatewayDeferredStage.tla`
- By hand on a Mac: the first window comes to the front over another app, and its
  opening light is seen from the start. No test reaches the window level.
