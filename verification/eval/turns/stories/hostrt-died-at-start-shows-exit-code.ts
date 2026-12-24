import assert from "node:assert/strict"
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { newChat } from "../../src/client-steps.ts"

type Config = {
  agents: { runtimes: Record<string, { command: string; args: string[] }> }
}

function launchThroughDyingProgram(namespace: string) {
  const path = join(namespace, "config.json")
  const config = JSON.parse(readFileSync(path, "utf8")) as Config
  const runtime = config.agents.runtimes.opencode
  assert.ok(runtime, "the world configured no opencode runtime")
  const folder = join(namespace, "opencode-program")
  mkdirSync(folder, { recursive: true })
  const program = join(folder, "opencode")
  writeFileSync(
    program,
    '#!/bin/sh\necho "sandbox: nested sandbox refused under $HOME" >&2\nexit 3\n',
  )
  chmodSync(program, 0o755)
  runtime.command = program
  writeFileSync(path, JSON.stringify(config))
}

export default story(
  {
    rule: "HOSTRT-044",
    scenario: "died-at-start-shows-exit-code",
    needs: ["world.local", "agent.mock", "agent.mock.opencode"],
    world: {
      gateway: gateway.local(),
      agents: { opencode: mock.opencode() },
    },
  },
  async ({ world, people }) => {
    assert.ok(world.gateway, "the world has no local gateway")
    launchThroughDyingProgram(world.gateway.namespace)
    await world.server.restart()
    const client = await people.owner.connect({ app: true })
    const refused = await newChat(client, { agent: "opencode" }).then(
      () => undefined,
      (error: { code?: string; message?: string; details?: unknown }) => error,
    )
    assert.ok(refused, "an agent that exits at start opened a session")
    assert.equal(refused.code, "agent_exited", JSON.stringify(refused))
    assert.deepEqual(refused.details, { code: 3 })
    assert.ok(
      !JSON.stringify([refused.message, refused]).includes("sandbox"),
      "what the agent printed reached the client",
    )
  },
)
