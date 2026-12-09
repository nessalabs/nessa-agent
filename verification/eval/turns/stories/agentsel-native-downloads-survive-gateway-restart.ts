import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, story, systemProcesses } from "../../src/index.ts"
import { repoRoot } from "../../src/capabilities.ts"

const TARGET_AGENTS = ["claude", "codex"] as const

export default story(
  {
    rule: "AGENTSEL-010",
    scenario: "native-downloads-survive-gateway-restart",
    needs: ["world.local", "agent.realCli"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const processes = systemProcesses()
    const initial = await client.agents.installOptions()

    for (const agent of TARGET_AGENTS) {
      const offer = initial.agents.find((each) => each.agent === agent)
      assert.ok(offer, `missing install option for ${agent}`)
      const installed = await client.agents.install(agent, randomUUID())
      assert.equal(installed.agent, agent)

      const checked = await client.agents.installOptions()
      assert.equal(checked.agents.find((each) => each.agent === agent)?.installed, true)

      const reused = await world.server.run(["install-agent", agent], {
        timeoutMs: 60_000,
      })
      assert.equal(reused.status, 0, reused.stderr)
      const report = JSON.parse(reused.stdout) as {
        readonly downloaded: boolean
        readonly executable: string
      }
      assert.equal(report.downloaded, false)

      const version = await processes.runUntil(
        {
          command: report.executable,
          args: ["--version"],
          cwd: repoRoot,
          env: process.env as Record<string, string>,
          tag: `native-version-${agent}-${world.id}`,
        },
        abort,
      )
      assert.equal(version.status, 0, version.stderr)
    }

    await world.server.restart()
    const afterClient = await people.owner.connect()
    try {
      const restored = await afterClient.agents.installOptions()
      for (const agent of TARGET_AGENTS) {
        assert.equal(
          restored.agents.find((each) => each.agent === agent)?.installed,
          true,
        )
      }
    } finally {
      afterClient.close()
    }
  },
)
