import assert from "node:assert/strict"
import { existsSync, mkdtempSync, rmSync } from "node:fs"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import { delimiter, join } from "node:path"
import { test } from "node:test"
import {
  FREE_PORTS,
  MOCK_AGENT_COMMANDS,
  freePort,
  gatewayEnvironment,
} from "./gateway-env.ts"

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

test("a free port can be listened on, is never handed out twice, and no outgoing connection is given it", async () => {
  const ports = await Promise.all(Array.from({ length: 50 }, () => freePort()))
  assert.equal(new Set(ports).size, ports.length)
  const lowestOutgoing = 32_768
  for (const port of ports)
    assert.ok(port >= FREE_PORTS.from && port < FREE_PORTS.to && port < lowestOutgoing)
  const server = createServer()
  await new Promise<void>((done, fail) => {
    server.once("error", fail)
    server.listen(ports[0], "127.0.0.1", done)
  })
  await new Promise((done) => server.close(done))
})
