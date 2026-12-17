# Gateway pairing add-device flow

## User intent

Places › Devices › Add device offers the four device tiles (`gateway`,
`organization`, `phone`, `cloud`), and choosing Gateway opens the add-gateway
pairing page where the same-person choice checkbox toggles cleanly and Back
returns without errors.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Credentials state](../../../docs/state/services/credentials/README.md)

## Requirements

- **GWPAIR-001**: Places › Devices › Add device offers `gateway`, `organization`, `phone`, and `cloud`, and the Gateway pairing flow renders its same-person option and navigates cleanly. An invitation's create, cancel, same-person sign-in and resume after a reload leave no browser error in Chromium or WebKit.
  Required scenarios: devices-add-gateway-tiles-and-choice, gateway-pairing-invitation-lifecycle-and-resume, gateway-pairing-invitation-lifecycle-and-resume-webkit

## Plan

- [x] `spec-test` Eval story verifying the Devices Add device tiles and Gateway pairing page controls in the real desktop window.

## Verification

- `verification/eval/desktop/stories/gateway-pairing-flow.ts`
- `verification/eval/desktop/stories/gateway-pairing-invitation.ts` and `gateway-pairing-invitation-webkit.ts`, one flow in `verification/eval/desktop/gateway-pairing.ts` run in each engine.
