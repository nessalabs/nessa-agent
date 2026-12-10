import assert from "node:assert/strict"
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import {
  gateway,
  mock,
  story,
  waitFor,
  type AgentHandle,
  type PersonClient,
} from "../../src/index.ts"

const TESTED = "1.18.31"

type Config = {
  agents: { runtimes: Record<string, { command: string; args: string[] }> }
}

function launchThroughWrapper(namespace: string): string {
  const path = join(namespace, "config.json")
  const config = JSON.parse(readFileSync(path, "utf8")) as Config
  const runtime = config.agents.runtimes.opencode
  assert.ok(runtime, "the world configured no opencode runtime")
  const folder = join(namespace, "opencode-program")
  mkdirSync(folder, { recursive: true })
  const wrapper = join(folder, "opencode")
  writeFileSync(
    wrapper,
    `#!/bin/sh\nMOCK_AGENTS_LAUNCHER="$0" exec "${runtime.command}" "$@"\n`,
  )
  chmodSync(wrapper, 0o755)
  runtime.command = wrapper
  writeFileSync(path, JSON.stringify(config))
  return wrapper
}

async function turnOn(
  client: PersonClient,
  prompt: string,
  abort: AbortSignal,
) {
  const { conversationId } = await client.conversation.create({ agent: "opencode" })
  await client.conversation.submit(client.conversation.prepare(conversationId, prompt))
  return waitFor(
    async () =>
      (await client.conversation.read(conversationId)).messages.find(
        (each) => each.userText === prompt,
      ),
    (turn) => turn !== undefined && (turn.status === "completed" || turn.status === "failed"),
    abort,
    `the turn "${prompt}" to settle`,
  )
}

async function received(agent: AgentHandle) {
  const counts = new Map<string, number>()
  for (const { direction, frame } of await agent.frames()) {
    const method = (frame as { method?: unknown }).method
    if (direction === "received" && typeof method === "string")
      counts.set(method, (counts.get(method) ?? 0) + 1)
  }
  return (method: string) => counts.get(method) ?? 0
}

export default story(
  {
    rule: "HOSTRT-021",
    scenario: "direct-agent-version-band",
    needs: ["world.local", "agent.mock", "agent.mock.opencode"],
    world: { gateway: gateway.local(), agents: { opencode: mock.opencode() } },
  },
  async ({ world, people, abort }) => {
    const namespace = world.gateway?.namespace
    assert.ok(namespace, "the world has no local gateway")
    const wrapper = launchThroughWrapper(namespace)
    const report = (version: string) => writeFileSync(`${wrapper}.version`, `${version}\n`)
    report(TESTED)
    await world.server.restart()
    const client = await people.owner.connect({ app: true })
    const opencode = world.agent("opencode")

    for (const version of ["1.18.32", "1.18.30"]) {
      report(version)
      const before = await received(opencode)
      const refused = await client.conversation.create({ agent: "opencode" }).then(
        () => undefined,
        (error: { code?: string }) => error.code ?? String(error),
      )
      assert.equal(refused, "agent_operation_failed", `opencode ${version} opened a session`)
      const after = await received(opencode)
      assert.ok(
        after("initialize") > before("initialize"),
        `opencode ${version} was never started`,
      )
      for (const method of ["session/new", "session/prompt"])
        assert.equal(after(method), before(method), `opencode ${version} was sent ${method}`)
    }

    report(TESTED)
    await opencode.queueTurn({ steps: [{ do: "text", chunks: ["in band"] }, { do: "end" }] })
    const ran = await turnOn(client, `run on ${TESTED}`, abort)
    assert.equal(ran?.status, "completed", `opencode ${TESTED}: ${ran?.error}`)
  },
)
