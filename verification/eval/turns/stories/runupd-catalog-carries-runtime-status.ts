import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "RUNUPD-002",
    scenario: "catalog-carries-published-status",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people }) => {
    const owner = await people.owner.app()
    const requestId = randomUUID()
    const cleared = await owner.agents.setExecutablePath("codex", null, requestId)
    assert.equal(cleared.status.agent, "codex")
    assert.equal(cleared.status.pinned, false, "clearing a pin leaves the agent unpinned")
    const again = await owner.agents.setExecutablePath("codex", null, requestId)
    assert.equal(again.status.pinned, false, "a retry of the same command answers the same")
    const status = await owner.agents.runtimeStatus()
    const listed = await owner.agents.list()
    assert.equal(listed.gatewayEpoch, status.gatewayEpoch)
    assert.deepEqual(
      listed.runtimes,
      status.agents,
      "agents.list carries the one published status agents.runtimeStatus reads",
    )
    const codex = status.agents.find((each) => each.agent === "codex")
    assert.ok(codex, "codex has a status")
    assert.ok(
      codex.generation >= cleared.status.generation,
      "a later read never shows an older generation than the answer",
    )
  },
)
