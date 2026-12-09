# Sandbox lifecycle, turns, sleep, crash recovery, lost wakes, and MCP tools

## User intent

Team chats run their agent turns inside per-conversation sandboxes managed by a
sandbox provider. A sandbox wakes on the first turn, parks its slot cleanly when
idle or stopped, survives a gateway crash and restart in the same generation,
resets on demand, sleeps to a snapshot after its idle budget with wake/snapshot
measures, recovers from a crashed runner or a lost wake by waking the next
generation while refusing the abandoned runner, and relays gateway MCP tool
calls and background commands through the runner without stand-in refusals.

Sources:

- `docs/state/services/gateway/sandbox-lifecycle.md`
- `docs/state/services/gateway/sandbox-provider-key.md`
- `docs/state/services/gateway/sandbox-mcp-channels.md`

## Requirements

- **SBXLIFE-001**: On the local-process provider, creating the same generation twice returns the same instance, stop/start preserves disk, snapshot/restore carries workspace files to the next generation, crashing a runner is observable and recoverable, destroying retires the key (`refused:KeyRetired`), and through the gateway a settled or stopped turn parks its slot with zero agent processes while a gateway SIGKILL + restart resumes the same runner and agent session with workspace files intact.
  Required scenarios: sandbox-provider-and-gateway-lifecycle
- **SBXLIFE-002**: A sandbox chat wakes on its first turn, reuses the same generation on subsequent turns, refuses `conversation.resetSandbox` with a stale `expectedLease` (`conversation_configuration_changed`), sleeps and stops its runner on a valid reset, and wakes the next generation on the next turn.
  Required scenarios: sandbox-turn-and-reset-generation
- **SBXLIFE-003**: A sandbox left idle past `NESSA_SANDBOX_IDLE_SLEEP_MS` sleeps to a snapshot with its runner stopped, restores workspace files on the next generation's wake, and logs coherent `nessa.sandbox.*` wake, snapshot, and awake-time measures.
  Required scenarios: sandbox-idle-sleep-and-wake-measures
- **SBXLIFE-004**: Killing a sandbox runner mid-turn refuses reads as `conversation_closed` until the lost generation sleeps, settles the interrupted turn once as non-completed with zero leftover processes, and wakes the next generation with the preserved workspace on the following turn.
  Required scenarios: sandbox-runner-crash-and-reopen
- **SBXLIFE-005**: When a sandbox wake exceeds `NESSA_SANDBOX_WAKE_MS`, the window surfaces `"Machine unreachable"` and marks generation 1 `unavailable`, clicking `"Send again"` wakes generation 2 and completes the turn, and the abandoned generation 1 runner is refused (`runner credential refused`) when it dials late.
  Required scenarios: sandbox-lost-wake-refusal-and-retry
- **SBXLIFE-006**: Turns inside a sandbox relay gateway MCP tool calls (both succeeding and failing calls) and `nessa-background` tasks through the runner in the same generation with zero `"refused an MCP stand-in"` log lines.
  Required scenarios: sandbox-mcp-tools-and-background-task

## Verification

- `verification/eval/enterprise/stories/sandbox-lifecycle-provider-and-gateway.ts`
- `verification/eval/enterprise/stories/sandbox-turn-and-reset.ts`
- `verification/eval/enterprise/stories/sandbox-idle-sleep-and-measures.ts`
- `verification/eval/enterprise/stories/sandbox-runner-crash-recovery.ts`
- `verification/eval/enterprise/stories/sandbox-lost-wake-retry.ts`
- `verification/eval/enterprise/stories/sandbox-mcp-and-background.ts`
