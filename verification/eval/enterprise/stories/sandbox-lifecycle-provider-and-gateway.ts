import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { startLocalSandboxHost, type LocalSandboxHost } from "../local-sandbox-host.ts"
import { prepareSandboxGateway } from "../sandbox-gateway.ts"

const DEPLOYMENT = "eval-sandbox-lifecycle"
const MARKER = "kept-across-restart.txt"

function conversationIdFor(seed: number): string {
  return `5b0c0000-0000-4000-8000-${String(Math.abs(seed) % 1_000_000_000_000).padStart(12, "0")}`
}

async function waitHostState(
  host: LocalSandboxHost,
  fields: Readonly<Record<string, unknown>>,
  wanted: readonly string[],
  abort: AbortSignal,
): Promise<string | undefined> {
  return waitFor(
    async () => (await host.call<string>("state", fields, abort)).ok,
    (state) => state !== undefined && wanted.includes(state),
    AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
    `sandbox host state to reach ${wanted.join("|")}`,
  )
}

async function verifyProviderLifecycle(seed: number, abort: AbortSignal): Promise<void> {
  const host = await startLocalSandboxHost()
  try {
    const g1 = {
      conversation: conversationIdFor(seed),
      deployment: DEPLOYMENT,
      generation: 1,
    }
    const g2 = { ...g1, generation: 2 }

    const first = await host.call<{ readonly instance: string; readonly name: string }>(
      "create",
      g1,
      abort,
    )
    const again = await host.call<{ readonly instance: string; readonly name: string }>(
      "create",
      g1,
      abort,
    )
    assert.ok(first.ok, `first create failed: ${JSON.stringify(first)}`)
    assert.equal(
      again.ok?.instance,
      first.ok.instance,
      "second create returns the same instance",
    )
    const g1Name = first.ok.name
    assert.equal(await waitHostState(host, g1, ["running"], abort), "running")

    const table = host.instances().find((entry) => entry.name === g1Name)
    assert.ok(table?.alive, `g1 runner is alive: ${JSON.stringify(table)}`)
    assert.equal(
      JSON.stringify(table.labels ?? {}).includes("nsb1."),
      false,
      "bootstrap token is not written into instance.json",
    )

    const readyPath = join(table.folder, "fs", "ready")
    await waitFor(
      () => existsSync(readyPath),
      (ready) => ready,
      AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
      "g1 runner fs/ready marker",
    )
    mkdirSync(table.workspace, { recursive: true })
    writeFileSync(join(table.workspace, "work.txt"), "turn one")

    await host.call("stop", g1, abort)
    assert.equal(await waitHostState(host, g1, ["stopped"], abort), "stopped")
    await host.call("start", g1, abort)
    assert.equal(await waitHostState(host, g1, ["running"], abort), "running")
    assert.equal(
      existsSync(join(table.workspace, "work.txt")),
      true,
      "start keeps g1 workspace disk",
    )

    const shot = await host.call<{
      readonly id: string
      readonly generation: number
      readonly bytes: number
      readonly sha256: string
    }>("snapshot", g1, abort)
    assert.ok(shot.ok, `snapshot failed: ${JSON.stringify(shot)}`)
    const restored = await host.call<{ readonly name: string }>(
      "restore",
      { ...g2, snapshot: shot.ok },
      abort,
    )
    assert.ok(restored.ok, `restore failed: ${JSON.stringify(restored)}`)
    const g2Name = restored.ok.name

    await host.call("stop", g1, abort)
    assert.equal(await waitHostState(host, g1, ["stopped"], abort), "stopped")
    assert.equal(
      (await host.call<string>("state", g2, abort)).ok,
      "running",
      "stopping g1 leaves g2 running",
    )
    const g2Table = host.instances().find((entry) => entry.name === g2Name)
    assert.ok(g2Table, "g2 instance exists")
    const restoredFile = join(g2Table.workspace, "work.txt")
    await waitFor(
      () => existsSync(restoredFile),
      (found) => found,
      AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
      "g2 restored work.txt",
    )
    assert.equal(readFileSync(restoredFile, "utf8"), "turn one")

    host.crash(g2Name)
    assert.equal(await waitHostState(host, g2, ["stopped"], abort), "stopped")
    const listed = await host.call<readonly { readonly name: string }[]>(
      "list",
      { conversation: g1.conversation },
      abort,
    )
    assert.equal(
      listed.ok?.some((entry) => entry.name === g2Name),
      true,
      "crashed g2 instance remains listed for sweep",
    )
    await host.call("start", g2, abort)
    assert.equal(await waitHostState(host, g2, ["running"], abort), "running")

    for (const fields of [g1, g2]) {
      const destroyed = await host.call<string>("destroy", fields, abort)
      assert.equal(destroyed.ok, "Confirmed")
    }
    const retired = await host.call("create", g1, abort)
    assert.equal(retired.error, "refused:KeyRetired")

    const left = await host.call<readonly { readonly name: string }[]>(
      "listDeployment",
      { deployment: DEPLOYMENT },
      abort,
    )
    assert.equal(
      (left.ok ?? []).some((entry) => entry.name.startsWith(`sbx-${g1.conversation}`)),
      false,
      "destroyed instances are no longer listed",
    )
  } finally {
    await host.close()
  }
}

export default story(
  {
    rule: "SBXLIFE-001",
    scenario: "sandbox-provider-and-gateway-lifecycle",
    needs: [
      "world.local",
      "world.window.chromium",
      "people.window",
      "fault.kill",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, seed, abort }) => {
    await verifyProviderLifecycle(seed, abort)

    const stack = await prepareSandboxGateway({
      world,
      owner: people.owner,
      abort,
    })
    try {
      const claude = world.agent("claude")
      const firstPrompt = `sandbox lifecycle before park ${seed}`
      const firstReply = `lifecycle-reply-one-${seed}`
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
      const workspace = stack.workspace(firstGen)
      assert.ok(workspace, `generation ${firstGen} has a workspace`)

      const assertParked = async (label: string) => {
        await waitFor(
          async () =>
            (await stack.client.sessions.get({ sessionId: conversationId })).lease
              ?.state === "ended",
          (ended) => ended,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          `${label}: slot to park`,
        )
        await waitFor(
          () => stack.agentProcesses(firstGen).length === 0,
          (quiet) => quiet,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          `${label}: zero agent processes left in sandbox`,
        )
      }
      await assertParked("after first turn")

      const stopPrompt = `sandbox lifecycle stop ${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: ["Working..."] }, { do: "wait-cancel" }],
      })
      await stack.typeInChat(conversationId, stopPrompt, abort)
      await waitFor(
        async () =>
          (await stack.client.sessions.get({ sessionId: conversationId })).messages.some(
            (each) => each.userText === stopPrompt && each.status === "running",
          ) && stack.agentProcesses(firstGen).length > 0,
        (running) => running,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "turn to run with an agent process in the sandbox",
      )
      await stack.stopInChat(abort)
      const stopped = await stack.waitTurnSettled(
        conversationId,
        stopPrompt,
        abort,
        30_000,
      )
      assert.notEqual(stopped.status, "completed", "Stop ended turn without completing")
      await assertParked("after Stop")

      const afterStop = (await stack.client.sessions.get({ sessionId: conversationId }))
        .sandbox
      assert.equal(afterStop?.state, "awake")
      assert.equal(afterStop?.generation, firstGen)

      const kept = `written before restart ${randomUUID()}`
      writeFileSync(join(workspace, MARKER), kept, { mode: 0o666 })
      const runnersBefore = stack.liveRunners()
      const sessionsBefore = stack.sessionsReady()
      await stack.restartAfterKill(abort)

      const resumedPrompt = `sandbox lifecycle after restart ${seed}`
      const resumedReply = `lifecycle-reply-resumed-${seed}`
      await claude.queueTurn({
        steps: [{ do: "text", chunks: [resumedReply] }, { do: "end" }],
      })
      await stack.typeInChat(conversationId, resumedPrompt, abort)
      const resumedTurn = await stack.waitTurnSettled(
        conversationId,
        resumedPrompt,
        abort,
      )
      assert.equal(resumedTurn.status, "completed")
      await stack.waitTranscriptContains(resumedReply, abort)

      const resumedSandbox = await stack.waitSandbox(
        conversationId,
        (sandbox) => sandbox?.state === "awake",
        abort,
      )
      assert.equal(resumedSandbox?.generation, firstGen)

      const runnersAfter = stack.liveRunners()
      assert.equal(runnersBefore.length, 1)
      assert.deepEqual(
        runnersAfter,
        runnersBefore,
        "runner PID carried over gateway SIGKILL + restart",
      )

      const opened = stack.sessionsReady().slice(sessionsBefore.length)
      const priorSession = sessionsBefore.at(-1)?.session
      assert.equal(opened.length, 1)
      assert.equal(opened[0]!.restored, true)
      assert.ok(priorSession)
      assert.equal(opened[0]!.session, priorSession)

      assert.equal(existsSync(join(workspace, MARKER)), true)
      assert.equal(readFileSync(join(workspace, MARKER), "utf8"), kept)
      await assertParked("after restart")
    } finally {
      await stack.close()
    }
  },
)
