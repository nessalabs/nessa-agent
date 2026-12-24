import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  gateway,
  mock,
  story,
  systemProcesses,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { refusalCode } from "../group-turns.ts"
import { prepareSandboxGateway } from "../sandbox-gateway.ts"

function resetSandbox(
  client: PersonClient,
  params: {
    readonly conversationId: string
    readonly requestId: string
    readonly expectedLease: number
  },
): Promise<{ readonly sandbox?: { readonly state?: string } }> {
  const wire = (
    client as unknown as {
      readonly wire: {
        request(method: string, payload: unknown): Promise<unknown>
      }
    }
  ).wire
  return wire.request("conversation.resetSandbox", params) as Promise<{
    readonly sandbox?: { readonly state?: string }
  }>
}

export default story(
  {
    rule: "SBXLIFE-002",
    scenario: "sandbox-turn-and-reset-generation",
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
    })
    try {
      const claude = world.agent("claude")
      const processes = systemProcesses()

      const firstPrompt = `sandbox turn one ${seed}`
      const firstReply = `sandbox-turn-reply-1-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [firstReply] }, { do: "end" }],
      })

      const conversationId = await stack.startChat(firstPrompt, abort)
      const firstTurn = await stack.waitTurnSettled(conversationId, firstPrompt, abort)
      assert.equal(firstTurn.status, "completed")
      await stack.waitTranscriptContains(firstReply, abort)

      const awake = await stack.waitSandbox(
        conversationId,
        (sandbox) => sandbox?.state === "awake",
        abort,
      )
      const firstGen = awake?.generation
      assert.ok(firstGen && firstGen > 0, "first turn woke generation > 0")

      const assertParked = async (label: string) => {
        await waitFor(
          async () =>
            (await stack.client.calls.sessions.get({ conversationId })).lease?.state ===
            "ended",
          (ended) => ended,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          `${label} turn slot to park`,
        )
      }
      await assertParked("first")
      assert.equal(stack.pidFiles().length, 1, "one runner pid file exists")

      const secondPrompt = `sandbox turn two ${seed}`
      const secondReply = `sandbox-turn-reply-2-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [secondReply] }, { do: "end" }],
      })
      await stack.typeInChat(conversationId, secondPrompt, abort)
      const secondTurn = await stack.waitTurnSettled(conversationId, secondPrompt, abort)
      assert.equal(secondTurn.status, "completed")
      await stack.waitTranscriptContains(secondReply, abort)

      const again = await stack.waitSandbox(
        conversationId,
        (sandbox) => sandbox?.state === "awake",
        abort,
      )
      assert.equal(again?.generation, firstGen, "second turn stayed in same generation")
      await assertParked("second")

      const staleCode = await refusalCode(
        resetSandbox(stack.client, {
          conversationId,
          requestId: randomUUID(),
          expectedLease: 1_000_000,
        }),
      )
      assert.equal(staleCode, "conversation_configuration_changed")

      const runningBeforeReset = stack.runnerPids()
      assert.ok(runningBeforeReset.length > 0, "runner PID seen before reset")
      const { lease } = await stack.client.calls.sessions.get({ conversationId })
      const reset = await resetSandbox(stack.client, {
        conversationId,
        requestId: randomUUID(),
        expectedLease: lease?.revision ?? 0,
      })
      assert.equal(reset.sandbox?.state, "asleep")

      await waitFor(
        () => !runningBeforeReset.some((pid) => processes.alive(pid)),
        (stopped) => stopped,
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "runners from prior generation to stop after reset",
      )

      const thirdPrompt = `sandbox turn after reset ${seed}`
      const thirdReply = `sandbox-turn-reply-3-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [thirdReply] }, { do: "end" }],
      })
      await stack.typeInChat(conversationId, thirdPrompt, abort)
      const thirdTurn = await stack.waitTurnSettled(conversationId, thirdPrompt, abort)
      assert.equal(thirdTurn.status, "completed")
      await stack.waitTranscriptContains(thirdReply, abort)

      const next = await stack.waitSandbox(
        conversationId,
        (sandbox) => sandbox?.state === "awake",
        abort,
      )
      assert.ok(
        next?.generation !== undefined && next.generation > firstGen,
        `next generation ${next?.generation} > ${firstGen}`,
      )
    } finally {
      await stack.close()
    }
  },
)
