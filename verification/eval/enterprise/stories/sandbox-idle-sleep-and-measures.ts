import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, systemProcesses, waitFor } from "../../src/index.ts"
import { prepareSandboxGateway } from "../sandbox-gateway.ts"

const IDLE_MS = 2_000
const MARKER = "kept-across-sleep.txt"

export default story(
  {
    rule: "SBXLIFE-003",
    scenario: "sandbox-idle-sleep-and-wake-measures",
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

      const firstPrompt = `sandbox sleep before ${seed}`
      const firstReply = `sandbox-sleep-reply-1-${seed}`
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
      assert.ok(firstGen && firstGen > 0, "first generation woke")
      const workspace = stack.workspace(firstGen)
      assert.ok(workspace, `generation ${firstGen} has a workspace`)

      const markerText = `written before sleep ${randomUUID()}`
      writeFileSync(join(workspace, MARKER), markerText, { mode: 0o666 })
      const running = stack.runnerPids()
      assert.ok(running.length > 0, "runner PID seen before idle sleep")

      await waitFor(
        async () => {
          const { sandbox } = await stack.client.sessions.get({
            sessionId: conversationId,
          })
          return sandbox?.state === "asleep" && sandbox.generation === firstGen
        },
        (asleep) => asleep,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "idle sandbox to sleep",
      )
      await waitFor(
        () => !running.some((pid) => processes.alive(pid)),
        (stopped) => stopped,
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "sleeping sandbox runner to exit",
      )
      assert.ok(stack.snapshots().length > 0, "sleep kept at least one snapshot")

      const secondPrompt = `sandbox sleep after ${seed}`
      const secondReply = `sandbox-sleep-reply-2-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [secondReply] }, { do: "end" }],
      })
      await stack.typeInChat(conversationId, secondPrompt, abort)
      const secondTurn = await stack.waitTurnSettled(conversationId, secondPrompt, abort)
      assert.equal(secondTurn.status, "completed")
      await stack.waitTranscriptContains(secondReply, abort)

      const next = await stack.waitSandbox(
        conversationId,
        (sandbox) => sandbox?.state === "awake" && (sandbox.generation ?? 0) > firstGen,
        abort,
      )
      assert.equal(next?.generation, firstGen + 1)

      const restoredWorkspace = stack.workspace(firstGen + 1)
      assert.ok(restoredWorkspace)
      assert.equal(existsSync(join(restoredWorkspace, MARKER)), true)
      assert.equal(readFileSync(join(restoredWorkspace, MARKER), "utf8"), markerText)

      const measures = stack.measures()
      const read = (measure: string, phase: string | null = null) =>
        measures
          .filter((each) => each.measure === measure && each.phase === phase)
          .map((each) => each.value)

      const hello = read("nessa.sandbox.wake.duration", "hello")
      const providerStart = read("nessa.sandbox.wake.duration", "provider_start")
      const snapshotBytes = read("nessa.sandbox.snapshot.bytes")
      const awakeSeconds = read("nessa.sandbox.awake.seconds")
      assert.equal(read("nessa.sandbox.wakes").length, 2)
      assert.equal(hello.length, 2)
      assert.equal(providerStart.length, 2)
      for (const [at, seconds] of hello.entries()) {
        assert.ok(
          seconds >= providerStart[at]!,
          `hello[${at}] (${seconds}) >= provider_start[${at}] (${providerStart[at]})`,
        )
      }

      const setup = read("nessa.sandbox.wake.duration", "runner_setup")
      const restore = read("nessa.sandbox.wake.duration", "restore")
      const dial = read("nessa.sandbox.wake.duration", "dial")
      const adopt = read("nessa.sandbox.wake.duration", "adopt")
      assert.equal(setup.length, 2)
      assert.equal(restore.length, 2)
      assert.equal(dial.length, 2)
      assert.ok(adopt.length >= 2)
      for (const [at, seconds] of hello.entries()) {
        assert.ok(seconds >= setup[at]!, `hello[${at}] >= runner_setup[${at}]`)
        assert.ok(setup[at]! >= restore[at]!, `runner_setup[${at}] >= restore[${at}]`)
      }

      assert.equal(snapshotBytes.length, 1)
      assert.ok(snapshotBytes[0]! > 0)
      assert.equal(read("nessa.sandbox.snapshot.duration").length, 1)
      assert.equal(awakeSeconds.length, 1)
      assert.ok(awakeSeconds[0]! * 1000 >= IDLE_MS)
    } finally {
      await stack.close()
    }
  },
)
