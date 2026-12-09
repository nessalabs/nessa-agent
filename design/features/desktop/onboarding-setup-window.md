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

## Plan

- [x] `spec-test` Eval story opening `/index.html?surface=setup` with the desktop host shim and verifying welcome, no vault prompt, picker navigation, Back, Close handoff, and zero errors.

## Verification

- `verification/eval/desktop/stories/onboarding-setup-window.ts`
