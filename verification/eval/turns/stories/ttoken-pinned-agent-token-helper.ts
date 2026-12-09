import assert from "node:assert/strict"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { NotReachedError } from "../../src/api.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { story, systemProcesses } from "../../src/index.ts"

const DEAD_PROXY = "http://127.0.0.1:9"
const LEAKED = {
  ANTHROPIC_API_KEY: "leaked-anthropic",
  CLAUDE_CODE_OAUTH_TOKEN: "leaked-oauth",
  ANTHROPIC_AUTH_TOKEN: "leaked-auth",
  OPENAI_API_KEY: "leaked-openai",
  CODEX_API_KEY: "leaked-codex",
} as const

const HARNESSES = join(repoRoot, "crates/nessa-sdk/harnesses")
const AGENTS = {
  claude: {
    bin: "claude-acp/node_modules/.bin/claude-agent-acp",
    model: "claude-sonnet-4-5-20250929",
  },
  codex: {
    bin: "codex-acp/node_modules/.bin/codex-acp",
    model: "gpt-5.2-codex",
  },
} as const

type AgentKey = keyof typeof AGENTS

type LaunchOutput = {
  readonly arguments: readonly string[]
  readonly environment: Readonly<Record<string, string>>
  readonly apiKeyHelper?: string
  readonly configFile: { readonly name: string; readonly text: string }
  readonly spec: {
    readonly removedCredentials: readonly string[]
    readonly session: { readonly codexDelivery?: string }
  }
}

type HelperRun = {
  readonly argv: readonly string[]
  readonly leaked: readonly string[]
}

type SeenRequest = {
  readonly path: string
  readonly status: number
  readonly account: string
  readonly model: string
}

type FakeProvider = {
  readonly url: string
  key(account: string): string
  fail(path: string, options: { readonly status: number; readonly times: number }): void
  seen(): readonly SeenRequest[]
  close(): Promise<void>
}

function writeHelperScript(dir: string): string {
  const path = join(dir, "token-helper.mjs")
  writeFileSync(
    path,
    [
      `#!${process.execPath}`,
      `import { appendFileSync, readFileSync } from "node:fs"`,
      `const leaked = ${JSON.stringify(Object.keys(LEAKED))}.filter((name) => name in process.env)`,
      `appendFileSync(${JSON.stringify(join(dir, "helper.jsonl"))}, JSON.stringify({ argv: process.argv.slice(2), leaked }) + "\\n")`,
      `process.stdout.write(readFileSync(${JSON.stringify(join(dir, "key.txt"))}, "utf8"))`,
    ].join("\n"),
  )
  chmodSync(path, 0o755)
  return path
}

function readHelperRuns(dir: string): readonly HelperRun[] {
  const path = join(dir, "helper.jsonl")
  if (!existsSync(path)) return []
  return readFileSync(path, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as HelperRun)
}

function assertNoLeak(launched: LaunchOutput, helper: readonly HelperRun[]): void {
  const removed = new Set(launched.spec.removedCredentials)
  assert.ok(removed.size > 0)
  for (const name of removed) {
    assert.equal(Object.hasOwn(launched.environment, name), false, name)
  }
  for (const run of helper) {
    assert.deepEqual(
      run.leaked.filter((name) => removed.has(name)),
      [],
      "a removed credential reached the helper",
    )
  }
}

export default story(
  {
    rule: "TTOKEN-006",
    scenario: "pinned-agent-token-helper",
    needs: [],
    world: {},
  },
  async ({ world, abort }) => {
    for (const agent of ["claude", "codex"] as const) {
      if (!existsSync(join(HARNESSES, AGENTS[agent].bin))) {
        throw new NotReachedError(
          ["agent.realCli"],
          `pinned ${agent} harness is not installed`,
        )
      }
    }

    const processes = systemProcesses()
    let launcher = process.env.NESSA_AGENT_LAUNCH_EXAMPLE
    if (!launcher) {
      const built = await processes.runUntil(
        {
          command: "cargo",
          args: ["build", "-q", "-p", "nessa-agent-launch", "--example", "launch"],
          cwd: repoRoot,
          env: process.env as Record<string, string>,
          tag: `launch-build-${world.id}`,
        },
        abort,
      )
      assert.equal(built.status, 0, built.stderr)
      launcher = join(
        process.env.CARGO_TARGET_DIR ?? join(repoRoot, "target"),
        "debug/examples/launch",
      )
    }
    assert.ok(existsSync(launcher), `missing launch example at ${launcher}`)

    const fakeModule = (await import(
      new URL("../../../desktop/scripts/lib/fake-model-provider.mjs", import.meta.url)
        .href
    )) as {
      FAKE_MODELS: { readonly anthropic: string; readonly responses: string }
      startFakeModelProvider(options: { readonly seed: number }): Promise<FakeProvider>
    }
    const models: Record<AgentKey, string> = {
      claude: fakeModule.FAKE_MODELS.anthropic,
      codex: fakeModule.FAKE_MODELS.responses,
    }

    const scratch = mkdtempSync(join(tmpdir(), "nessa-pinned-agents-"))
    const runTurn = async (
      agent: AgentKey,
      options: { readonly failWith?: number; readonly configFile?: boolean } = {},
    ) => {
      const provider = await fakeModule.startFakeModelProvider({ seed: 7 })
      try {
        const dir = mkdtempSync(join(scratch, `${agent}-`))
        const home = join(dir, "native")
        mkdirSync(home)
        const helper = writeHelperScript(dir)
        writeFileSync(join(dir, "key.txt"), provider.key("red"))

        const specRun = await processes.runUntil(
          {
            command: launcher,
            args: [
              agent,
              JSON.stringify({
                ModelBaseUrl: provider.url,
                TokenHelper: helper,
                Workspace: dir,
                TurnHome: dir,
                EgressProxy: DEAD_PROXY,
              }),
              home,
            ],
            cwd: repoRoot,
            env: { PATH: process.env.PATH ?? "", HOME: dir, ...LEAKED },
            tag: `launch-spec-${agent}-${world.id}`,
          },
          abort,
        )
        assert.equal(specRun.status, 0, specRun.stderr)
        const launched = JSON.parse(specRun.stdout) as LaunchOutput
        const env: Record<string, string> = { ...launched.environment }
        if (agent === "codex") {
          if (options.configFile !== false) {
            writeFileSync(join(home, launched.configFile.name), launched.configFile.text)
          }
          env.CODEX_CONFIG = JSON.stringify({ model: models.codex })
        }
        if (options.failWith !== undefined) {
          provider.fail("", { status: options.failWith, times: 1 })
        }

        const rpc = processes.openJsonRpc({
          command: join(HARNESSES, AGENTS[agent].bin),
          args: launched.arguments,
          cwd: dir,
          env,
          tag: `pinned-acp-${agent}-${world.id}`,
        })
        try {
          await rpc.call(
            "initialize",
            { protocolVersion: 1, clientCapabilities: {} },
            abort,
          )
          const meta =
            agent === "claude"
              ? {
                  claudeCode: {
                    options: {
                      model: models.claude,
                      settingSources: [],
                      settings: { apiKeyHelper: launched.apiKeyHelper },
                    },
                  },
                }
              : {}
          const opened = await rpc.call(
            "session/new",
            { cwd: dir, mcpServers: [], _meta: meta },
            abort,
          )
          if (opened.error !== undefined) {
            return {
              opened,
              prompted: undefined,
              launched,
              seen: provider.seen(),
              helper: readHelperRuns(dir),
            }
          }
          const sessionId = (opened.result as { readonly sessionId: string }).sessionId
          const prompted = await rpc.call(
            "session/prompt",
            { sessionId, prompt: [{ type: "text", text: "say hi" }] },
            abort,
          )
          return {
            opened,
            prompted,
            launched,
            seen: provider
              .seen()
              .filter((request) => /\/(messages|responses)$/.test(request.path)),
            helper: readHelperRuns(dir),
          }
        } finally {
          rpc.close()
        }
      } finally {
        await provider.close()
      }
    }

    try {
      for (const agent of ["claude", "codex"] as const) {
        const clean = await runTurn(agent)
        assert.equal(
          (clean.prompted?.result as { readonly stopReason?: string } | undefined)
            ?.stopReason,
          "end_turn",
          JSON.stringify(clean.prompted),
        )
        assert.equal(clean.seen.length, 1)
        assert.equal(clean.seen[0]?.status, 200)
        assert.equal(clean.seen[0]?.account, "red")
        assert.equal(clean.seen[0]?.model, models[agent])
        assert.ok(clean.helper.length >= 1)
        assert.deepEqual(clean.helper[0]?.argv, [
          agent === "claude" ? "anthropic" : "openai",
        ])
        assert.equal(clean.launched.environment.HTTPS_PROXY, DEAD_PROXY)
        assert.equal(clean.launched.environment.NO_PROXY, "127.0.0.1,localhost")
        assert.equal(clean.launched.environment.GIT_CONFIG_VALUE_0, DEAD_PROXY)
        assertNoLeak(clean.launched, clean.helper)

        const retried401 = await runTurn(agent, { failWith: 401 })
        assert.equal(
          (retried401.prompted?.result as { readonly stopReason?: string } | undefined)
            ?.stopReason,
          "end_turn",
        )
        assert.deepEqual(
          retried401.seen.map((request) => request.status),
          [401, 200],
        )
        assert.equal(retried401.helper.length, clean.helper.length + 1)
        assertNoLeak(retried401.launched, retried401.helper)

        const retried403 = await runTurn(agent, { failWith: 403 })
        assert.equal(
          (retried403.prompted?.result as { readonly stopReason?: string } | undefined)
            ?.stopReason,
          "end_turn",
        )
        assert.deepEqual(
          retried403.seen.map((request) => request.status),
          [403, 200],
        )
        assert.equal(
          retried403.helper.length,
          clean.helper.length + (agent === "claude" ? 1 : 0),
        )
      }

      const codexNoConfig = await runTurn("codex", { configFile: false })
      assert.equal(
        (codexNoConfig.opened.error as { readonly message?: string } | undefined)
          ?.message,
        "Authentication required",
      )
      assert.equal(codexNoConfig.seen.length, 0)
      assert.equal(codexNoConfig.launched.spec.session.codexDelivery, "configFile")
    } finally {
      rmSync(scratch, { recursive: true, force: true })
    }
  },
)
