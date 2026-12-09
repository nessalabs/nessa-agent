import assert from "node:assert/strict"
import { existsSync, mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { delimiter, join } from "node:path"
import { test } from "node:test"
import { MOCK_AGENT_COMMANDS, gatewayEnvironment } from "./gateway-env.ts"

test("the world gateway finds the pinned mock agents by command name before the host's own", () => {
  const directory = mkdtempSync(join(tmpdir(), "eval-gateway-env-"))
  try {
    const env = gatewayEnvironment({ port: 1, instance: "eval" }, directory, {
      PATH: "/usr/bin",
    })
    assert.deepEqual(env.PATH?.split(delimiter), [MOCK_AGENT_COMMANDS, "/usr/bin"])
    const chosen = gatewayEnvironment(
      { port: 1, instance: "eval", environment: { PATH: "/opt/tools" } },
      mkdtempSync(join(directory, "chosen-")),
      { PATH: "/usr/bin" },
    )
    assert.deepEqual(chosen.PATH?.split(delimiter), [MOCK_AGENT_COMMANDS, "/opt/tools"])
    const bare = gatewayEnvironment(
      { port: 1, instance: "eval" },
      mkdtempSync(join(directory, "bare-")),
      {},
    )
    assert.deepEqual(bare.PATH?.split(delimiter), [MOCK_AGENT_COMMANDS])
    for (const command of ["mock-claude", "mock-codex", "mock-opencode", "mock-kiro"])
      assert.ok(existsSync(join(MOCK_AGENT_COMMANDS, command)), `${command} is installed`)
  } finally {
    rmSync(directory, { recursive: true, force: true })
  }
})
