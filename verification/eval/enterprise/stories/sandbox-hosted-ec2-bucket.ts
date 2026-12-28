import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, systemProcesses, waitFor } from "../../src/index.ts"
import { CELL, startHostedCell, type HostedCellHandle } from "../hosted-cell.ts"
import { prepareSandboxGateway, recordedRunners } from "../sandbox-gateway.ts"

const IDLE_MS = 2_000
const MARKER = "kept-in-the-bucket.txt"
const SNAPSHOTS = `${CELL.prefix}sandbox-snapshots/`
const LEFT_LONG_AGO = `${SNAPSHOTS}an-upload-given-up-an-hour-ago`
const LEFT_JUST_NOW = `${SNAPSHOTS}an-upload-still-arriving`

export default story(
  {
    rule: "SBXLIFE-008",
    scenario: "hosted-ec2-bucket-sleep-and-sweep",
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
    let cell: HostedCellHandle | undefined
    let stack: Awaited<ReturnType<typeof prepareSandboxGateway>> | undefined
    try {
      stack = await prepareSandboxGateway({
        world,
        owner: people.owner,
        abort,
        environment: async ({ scratch, wrapper }) => {
          cell = await startHostedCell({
            scratch,
            runner: wrapper,
            cloud: "ec2",
            now: () => world.clock.wallNow(),
            abort,
          })
          cell.bucket.seed(LEFT_LONG_AGO, 60 * 60_000)
          cell.bucket.seed(LEFT_JUST_NOW, 0)
          return {
            ...cell.environment,
            NESSA_SANDBOX_IDLE_SLEEP_MS: String(IDLE_MS),
            NESSA_SANDBOX_SWEEP_MS: "1000",
          }
        },
      })
      assert.ok(cell, "hosted cell started")
      const activeCell = cell
      const claude = world.agent("claude")
      const processes = systemProcesses()

      const machines = async (generation: number) =>
        (await activeCell.instances(abort)).filter((instance) =>
          instance.name?.endsWith(`-g${generation}`),
        )

      const firstPrompt = `sandbox hosted ec2 before ${seed}`
      const firstReply = `sandbox-hosted-ec2-reply-1-${seed}`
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

      const [machine] = await machines(firstGen)
      assert.ok(machine?.name, `fake EC2 holds instance for generation ${firstGen}`)
      assert.equal(machine.token, machine.name, "launch token matches key name")

      const folder = activeCell.machine(machine.name)
      const workspace = join(folder, "fs", "workspace")
      assert.equal(existsSync(workspace), true, `workspace exists at ${workspace}`)

      const markerText = `written before sleep ${randomUUID()}`
      writeFileSync(join(workspace, MARKER), markerText, { mode: 0o666 })
      const running = recordedRunners(folder)
      assert.ok(running.length > 0, "runner PID seen before idle sleep")

      await waitFor(
        async () => {
          const { sandbox } = await stack!.client.sessions.get({
            sessionId: conversationId,
          })
          return sandbox?.state === "asleep" && sandbox.generation === firstGen
        },
        (asleep) => asleep,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "idle hosted sandbox to sleep",
      )
      await waitFor(
        () => !running.some((pid) => processes.alive(pid)),
        (stopped) => stopped,
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "sleeping hosted runner to exit",
      )

      await waitFor(
        () => !activeCell.bucket.objects.has(LEFT_LONG_AGO),
        (swept) => swept,
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "hour-old orphan object to be swept from bucket",
      )
      assert.equal(
        activeCell.bucket.objects.has(LEFT_JUST_NOW),
        true,
        "recently written object was kept",
      )

      const kept = [...activeCell.bucket.objects.keys()].filter(
        (each) => each !== LEFT_JUST_NOW,
      )
      assert.equal(kept.length, 1, `one snapshot left in bucket: ${JSON.stringify(kept)}`)
      assert.ok(kept[0]!.startsWith(SNAPSHOTS))

      const unsignedStatus = await activeCell.bucket.unsigned(kept[0]!)
      assert.equal(unsignedStatus, 403, "unsigned read refused with 403")

      const uploads = activeCell.bucket.requests.filter((each) => each.method === "PUT")
      assert.equal(
        uploads.some((each) => each.presigned && each.status === 200),
        true,
        "runner uploaded snapshot through presigned URL",
      )

      const secondPrompt = `sandbox hosted ec2 after ${seed}`
      const secondReply = `sandbox-hosted-ec2-reply-2-${seed}`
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

      const [woken] = await machines(firstGen + 1)
      assert.ok(woken?.name)
      const restored = join(activeCell.machine(woken.name), "fs", "workspace", MARKER)
      assert.equal(existsSync(restored), true)
      assert.equal(readFileSync(restored, "utf8"), markerText)

      const refused = activeCell.bucket.requests.filter((each) => each.status === 403)
      assert.equal(refused.length, 1, "only the deliberate unsigned probe got 403")
    } finally {
      try {
        await stack?.close()
      } finally {
        await cell?.close()
      }
    }
  },
)
