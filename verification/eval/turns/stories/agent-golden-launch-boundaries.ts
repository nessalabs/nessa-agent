import assert from "node:assert/strict"
import { chmodSync, existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, mock, story } from "../../src/index.ts"
import { replyText, seedConversation } from "../turns.ts"
import { forkChat } from "../../src/client-steps.ts"

const GOLDEN_DIR = join(repoRoot, "verification/agents/golden")
const GOLDEN_AGENTS = ["claude", "codex", "opencode", "kiro", "antigravity"] as const
const RECORDER = join(repoRoot, "scripts/fixtures/acp-recorder/acp-launch-recorder.mjs")

type GoldenFile = {
  readonly agent: string
  readonly steps: readonly {
    readonly step: string
    readonly processes?: readonly {
      readonly frames?: readonly {
        readonly method?: string
        readonly frame?: { readonly method?: string }
      }[]
    }[]
  }[]
}

type RuntimeEntry = {
  command?: string
  stagedRuntime?: string[]
  args?: string[]
}

function wrapWithRecorder(configPath: string, recordingDir: string): void {
  const config = JSON.parse(readFileSync(configPath, "utf8")) as {
    agents?: { runtimes?: Record<string, RuntimeEntry> }
  }
  const runtimes = config.agents?.runtimes
  assert.ok(runtimes, `missing runtimes in ${configPath}`)
  for (const agentName of ["codex", "claude"] as const) {
    if (!Object.hasOwn(runtimes, agentName)) continue
    const runtime = runtimes[agentName]
    if (!runtime?.command) continue
    const originalCommand = runtime.command
    const originalStaged = runtime.stagedRuntime ?? []
    const originalArgs = runtime.args ?? []
    const markerPath = join(recordingDir, `${agentName}.marker`)
    writeFileSync(markerPath, "")
    runtime.command = process.execPath
    runtime.stagedRuntime = []
    runtime.args = [
      RECORDER,
      markerPath,
      originalCommand,
      ...originalStaged,
      ...originalArgs,
    ]
  }
  writeFileSync(configPath, JSON.stringify(config))
  chmodSync(configPath, 0o600)
}

export default story(
  {
    rule: "AGENT-003",
    scenario: "golden-launch-boundaries",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    assert.ok(existsSync(RECORDER), `missing acp-launch-recorder at ${RECORDER}`)

    const goldens = new Map<string, GoldenFile>()
    for (const agent of GOLDEN_AGENTS) {
      const goldenPath = join(GOLDEN_DIR, `process-${agent}.json`)
      assert.ok(existsSync(goldenPath), `missing golden capture ${goldenPath}`)
      const parsed = JSON.parse(readFileSync(goldenPath, "utf8")) as GoldenFile
      assert.equal(parsed.agent, agent)
      assert.ok(Array.isArray(parsed.steps) && parsed.steps.length > 0)
      goldens.set(agent, parsed)
    }

    const recordingDir = world.server.directory
    const configPath = join(world.gateway.namespace, "config.json")
    await world.server.restart({
      whileStopped: () => wrapWithRecorder(configPath, recordingDir),
    })

    const client = await people.owner.connect()
    try {
      const listed = await client.calls.agents.list()
      assert.ok(listed.agents.some((each) => each.agent === "codex"))
      assert.ok(listed.agents.some((each) => each.agent === "claude"))

      for (const agentName of ["codex", "claude"] as const) {
        const handle = world.agent(agentName)
        const { conversationId, firstTurn } = await seedConversation(
          client,
          (queued) => handle.queueTurn(queued),
          agentName,
          `golden launch boundary turn on ${agentName}`,
          abort,
        )
        assert.equal(firstTurn.status, "completed")
        assert.ok(replyText(firstTurn).length > 0)

        const forked = await forkChat(client, conversationId)
        assert.ok(forked.conversationId)
        const deleted = await client.calls.sessions.delete({
          conversationId: forked.conversationId,
        })
        assert.equal(deleted.applied, true)

        const recordingFiles = readdirSync(recordingDir)
          .filter(
            (name) => name.startsWith(`${agentName}.marker-`) && name.endsWith(".jsonl"),
          )
          .sort()
        assert.ok(
          recordingFiles.length > 0,
          `missing ACP launch recording for ${agentName}`,
        )
        const recorded = recordingFiles.flatMap((name) =>
          readFileSync(join(recordingDir, name), "utf8")
            .split("\n")
            .filter(Boolean)
            .map(
              (line) =>
                JSON.parse(line) as {
                  readonly direction?: string
                  readonly frame?: { readonly method?: string }
                },
            ),
        )
        assert.ok(
          recorded.some((entry) => entry.direction === "launch"),
          `${agentName} recording must capture launch argv and environment`,
        )
        const methods = new Set(
          recorded
            .map((entry) => entry.frame?.method)
            .filter((method): method is string => typeof method === "string"),
        )
        for (const required of ["initialize", "session/new", "session/prompt"]) {
          assert.ok(
            methods.has(required),
            `${agentName} recording missing ACP method ${required}`,
          )
        }
        const golden = goldens.get(agentName)
        assert.ok(golden)
        const goldenMethods = new Set(
          golden.steps.flatMap((step) =>
            (step.processes ?? []).flatMap((proc) =>
              (proc.frames ?? [])
                .map((frame) => frame.frame?.method ?? frame.method)
                .filter((method): method is string => typeof method === "string"),
            ),
          ),
        )
        for (const required of ["initialize", "session/new", "session/prompt"]) {
          assert.ok(
            goldenMethods.has(required),
            `${agentName} golden file missing ACP method ${required}`,
          )
        }
      }
    } finally {
      client.close()
    }
  },
)
