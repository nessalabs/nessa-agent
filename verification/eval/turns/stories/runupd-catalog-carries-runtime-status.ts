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
    const cleared = await owner.calls.agents.setExecutablePath(
      { agent: "codex", path: null },
      { requestId },
    )
    assert.equal(cleared.status.agent, "codex")
    assert.equal(cleared.status.pinned, false, "clearing a pin leaves the agent unpinned")
    const again = await owner.calls.agents.setExecutablePath(
      { agent: "codex", path: null },
      { requestId },
    )
    assert.equal(
      again.status.pinned,
      false,
      "a retry of the same command answers the same",
    )
    const status = await owner.calls.agents.listRuntimes()
    const listed = await owner.calls.agents.list()
    assert.equal(listed.gatewayEpoch, status.gatewayEpoch)
    assert.deepEqual(
      listed.runtimes.map((each) => each.agent),
      status.agents.map((each) => each.agent),
      "agents.list carries a status for every agent agents.runtimeStatus names",
    )
    for (const read of status.agents) {
      const carried = listed.runtimes.find((each) => each.agent === read.agent)
      assert.ok(
        carried && carried.generation >= read.generation,
        `the later read of ${read.agent} is never older`,
      )
    }
    const codex = listed.runtimes.find((each) => each.agent === "codex")
    assert.ok(codex, "codex has a status")
    assert.ok(
      codex.generation >= cleared.status.generation,
      "a later read never shows an older generation than the answer",
    )
  },
)
