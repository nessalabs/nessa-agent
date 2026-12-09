# Cloud Box gateways settings

## User intent

Settings › Connections › Gateways lists no Cloud Box rows before a Cloud Box
is created and does not offer a "Create Cloud Box" button on the Gateways page
itself; completing a conversation turn in the desktop workspace leaves the
Gateways tab clean and error-free.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Host service state](../../../docs/state/services/host/README.md)

## Requirements

- **CLOUDBOX-001**: Settings › Connections › Gateways renders zero `[data-cloud-box]` rows before a Cloud Box is created, offers no "Create Cloud Box" button, and stays clean and error-free after completing a conversation turn.
  Required scenarios: cloudbox-gateways-clean-before-creation

## Plan

- [x] `spec-test` Eval story verifying Settings › Connections › Gateways initial state without Cloud Box rows or creation button before and after a completed conversation turn.

## Verification

- `verification/eval/desktop/stories/cloudbox-gateways.ts`
