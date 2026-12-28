import assert from "node:assert/strict"
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, mock, story, type PersonClient } from "../../src/index.ts"

const DIGEST = "a".repeat(64)

function programNames(): Record<string, string[]> {
  const catalog = JSON.parse(
    readFileSync(join(repoRoot, "catalog/runtimes.json"), "utf8"),
  )
  return Object.fromEntries(
    Object.entries(
      catalog.agents as Record<string, { detection: { names: string[] } }>,
    ).map(([agent, rules]) => [agent, rules.detection.names]),
  )
}

function plant(file: string, version: string): void {
  writeFileSync(file, `#!/bin/sh\necho ${version}\n`)
  chmodSync(file, 0o755)
}

function seedOldStore(root: string): string[] {
  const planted: string[] = []
  for (const [agent, names] of Object.entries(programNames())) {
    const home = join(root, agent)
    const version = "9.9.9"
    const artifact = join(home, "versions", version, DIGEST)
    for (const folder of [artifact, join(home, "bin")])
      mkdirSync(folder, { recursive: true })
    const files = []
    for (const name of names) {
      for (const file of [
        join(artifact, name),
        join(home, name),
        join(home, "bin", name),
      ]) {
        plant(file, version)
        planted.push(file)
      }
      files.push({ path: name, role: "launch" })
    }
    writeFileSync(
      join(home, "installed.json"),
      JSON.stringify({
        version,
        platform: process.platform === "darwin" ? "darwin-arm64" : "linux-x64",
        libc: process.platform === "darwin" ? null : "glibc",
        requires_avx2: false,
        digest: DIGEST,
        files,
      }),
    )
  }
  return planted
}

async function resolved(client: PersonClient) {
  const { items: agents } = await client.agents.listRuntimes()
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
    const namespace = world.gateway?.namespace
    assert.ok(namespace, "the world has no local gateway")
    const root = join(namespace, "agents")
    const planted = seedOldStore(root)
    assert.ok(planted.length > 0, "no old-store program was planted")

    await world.server.restart()
    const after = await resolved(await people.owner.connect({ app: true }))

    assert.deepEqual(after, before, "an old managed store changed which programs resolve")
    for (const { agent, path } of after)
      assert.ok(
        path === undefined || !path.startsWith(root),
        `${agent} resolved to ${path}, inside the old store`,
      )
  },
)
