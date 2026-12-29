import assert from "node:assert/strict"
import { chmodSync, existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { setTimeout } from "node:timers/promises"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { shellQuoted } from "../catalog-agents.ts"

const CAPTURED_ENTRY = "/nessa-eval-captured/bin"

const heldShell = (holding: string, release: string, answered: string) => `#!/bin/sh
for last; do :; done
: > ${shellQuoted(holding)}
while [ ! -e ${shellQuoted(release)} ]; do /bin/sleep 0.05; done
: > ${shellQuoted(answered)}
PATH=${CAPTURED_ENTRY}:/usr/bin:/bin
export PATH
exec /bin/sh -c "$last"
`

const probeServer = (pathFile: string) => `#!/bin/sh
printf '%s' "$PATH" > ${shellQuoted(pathFile)}
exit 0
`

function place(file: string, text: string): void {
  writeFileSync(file, text)
  chmodSync(file, 0o755)
}

export default story(
  {
    rule: "HOSTRT-011",
    scenario: "serves-while-capturing",
    needs: ["world.local", "agent.mock", "fault.loginShell"],
    world: { gateway: gateway.local(), agents: { opencode: mock.opencode() } },
  },
  async ({ world, people, abort }) => {
    const at = (name: string) => join(world.server.directory, name)
    const [holding, release, answered] = [
      at("shell-holding"),
      at("shell-release"),
      at("shell-answered"),
    ]
    const server = at("envprobe.sh")
    const pathFile = at("envprobe.path")
    place(server, probeServer(pathFile))
    const owner = await people.owner.app()
    const { revision } = await owner.plugins.listMcpServers()
    await owner.plugins.saveMcpServer({
      ifRevision: revision,
      server: {
        kind: "stdio",
        name: "envprobe",
        command: server,
        args: [],
        env: [],
        enabled: false,
      },
    })

    await world.server.restart({
      whileStopped: () =>
        place(
          join(world.controlDir, "login-shell"),
          heldShell(holding, release, answered),
        ),
    })
    await waitFor(
      () => existsSync(holding),
      (started) => started,
      abort,
      "the login shell to start",
    )
    const client = await people.owner.connect({ app: true })
    const runtimes = await client.agents.listRuntimes()
    assert.ok(runtimes.items.length > 0)
    assert.ok(
      !existsSync(answered),
      "the gateway answers while its login shell is still running",
    )

    const checked = client.plugins
      .checkMcpServer({ name: "envprobe" })
      .catch(() => undefined)
    const meanwhile = await Promise.race([
      checked.then(() => "ended"),
      setTimeout(1_000, "waits", { signal: abort }),
    ])
    assert.equal(meanwhile, "waits", "the check waits for the login shell")
    assert.ok(!existsSync(pathFile), "the MCP server is not started before it")
    writeFileSync(release, "")
    await checked
    const path = await waitFor(
      () => (existsSync(pathFile) ? readFileSync(pathFile, "utf8") : ""),
      (text) => text !== "",
      abort,
      "the probe MCP server to record its PATH",
    )
    assert.equal(
      path.split(":")[0],
      CAPTURED_ENTRY,
      "an MCP server asked for meanwhile starts with the PATH the shell gives",
    )
  },
)
