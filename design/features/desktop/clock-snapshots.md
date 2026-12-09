# Clock snapshot stability and tick publication

## User intent

The desktop `ClockProvider` and `useNow` hook register interval timers on
mount, keep snapshots stable with zero published ticks before an interval
boundary elapses, publish ticks once the clock crosses interval boundaries,
and run cleanly across view mount/unmount transitions with zero React console
or page errors.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Desktop verification](../../../docs/state/feature-verification.md)

## Requirements

- **CLOCK-001**: `ClockProvider` and `useNow` keep snapshots stable within an interval bucket, publish ticks across interval boundaries, and handle view mount/unmount cleanly with zero console or page errors.
  Required scenarios: clock-provider-snapshots-and-cleanup

## Plan

- [x] `spec-test` Eval story verifying `ClockProvider` / `useNow` interval registration, intra-bucket stability, boundary tick publication, and clean mount/unmount lifecycle in Chromium.

## Verification

- `verification/eval/desktop/stories/clock-snapshots.ts`
