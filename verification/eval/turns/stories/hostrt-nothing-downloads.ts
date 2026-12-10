import assert from "node:assert/strict"
import { chmodSync, mkdirSync, readdirSync, statSync, writeFileSync } from "node:fs"
import { join, sep } from "node:path"
import { gateway, mock, story, type PersonClient } from "../../src/index.ts"

const OLD_STORE_AGENTS = ["claude", "codex", "opencode", "kiro", "antigravity"]

function storeRoots(directory: string): string[] {
  return readdirSync(directory, { recursive: true, encoding: "utf8" })
    .filter((path) => path === "agents" || path.endsWith(`${sep}agents`))
    .map((path) => join(directory, path))
    .filter((path) => statSync(path).isDirectory())
}

function seedOldStore(root: string): void {
  for (const agent of OLD_STORE_AGENTS) {
    const artifact = join(root, agent, "versions", "9.9.9", "old-build")
    mkdirSync(artifact, { recursive: true })
    const program = join(artifact, agent === "antigravity" ? "agy" : agent)
    writeFileSync(program, "#!/bin/sh\necho 9.9.9\n")
    chmodSync(program, 0o755)
    writeFileSync(
      join(root, agent, "installed.json"),
      JSON.stringify({ agent, version: "9.9.9", executable: program }),
    )
  }
}

async function resolved(client: PersonClient) {
  const { agents } = await client.agents.runtimeStatus()
  return agents.map(({ agent, state, path, version }) => ({
    agent,
    state,
    path,
    version,
  }))
}

export default story(
  {
    rule: "HOSTRT-029",
    scenario: "nothing-downloads",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people }) => {
    const before = await resolved(await people.owner.app())
    const roots = storeRoots(world.server.directory)
    assert.ok(
      roots.length > 0,
      "the gateway made no agents folder to plant the old store in",
    )
    for (const root of roots) seedOldStore(root)

    await world.server.restart()
    const after = await resolved(await people.owner.connect({ app: true }))

    assert.deepEqual(after, before, "an old managed store changed which programs resolve")
    for (const { agent, path } of after)
      for (const root of roots)
        assert.ok(
          path === undefined || !path.startsWith(root),
          `${agent} resolved to ${path}, inside the old store`,
        )
  },
)
