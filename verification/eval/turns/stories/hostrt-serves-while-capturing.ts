import assert from "node:assert/strict"
import { chmodSync, existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { shellQuoted } from "../catalog-agents.ts"

const CAPTURED_ENTRY = "/nessa-eval-captured/bin"
const OWN_PATH = "/nessa-eval-own/bin:/usr/bin:/bin"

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
    const owner = await people.owner.app()
    const probes = [
      { name: "envprobe", env: [] },
      { name: "ownpath", env: [{ name: "PATH", value: OWN_PATH }] },
    ]
    for (const { name, env } of probes) {
      const command = at(`${name}.sh`)
      place(command, probeServer(at(`${name}.path`)))
      const { revision } = await owner.plugins.listMcpServers()
      await owner.plugins.saveMcpServer({
        ifRevision: revision,
        server: { kind: "stdio", name, command, args: [], env, enabled: false },
      })
    }
    const recorded = (name: string) =>
      waitFor(
        () => {
          const file = at(`${name}.path`)
          return existsSync(file) ? readFileSync(file, "utf8") : ""
        },
        (text) => text !== "",
        abort,
        `the MCP server ${name} to record its PATH`,
      )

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

    const check = (name: string) =>
      client.plugins.checkMcpServer({ name }).catch(() => undefined)
    const checks = [check("envprobe"), check("ownpath")]
    assert.equal(
      await recorded("ownpath"),
      OWN_PATH,
      "an MCP server with a PATH of its own does not wait for the shell",
    )
    assert.ok(
      !existsSync(at("envprobe.path")),
      "one without, asked for before it, is not started yet",
    )
    assert.ok(!existsSync(answered), "the login shell is still running")
    writeFileSync(release, "")
    await Promise.all(checks)
    const path = await recorded("envprobe")
    assert.equal(
      path.split(":")[0],
      CAPTURED_ENTRY,
      "an MCP server asked for meanwhile starts with the PATH the shell gives",
    )
  },
)
