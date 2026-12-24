import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, systemProcesses, waitFor } from "../../src/index.ts"
import { prepareSandboxGateway } from "../sandbox-gateway.ts"

const WAKE_MS = 3_000
const LATE_S = 8

type SandboxEvent = {
  readonly event: string
  readonly details?: {
    readonly conversation?: string
    readonly machine?: number
    readonly failure?: string
  }
}

export default story(
  {
    rule: "SBXLIFE-005",
    scenario: "sandbox-lost-wake-refusal-and-retry",
    needs: [
      "world.local",
      "world.window.chromium",
      "people.window",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, seed, abort }) => {
    const stack = await prepareSandboxGateway({
      world,
      owner: people.owner,
      abort,
      before: [
        'case "$1:$root" in',
        "  archive:*) ;;",
        "  *-g1/fs)",
        '    if [ -z "$NESSA_LATE_RUNNER" ]; then',
        '      NESSA_LATE_RUNNER=1 setsid "$0" "$@" >"$(dirname "$0")/late.log" 2>&1 </dev/null &',
        "      exit 0",
        "    fi",
        `    sleep ${LATE_S}`,
        '    mkdir -p "$root"',
        "    ;;",
        "esac",
      ].join("\n"),
      environment: {
        NESSA_SANDBOX_WAKE_MS: String(WAKE_MS),
        NESSA_SANDBOX_SWEEP_MS: "1000",
      },
    })
    const processes = systemProcesses()
    try {
      const claude = world.agent("claude")
      const promptText = `sandbox lost wake ${seed}`
      const replyText = `sandbox-lost-wake-reply-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [replyText] }, { do: "end" }],
      })

      const askedAt = world.clock.wallNow()
      const conversationId = await stack.startChat(promptText, abort)
      const abandoned = `sbx-${conversationId}`

      const banner = stack.page.locator("[data-send-failure], [data-unsent]")
      const refusal = await waitFor(
        async () => {
          if ((await banner.count()) === 0) return null
          return await banner.first().innerText()
        },
        (text) => text !== null && text.length > 0,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "send failure banner after lost wake",
      )
      const refusedIn = world.clock.wallNow() - askedAt
      assert.ok(
        refusal?.includes("Machine unreachable"),
        `lost wake banner said ${JSON.stringify(refusal)}`,
      )
      assert.ok(
        refusedIn <= WAKE_MS + 15_000,
        `lost wake refused in ${refusedIn} ms (budget ${WAKE_MS} ms)`,
      )

      const lost = await stack.waitSandbox(
        conversationId,
        (sandbox) => sandbox?.state === "unavailable",
        abort,
      )
      assert.equal(lost?.state, "unavailable")
      assert.equal(lost?.generation, 1)

      const retryButton = banner.first().getByRole("button", { name: "Send again" })
      await waitFor(
        async () => (await retryButton.count()) > 0 && (await retryButton.isVisible()),
        (ready) => ready,
        AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
        "Send again button to appear",
      )
      await retryButton.click({ timeout: 15_000 })

      const retriedTurn = await stack.waitTurnSettled(conversationId, promptText, abort)
      assert.equal(retriedTurn.status, "completed")
      await stack.waitTranscriptContains(replyText, abort)

      const next = await stack.waitSandbox(
        conversationId,
        (sandbox) => sandbox?.state === "awake",
        abort,
      )
      assert.equal(next?.generation, 2)

      await waitFor(
        () =>
          stack
            .log()
            .split("\n")
            .some(
              (line) =>
                line.includes("runner credential refused") && line.includes(abandoned),
            ),
        (refused) => refused,
        AbortSignal.any([abort, AbortSignal.timeout((LATE_S + 20) * 1000)]),
        "abandoned generation late runner credential refusal in gateway log",
      )

      const after = await stack.client.sessions.get({ sessionId: conversationId })
      assert.equal(after.sandbox?.state, "awake")
      assert.equal(after.sandbox?.generation, 2)
      const completedTurns = after.messages.filter((each) => each.status === "completed")
      assert.equal(completedTurns.length, 1)
      assert.equal(stack.liveRunners().length, 1)

      const told = readFileSync(join(world.server.namespace, "logs", "runs.log"), "utf8")
        .trimEnd()
        .split("\n")
        .map((line) => JSON.parse(line) as SandboxEvent)
        .filter(
          ({ event, details }) =>
            details?.conversation === conversationId &&
            ["sandbox.wake_requested", "sandbox.wake_failed", "sandbox.awake"].includes(
              event,
            ),
        )
        .map(({ event, details }) => [event, details?.machine, details?.failure])
      assert.deepEqual(told, [
        ["sandbox.wake_requested", 1, undefined],
        ["sandbox.wake_failed", 1, "timed_out"],
        ["sandbox.wake_requested", 2, undefined],
        ["sandbox.awake", 2, undefined],
      ])
    } finally {
      for (const proc of processes.left({
        tag: "eval-sandbox-late-sweep",
        root: stack.sandboxes,
      })) {
        if (proc.command.includes("-g1/fs") && processes.alive(proc.pid)) {
          processes.signal(proc.pid, "SIGKILL")
        }
      }
      await stack.close()
    }
  },
)
