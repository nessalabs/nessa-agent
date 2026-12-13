# Linked devices settings

## User intent

Settings › Connections › Linked devices reflects linking off, Pair turning
linking on across a gateway restart and then opening a code, web tunnel toggling and named-mode routing,
refused sign-ins naming `auth recover-owner`, pairing code modal presentation
with a single signal orb (no QR orb), Escape/Show/Cancel lifecycle, and
confirmed device revocation without exposing raw wire error codes.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Credentials state](../../../docs/state/services/credentials/README.md)

## Requirements

- **LINKED-001**: Settings › Connections › Linked devices handles off, Pair turning linking on across a restart, the linking switch under More options, web tunnel, refused sign-in, pairing modal lifecycle, and confirmed revocation without exposing raw wire codes.
  Required scenarios: linked-devices-pair-turns-linking-on-tunnel-refused-and-revoke

## Plan

- [x] `spec-test` Eval story driving the real desktop Settings › Connections › Linked devices tab against a scripted `/browser/session` WebSocket.

## Verification

- `verification/eval/desktop/stories/linked-devices.ts`
