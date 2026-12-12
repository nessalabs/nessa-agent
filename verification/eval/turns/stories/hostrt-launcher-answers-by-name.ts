import assert from "node:assert/strict"
import { chmodSync, mkdirSync, symlinkSync, writeFileSync } from "node:fs"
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
const BIN = join(BASE, "bin")
const FOUND = join(BIN, "opencode")

function plantLauncher(): void {
  const tools = join(BASE, "tools")
  mkdirSync(tools, { recursive: true })
  mkdirSync(BIN, { recursive: true })
  const launcher = join(tools, "launcher")
  writeFileSync(
    launcher,
    [
      "#!/bin/sh",
      'case "$(basename "$0") $1" in',
      `  "opencode --version") echo "${OPENCODE_VERSION}" ;;`,
      '  *) echo "launcher: no tool named $(basename "$0")" >&2; exit 2 ;;',
      "esac",
      "",
    ].join("\n"),
  )
  chmodSync(launcher, 0o755)
  symlinkSync(launcher, FOUND)
}

export default story(
  {
    rule: "HOSTRT-042",
    scenario: "multiplexer-answers-by-name",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local({
        environment: { PATH: [BIN, process.env.PATH ?? ""].join(delimiter) },
      }),
      agents: { codex: mock.codex() },
    },
  },
  async ({ people, abort }) => {
    try {
      plantLauncher()
      const opencode = await settledOpencode(await people.owner.app(), abort)
      refuseWhenFoundElsewhere(opencode.path, BASE)
      assert.equal(
        opencode.state,
        "ready",
        `a launcher that answers by its name read ${opencode.state} (${opencode.invalidReason ?? "no reason"})`,
      )
      assert.equal(opencode.path, FOUND, "the status names the path it was found at")
      assert.equal(opencode.version, OPENCODE_VERSION)
    } finally {
      removeFolder(BASE)
    }
  },
)
