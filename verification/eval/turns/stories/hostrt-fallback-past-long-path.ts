import assert from "node:assert/strict"
import { chmodSync, mkdirSync, writeFileSync } from "node:fs"
import { delimiter, join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import {
  OPENCODE_VERSION,
  foundProgramsFolder,
  refuseWhenFoundElsewhere,
  removeFolder,
  settledOpencode,
} from "../found-programs.ts"

const BASE = foundProgramsFolder()
const HOME = join(BASE, "home")
const FALLBACK = join(HOME, ".opencode/bin/opencode")
const LONG_PATH = Array.from({ length: 24 }, (_, index) =>
  join(BASE, "path", String(index)),
)

function plantFallback(): void {
  mkdirSync(join(HOME, ".opencode/bin"), { recursive: true })
  writeFileSync(FALLBACK, `#!/bin/sh\necho "${OPENCODE_VERSION}"\n`)
  chmodSync(FALLBACK, 0o755)
}

export default story(
  {
    rule: "HOSTRT-041",
    scenario: "fallback-past-long-path",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local({
        environment: {
          get HOME() {
            mkdirSync(HOME, { recursive: true })
            return HOME
          },
          PATH: [...LONG_PATH, process.env.PATH ?? ""].join(delimiter),
        },
      }),
      agents: { codex: mock.codex() },
    },
  },
  async ({ people, abort }) => {
    try {
      plantFallback()
      const opencode = await settledOpencode(await people.owner.app(), abort)
      refuseWhenFoundElsewhere(opencode.path, BASE)
      assert.equal(
        opencode.state,
        "ready",
        `OpenCode at a catalog fallback path behind a ${LONG_PATH.length}-folder PATH read ${opencode.state}`,
      )
      assert.equal(opencode.path, FALLBACK)
      assert.equal(opencode.version, OPENCODE_VERSION)
    } finally {
      removeFolder(BASE)
    }
  },
)
