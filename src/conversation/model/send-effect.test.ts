import { expect, it } from "vitest"
import type { PermissionAsk } from "./permission-ask"
import { sendEffect } from "./send-effect"

const ask: PermissionAsk = {
  reviewId: "a".repeat(32),
  turnId: "run",
  permissionId: "a",
  toolId: "a",
  title: "Run",
  toolName: "Bash",
  argumentsJson: "{}",
  origin: { kind: "harness" },
  ask: "tool",
  options: [{ id: "deny", label: "Deny", effect: "deny", remembers: false }],
}

const waiting = (permissions: boolean, steer: boolean, asks = [ask]) => ({
  permissions: asks,
  capabilities: { permissions, steer },
})

const down = [{ ask, optionId: "deny" }]
const askId = "f".repeat(32)

it.each([
  ["steers past a question", waiting(true, true), {}, down, true],
  ["queues for an agent that cannot be steered", waiting(true, false), {}, down, false],
  [
    "queues for it even when asked to steer",
    waiting(true, false),
    { steering: true },
    down,
    false,
  ],
  ["answers nothing where answers are not taken", waiting(false, true), {}, [], false],
  [
    "keeps the questions while answering the agent's own",
    waiting(true, true),
    { answersAsk: askId, steering: true },
    [],
    true,
  ],
  [
    "leaves a question the person may not have seen",
    waiting(true, true),
    { leavesAsks: true },
    [],
    false,
  ],
  ["sends as asked when nothing waits", waiting(true, true, []), {}, [], false],
  [
    "leaves a waiting question alone and waits its turn when a card's button is pressed",
    waiting(true, true),
    { press: { viewId: askId, version: "1.0", action: "send" }, steering: true },
    [],
    false,
  ],
  ["sends as asked before the chat exists", undefined, { steering: true }, [], true],
])(
  "[PANELASK-005|test|every-way-of-sending] %s",
  (_name, remote, send, turnDown, steering) => {
    expect(sendEffect(remote, send)).toEqual({ turnDown, steering })
  },
)
