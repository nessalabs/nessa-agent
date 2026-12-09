# Enterprise chaos, scale, viewer load, two-window sync, and sandbox wake costs

## User intent

An enterprise gateway stays consistent under fault injection (leader restarts,
crashed sandbox runners, concurrent turns), handles concurrent client sockets
and conversations cleanly at scale, delivers live replies across multiple
viewer windows and reconnects without losing turns, and logs ordered wake and
sleep cost measures for sandbox generations.

Sources:

- `docs/state/services/gateway/sandbox-lifecycle.md`
- `docs/state/services/gateway/hosted-leadership.md`

## Requirements

- **ENTCHAOS-001**: Under randomized enterprise conversation turns interleaved with gateway restart faults, settling leaves no conversation with active work, every turn settled in a terminal state with no duplicate execution IDs, and complete transcripts.
  Required scenarios: enterprise-chaos-under-faults
- **ENTSCALE-001**: Multiple concurrent owner sockets creating conversations, running multi-round turns, and listing conversations complete with zero failed operations and consistent conversation counts across sockets.
  Required scenarios: gateway-concurrent-sockets-and-conversations
- **ENTLOAD-001**: Multiple concurrent Chromium viewer windows subscribed to the same conversation render every turn's reply without page errors or console errors.
  Required scenarios: gateway-multi-viewer-delivery-under-load
- **ENTLOAD-002**: Two Chromium windows viewing the same conversation stay synchronized across live turns and across a gateway restart without reloading, with zero unexpected page errors.
  Required scenarios: two-window-live-chat-sync-and-reconnect
- **ENTLOAD-003**: A sandbox wake, idle sleep, and subsequent wake produce positive, ordered `nessa.sandbox.*` duration and snapshot-size measures consistent with the sandbox cost model.
  Required scenarios: sandbox-wake-and-sleep-cost-measures

## Verification

- `verification/eval/enterprise/stories/enterprise-chaos-under-faults.ts`
- `verification/eval/enterprise/stories/enterprise-gateway-scale.ts`
- `verification/eval/enterprise/stories/enterprise-viewer-load.ts`
- `verification/eval/enterprise/stories/enterprise-two-window-chat.ts`
- `verification/eval/enterprise/stories/enterprise-sandbox-wake-costs.ts`
- `verification/eval/enterprise/sandbox-cost-model.test.ts`
