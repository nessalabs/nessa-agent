import assert from "node:assert/strict"
import { gateway, mock, story, systemProcesses, waitFor } from "../../src/index.ts"
import { estimateSandboxCost, quantile } from "../sandbox-cost-model.ts"
import { prepareSandboxGateway } from "../sandbox-gateway.ts"

const IDLE_MS = 2_000

export default story(
  {
    rule: "ENTLOAD-003",
    scenario: "sandbox-wake-and-sleep-cost-measures",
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
      environment: {
        NESSA_SANDBOX_IDLE_SLEEP_MS: String(IDLE_MS),
        NESSA_SANDBOX_SWEEP_MS: "1000",
      },
    })
    try {
      const claude = world.agent("claude")
      const processes = systemProcesses()

      const firstPrompt = `wake cost first ${seed}`
      const firstReply = `wake-cost-reply-1-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [firstReply] }, { do: "end" }],
      })
      const conversationId = await stack.startChat(firstPrompt, abort)
      const firstTurn = await stack.waitTurnSettled(conversationId, firstPrompt, abort)
      assert.equal(firstTurn.status, "completed")
      await stack.waitTranscriptContains(firstReply, abort)

      const awake = await stack.waitSandbox(
        conversationId,
        (sandbox) => (sandbox?.generation ?? 0) > 0,
        abort,
      )
      const firstGen = awake?.generation
      assert.ok(firstGen && firstGen > 0)
      const running = stack.runnerPids()

      await waitFor(
        async () => {
          const { sandbox } = await stack.client.sessions.get({
            sessionId: conversationId,
          })
          return sandbox?.state === "asleep" && sandbox.generation === firstGen
        },
        (asleep) => asleep,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "sandbox to sleep for cost measurement",
      )
      await waitFor(
        () => !running.some((pid) => processes.alive(pid)),
        (stopped) => stopped,
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "sleeping runner to stop",
      )

      const secondPrompt = `wake cost second ${seed}`
      const secondReply = `wake-cost-reply-2-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [secondReply] }, { do: "end" }],
      })
      await stack.typeInChat(conversationId, secondPrompt, abort)
      const secondTurn = await stack.waitTurnSettled(conversationId, secondPrompt, abort)
      assert.equal(secondTurn.status, "completed")
      await stack.waitTranscriptContains(secondReply, abort)

      const measures = stack.measures()
      const read = (measure: string, phase: string | null = null) =>
        measures
          .filter((each) => each.measure === measure && each.phase === phase)
          .map((each) => each.value)

      const hello = read("nessa.sandbox.wake.duration", "hello")
      const setup = read("nessa.sandbox.wake.duration", "runner_setup")
      const restore = read("nessa.sandbox.wake.duration", "restore")
      const snapshotBytes = read("nessa.sandbox.snapshot.bytes")
      const awakeSeconds = read("nessa.sandbox.awake.seconds")

      assert.equal(hello.length, 2)
      assert.equal(setup.length, 2)
      assert.equal(restore.length, 2)
      assert.ok(quantile(hello, 0.5) >= quantile(restore, 0.5))
      assert.equal(snapshotBytes.length, 1)
      assert.ok(snapshotBytes[0]! > 0)
      assert.equal(awakeSeconds.length, 1)
      assert.ok(awakeSeconds[0]! * 1000 >= IDLE_MS)

      const cost = estimateSandboxCost({
        awakeSeconds: awakeSeconds[0]!,
        snapshotBytes: snapshotBytes[0]!,
        wakes: hello.length,
      })
      assert.ok(cost.totalUsd > 0)
    } finally {
      await stack.close()
    }
  },
)
