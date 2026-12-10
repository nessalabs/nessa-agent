import assert from "node:assert/strict"
import { createHash, randomBytes, randomUUID } from "node:crypto"
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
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
import { startHostedCell } from "../hosted-cell.ts"
import { startPostgresDeployment } from "../postgres-deployment.ts"
import { recordedRunners, writeRunnerWrapper } from "../sandbox-gateway.ts"

const MARKER = "kept-across-a-boat-sleep.txt"
const IDLE_MS = 2_000

const suffix = (deployment: string) => deployment.replaceAll("-", "_")
const fingerprint = (key: string) =>
  `sha256:${createHash("sha256").update(key).digest("hex").slice(0, 16)}`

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
    rule: "BSBX-012",
    scenario: "hosted-boat-key-and-sleep-pair",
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

    const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-hosted-boat-"))
    const key = `boat_eval_${randomBytes(24).toString("hex")}`
    const keyFile = join(scratch, "boat-api-key")
    writeFileSync(keyFile, `${key}\n`, { mode: 0o600 })

    const modelProvider = await startModelProvider()
    const wrapper = writeRunnerWrapper({
      scratch,
      runner,
      agentArgv: claudeLaunch.argv,
      modelBaseUrl: modelProvider.anthropicUrl,
    })

    let cell: Awaited<ReturnType<typeof startHostedCell>> | undefined
    try {
      cell = await startHostedCell({
        scratch,
        runner: wrapper,
        cloud: "boat",
        now: () => world.clock.wallNow(),
        abort,
      })
      await cell.fault({ acceptKey: key }, abort)

      const pg = await startPostgresDeployment({
        abort,
        extraEnv: {
          ...cell.environment,
          NESSA_SANDBOX_MCP_STAND_IN: standIn,
          NESSA_SANDBOX_IDLE_SLEEP_MS: String(IDLE_MS),
          NESSA_SANDBOX_SWEEP_MS: "1000",
        },
      })
      let client: PersonClient | undefined
      try {
        pg.configureClaude(claudeLaunch.argv, claudeLaunch.model)
        const provisioned = await pg.provision(abort)
        assert.equal(provisioned.status, 0, `provision failed: ${provisioned.text}`)

        const set = await pg.command(
          ["deployment", "set-boat-key", "--key-file", keyFile],
          abort,
        )
        assert.equal(set.status, 0, `set-boat-key failed: ${set.text}`)
        assert.ok(set.text.includes(fingerprint(key)))
        assert.equal(set.text.includes(key), false, "set-boat-key must not print key")

        const kept = await pg.command(
          ["deployment", "set-boat-key", "--key-file", keyFile, "--if-absent"],
          abort,
        )
        assert.equal(kept.status, 0, `set-boat-key --if-absent failed: ${kept.text}`)
        assert.match(kept.text, /already stored/)
        assert.equal(kept.text.includes(key), false)

        const replicaA = await pg.start("a", abort)
        const leader = await pg.leader([replicaA], abort, 60_000)
        client = await pg.connect(leader)

        const conversationId = randomUUID()
        await client.conversation.create({ conversationId, agent: "claude" })

        const firstText = `hosted boat turn one ${seed}`
        await claude.queueTurn({
          steps: [{ do: "text", chunks: [`boat-reply-1-${seed}`] }, { do: "end" }],
        })
        await client.conversation.submit(
          client.conversation.prepare(conversationId, firstText),
        )
        await waitFor(
          async () =>
            (await client!.conversation.read(conversationId)).messages.some(
              (each) => each.userText === firstText && each.status === "completed",
            ),
          (done) => done,
          AbortSignal.any([abort, AbortSignal.timeout(120_000)]),
          "first turn on Boat sandbox to complete",
        )

        const awake = await waitFor(
          async () => {
            const { sandbox } = await client!.conversation.read(conversationId)
            return sandbox?.state === "awake" && (sandbox.generation ?? 0) > 0
              ? sandbox
              : null
          },
          (found) => found !== null,
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
          "Boat sandbox to wake",
        )
        assert.ok(awake?.generation)
        const firstGen = awake.generation

        const machines = async (generation: number) =>
          (await cell!.instances(abort)).filter((each) =>
            each.name?.endsWith(`-g${generation}`),
          )
        const [machine] = await machines(firstGen)
        assert.ok(machine?.name, `fake Boat holds sandbox for generation ${firstGen}`)
        assert.equal(machine.token, machine.name)
        assert.equal(
          JSON.stringify(machine).includes(key),
          false,
          "Boat sandbox metadata must not include API key",
        )

        const folder = cell.machine(machine.name)
        const workspace = join(folder, "fs", "workspace")
        assert.equal(existsSync(workspace), true)
        const markerText = `written on Boat before sleep ${randomUUID()}`
        writeFileSync(join(workspace, MARKER), markerText, { mode: 0o666 })

        const running = recordedRunners(folder)
        assert.ok(running.length > 0)
        await waitFor(
          async () => {
            const { sandbox } = await client!.conversation.read(conversationId)
            return sandbox?.state === "asleep" && sandbox.generation === firstGen
          },
          (asleep) => asleep,
          AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
          "idle Boat sandbox to sleep",
        )
        await waitFor(
          () => !running.some((pid) => processes.alive(pid)),
          (stopped) => stopped,
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
          "Boat runner to stop on sleep",
        )
        assert.equal(
          cell.bucket.requests.some(
            (each) => each.method === "PUT" && each.presigned && each.status === 200,
          ),
          true,
        )

        const secondText = `hosted boat turn two ${seed}`
        await claude.queueTurn({
          steps: [{ do: "text", chunks: [`boat-reply-2-${seed}`] }, { do: "end" }],
        })
        await client.conversation.submit(
          client.conversation.prepare(conversationId, secondText),
        )
        await waitFor(
          async () =>
            (await client!.conversation.read(conversationId)).messages.some(
              (each) => each.userText === secondText && each.status === "completed",
            ),
          (done) => done,
          AbortSignal.any([abort, AbortSignal.timeout(120_000)]),
          "second turn after Boat sleep to complete",
        )

        const next = await waitFor(
          async () => {
            const { sandbox } = await client!.conversation.read(conversationId)
            return sandbox?.state === "awake" && (sandbox.generation ?? 0) > firstGen
              ? sandbox
              : null
          },
          (found) => found !== null,
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
          "Boat sandbox to wake next generation",
        )
        assert.equal(next?.generation, firstGen + 1)

        const [woken] = await machines(firstGen + 1)
        assert.ok(woken?.name)
        const restored = join(cell.machine(woken.name), "fs", "workspace", MARKER)
        assert.equal(existsSync(restored), true)
        assert.equal(readFileSync(restored, "utf8"), markerText)

        await waitFor(
          async () => {
            const list = await cell!.instances(abort)
            return (
              !list.some((each) => each.name === machine.name) ||
              list.some((each) => each.name === machine.name && each.gone)
            )
          },
          (retired) => retired,
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
          "first generation Boat sandbox to retire",
        )

        const auditedRaw = await pg.sql(
          pg.postgres,
          `SELECT json_build_object('initiator', initiator, 'fields', fields) FROM "a_${suffix(pg.deployment)}".audit_events WHERE kind='deployment.boat_key_set' ORDER BY sequence`,
          abort,
        )
        const records = auditedRaw
          .split("\n")
          .filter(Boolean)
          .map(
            (row) =>
              JSON.parse(row) as {
                readonly initiator?: string
                readonly fields?: { readonly fingerprint?: string }
              },
          )
        assert.deepEqual(
          records.map((each) => each.fields?.fingerprint),
          [fingerprint(key)],
        )
        assert.equal(
          records.every((each) => /^operator:.+/.test(each.initiator ?? "")),
          true,
        )
        assert.equal(JSON.stringify(records).includes(key), false)

        const dump = await pg.dump(abort)
        assert.equal(dump.includes(key), false)
        assert.equal(dump.includes(Buffer.from(key).toString("hex")), false)
        assert.equal(pg.logs().includes(key), false)
        assert.equal(cell.said().includes(key), false)
      } finally {
        client?.close()
        await pg.close()
      }
    } finally {
      try {
        await cell?.close()
      } finally {
        await modelProvider.close().catch(() => {})
        rmSync(scratch, { recursive: true, force: true })
      }
    }
  },
)
