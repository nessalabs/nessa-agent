# Enterprise chaos, scale, viewer load, two-window sync, and sandbox wake costs

## User intent

An enterprise gateway stays consistent under fault injection (leader restarts,
crashed sandbox runners, concurrent turns), handles concurrent client sockets
and conversations cleanly at scale, delivers live replies across multiple
viewer windows and reconnects without losing turns, and logs ordered wake and
sleep cost measures for sandbox generations. The enterprise authority above
organizations answers every organization call honestly while it is paused,
its store refuses writes, it issues views already past their maximum age and writers race.

Sources:

- `docs/state/services/gateway/sandbox-lifecycle.md`
- `docs/state/services/gateway/hosted-leadership.md`

## Requirements

- **ENTCHAOS-001**: Under randomized enterprise conversation turns interleaved with gateway restart faults, settling leaves no conversation with active work, every turn settled in a terminal state with no duplicate execution IDs, and complete transcripts.
  Required scenarios: enterprise-chaos-under-faults
- **ENTCHAOS-002**: An enterprise authority under organization calls interleaved with an authority pause, an unavailable store, views held past their maximum age by the world's clock, an authority restart and several writers racing one revision answers honestly: every commit and refusal it answered is in its audit log, the log holds no commit or refusal beyond those plus the calls no writer saw an answer to in that run, at most one answered writer commits each revision, and each enterprise's revision is one more than the commits in its log.
  Required scenarios: enterprise-chaos-under-faults, authority-fault-hooks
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
- `verification/eval/enterprise/stories/authority-fault-hooks.ts`
- Model: `docs/state/services/enterprise/authority-under-faults.md` (what the harness may conclude from answers it did and did not see)
- `verification/eval/enterprise/stories/enterprise-gateway-scale.ts`
- `verification/eval/enterprise/stories/enterprise-viewer-load.ts`
- `verification/eval/enterprise/stories/enterprise-two-window-chat.ts`
- `verification/eval/enterprise/stories/enterprise-sandbox-wake-costs.ts`
- `verification/eval/enterprise/sandbox-cost-model.test.ts`
