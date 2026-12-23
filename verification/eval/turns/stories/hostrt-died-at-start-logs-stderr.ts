import assert from "node:assert/strict"
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import { newChat } from "../../src/client-steps.ts"

type Config = {
  agents: { runtimes: Record<string, { command: string; args: string[] }> }
}

const LOGGED = "agent failed before it answered initialize"
const LOG_WAIT_MS = 10_000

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
    rule: "HOSTRT-043",
    scenario: "died-at-start-logs-stderr",
    needs: ["world.local", "agent.mock", "agent.mock.opencode"],
    world: {
      gateway: gateway.local(),
      agents: { opencode: mock.opencode() },
    },
  },
  async ({ world, people, abort }) => {
    const timer = realTimer()
    assert.ok(world.gateway, "the world has no local gateway")
    launchThroughDyingProgram(world.gateway.namespace)
    await world.server.restart()
    const client = await people.owner.connect({ app: true })
    const answer = await newChat(client, { agent: "opencode" }).then(
      () => undefined,
      (error: { code?: string }) => error.code ?? String(error),
    )
    assert.ok(answer !== undefined, "an agent that exits at start opened a session")
    const logged = () =>
      world.server
        .output()
        .split("\n")
        .find((each) => each.includes(LOGGED))
    const deadline = timer.now() + LOG_WAIT_MS
    while (logged() === undefined && timer.now() < deadline) await timer.sleep(50, abort)
    const line = logged()
    assert.ok(line, `the failed start was not logged within ${LOG_WAIT_MS} ms`)
    assert.ok(line?.includes("sandbox: nested sandbox refused under $HOME"), line)
    assert.ok(line?.includes("exit status: 3"), line)
    assert.ok(
      !world.server.output().includes(`refused under /`),
      "a home path was logged",
    )
  },
)
