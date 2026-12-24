import assert from "node:assert/strict"
import { chmodSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor, type PersonClient } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import type { GatewayServer } from "../../src/api.ts"

const ADAPTER = new URL(
  "../../../../crates/nessa-login-shell/src/infrastructure/account.rs",
  import.meta.url,
)

function captureBudgetMs(): number {
  const seconds =
    /pub const BUDGET: std::time::Duration = std::time::Duration::from_secs\((\d+)\);/.exec(
      readFileSync(ADAPTER, "utf8"),
    )?.[1]
  assert.ok(seconds !== undefined, "the login-shell adapter names its capture budget")
  return Number(seconds) * 1000
}
const SLACK_MS = 5_000
const CAPTURED_ENTRY = "/nessa-eval-captured/bin"

const answeringShell = `#!/bin/sh
for last; do :; done
PATH=${CAPTURED_ENTRY}:/usr/bin:/bin
export PATH
exec /bin/sh -c "$last"
`

const hangingShell = (pidFile: string) => `#!/bin/sh
echo $$ > ${JSON.stringify(pidFile)}
exec /bin/sleep 600
`

const probeServer = (pathFile: string) => `#!/bin/sh
printf '%s' "$PATH" > ${JSON.stringify(pathFile)}
exit 0
`

function place(file: string, text: string): void {
  writeFileSync(file, text)
  chmodSync(file, 0o755)
}

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

async function mcpPath(
  client: PersonClient,
  pathFile: string,
  abort: AbortSignal,
): Promise<string> {
  rmSync(pathFile, { force: true })
  await client.calls.plugins.checkMcpServer({ name: "envprobe" }).catch(() => undefined)
  const recorded = await waitFor(
    () => (existsSync(pathFile) ? readFileSync(pathFile, "utf8") : undefined),
    (text) => text !== undefined,
    abort,
    "the probe MCP server to record its PATH",
  )
  assert.ok(recorded !== undefined)
  return recorded
}

async function timedRestart(
  server: GatewayServer,
  whileStopped: () => void,
): Promise<number> {
  const timer = realTimer()
  const started = timer.now()
  await server.restart({ whileStopped })
  return timer.now() - started
}

export default story(
  {
    rule: "HOSTRT-011",
    scenario: "hanging-profile-does-not-block",
    needs: ["world.local", "agent.mock", "fault.loginShell"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const shell = join(world.controlDir, "login-shell")
    const pidFile = join(world.server.directory, "login-shell.pid")
    const server = join(world.server.directory, "envprobe.sh")
    const pathFile = join(world.server.directory, "envprobe.path")
    place(server, probeServer(pathFile))

    const owner = await people.owner.app()
    const { revision } = await owner.calls.plugins.listMcpServers()
    await owner.calls.plugins.saveMcpServer({
      revision,
      server: {
        kind: "stdio",
        name: "envprobe",
        command: server,
        args: [],
        env: [],
        enabled: false,
      },
    })

    const runsLog = () =>
      readFileSync(join(world.server.namespace, "logs", "runs.log"), "utf8")
    const told = await waitFor(
      async () =>
        runsLog()
          .split("\n")
          .filter((line) => line.endsWith("}"))
          .map((line) => JSON.parse(line) as { by?: string; event: string })
          .filter(({ event }) => event.startsWith("mcp_server.")),
      (events) => events.length >= 2,
      abort,
      "the saved MCP server in the log",
    )
    assert.deepEqual(
      told.map(({ by, event }) => [by, event]),
      [
        ["mcpServers.save", "mcp_server.save_requested"],
        ["mcpServers.save", "mcp_server.saved"],
      ],
    )
    assert.doesNotMatch(runsLog(), /envprobe/)

    const answered = await timedRestart(world.server, () => place(shell, answeringShell))
    const captured = await mcpPath(
      await people.owner.connect({ app: true }),
      pathFile,
      abort,
    )
    assert.equal(
      captured.split(":")[0],
      CAPTURED_ENTRY,
      "an MCP server starts with the PATH the startup capture found",
    )

    const hung = await timedRestart(world.server, () =>
      place(shell, hangingShell(pidFile)),
    )
    assert.ok(
      hung - answered < captureBudgetMs() + SLACK_MS,
      `a hanging profile held startup ${Math.round(hung - answered)} ms past an answering one`,
    )
    const pid = Number(readFileSync(pidFile, "utf8").trim())
    assert.ok(Number.isInteger(pid) && pid > 0, `pid file held ${pid}`)
    await waitFor(
      async () => alive(pid),
      (running) => !running,
      abort,
      "the hung login shell to be killed",
    )

    const after = await people.owner.connect({ app: true })
    const status = await after.calls.agents.listRuntimes()
    assert.ok(status.agents.length > 0, "the gateway serves while the profile hangs")
    const fallback = await mcpPath(after, pathFile, abort)
    assert.ok(fallback.length > 0, "an MCP server still gets a PATH")
    assert.ok(
      !fallback.split(":").includes(CAPTURED_ENTRY),
      "after a failed startup capture an MCP server starts with the gateway's own PATH",
    )
  },
)
