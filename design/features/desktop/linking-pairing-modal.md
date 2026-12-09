# Native linking phone pairing approval modal

## User intent

When native linking is enabled, Pair a device opens a pairing modal inside
Settings with a single signal orb (no QR orb), preserves the open code across
Escape and Show code, transitions to showing the claimed device's key
fingerprint and an enabled Approve control once a phone claims the code, and
lists the approved device after approval.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Credentials state](../../../docs/state/services/credentials/README.md)

## Requirements

- **LINKING-001**: The Linked devices pairing modal renders inside Settings with one signal orb, preserves the code across Escape/Show, displays the claimed device fingerprint and Approve button, and adds the approved device to the credentials list.
  Required scenarios: linking-pairing-modal-claim-and-approve

## Plan

- [x] `spec-test` Eval story driving the Settings › Connections › Linked devices pairing modal through code creation, Escape/Show, phone claim fingerprint display, and Approve.

## Verification

- `verification/eval/desktop/stories/linking-pairing-modal.ts`
