import assert from "node:assert/strict"
import { chmodSync, mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { shellQuoted } from "../catalog-agents.ts"
import { OPENCODE_VERSION, foundProgramsFolder, removeFolder } from "../found-programs.ts"

const BASE = foundProgramsFolder()
const BIN = join(BASE, "login-bin")

function place(file: string, text: string): void {
  writeFileSync(file, text)
  chmodSync(file, 0o755)
}

const loginShell = `#!/bin/sh
for last; do :; done
PATH=${shellQuoted(BIN)}:/usr/bin:/bin
export PATH
exec /bin/sh -c "$last"
`

export default story(
  {
    rule: "HOSTRT-011",
    scenario: "ssh-host-reads-status",
    needs: ["world.local", "agent.mock", "fault.loginShell"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    try {
      mkdirSync(BIN, { recursive: true })
      place(
        join(BIN, "opencode"),
        `#!/bin/sh\n[ "$1" = "--version" ] && echo "${OPENCODE_VERSION}"\n`,
      )
      await world.server.restart({
        whileStopped: () => place(join(world.controlDir, "login-shell"), loginShell),
      })
      const client = await people.owner.app()
      const opencode = await waitFor(
        async () =>
          (await client.calls.agents.listRuntimes()).agents.find(
            (each) => each.agent === "opencode",
          ),
        (each) => each !== undefined && each.state !== "resolving" && !each.provisional,
        abort,
        "OpenCode's status from the startup capture to settle",
      )
      assert.ok(opencode, "runtimeStatus names no OpenCode")
      assert.equal(
        opencode.path,
        join(BIN, "opencode"),
        "a gateway with no window finds the program on its own login shell's PATH",
      )
      assert.equal(
        opencode.state,
        "ready",
        `a program on the login shell's PATH read ${opencode.state} (${opencode.invalidReason ?? "no reason"})`,
      )
      assert.equal(opencode.version, OPENCODE_VERSION)
      assert.equal(opencode.provisional, false)
    } finally {
      removeFolder(BASE)
    }
  },
)
