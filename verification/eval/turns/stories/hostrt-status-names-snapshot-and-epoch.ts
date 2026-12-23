import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, type PersonClient } from "../../src/index.ts"
import { refusal } from "../../desktop/conversations.ts"

const EPOCH = /^[0-9a-f]{32}$/

async function stamped(client: PersonClient) {
  const status = await client.calls.agents.listRuntimes()
  const listed = await client.calls.agents.list()
  const described = await client.calls.agents.listDetails()
  assert.match(status.gatewayEpoch, EPOCH)
  assert.ok(status.snapshotId >= 1, `snapshotId ${status.snapshotId}`)
  for (const [what, answer] of [
    ["agents.list", listed],
    ["agents.describe", described],
  ] as const) {
    assert.equal(
      answer.gatewayEpoch,
      status.gatewayEpoch,
      `${what} came from another process`,
    )
    assert.equal(answer.snapshotId, status.snapshotId, `${what} read another snapshot`)
  }
  assert.equal(listed.catalog.source, "baseline")
  assert.ok(listed.catalog.revision >= 1)
  assert.deepEqual(
    status.agents.map((each) => each.agent),
    described.agents.map((each) => each.name),
    "runtimeStatus names every described agent, in listing order",
  )
  return status
}

export default story(
  {
    rule: "HOSTRT-040",
    scenario: "status-names-snapshot-and-epoch",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people }) => {
    const before = await stamped(await people.owner.app())
    for (const status of before.agents) {
      assert.equal(status.provisional, false)
      assert.equal(status.pinned, false)
    }
    const owner = await people.owner.app()
    const recheck = await owner.calls.agents.checkRuntimes(
      {},
      { requestId: randomUUID() },
    )
    assert.equal(recheck.gatewayEpoch, before.gatewayEpoch)
    assert.deepEqual(
      recheck.generations.map((each) => each.agent).sort(),
      before.agents.map((each) => each.agent).sort(),
      "Re-check answers a generation for every agent",
    )
    for (const each of recheck.generations) {
      const held = before.agents.find((status) => status.agent === each.agent)
      assert.ok(each.generation > held!.generation, `${each.agent} generation moves on`)
    }
    assert.equal(
      await refusal(
        owner.calls.agents.setExecutablePath(
          { agent: "codex", path: null },
          { requestId: randomUUID() },
        ),
      ),
      "allowed",
      "clearing a pin validates nothing",
    )
    await world.server.restart()
    const after = await stamped(await people.owner.connect({ app: true }))
    assert.notEqual(
      after.gatewayEpoch,
      before.gatewayEpoch,
      "a restart starts a new epoch",
    )
  },
)
