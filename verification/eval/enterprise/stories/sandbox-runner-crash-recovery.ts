import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, systemProcesses, waitFor } from "../../src/index.ts"
import { refusalCode } from "../group-turns.ts"
import { prepareSandboxGateway } from "../sandbox-gateway.ts"

const MARKER = "kept-across-crash.txt"
const LOST_RUNNER_MS = 3_000
const REOPENS_WITHIN_MS = 45_000

export default story(
  {
    rule: "SBXLIFE-004",
    scenario: "sandbox-runner-crash-and-reopen",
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
        NESSA_SANDBOX_LOST_RUNNER_MS: String(LOST_RUNNER_MS),
        NESSA_SANDBOX_SWEEP_MS: "1000",
      },
    })
    try {
      const claude = world.agent("claude")
      const processes = systemProcesses()

      const firstPrompt = `sandbox crash before ${seed}`
      const firstReply = `sandbox-crash-reply-1-${seed}`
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
      const [folder] = stack.instanceFolders(firstGen)
      assert.ok(workspace && folder, `generation ${firstGen} has workspace and folder`)

      const kept = `written before crash ${randomUUID()}`
      writeFileSync(join(workspace, MARKER), kept, { mode: 0o666 })

      const cutPrompt = `sandbox crash cut ${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["Working..."] }, { do: "wait-cancel" }],
      })
      await stack.typeInChat(conversationId, cutPrompt, abort)
      await waitFor(
        async () =>
          (await stack.client.sessions.get({ sessionId: conversationId })).messages.some(
            (each) => each.userText === cutPrompt && each.status === "running",
          ),
        (running) => running,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "turn to run before runner kill",
      )
      await stack.waitTranscriptContains("Working...", abort)

      const runners = stack.liveRunners()
      assert.equal(runners.length, 1, "one live runner before SIGKILL")
      for (const pid of runners) processes.signal(pid, "SIGKILL")

      let refusals = 0
      const reopened = await waitFor(
        async () => {
          try {
            const view = await stack.client.sessions.get({ sessionId: conversationId })
            return refusals > 0 &&
              view.messages.some(
                (each) => each.userText === cutPrompt && each.status !== "running",
              )
              ? view
              : null
          } catch (error) {
            const code = await refusalCode(Promise.reject(error))
            if (!code.includes("session_closed")) throw error
            refusals += 1
            return null
          }
        },
        (view) => view !== null,
        AbortSignal.any([abort, AbortSignal.timeout(REOPENS_WITHIN_MS)]),
        "conversation to close on runner crash and reopen with settled cut turn",
      )
      assert.ok(reopened)
      assert.ok(refusals > 0, "reads were refused while lost runner was settling")

      const cut = reopened.messages.filter((each) => each.userText.endsWith(cutPrompt))
      assert.equal(cut.length, 1)
      assert.notEqual(cut[0]!.status, "completed")
      assert.equal(reopened.sandbox?.state, "asleep")
      assert.equal(reopened.sandbox?.generation, firstGen)

      const left = [
        ...runners.filter((pid) => processes.alive(pid)),
        ...stack.processesUnder(folder),
      ]
      assert.deepEqual(left, [], `no processes left in generation ${firstGen}`)

      const nextPrompt = `sandbox crash after ${seed}`
      const nextReply = `sandbox-crash-reply-2-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [nextReply] }, { do: "end" }],
      })
      await stack.typeInChat(conversationId, nextPrompt, abort)
      const nextTurn = await stack.waitTurnSettled(conversationId, nextPrompt, abort)
      assert.equal(nextTurn.status, "completed")
      await stack.waitTranscriptContains(nextReply, abort)

      const next = await stack.waitSandbox(
        conversationId,
        (sandbox) => sandbox?.state === "awake" && (sandbox.generation ?? 0) > firstGen,
        abort,
      )
      assert.equal(next?.generation, firstGen + 1)

      const restoredWorkspace = stack.workspace(firstGen + 1)
      assert.ok(restoredWorkspace)
      assert.equal(existsSync(join(restoredWorkspace, MARKER)), true)
      assert.equal(readFileSync(join(restoredWorkspace, MARKER), "utf8"), kept)

      const after = await stack.client.sessions.get({ sessionId: conversationId })
      const cutAgain = after.messages.filter((each) => each.userText.endsWith(cutPrompt))
      assert.equal(cutAgain.length, 1)
      assert.notEqual(cutAgain[0]!.status, "completed")
    } finally {
      await stack.close()
    }
  },
)
