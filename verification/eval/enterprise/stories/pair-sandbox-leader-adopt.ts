import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import {
  gateway,
  mock,
  story,
  systemProcesses,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { sandboxRunnerExecutable } from "../../src/sandbox.ts"
import { startModelProvider } from "../fake-model-probe.ts"
import {
  startPostgresDeployment,
  type DeploymentReplica,
} from "../postgres-deployment.ts"
import { leaderFront, recordedRunners, writeRunnerWrapper } from "../sandbox-gateway.ts"

function readClaudeLaunch(namespace: string): {
  readonly argv: readonly string[]
  readonly model: string
} {
  const raw = JSON.parse(readFileSync(join(namespace, "config.json"), "utf8")) as {
    agents?: {
      runtimes?: Record<
        string,
        { command?: string; stagedRuntime?: string[]; args?: string[]; model?: string }
      >
    }
  }
  const runtime = raw.agents?.runtimes?.claude
  assert.ok(runtime?.command && runtime.model, "claude runtime configured")
  return {
    argv: [runtime.command, ...(runtime.stagedRuntime ?? []), ...(runtime.args ?? [])],
    model: runtime.model,
  }
}

export default story(
  {
    rule: "SBXLIFE-010",
    scenario: "sandbox-leader-failover-adopt",
    needs: ["world.postgres", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.postgres(), agents: { claude: mock.claude() } },
  },
  async ({ world, seed, abort }) => {
    const gatewayEndpoint = world.gateway
    assert.ok(gatewayEndpoint, "world.gateway is available")
    const runner = sandboxRunnerExecutable(undefined, process.env, repoRoot)
    if (!existsSync(runner)) {
      throw new Error(
        `nessa-sandbox-runner is not built (cargo build -p nessa-sandbox-runner): ${runner}`,
      )
    }
    const standIn =
      process.env.NESSA_SANDBOX_MCP_STAND_IN ??
      join(dirname(runner), "nessa-mcp-stand-in")
    const claudeLaunch = readClaudeLaunch(gatewayEndpoint.namespace)
    const claude = world.agent("claude")
    const processes = systemProcesses()

    const modelProvider = await startModelProvider()
    const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-sandbox-adopt-"))
    const wrapper = writeRunnerWrapper({
      scratch,
      runner,
      agentArgv: claudeLaunch.argv,
      modelBaseUrl: modelProvider.anthropicUrl,
    })

    let replicas: DeploymentReplica[] = []
    const front = await leaderFront(() => replicas)
    try {
      const pg = await startPostgresDeployment({
        abort,
        extraEnv: {
          NESSA_SANDBOX_PROVIDER: "local-process",
          NESSA_SANDBOX_RUNNER: wrapper,
          NESSA_SANDBOX_MCP_STAND_IN: standIn,
          NESSA_SANDBOX_RUNNER_URL: front.url,
          NESSA_SANDBOX_LOST_RUNNER_MS: "60000",
        },
      })
      let client: PersonClient | undefined
      let successor: PersonClient | undefined
      try {
        pg.configureClaude(claudeLaunch.argv, claudeLaunch.model)
        const provisioned = await pg.provision(abort)
        assert.equal(provisioned.status, 0, `provision failed: ${provisioned.text}`)

        const replicaA = await pg.start("a", abort)
        const replicaB = await pg.start("b", abort)
        replicas = [replicaA, replicaB]
        const first = await pg.leader(replicas, abort, 60_000)
        const standby = first === replicaA ? replicaB : replicaA

        client = await pg.connect(first)
        const conversationId = randomUUID()
        await client.conversation.create({ conversationId, agent: "claude" })

        const firstPrompt = `sandbox adopt before ${seed}`
        await claude.queueTurn({
          steps: [{ do: "text", chunks: [`adopt-reply-1-${seed}`] }, { do: "end" }],
        })
        await client.conversation.submit(
          client.conversation.prepare(conversationId, firstPrompt),
        )
        await waitFor(
          async () =>
            (await client!.conversation.read(conversationId)).messages.some(
              (each) => each.userText === firstPrompt && each.status === "completed",
            ),
          (done) => done,
          AbortSignal.any([abort, AbortSignal.timeout(120_000)]),
          "first turn before adopt to complete",
        )

        const awake = (await client.conversation.read(conversationId)).sandbox
        const runnersBefore = recordedRunners(pg.directory).filter((pid) =>
          processes.alive(pid),
        )
        assert.equal(awake?.state, "awake")
        assert.equal(runnersBefore.length, 1, "one live runner before leader kill")
        const generation = awake.generation

        const cutPrompt = `sandbox adopt cut ${seed}`
        const resumedReply = `adopt-resumed-${seed}`
        await claude.queueTurn({
          steps: [{ do: "text", chunks: ["Working..."] }, { do: "wait-cancel" }],
        })
        await client.conversation.submit(
          client.conversation.prepare(conversationId, cutPrompt),
        )
        await waitFor(
          async () =>
            (await client!.conversation.read(conversationId)).messages.some(
              (each) =>
                each.userText === cutPrompt &&
                each.status === "running" &&
                JSON.stringify(each.parts).includes("Working..."),
            ),
          (running) => running,
          AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
          "cut turn to start streaming Working... before leader kill",
        )

        await claude.queueTurn({
          steps: [{ do: "text", chunks: [resumedReply] }, { do: "end" }],
        })

        client.close()
        client = undefined
        const epoch = first.epoch()
        first.kill()
        assert.equal(await first.exited(5_000, abort), true)

        const next = await pg.leader([standby], abort, 30_000 + pg.ttlMs * 4)
        assert.ok(next.epoch() > epoch, `new leader epoch ${next.epoch()} > ${epoch}`)

        successor = await pg.connect(next)
        const carried = await waitFor(
          async () => {
            const view = await successor!.conversation
              .read(conversationId)
              .catch(() => null)
            return (
              view?.messages.find(
                (each) =>
                  each.retried === true &&
                  each.userText === cutPrompt &&
                  each.status === "completed",
              ) ?? null
            )
          },
          (found) => found !== null,
          AbortSignal.any([abort, AbortSignal.timeout(120_000)]),
          "new leader to retry and complete interrupted turn",
        )
        assert.ok(carried)
        assert.ok(JSON.stringify(carried).includes(resumedReply))

        const adopted = (await successor.conversation.read(conversationId)).sandbox
        assert.equal(adopted?.state, "awake")
        assert.equal(adopted?.generation, generation)

        const runnersAfter = recordedRunners(pg.directory).filter((pid) =>
          processes.alive(pid),
        )
        assert.deepEqual(
          runnersAfter,
          runnersBefore,
          "same runner PID adopted by successor leader",
        )

        const lastPrompt = `sandbox adopt after ${seed}`
        await claude.queueTurn({
          steps: [{ do: "text", chunks: [`adopt-reply-3-${seed}`] }, { do: "end" }],
        })
        await successor.conversation.submit(
          successor.conversation.prepare(conversationId, lastPrompt),
        )
        await waitFor(
          async () =>
            (await successor!.conversation.read(conversationId)).messages.some(
              (each) => each.userText === lastPrompt && each.status === "completed",
            ),
          (done) => done,
          AbortSignal.any([abort, AbortSignal.timeout(120_000)]),
          "turn after adopt to complete",
        )
        const final = (await successor.conversation.read(conversationId)).sandbox
        assert.equal(final?.generation, generation)
      } finally {
        client?.close()
        successor?.close()
        const left = recordedRunners(pg.directory).filter((pid) => processes.alive(pid))
        await pg.close()
        for (const pid of left) {
          if (processes.alive(pid)) processes.signal(pid, "SIGKILL")
        }
      }
    } finally {
      try {
        await front.close()
      } finally {
        await modelProvider.close().catch(() => {})
        rmSync(scratch, { recursive: true, force: true })
      }
    }
  },
)
