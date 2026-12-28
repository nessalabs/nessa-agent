import assert from "node:assert/strict"
import { chmodSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import {
  gateway,
  mock,
  story,
  waitFor,
  type AgentHandle,
  type PersonClient,
} from "../../src/index.ts"
import { writeOverride } from "../pages/catalog-override.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

type Agent = "opencode" | "kiro"

type Band = {
  adapter: string
  minCliVersion: string
  maxTestedCliVersion: string
  enforceMaxTested: boolean
}

type Config = {
  agents: { runtimes: Record<string, { command: string; args: string[] }> }
}

function directBand(agent: Agent): Band {
  const catalog = JSON.parse(
    readFileSync(join(repoRoot, "catalog/runtimes.json"), "utf8"),
  )
  const band = (catalog.agents[agent].bands as Band[]).find(
    (each) => each.adapter === "direct",
  )
  assert.ok(band, `the catalog has no direct band for ${agent}`)
  return band
}

function step(version: string, by: number): string {
  const [major, minor, patch] = version.split(".").map(Number)
  return `${major}.${minor}.${patch + by}`
}

function launchThroughWrappers(namespace: string, agents: readonly Agent[]) {
  const path = join(namespace, "config.json")
  const config = JSON.parse(readFileSync(path, "utf8")) as Config
  const wrappers = new Map<Agent, string>()
  for (const agent of agents) {
    const runtime = config.agents.runtimes[agent]
    assert.ok(runtime, `the world configured no ${agent} runtime`)
    const folder = join(namespace, `${agent}-program`)
    mkdirSync(folder, { recursive: true })
    const wrapper = join(folder, agent)
    writeFileSync(
      wrapper,
      `#!/bin/sh\nMOCK_AGENTS_LAUNCHER="$0" exec "${runtime.command}" "$@"\n`,
    )
    chmodSync(wrapper, 0o755)
    runtime.command = wrapper
    wrappers.set(agent, wrapper)
  }
  writeFileSync(path, JSON.stringify(config))
  return (agent: Agent, version: string) =>
    writeFileSync(`${wrappers.get(agent)}.version`, `${version}\n`)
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

async function refused(client: PersonClient, handle: AgentHandle, why: string) {
  const before = await received(handle)
  const answer = await newChat(client, { agent: handle.kind }).then(
    () => undefined,
    (error: { code?: string }) => error.code ?? String(error),
  )
  assert.equal(answer, "agent_operation_failed", `${handle.kind} ${why} opened a session`)
  const after = await received(handle)
  assert.ok(
    after("initialize") > before("initialize"),
    `${handle.kind} ${why} never started`,
  )
  for (const method of ["session/new", "session/prompt"])
    assert.equal(
      after(method),
      before(method),
      `${handle.kind} ${why} was sent ${method}`,
    )
}

async function runs(
  client: PersonClient,
  handle: AgentHandle,
  prompt: string,
  abort: AbortSignal,
) {
  await handle.queueTurn({ steps: [{ do: "text", chunks: ["in band"] }, { do: "end" }] })
  const { sessionId: conversationId } = await newChat(client, { agent: handle.kind })
  await sendText(client, conversationId, prompt)
  const turn = await waitFor(
    async () =>
      (await client.sessions.get({ sessionId: conversationId })).messages.find(
        (each) => each.userText === prompt,
      ),
    (turn) => turn?.status === "completed" || turn?.status === "failed",
    abort,
    `the turn "${prompt}" to settle`,
  )
  assert.equal(turn?.status, "completed", `${handle.kind} "${prompt}": ${turn?.error}`)
}

function untestedIn(value: unknown): Record<string, unknown>[] {
  if (typeof value !== "object" || value === null) return []
  const record = value as Record<string, unknown>
  if (record.kind === "untested_version_launch") return [record]
  return Object.values(record).flatMap(untestedIn)
}

function auditedUntested(directory: string): Record<string, unknown>[] {
  return readdirSync(directory, { recursive: true, encoding: "utf8" })
    .filter((path) => path.split("/").includes("audit"))
    .flatMap((path) => {
      try {
        return readFileSync(join(directory, path), "utf8").split("\n")
      } catch {
        return []
      }
    })
    .filter((line) => line.includes("untested_version_launch"))
    .flatMap((line) => untestedIn(JSON.parse(line)))
}

export default story(
  {
    rule: "HOSTRT-021",
    scenario: "direct-agent-version-band",
    needs: ["world.local", "agent.mock", "agent.mock.opencode", "agent.mock.kiro"],
    world: {
      gateway: gateway.local(),
      agents: { opencode: mock.opencode(), kiro: mock.kiro() },
    },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway, "the world has no local gateway")
    const { namespace, directory } = world.gateway
    const opencodeBand = directBand("opencode")
    const kiroBand = directBand("kiro")
    assert.ok(opencodeBand.enforceMaxTested, "opencode's band no longer enforces its max")
    assert.ok(!kiroBand.enforceMaxTested, "kiro's band now enforces its max")
    const tested = opencodeBand.maxTestedCliVersion
    const report = launchThroughWrappers(namespace, ["opencode", "kiro"])
    report("opencode", tested)
    report("kiro", kiroBand.maxTestedCliVersion)
    await world.server.restart()
    const client = await people.owner.connect({ app: true })
    const opencode = world.agent("opencode")
    const kiro = world.agent("kiro")

    await runs(client, opencode, `opencode at ${tested}`, abort)

    report("opencode", step(tested, 1))
    await refused(client, opencode, "above its enforced max-tested")
    report("opencode", step(opencodeBand.minCliVersion, -1))
    await refused(client, opencode, "below its minimum")

    report("opencode", tested)
    writeOverride(namespace, { runtimes: { opencode: { blockedCliVersions: [tested] } } })
    await waitFor(
      () => client.agents.list(),
      (listed) => listed.catalog.overrideState === "applied",
      abort,
      "the override blocking the tested version to apply",
    )
    await refused(client, opencode, "at a version the catalog blocked")

    const above = step(kiroBand.maxTestedCliVersion, 1)
    report("kiro", above)
    assert.deepEqual(auditedUntested(directory), [])
    await runs(client, kiro, `kiro at ${above}`, abort)
    const audited = auditedUntested(directory)
    assert.equal(audited.length, 1, JSON.stringify(audited))
    assert.deepEqual(
      {
        agent: audited[0].agent,
        version: audited[0].version,
        maxTestedVersion: audited[0].maxTestedVersion,
      },
      { agent: "kiro", version: above, maxTestedVersion: kiroBand.maxTestedCliVersion },
    )
  },
)
